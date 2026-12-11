// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clips with a frequency mask. The clip's Voice Chain is run over the clip's
//! region once, and the result is blended in only inside the mask's boxes
//! (`dsp::spectral::apply_inside`). The blended region is kept as a copy in the
//! app's cache folder and the clip plays from that copy, so playback pays no
//! extra cost and the original file is never changed. The copy's name comes
//! from the file, the region, the boxes and the chain, so any change to them
//! makes a new copy and the old one is left for the cache cleaner.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::codecs::AudioReader;
use crate::dsp::spectral::{apply_inside, Mask};
use crate::session::model::{EffectChain, MaskBox};

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Where masked copies go (set once at startup).
pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

/// What a masked copy is made from.
pub struct Job<'a> {
    pub path: &'a Path,
    /// The audio stream of the file the clip plays (None is the default one).
    pub stream: Option<u32>,
    /// First and last (exclusive) source sample of the clip, at the file's rate.
    pub source_in: u64,
    pub source_out: u64,
    pub session_rate: u32,
    pub boxes: &'a [MaskBox],
    pub chain: &'a EffectChain,
}

fn copy_path(dir: &Path, job: &Job) -> Option<PathBuf> {
    let meta = std::fs::metadata(job.path).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let boxes = serde_json::to_string(job.boxes).ok()?;
    let chain = serde_json::to_string(job.chain).ok()?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in job
        .path
        .to_string_lossy()
        .bytes()
        .chain(meta.len().to_le_bytes())
        .chain(modified.to_le_bytes())
        .chain(job.source_in.to_le_bytes())
        .chain(job.source_out.to_le_bytes())
        .chain(job.session_rate.to_le_bytes())
        .chain(boxes.bytes())
        .chain(chain.bytes())
        .chain(job.stream.map(u32::to_le_bytes).into_iter().flatten())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    Some(dir.join(format!("{h:016x}.wav")))
}

/// The masked copy, if it has been made.
pub fn cached(job: &Job) -> Option<PathBuf> {
    copy_path(DIR.get()?, job).filter(|p| p.exists())
}

/// Makes the masked copy (once). Mono and stereo files only.
pub fn prepare(job: &Job) -> Result<PathBuf, String> {
    let dir = DIR
        .get()
        .ok_or("There is no cache folder for masked clips.")?;
    prepare_in(dir, job)
}

