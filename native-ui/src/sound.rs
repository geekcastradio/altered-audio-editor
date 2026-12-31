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
pub(crate) fn env_gain(env: &[(f64, f64)], at: f64) -> f32 {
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
    /// Hears what plays folded to mono, or with a side muted. The file is not changed.
    fn listen(&mut self, _mono: bool, _mute: [bool; 2]) {}
    /// The highest left and right samples played since the last time.
    fn peaks(&self) -> [f32; 2] {
        [0.0; 2]
    }
}

/// One stereo frame as the listening checks make it, by the engine's rule: with one side muted and
/// mono on, the side that is left is heard on both.
pub fn listen_to(frame: &mut [f32], mono: bool, mute: [bool; 2]) {
    for (v, off) in frame.iter_mut().zip(mute) {
        if off {
            *v = 0.0;
        }
    }
    if mono {
        let share = if mute[0] != mute[1] { 1.0 } else { 0.5 };
        let both = (frame[0] + frame[1]) * share;
        frame.fill(both);
    }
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

/// One thing to record: an armed track, or the open file.
#[derive(Clone, Debug, PartialEq)]
pub struct TakeAsk {
    /// The track's place in the list, or "wave".
    pub key: String,
    /// The input as the app saves it ("Mono: Name 1"); None is the system's default.
    pub input: Option<String>,
    pub channels: u16,
    /// The file's name, without extension.
    pub name: String,
    /// Heard through the speakers while it is open, through this Voice Chain.
    pub monitor: bool,
    pub chain: Option<serde_json::Value>,
    /// Seconds of the input to keep in memory until recording begins, for the front of the take.
    pub keep: f32,
}

/// A take that is written.
#[derive(Clone, Debug, PartialEq)]
pub struct TakeDone {
    pub key: String,
    pub path: std::path::PathBuf,
    pub rate: u32,
    pub channels: u16,
    pub frames: u64,
    /// How many of them, at the front, are from before Record was pressed.
    pub lead: u64,
}

/// What the inputs give now, since it was last asked.
#[derive(Clone, Debug, Default)]
pub struct TakesNow {
    pub seconds: f64,
    pub peak: f32,
    /// Each target's highest sample, 0 to 1.
    pub peaks: std::collections::BTreeMap<String, f32>,
    /// The takes' waveforms since the last time: each target's channels, and for every block of
    /// `block` frames each channel's lowest and highest sample.
    pub live: Vec<(String, usize, Vec<i16>)>,
    pub block: usize,
    pub rate: u32,
    /// Why an input that was to be heard cannot be.
    pub note: Option<String>,
    /// While recording: which inputs stopped sending sound, and what to do about it.
    pub lost: Option<String>,
    /// The targets that have had no sound at all, some seconds into the take.
    pub silent: Vec<String>,
    /// While not recording: the seconds kept so far from each target's input.
    pub kept: std::collections::BTreeMap<String, f32>,
}

/// The sound inputs the window records from.
pub trait Recorder {
    /// Starts a take for each, written into `dir` as it runs. With no `dir` the inputs are only
    /// opened, for their meters.
    fn start(&mut self, asks: Vec<TakeAsk>, dir: Option<&std::path::Path>) -> Result<(), String>;
    /// Ends the takes. They are ready a moment later (`finished`).
    fn stop(&mut self);
    /// The takes, once after each `stop`.
    fn finished(&mut self) -> Option<Result<Vec<TakeDone>, String>>;
    fn now(&mut self) -> TakesNow {
        TakesNow::default()
    }
    fn close_meters(&mut self) {}
    /// The Voice Chains of what is monitored changed, by target: what the player hears follows.
    fn chains(&mut self, _asks: Vec<TakeAsk>) {}
    /// The armed MIDI tracks by place, as the session file has them, its tempo, and the notes
    /// (channel, number) a controller uses for something else.
    fn keys(
        &mut self,
        _tracks: Vec<(usize, serde_json::Value)>,
        _tempo: serde_json::Value,
        _bound: Vec<(u8, u8)>,
    ) {
    }
    /// Recording begins: what is played on them is kept until `keys_took`.
    fn keys_begin(&mut self) {}
    fn keys_took(&mut self) -> Vec<(usize, Vec<crate::midi_take::Played>)> {
        Vec::new()
    }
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
    decode_told(path, rate, stream, |_| {})
}

/// The same, with the share that is decoded told to `progress`.
#[cfg(all(feature = "media", not(test)))]
pub fn decode_told(
    path: &std::path::Path,
    rate: u32,
    stream: Option<u32>,
    mut progress: impl FnMut(f64),
) -> Result<crate::audio::Audio, String> {
    if let Some(whole) = crate::audio::direct(path, rate) {
        return Ok(whole);
    }
    if let Some(whole) = crate::audio::coded(path, stream, rate) {
        return Ok(whole);
    }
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
        if let Some(l) = limit.filter(|l| *l > 0) {
            progress(sink.frames() as f64 / l as f64);
        }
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
