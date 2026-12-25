// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the native window plays: a list of sources (decoded audio placed on the timeline) mixed to
//! stereo, and the small interface the window uses to hand them to a sound device. The device
//! itself lives in the window program (`bin/output.rs`), so this part builds and tests anywhere.
//!
//! Prototype limits, listed in `docs/decisions.md`: the app's own audio engine (`src-tauri/src/engine`)
//! is not used yet; whole files are decoded into memory; no effects, sends or automation.

use std::sync::Arc;

/// Decoded audio placed on the timeline. The audio is stereo, interleaved, at the device's rate.
#[derive(Clone, Debug)]
pub struct Source {
    pub pcm: crate::audio::Audio,
    /// The output frame where the source starts.
    pub start: u64,
    /// Frames into `pcm` where playing starts (a clip's trimmed start).
    pub offset: u64,
    /// How many frames to play.
    pub frames: u64,
    pub gain: f32,
    /// A volume curve over the source (fades): points of (frames from `start`, dB), or none.
    pub env: Option<Arc<Vec<(f64, f64)>>>,
}

impl Source {
    /// A source with no volume curve.
    pub fn plain(
        pcm: crate::audio::Audio,
        start: u64,
        offset: u64,
        frames: u64,
        gain: f32,
    ) -> Self {
        Self {
            pcm,
            start,
            offset,
            frames,
            gain,
            env: None,
        }
    }
}

/// The gain of a volume curve `at` frames in: held before the first point and after the last,
/// straight between points. The bottom of the range (-60 dB) is silence.
fn env_gain(env: &[(f64, f64)], at: f64) -> f32 {
    let db = match (env.first(), env.last()) {
        (Some(f), _) if at <= f.0 => f.1,
        (_, Some(l)) if at >= l.0 => l.1,
        _ => {
            let i = env.partition_point(|p| p.0 < at).max(1);
            let (a, b) = (env[i - 1], env[i.min(env.len() - 1)]);
            let t = ((at - a.0) / (b.0 - a.0).max(1.0)).clamp(0.0, 1.0);
            a.1 + (b.1 - a.1) * t
        }
    };
    if db <= -60.0 {
        0.0
    } else {
        10f64.powf(db / 20.0) as f32
    }
}

/// Adds the sources, as they sound from output frame `from`, into `out` (stereo, interleaved).
/// `scratch` holds what is read from a source: for the sound thread (`rt`) it must already be big
/// enough (nothing is allocated, nothing waits, and a source whose audio is not ready is silent);
/// otherwise it grows as needed.
pub fn mix_into(sources: &[Source], from: u64, out: &mut [f32], scratch: &mut Vec<f32>, rt: bool) {
    let frames = (out.len() / 2) as u64;
    for s in sources {
        let end = s.start + s.frames;
        let lo = from.max(s.start);
        let hi = (from + frames).min(end);
        if hi <= lo {
            continue;
        }
        let n = (hi - lo) as usize * 2;
        if scratch.len() < n {
            if rt {
                continue;
            }
            scratch.resize(n, 0.0);
        }
        let at = s.offset + (lo - s.start);
        let part = &mut scratch[..n];
        if rt {
            s.pcm.read_rt(at, part);
        } else {
            s.pcm.read(at, part);
        }
        let dst = (lo - from) as usize * 2;
        match &s.env {
            None => {
                for (i, v) in part.iter().enumerate() {
                    out[dst + i] += v * s.gain;
                }
            }
            Some(env) => {
                for f in 0..n / 2 {
                    let g = s.gain * env_gain(env, (lo - s.start) as f64 + f as f64);
                    out[dst + f * 2] += part[f * 2] * g;
                    out[dst + f * 2 + 1] += part[f * 2 + 1] * g;
                }
            }
        }
    }
}

/// The last output frame any source reaches.
pub fn end_frame(sources: &[Source]) -> u64 {
    sources
        .iter()
        .map(|s| s.start + s.frames)
        .max()
        .unwrap_or(0)
}

