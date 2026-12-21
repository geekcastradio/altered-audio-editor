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

/// Decoded audio placed on the timeline. `pcm` is stereo, interleaved, at the device's rate.
#[derive(Clone, Debug)]
pub struct Source {
    pub pcm: Arc<Vec<f32>>,
    /// The output frame where the source starts.
    pub start: u64,
    /// Frames into `pcm` where playing starts (a clip's trimmed start).
    pub offset: u64,
    /// How many frames to play.
    pub frames: u64,
    pub gain: f32,
}

/// Adds the sources, as they sound from output frame `from`, into `out` (stereo, interleaved).
pub fn mix_into(sources: &[Source], from: u64, out: &mut [f32]) {
    let frames = (out.len() / 2) as u64;
    for s in sources {
        let end = s.start + s.frames;
        let lo = from.max(s.start);
        let hi = (from + frames).min(end);
        for f in lo..hi {
            let src = (s.offset + (f - s.start)) as usize * 2;
            let dst = (f - from) as usize * 2;
            if let (Some(l), Some(r)) = (s.pcm.get(src), s.pcm.get(src + 1)) {
                out[dst] += l * s.gain;
                out[dst + 1] += r * s.gain;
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

/// A sound input the window records from.
pub trait Recorder {
    /// Starts capturing.
    fn start(&mut self) -> Result<(), String>;
    /// Stops and hands over everything captured.
    fn stop(&mut self) -> Option<Recording>;
    /// Called every frame while recording, to move what was captured out of the device's buffer.
    fn poll(&mut self) {}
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

/// Decodes the stereo, interleaved samples of a file at `rate`.
#[cfg(all(feature = "media", not(test)))]
pub fn decode(path: &std::path::Path, rate: u32) -> Result<Arc<Vec<f32>>, String> {
    // Half an hour at most: the whole file is kept in memory.
    const LIMIT: usize = 30 * 60 * 2;
    let mut reader = crate::codecs::AudioReader::open(path, 2, Some(rate))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut pcm = Vec::new();
    while reader
        .read_into(&mut pcm)
        .map_err(|e| format!("{}: {e}", path.display()))?
    {
        if pcm.len() > LIMIT * rate as usize {
            break;
        }
    }
    // The resampler can end with a little padding; the file's own length is the truth.
    if let Ok(info) = crate::codecs::probe(path) {
        if info.length > 0 && info.sample_rate > 0 {
            let frames = (info.length as f64 * f64::from(rate) / f64::from(info.sample_rate))
                .round() as usize;
            pcm.truncate(frames * 2);
        }
    }
    Ok(Arc::new(pcm))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(start: u64, offset: u64, frames: u64, v: f32, gain: f32) -> Source {
        Source {
            pcm: Arc::new(vec![v; 64]),
            start,
            offset,
            frames,
            gain,
        }
    }

    #[test]
    fn sources_are_placed_and_added() {
        let mut out = vec![0.0; 8]; // 4 frames
        mix_into(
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
        mix_into(&[src(0, 0, 5, 1.0, 1.0)], 3, &mut out);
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
        let s = Source {
            pcm: Arc::new(pcm),
            start: 0,
            offset: 3,
            frames: 2,
            gain: 1.0,
        };
        let mut out = vec![0.0; 4];
        mix_into(&[s], 0, &mut out);
        assert_eq!(out[0], 0.75);
    }
}