pub fn prepare_in(dir: &Path, job: &Job) -> Result<PathBuf, String> {
    let out = copy_path(dir, job).ok_or("The clip's file could not be read.")?;
    if out.exists() {
        return Ok(out);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not make the cache folder: {e}"))?;
    let probe =
        AudioReader::open_stream(job.path, 2, None, job.stream).map_err(|e| e.to_string())?;
    let ch = probe.source_channels().max(1);
    let rate = probe.source_rate();
    drop(probe);
    if ch > 2 {
        return Err("A mask works on mono and stereo files.".into());
    }
    let frames = job.source_out.saturating_sub(job.source_in) as usize;
    if frames == 0 {
        return Err("The clip is empty.".into());
    }
    let mut r =
        AudioReader::open_stream(job.path, ch, None, job.stream).map_err(|e| e.to_string())?;
    r.seek(job.source_in as f64 / f64::from(rate))
        .map_err(|e| e.to_string())?;
    let mut audio: Vec<f32> = Vec::with_capacity(frames * ch);
    while audio.len() < frames * ch {
        if !r.read_into(&mut audio).map_err(|e| e.to_string())? {
            break;
        }
    }
    audio.truncate(frames * ch);
    let have = audio.len() / ch;
    if have == 0 {
        return Err("The clip has no sound to process.".into());
    }
    let processed = crate::commands::wave_fx::chain_over_range(
        job.chain, &audio, ch, rate, 0, have,
    )?
    .ok_or("The clip's Voice Chain is empty or bypassed, so the mask has nothing to apply.")?;
    let scale = f64::from(rate) / f64::from(job.session_rate.max(1));
    let nyquist = rate as f32 / 2.0;
    let mut result = audio.clone();
    for c in 0..ch {
        let original: Vec<f32> = audio.iter().skip(c).step_by(ch).copied().collect();
        let changed: Vec<f32> = processed
            .iter()
            .skip(c)
            .step_by(ch)
            .copied()
            .take(have)
            .collect();
        let mut current = original;
        for b in job.boxes {
            let start = (b.start as f64 * scale).min(have as f64);
            let end = (b.end as f64 * scale).min(have as f64);
            if end <= start {
                continue;
            }
            let mask = Mask::rect(
                start,
                end,
                b.low_hz as f32,
                (b.high_hz as f32).min(nyquist),
                nyquist,
            );
            let n = current.len().min(changed.len());
            current = apply_inside(&current[..n], &changed[..n], rate, 0.0, &mask);
        }
        for (i, v) in current.into_iter().enumerate() {
            result[i * ch + c] = v;
        }
    }
    let spec = hound::WavSpec {
        channels: ch as u16,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let part = out.with_extension("part");
    let written = (|| -> Result<(), String> {
        let mut w = hound::WavWriter::create(&part, spec).map_err(|e| e.to_string())?;
        for v in &result {
            w.write_sample(*v).map_err(|e| e.to_string())?;
        }
        w.finalize().map_err(|e| e.to_string())
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, &out).map_err(|e| format!("Could not keep the masked copy: {e}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::model::{new_id, EffectSlot};

    fn gain_chain(db: f64) -> EffectChain {
        let mut c = EffectChain::default();
        c.slots.push(EffectSlot {
            id: new_id(),
            effect: "altaudio.gain".into(),
            enabled: true,
            params: [("gain".to_string(), db)].into_iter().collect(),
            preset: None,
            sidechain: None,
            plugin_state: None,
            data: None,
            position: None,
        });
        c
    }

    /// Level of `freq` in `x` from a single-bin DFT.
    fn level(x: &[f32], rate: f32, freq: f32) -> f32 {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let a = 2.0 * std::f64::consts::PI * f64::from(freq) * i as f64 / f64::from(rate);
            re += f64::from(*v) * a.cos();
            im -= f64::from(*v) * a.sin();
        }
        ((re * re + im * im).sqrt() / x.len() as f64 * 2.0) as f32
    }

    #[test]
    fn the_chain_acts_only_inside_the_box() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.wav");
        let rate = 48_000u32;
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let total = rate as usize * 3;
        let mut w = hound::WavWriter::create(&src, spec).unwrap();
        for i in 0..total {
            let t = i as f32 / rate as f32;
            let v = 0.3 * (2.0 * std::f32::consts::PI * 100.0 * t).sin()
                + 0.3 * (2.0 * std::f32::consts::PI * 3_000.0 * t).sin();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
        let boxes = [MaskBox {
            start: rate as u64,
            end: 2 * rate as u64,
            low_hz: 40.0,
            high_hz: 400.0,
        }];
        let chain = gain_chain(-30.0);
        let job = Job {
            path: &src,
            stream: None,
            source_in: 0,
            source_out: total as u64,
            session_rate: rate,
            boxes: &boxes,
            chain: &chain,
        };
        let out = prepare_in(&dir.path().join("masks"), &job).unwrap();
        assert_eq!(prepare_in(&dir.path().join("masks"), &job).unwrap(), out);
        let s: Vec<f32> = hound::WavReader::open(&out)
            .unwrap()
            .samples::<f32>()
            .map(Result::unwrap)
            .collect();
        assert_eq!(s.len(), total);
        let r = rate as usize;
        let mid = &s[r + r / 4..2 * r - r / 4];
        let before = &s[..r / 2];
        // Inside the box the 100 Hz tone drops a lot and the 3 kHz tone stays.
        assert!(level(mid, rate as f32, 100.0) < 0.05, "100 Hz inside");
        assert!(
            (level(mid, rate as f32, 3_000.0) - 0.3).abs() < 0.04,
            "3 kHz inside"
        );
        // Outside the box nothing changes.
        assert!(
            (level(before, rate as f32, 100.0) - 0.3).abs() < 0.04,
            "100 Hz outside"
        );
    }

    #[test]
    fn a_changed_box_makes_a_new_copy() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.wav");
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 8_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&src, spec).unwrap();
        for i in 0..8_000 {
            w.write_sample((i % 100) as i16).unwrap();
        }
        w.finalize().unwrap();
        let chain = gain_chain(-6.0);
        let a = [MaskBox {
            start: 0,
            end: 4_000,
            low_hz: 0.0,
            high_hz: 200.0,
        }];
        let b = [MaskBox {
            start: 0,
            end: 4_000,
            low_hz: 0.0,
            high_hz: 300.0,
        }];
        let mk = |boxes: &[MaskBox]| {
            copy_path(
                dir.path(),
                &Job {
                    path: &src,
                    stream: None,
                    source_in: 0,
                    source_out: 8_000,
                    session_rate: 8_000,
                    boxes,
                    chain: &chain,
                },
            )
        };
        assert_ne!(mk(&a), mk(&b));
        assert_eq!(mk(&a), mk(&a));
    }
}