/// A sound device the window plays through.
pub trait Sink {
    /// The device's sample rate: sources must be decoded at it.
    fn rate(&self) -> u32;
    /// Starts playing the sources from output frame `from`.
    fn play(&mut self, sources: Vec<Source>, from: u64);
    /// Stops at once.
    fn stop(&mut self);
    /// The output frame the device is at while playing.
    fn position(&self) -> Option<u64>;
}

/// What a recording took: interleaved samples of the input device's own channels and rate.
#[derive(Clone, Debug)]
pub struct Recording {
    pub rate: u32,
    pub channels: usize,
    pub samples: Vec<f32>,
}

/// The machine's sound devices by name, inputs with how many channels each has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Devices {
    pub outputs: Vec<String>,
    pub inputs: Vec<(String, u16)>,
}

impl Devices {
    /// Every channel and pair of every input, written as the app saves the choice:
    /// "Mono: Name 1" or "Stereo: Name 1-2".
    pub fn input_choices(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (name, channels) in &self.inputs {
            out.extend((1..=*channels).map(|c| format!("Mono: {name} {c}")));
            out.extend(
                (1..*channels)
                    .step_by(2)
                    .map(|c| format!("Stereo: {name} {c}-{}", c + 1)),
            );
        }
        out
    }
}

/// A saved input choice as (device name, first channel from 0, how many channels).
pub fn parse_input(choice: &str) -> Option<(&str, usize, usize)> {
    let (count, rest) = match choice.split_once(": ")? {
        ("Mono", rest) => (1, rest),
        ("Stereo", rest) => (2, rest),
        _ => return None,
    };
    let (name, channels) = rest.rsplit_once(' ')?;
    let first: usize = channels.split('-').next()?.parse().ok()?;
    Some((name, first.checked_sub(1)?, count))
}

/// Keeps `count` channels from `first` of a recording. It is left whole when it lacks them.
pub fn pick_channels(mut rec: Recording, first: usize, count: usize) -> Recording {
    if count == 0 || first + count > rec.channels || count == rec.channels {
        return rec;
    }
    rec.samples = rec
        .samples
        .chunks_exact(rec.channels)
        .flat_map(|frame| frame[first..first + count].iter().copied())
        .collect();
    rec.channels = count;
    rec
}

/// A sound input the window records from.
pub trait Recorder {
    /// Starts capturing.
    fn start(&mut self) -> Result<(), String>;
    /// Stops and hands over everything captured.
    fn stop(&mut self) -> Option<Recording>;
    /// Called every frame while recording, to move what was captured out of the device's buffer.
    fn poll(&mut self) {}
    /// The saved input to record from at the next start; None is the system's default.
    fn choose(&mut self, _input: Option<&str>) {}
}

/// Turns a recording into stereo, interleaved audio at `rate` (a mono input is put on both sides;
/// the rate is changed by straight-line interpolation, which is plain but keeps speech clean).
pub fn to_stereo(rec: &Recording, rate: u32) -> Vec<f32> {
    let ch = rec.channels.max(1);
    let frames = rec.samples.len() / ch;
    if frames == 0 {
        return Vec::new();
    }
    let at = |f: usize, c: usize| rec.samples[f * ch + c.min(ch - 1)];
    let out_frames = (frames as f64 * f64::from(rate) / f64::from(rec.rate.max(1))) as usize;
    let step = f64::from(rec.rate) / f64::from(rate.max(1));
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let p = i as f64 * step;
        let (a, frac) = (p as usize, (p - p.floor()) as f32);
        let b = (a + 1).min(frames - 1);
        for c in 0..2 {
            out.push(at(a.min(frames - 1), c) * (1.0 - frac) + at(b, c) * frac);
        }
    }
    out
}

/// Decodes a file's stereo audio at `rate`: into memory when short, into a temporary file read back
/// in pieces when long, so a long episode takes little memory.
#[cfg(all(feature = "media", not(test)))]
pub fn decode(path: &std::path::Path, rate: u32) -> Result<crate::audio::Audio, String> {
    decode_stream(path, rate, None)
}

