// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Loading the model and splitting one file into voice and music.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use demucs_core::listener::{ForwardEvent, ForwardListener};
use demucs_core::model::metadata::StemId;
use demucs_core::{num_chunks, Demucs, ModelOptions};

use crate::audio::{add_into, read_wav, write_wav};
use crate::{emit_progress, emit_status};

#[cfg(not(feature = "cpu"))]
use burn::backend::wgpu::{graphics::AutoGraphicsApi, init_setup, RuntimeOptions};
#[cfg(not(feature = "cpu"))]
use cubecl::config::{autotune::AutotuneConfig, cache::CacheConfig, GlobalConfig};

#[cfg(not(feature = "cpu"))]
type B = burn::backend::wgpu::Wgpu;
#[cfg(feature = "cpu")]
type B = burn::backend::NdArray<f32>;

/// Steps the network reports for each piece of audio: 8 encoder layers, the transformer,
/// 8 decoder layers and the final scaling.
const STEPS_PER_CHUNK: usize = 18;

pub struct Done {
    pub voice: PathBuf,
    pub music: PathBuf,
}

/// Counts the network's steps and tells the editor when the whole percent changes.
struct Progress {
    done: usize,
    total: usize,
    last_percent: i64,
}

impl Progress {
    fn new(chunks: usize) -> Self {
        Progress {
            done: 0,
            total: (chunks * STEPS_PER_CHUNK).max(1),
            last_percent: -1,
        }
    }

    /// The new fraction when a step counted and the whole percent moved on.
    fn step(&mut self) -> Option<f64> {
        self.done = (self.done + 1).min(self.total);
        let fraction = self.done as f64 / self.total as f64;
        let percent = (fraction * 100.0).floor() as i64;
        if percent == self.last_percent {
            return None;
        }
        self.last_percent = percent;
        Some(fraction)
    }
}

impl ForwardListener for Progress {
    fn on_event(&mut self, event: ForwardEvent) {
        if matches!(
            event,
            ForwardEvent::EncoderDone { .. }
                | ForwardEvent::DecoderDone { .. }
                | ForwardEvent::TransformerDone { .. }
                | ForwardEvent::Denormalized
        ) {
            if let Some(f) = self.step() {
                emit_progress(f);
            }
        }
    }
}

pub fn separate(model: &Path, input: &Path, out: &Path) -> Result<Done> {
    emit_status("Reading the clip");
    let audio = read_wav(input)?;
    emit_status("Loading the model");
    let bytes = std::fs::read(model)
        .with_context(|| format!("Could not read the model file {}", model.display()))?;
    let net = load(&bytes)?;

    emit_status("Separating");
    let n44 = if audio.rate == 44_100 {
        audio.left.len()
    } else {
        (audio.left.len() as f64 * 44_100.0 / f64::from(audio.rate)).ceil() as usize
    };
    let mut progress = Progress::new(num_chunks(n44));
    let stems = pollster::block_on(net.separate_with_listener(
        &audio.left,
        &audio.right,
        audio.rate,
        &mut progress,
    ))
    .context("The separation failed")?;

    let mut voice = None;
    let mut music: Option<(Vec<f32>, Vec<f32>)> = None;
    for stem in stems {
        if stem.id == StemId::Vocals {
            voice = Some((stem.left, stem.right));
        } else {
            match music.as_mut() {
                Some((l, r)) => {
                    add_into(l, &stem.left);
                    add_into(r, &stem.right);
                }
                None => music = Some((stem.left, stem.right)),
            }
        }
    }
    let (Some(voice), Some(music)) = (voice, music) else {
        bail!("The model did not give a voice part and a music part. Is it the right file?");
    };

    std::fs::create_dir_all(out).with_context(|| format!("Could not create {}", out.display()))?;
    emit_status("Writing the results");
    let voice_path = out.join("voice.wav");
    let music_path = out.join("music.wav");
    write_wav(&voice_path, &voice.0, &voice.1, audio.rate)?;
    write_wav(&music_path, &music.0, &music.1, audio.rate)?;
    Ok(Done {
        voice: voice_path,
        music: music_path,
    })
}

/// The graphics card (or the processor, in the processor-only build), set up for one run.
#[cfg(not(feature = "cpu"))]
fn device() -> <B as burn::tensor::backend::Backend>::Device {
    let device = Default::default();
    GlobalConfig::set(GlobalConfig {
        autotune: AutotuneConfig {
            cache: CacheConfig::Global,
            ..Default::default()
        },
        ..Default::default()
    });
    init_setup::<AutoGraphicsApi>(
        &device,
        RuntimeOptions {
            tasks_max: 128,
            ..Default::default()
        },
    );
    device
}

