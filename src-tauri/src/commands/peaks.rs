// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Waveform peaks for the Editor. Building runs off the UI thread and
//! reports progress as `peaks-progress` events.

use std::path::PathBuf;

use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Response;

use crate::peaks::{self, PeakSummary};

/// Builds a file's waveform peaks if they are not held already and returns their summary.
#[tauri::command]
pub async fn peaks_ensure(
    core: tauri::State<'_, crate::app_core::AppCore>,
    path: PathBuf,
    stream: Option<u32>,
) -> Result<PeakSummary, String> {
    let core = core.inner().clone();
    spawn_blocking(move || core.peaks_ensure(&path, stream))
        .await
        .map_err(|e| e.to_string())?
}

/// One level of peaks as raw little-endian i16 pairs (min, max per channel).
/// If the file changed since the summary was made, the peaks are built again first.
#[tauri::command]
pub async fn peaks_level(
    path: PathBuf,
    level: usize,
    stream: Option<u32>,
) -> Result<Response, String> {
    spawn_blocking(move || {
        peaks::read_level_stream(&path, stream, level).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
    .map(Response::new)
}

/// The most frames [`media_frames`] reads at once.
const MAX_FRAMES: u64 = 1 << 20;

/// Exact samples of a file, for drawing when zoomed in past what the
/// peak cache holds: `count` frames from frame `start`, at the file's own
/// rate, left and right (mono files have one channel). Little-endian: a
/// u32 channel count, then interleaved f32 samples.
#[tauri::command]
pub async fn media_frames(
    path: PathBuf,
    start: u64,
    count: u64,
    stream: Option<u32>,
) -> Result<Response, String> {
    spawn_blocking(move || read_frames(&path, stream, start, count.min(MAX_FRAMES)))
        .await
        .map_err(|e| e.to_string())?
        .map(Response::new)
}

fn read_frames(
    path: &std::path::Path,
    stream: Option<u32>,
    start: u64,
    count: u64,
) -> Result<Vec<u8>, String> {
    let probe = crate::codecs::AudioReader::open_stream(path, 2, None, stream)
        .map_err(|e| e.to_string())?;
    let channels = probe.source_channels().clamp(1, 64);
    drop(probe);
    let mut r = crate::codecs::AudioReader::open_stream(path, channels, None, stream)
        .map_err(|e| e.to_string())?;
    let rate = f64::from(r.source_rate().max(1));
    // Some files cannot jump to a spot; read from the start and drop what comes before it.
    let mut skip = 0usize;
    if r.seek(start as f64 / rate).is_err() {
        r = crate::codecs::AudioReader::open_stream(path, channels, None, stream)
            .map_err(|e| e.to_string())?;
        skip = start as usize * channels;
    }
    let want = count as usize * channels;
    let mut samples = Vec::with_capacity(want);
    while skip > 0 {
        let mut block = Vec::new();
        if !r.read_into(&mut block).map_err(|e| e.to_string())? {
            break;
        }
        let drop = block.len().min(skip);
        skip -= drop;
        samples.extend_from_slice(&block[drop..]);
    }
    while samples.len() < want {
        if !r.read_into(&mut samples).map_err(|e| e.to_string())? {
            break;
        }
    }
    samples.truncate(want);
    let mut out = Vec::with_capacity(4 + samples.len() * 4);
    out.extend_from_slice(&(channels as u32).to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    Ok(out)
}

/// Frames in one step of the average level (RMS) overview.
const RMS_BUCKET: usize = 256;

/// The average level (RMS) of a whole file, one value per `RMS_BUCKET` frames and channel, for
/// drawing the RMS inside the waveform. Little-endian: a u32 channel count, a u32 frames per
/// step, then f32 values, channels interleaved. Reads the file once, so a long one takes a moment.
#[tauri::command]
pub async fn media_rms(path: PathBuf, stream: Option<u32>) -> Result<Response, String> {
    spawn_blocking(move || rms_overview(&path, stream))
        .await
        .map_err(|e| e.to_string())?
        .map(Response::new)
}

fn rms_overview(path: &std::path::Path, stream: Option<u32>) -> Result<Vec<u8>, String> {
    let probe = crate::codecs::AudioReader::open_stream(path, 2, None, stream)
        .map_err(|e| e.to_string())?;
    let channels = probe.source_channels().clamp(1, 64);
    drop(probe);
    let mut r = crate::codecs::AudioReader::open_stream(path, channels, None, stream)
        .map_err(|e| e.to_string())?;
    let mut out: Vec<f32> = Vec::new();
    let mut sums = vec![0f64; channels];
    let mut in_step = 0usize;
    let mut block = Vec::with_capacity(16384);
    let flush = |out: &mut Vec<f32>, sums: &mut [f64], n: usize| {
        for s in sums.iter_mut() {
            out.push((*s / n as f64).sqrt() as f32);
            *s = 0.0;
        }
    };
    loop {
        block.clear();
        if !r.read_into(&mut block).map_err(|e| e.to_string())? {
            break;
        }
        for frame in block.chunks_exact(channels) {
            for (s, v) in sums.iter_mut().zip(frame) {
                *s += f64::from(*v) * f64::from(*v);
            }
            in_step += 1;
            if in_step == RMS_BUCKET {
                flush(&mut out, &mut sums, in_step);
                in_step = 0;
            }
        }
    }
    if in_step > 0 {
        flush(&mut out, &mut sums, in_step);
    }
    let mut bytes = Vec::with_capacity(8 + out.len() * 4);
    bytes.extend_from_slice(&(channels as u32).to_le_bytes());
    bytes.extend_from_slice(&(RMS_BUCKET as u32).to_le_bytes());
    for v in out {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rms_overview_has_one_value_per_step_and_channel() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("steady.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for _ in 0..1_000 {
            w.write_sample(16_384i16).unwrap(); // left: 0.5
            w.write_sample(0i16).unwrap(); // right: silent
        }
        w.finalize().unwrap();
        let bytes = rms_overview(&path, None).unwrap();
        let channels = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        let step = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        assert_eq!((channels, step), (2, 256));
        let values: Vec<f32> = bytes[8..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        // 1,000 frames: three full steps and a short one, two channels each.
        assert_eq!(values.len(), 8);
        assert!((values[0] - 0.5).abs() < 1e-3, "{values:?}");
        assert!(values[1].abs() < 1e-6);
        assert!(
            (values[6] - 0.5).abs() < 1e-3,
            "the short last step is averaged over its own length"
        );
    }

    #[test]
    fn reads_exact_frames_from_a_spot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ramp.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..10_000 {
            w.write_sample(i as f32 / 10_000.0).unwrap();
            w.write_sample(-(i as f32) / 10_000.0).unwrap();
        }
        w.finalize().unwrap();
        let b = read_frames(&path, None, 4_321, 3).unwrap();
        let f = |k: usize| f32::from_le_bytes(b[4 + k * 4..8 + k * 4].try_into().unwrap());
        assert_eq!(u32::from_le_bytes(b[..4].try_into().unwrap()), 2);
        assert_eq!(b.len(), 4 + 6 * 4);
        assert_eq!((f(0), f(1), f(4)), (0.4321, -0.4321, 0.4323));
        // Past the end: what there is.
        assert_eq!(
            read_frames(&path, None, 9_999, 10).unwrap().len(),
            4 + 2 * 4
        );
    }

    #[test]
    fn frames_come_from_the_audio_stream_asked_for() {
        let video =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/two-audio.mp4");
        let streams = crate::codecs::audio_streams(&video).unwrap();
        assert_eq!(streams.len(), 2);
        let channels = |id: u32| {
            let b = read_frames(&video, Some(id), 0, 100).unwrap();
            u32::from_le_bytes(b[..4].try_into().unwrap())
        };
        // The first stream is stereo, the second is mono.
        assert_eq!(channels(streams[0].id), 2);
        assert_eq!(channels(streams[1].id), 1);
    }
}

/// The Phase Wheel's picture of what is playing now: the newest `size`
/// frames (one of 1024 to 16384; smaller is lighter), comparing signal
/// `a` against `b` (left, right, mid or side). Little-endian f32s: the
/// correlation, then phase, level, pitch and coherence for each band with sound.
/// The Phase Wheel while stopped: the same picture for the `size` frames
/// of the session (or the Waveform editor's file, with `wave`) that end
/// at `position`, so it follows the playhead as it is moved.
#[tauri::command]
pub async fn scope_phase_at(
    open: tauri::State<'_, super::session::OpenSession>,
    open_wave: tauri::State<'_, super::wave::OpenWave>,
    position: u64,
    size: usize,
    a: crate::engine::scope::Signal,
    b: crate::engine::scope::Signal,
    wave: bool,
) -> Result<Response, String> {
    use crate::engine::scope;
    let session = if wave {
        let w = open_wave.0.lock().map_err(|e| e.to_string())?;
        match w.as_ref() {
            Some(w) => w.session.clone(),
            None => {
                return Ok(phase_bytes(&scope::Phase {
                    correlation: 0.0,
                    bins: Vec::new(),
                }))
            }
        }
    } else {
        open.0.lock().map_err(|e| e.to_string())?.session.clone()
    };
    let n = window(size);
    let rate = session.sample_rate.max(1);
    let p = spawn_blocking(move || scope::analyse(&mix_before(&session, position, n), a, b, rate))
        .await
        .map_err(|e| e.to_string())?;
    Ok(phase_bytes(&p))
}

/// The `n` frames of `session`'s mix that end at `position`, after the master fader.
fn mix_before(session: &crate::session::model::Session, position: u64, n: usize) -> Vec<[f32; 2]> {
    use crate::engine::{graph, plan, render::Renderer};
    let rate = session.sample_rate.max(1);
    let start = position.saturating_sub(n as u64);
    let ready = crate::engine::automation::with_moved_chains(session);
    let session = ready.as_ref().unwrap_or(session);
    let master = plan::master_gain(session);
    let mut mix = graph::Mix::new(
        Renderer::new(plan::build(session, rate), start),
        graph::Graph::new(session, rate, true),
    );
    let mut out = vec![Vec::new(); mix.outputs()];
    let mut frames: Vec<[f32; 2]> = Vec::with_capacity(n);
    while frames.len() < n {
        let got = mix.render((n - frames.len()).min(4_096), &mut out);
        if got == 0 {
            break;
        }
        frames.extend(
            out[0][..got * 2]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|f| [f[0] * master, f[1] * master]),
        );
    }
    frames
}

/// The spectrum of what is playing, for drawing behind an EQ's curve:
/// `points` levels in dBFS from 20 Hz to 20 kHz, even in pitch. While
/// stopped (`at` set), the audio just before that spot of the session, or
/// of the Waveform editor's file with `wave`.
#[tauri::command]
pub async fn scope_spectrum(
    open: tauri::State<'_, super::session::OpenSession>,
    open_wave: tauri::State<'_, super::wave::OpenWave>,
    size: usize,
    points: usize,
    at: Option<u64>,
    wave: bool,
) -> Result<Response, String> {
    use crate::engine::scope;
    let n = window(size);
    let levels = match at {
        None => scope::spectrum(&scope::latest(n), scope::rate(), points),
        Some(position) => {
            let session = if wave {
                let w = open_wave.0.lock().map_err(|e| e.to_string())?;
                match w.as_ref() {
                    Some(w) => w.session.clone(),
                    None => return Ok(Response::new(Vec::new())),
                }
            } else {
                open.0.lock().map_err(|e| e.to_string())?.session.clone()
            };
            let rate = session.sample_rate.max(1);
            spawn_blocking(move || {
                scope::spectrum(&mix_before(&session, position, n), rate, points)
            })
            .await
            .map_err(|e| e.to_string())?
        }
    };
    Ok(Response::new(
        levels
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<u8>>(),
    ))
}

fn window(size: usize) -> usize {
    use crate::engine::scope::SIZES;
    SIZES
        .iter()
        .copied()
        .find(|s| *s >= size)
        .unwrap_or(SIZES[SIZES.len() - 1])
}

fn phase_bytes(p: &crate::engine::scope::Phase) -> Response {
    let mut out = Vec::with_capacity(4 + p.bins.len() * 16);
    out.extend_from_slice(&p.correlation.to_le_bytes());
    for bin in &p.bins {
        out.extend_from_slice(&bin.phase.to_le_bytes());
        out.extend_from_slice(&bin.level.to_le_bytes());
        out.extend_from_slice(&bin.pitch.to_le_bytes());
        out.extend_from_slice(&bin.coherence.to_le_bytes());
    }
    Response::new(out)
}

#[tauri::command]
pub fn scope_phase(
    size: usize,
    a: crate::engine::scope::Signal,
    b: crate::engine::scope::Signal,
) -> Response {
    use crate::engine::scope;
    let p = scope::analyse(&scope::latest(window(size)), a, b, scope::rate());
    phase_bytes(&p)
}