/// Like `decode`, for one audio stream of a file that has several.
#[cfg(all(feature = "media", not(test)))]
pub fn decode_stream(
    path: &std::path::Path,
    rate: u32,
    stream: Option<u32>,
) -> Result<crate::audio::Audio, String> {
    let mut reader = crate::codecs::AudioReader::open_stream(path, 2, Some(rate), stream)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    // The resampler can end with a little padding; the file's own length is the truth.
    let limit = crate::codecs::probe_stream(path, stream)
        .ok()
        .filter(|i| i.length > 0 && i.sample_rate > 0)
        .map(|i| (i.length as f64 * f64::from(rate) / f64::from(i.sample_rate)).round() as u64);
    let mut sink = crate::audio::Sink::new(rate);
    let mut block = Vec::new();
    while reader
        .read_into(&mut block)
        .map_err(|e| format!("{}: {e}", path.display()))?
    {
        let room = limit.map_or(u64::MAX, |l| l.saturating_sub(sink.frames()));
        let frames = ((block.len() / 2) as u64).min(room) as usize;
        sink.push(&block[..frames * 2])
            .map_err(|e| format!("{}: {e}", path.display()))?;
        block.clear();
        if room == 0 {
            break;
        }
    }
    sink.finish()
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(start: u64, offset: u64, frames: u64, v: f32, gain: f32) -> Source {
        Source::plain(vec![v; 64].into(), start, offset, frames, gain)
    }

    fn mix(sources: &[Source], from: u64, out: &mut [f32]) {
        mix_into(sources, from, out, &mut Vec::new(), false);
    }

    #[test]
    fn sources_are_placed_and_added() {
        let mut out = vec![0.0; 8]; // 4 frames
        mix(
            &[src(2, 0, 10, 0.5, 1.0), src(0, 0, 3, 0.25, 2.0)],
            0,
            &mut out,
        );
        // Frames 0 and 1: the second source only; frame 2: both; frame 3: the first only.
        assert_eq!(out, vec![0.5, 0.5, 0.5, 0.5, 1.0, 1.0, 0.5, 0.5]);
    }

    #[test]
    fn mixing_from_the_middle_and_past_the_end() {
        let mut out = vec![0.0; 8];
        mix(&[src(0, 0, 5, 1.0, 1.0)], 3, &mut out);
        assert_eq!(out, vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(end_frame(&[src(4, 0, 5, 1.0, 1.0)]), 9);
    }

    #[test]
    fn a_mono_recording_becomes_stereo_at_the_output_rate() {
        let rec = Recording {
            rate: 100,
            channels: 1,
            samples: (0..100).map(|i| i as f32 / 100.0).collect(),
        };
        let out = to_stereo(&rec, 200);
        assert_eq!(out.len(), 400);
        assert_eq!(out[0], out[1], "both sides");
        // Half way between the first two input samples.
        assert!((out[2] - 0.005).abs() < 1e-6);
    }

    #[test]
    fn an_offset_skips_into_the_audio() {
        let mut pcm = vec![0.0; 16];
        pcm[6] = 0.75; // frame 3, left
        let s = Source::plain(pcm.into(), 0, 3, 2, 1.0);
        let mut out = vec![0.0; 4];
        mix(&[s], 0, &mut out);
        assert_eq!(out[0], 0.75);
    }

    #[test]
    fn a_volume_curve_fades_a_source() {
        // A fade in over 4 frames: silent at 0, full at 4.
        let mut s = src(0, 0, 8, 1.0, 1.0);
        s.env = Some(Arc::new(vec![(0.0, -60.0), (4.0, 0.0)]));
        let mut out = vec![0.0; 16];
        mix(&[s], 0, &mut out);
        assert_eq!(out[0], 0.0);
        assert!(out[2] > 0.0 && out[2] < 1.0 && out[4] > out[2]);
        assert!((out[8] - 1.0).abs() < 1e-6, "full from frame 4 on");
    }
}