#[cfg(feature = "cpu")]
fn device() -> <B as burn::tensor::backend::Backend>::Device {
    Default::default()
}

#[cfg(not(feature = "cpu"))]
fn load(bytes: &[u8]) -> Result<Demucs<B>> {
    let device = device();
    let net = Demucs::<B>::from_bytes(ModelOptions::FourStem, bytes, device)
        .context("The model file could not be loaded. It must be htdemucs.safetensors.")?;
    // The first run compiles the graphics card's programs, which takes a while. Later runs
    // find them kept on disk.
    let cache_dir = CacheConfig::Global.root().join("autotune");
    let cached =
        cache_dir.is_dir() && std::fs::read_dir(&cache_dir).is_ok_and(|mut d| d.next().is_some());
    if !cached {
        emit_status("Preparing the graphics card (first run only)");
        pollster::block_on(net.warmup());
    }
    Ok(net)
}

#[cfg(feature = "cpu")]
fn load(bytes: &[u8]) -> Result<Demucs<B>> {
    Demucs::<B>::from_bytes(ModelOptions::FourStem, bytes, Default::default())
        .context("The model file could not be loaded. It must be htdemucs.safetensors.")
}

/// Splits a clip with an MDX-Net model (UVR). The clip must be at 44.1 kHz; the editor converts it first.
pub fn separate_mdx(model: &Path, input: &Path, out: &Path) -> Result<Done> {
    emit_status("Reading the clip");
    let audio = read_wav(input)?;
    let rate = audio.rate;
    // The model works at 44.1 kHz. Another rate is converted for it and the results are
    // converted back, so the files keep the recording's own rate.
    let audio = if rate == 44_100 {
        audio
    } else {
        emit_status("Converting to 44.1 kHz");
        crate::audio::Stereo {
            left: crate::resample::convert(&audio.left, rate, 44_100)?,
            right: crate::resample::convert(&audio.right, rate, 44_100)?,
            rate: 44_100,
        }
    };
    emit_status("Loading the model");
    let bytes = std::fs::read(model)
        .with_context(|| format!("Could not read the model file {}", model.display()))?;
    let graph = crate::onnx::parse(&bytes)
        .context("The model file could not be read. It must be an MDX-Net .onnx file.")?;
    drop(bytes);
    let device = device();
    let net = crate::mdx::Net::<B>::new(graph, &device)?;

    emit_status("Separating");
    let mut last = -1i64;
    let (vl, vr) = crate::mdx::voice(
        &net,
        crate::mdx::VOC_FT,
        &audio.left,
        &audio.right,
        &device,
        |f| {
            let pct = (f * 100.0).floor() as i64;
            if pct != last {
                last = pct;
                emit_progress(f);
            }
        },
    )
    .context("The separation failed")?;
    let mut ml = audio.left.clone();
    let mut mr = audio.right.clone();
    for (m, v) in ml.iter_mut().zip(&vl) {
        *m -= v;
    }
    for (m, v) in mr.iter_mut().zip(&vr) {
        *m -= v;
    }

    let (vl, vr, ml, mr) = if rate == 44_100 {
        (vl, vr, ml, mr)
    } else {
        emit_status("Converting back");
        (
            crate::resample::convert(&vl, 44_100, rate)?,
            crate::resample::convert(&vr, 44_100, rate)?,
            crate::resample::convert(&ml, 44_100, rate)?,
            crate::resample::convert(&mr, 44_100, rate)?,
        )
    };
    std::fs::create_dir_all(out).with_context(|| format!("Could not create {}", out.display()))?;
    emit_status("Writing the results");
    let voice_path = out.join("voice.wav");
    let music_path = out.join("music.wav");
    write_wav(&voice_path, &vl, &vr, rate)?;
    write_wav(&music_path, &ml, &mr, rate)?;
    Ok(Done {
        voice: voice_path,
        music: music_path,
    })
}

#[cfg(test)]
mod tests {
    use super::Progress;

    #[test]
    fn reports_each_whole_percent_once_and_ends_at_one() {
        let mut p = Progress::new(1);
        let mut seen = Vec::new();
        for _ in 0..40 {
            if let Some(f) = p.step() {
                seen.push(f);
            }
        }
        assert!(seen.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(*seen.last().unwrap(), 1.0);
        assert!(seen.len() <= 19);
    }

    #[test]
    fn more_chunks_means_smaller_steps() {
        let mut p = Progress::new(10);
        assert!(p.step().unwrap() < 0.01);
    }
}
