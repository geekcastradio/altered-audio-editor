// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Loudness check (EBU R128 / ITU-R BS.1770): integrated loudness,
//! loudness range and true peak of the mix, the numbers podcast
//! platforms normalize by. Uses the same render as mixdowns, so the
//! numbers match the exported file.

use std::sync::atomic::AtomicBool;

use ebur128::{EbuR128, Mode};
use serde::Serialize;

use super::mixdown::{render_mix, MixdownError, MixdownRequest};
use crate::session::model::Session;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessReport {
    /// Integrated loudness of the stereo mix, LUFS.
    pub integrated: f64,
    /// Integrated loudness of the mix folded to mono, LUFS. Compare this
    /// with mono targets.
    pub integrated_mono: f64,
    /// Loudness range, LU.
    pub range: f64,
    /// Highest true (inter-sample) peak, dBTP.
    pub true_peak: f64,
    /// Highest sample peak, dBFS.
    pub sample_peak: f64,
    pub seconds: f64,
    pub cancelled: bool,
    /// True when a quick check read only slices of the mix: the numbers are
    /// an estimate and a peak between the slices is not seen.
    pub sampled: bool,
    /// Average level (RMS) of the stereo mix, dBFS. Null for silence.
    pub rms: Option<f64>,
    /// Quietest half second that is not digital silence, dBFS RMS: the room tone. Null when the file has no such gap.
    pub noise_floor: Option<f64>,
    /// Seconds of digital silence (below -120 dBFS), which audiobook checks reject.
    pub silent_seconds: f64,
}

/// Windows are 50 ms; the noise floor is the quietest run of this many.
const FLOOR_WINDOWS: usize = 10;
/// A window quieter than this (about -120 dBFS) is digital silence, not room tone.
const SILENT_POWER: f64 = 1e-12;

/// Average level (RMS) and noise floor of the mix, the two numbers
/// audiobook and voiceover delivery checks use besides peak.
///
/// RMS is over the whole stretch measured. The noise floor is the
/// quietest half second that is not digital silence: speech gaps hold
/// room tone, and a recording with no gaps has no floor to report.
pub(crate) struct LevelStats {
    win: usize,
    in_win: usize,
    win_sum: f64,
    total_sum: f64,
    frames: u64,
    windows: Vec<f64>,
}

impl LevelStats {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            win: (rate as usize / 20).max(1),
            in_win: 0,
            win_sum: 0.0,
            total_sum: 0.0,
            frames: 0,
            windows: Vec::new(),
        }
    }

    /// Adds interleaved stereo frames.
    pub(crate) fn add(&mut self, block: &[f32]) {
        for f in block.as_chunks::<2>().0 {
            let p = (f64::from(f[0]).powi(2) + f64::from(f[1]).powi(2)) * 0.5;
            self.total_sum += p;
            self.win_sum += p;
            self.frames += 1;
            self.in_win += 1;
            if self.in_win == self.win {
                self.windows.push(self.win_sum / self.win as f64);
                self.in_win = 0;
                self.win_sum = 0.0;
            }
        }
    }

    /// (RMS dBFS, noise floor dBFS, seconds of digital silence).
    pub(crate) fn finish(&self, rate: u32) -> (Option<f64>, Option<f64>, f64) {
        let db = |p: f64| 10.0 * p.log10();
        let rms = (self.frames > 0 && self.total_sum > 0.0)
            .then(|| db(self.total_sum / self.frames as f64));
        let silent = self.windows.iter().filter(|p| **p < SILENT_POWER).count() as f64
            * self.win as f64
            / f64::from(rate.max(1));
        let mut floor: Option<f64> = None;
        if self.windows.len() >= FLOOR_WINDOWS {
            for run in self.windows.windows(FLOOR_WINDOWS) {
                if run.iter().any(|p| *p < SILENT_POWER) {
                    continue;
                }
                let mean = run.iter().sum::<f64>() / FLOOR_WINDOWS as f64;
                floor = Some(floor.map_or(mean, |f: f64| f.min(mean)));
            }
        }
        (rms, floor.map(db), silent)
    }
}

/// Levels of each side of the stereo mix and of both together, for normalizing to a chosen
/// kind of level. Every number is dB (LUFS for loudness); null for silence.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChannelLevels {
    /// Sample peak of the left and right side, dBFS.
    pub peak: [Option<f64>; 2],
    /// Average level (RMS) of the left and right side, dBFS.
    pub rms: [Option<f64>; 2],
    /// Integrated loudness of each side on its own, LUFS.
    pub lufs: [Option<f64>; 2],
    pub peak_both: Option<f64>,
    pub rms_both: Option<f64>,
    /// Integrated loudness of the two sides together, LUFS.
    pub lufs_both: Option<f64>,
    pub seconds: f64,
    pub cancelled: bool,
}

/// Collects the levels of a stereo stream block by block.
pub(crate) struct ChannelMeter {
    peak: [f64; 2],
    sum: [f64; 2],
    frames: u64,
    rate: u32,
    side: [EbuR128; 2],
    both: EbuR128,
    split: [Vec<f32>; 2],
}

fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

impl ChannelMeter {
    pub(crate) fn new(rate: u32) -> Result<Self, MixdownError> {
        let one = || EbuR128::new(1, rate, Mode::I).map_err(meter_err);
        Ok(Self {
            peak: [0.0; 2],
            sum: [0.0; 2],
            frames: 0,
            rate,
            side: [one()?, one()?],
            both: EbuR128::new(2, rate, Mode::I).map_err(meter_err)?,
            split: [Vec::new(), Vec::new()],
        })
    }

    /// Adds interleaved stereo frames.
    pub(crate) fn add(&mut self, block: &[f32]) -> Result<(), MixdownError> {
        for s in &mut self.split {
            s.clear();
        }
        for f in block.as_chunks::<2>().0 {
            for (c, s) in f.iter().enumerate() {
                let v = f64::from(*s);
                self.peak[c] = self.peak[c].max(v.abs());
                self.sum[c] += v * v;
                self.split[c].push(*s);
            }
        }
        self.frames += (block.len() / 2) as u64;
        for (meter, samples) in self.side.iter_mut().zip(&self.split) {
            meter.add_frames_f32(samples).map_err(meter_err)?;
        }
        self.both.add_frames_f32(block).map_err(meter_err)?;
        Ok(())
    }

    pub(crate) fn finish(&self, cancelled: bool) -> Result<ChannelLevels, MixdownError> {
        let n = self.frames.max(1) as f64;
        let rms = |sum: f64| finite(db((sum / n).sqrt()));
        let lufs = |m: &EbuR128| -> Result<Option<f64>, MixdownError> {
            Ok(finite(m.loudness_global().map_err(meter_err)?))
        };
        Ok(ChannelLevels {
            peak: [finite(db(self.peak[0])), finite(db(self.peak[1]))],
            rms: [rms(self.sum[0]), rms(self.sum[1])],
            lufs: [lufs(&self.side[0])?, lufs(&self.side[1])?],
            peak_both: finite(db(self.peak[0].max(self.peak[1]))),
            rms_both: rms((self.sum[0] + self.sum[1]) / 2.0),
            lufs_both: lufs(&self.both)?,
            seconds: self.frames as f64 / f64::from(self.rate.max(1)),
            cancelled,
        })
    }
}

/// Measures the requested part of the session side by side: peak, RMS and loudness of the left
/// and right side and of both together.
pub fn measure_channels(
    session: &Session,
    req: &MixdownRequest,
    cancel: &AtomicBool,
    progress: impl FnMut(u64, u64),
) -> Result<ChannelLevels, MixdownError> {
    let mut meter = ChannelMeter::new(session.sample_rate)?;
    let r = render_mix(session, req, cancel, progress, |block| meter.add(block))?;
    meter.finish(r.cancelled)
}

fn db(x: f64) -> f64 {
    if x <= 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * x.log10()
    }
}

fn meter_err(e: ebur128::Error) -> MixdownError {
    MixdownError::Write(format!("Loudness meter: {e:?}"))
}

/// How many slices a quick check reads, and how long each is.
const QUICK_SLICES: u64 = 8;
const QUICK_SLICE_SECONDS: u64 = 30;

/// The parts a quick check reads: evenly spaced slices over `start..end`.
/// A span short enough that the slices would cover most of it is read whole.
pub(crate) fn quick_slices(start: u64, end: u64, rate: u32) -> Vec<(u64, u64)> {
    let len = end.saturating_sub(start);
    let slice = QUICK_SLICE_SECONDS * u64::from(rate);
    if len <= slice * QUICK_SLICES * 3 / 2 {
        return vec![(start, end)];
    }
    (0..QUICK_SLICES)
        .map(|i| {
            let from = start + i * (len - slice) / (QUICK_SLICES - 1);
            (from, from + slice)
        })
        .collect()
}

/// Measures the requested part of the session.
pub fn measure(
    session: &Session,
    req: &MixdownRequest,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<LoudnessReport, MixdownError> {
    let rate = session.sample_rate;
    let mut stereo = EbuR128::new(
        2,
        rate,
        Mode::I | Mode::LRA | Mode::TRUE_PEAK | Mode::SAMPLE_PEAK,
    )
    .map_err(meter_err)?;
    let mut mono = EbuR128::new(1, rate, Mode::I).map_err(meter_err)?;
    let mut folded: Vec<f32> = Vec::new();
    let mut levels = LevelStats::new(rate);
    let (from, to) = req
        .range
        .unwrap_or((0, super::mixdown::session_end(session)));
    let slices = if req.quick {
        quick_slices(from, to, rate)
    } else {
        vec![(from, to)]
    };
    let sampled = slices.len() > 1;
    let all: u64 = slices.iter().map(|(a, b)| b - a).sum();
    let mut frames = 0u64;
    let mut cancelled = false;
    for (a, b) in slices {
        let mut part = req.clone();
        part.range = Some((a, b));
        let base = frames;
        let r = render_mix(
            session,
            &part,
            cancel,
            |d, _| progress(base + d, all),
            |block| {
                stereo.add_frames_f32(block).map_err(meter_err)?;
                levels.add(block);
                folded.clear();
                folded.extend(block.as_chunks::<2>().0.iter().map(|f| (f[0] + f[1]) * 0.5));
                mono.add_frames_f32(&folded).map_err(meter_err)?;
                Ok(())
            },
        )?;
        frames += r.frames;
        if r.cancelled {
            cancelled = true;
            break;
        }
    }
    let peak = |f: &dyn Fn(u32) -> Result<f64, ebur128::Error>| -> Result<f64, MixdownError> {
        Ok(db((0..2)
            .map(f)
            .collect::<Result<Vec<_>, _>>()
            .map_err(meter_err)?
            .into_iter()
            .fold(0.0, f64::max)))
    };
    let (rms, noise_floor, silent_seconds) = levels.finish(rate);
    Ok(LoudnessReport {
        integrated: stereo.loudness_global().map_err(meter_err)?,
        integrated_mono: mono.loudness_global().map_err(meter_err)?,
        range: stereo.loudness_range().map_err(meter_err)?,
        true_peak: peak(&|c| stereo.true_peak(c))?,
        sample_peak: peak(&|c| stereo.sample_peak(c))?,
        seconds: frames as f64 / f64::from(rate.max(1)),
        cancelled,
        sampled,
        rms,
        noise_floor,
        silent_seconds,
    })
}

#[cfg(test)]
mod level_tests {
    use super::*;

    fn tone(amp: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let v = amp * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin();
                [v, v]
            })
            .collect()
    }

    #[test]
    fn rms_of_a_sine_is_three_db_under_its_peak() {
        let mut s = LevelStats::new(48_000);
        s.add(&tone(0.5, 96_000));
        let (rms, _, _) = s.finish(48_000);
        assert!((rms.unwrap() + 9.03).abs() < 0.05, "{rms:?}");
    }

    #[test]
    fn the_floor_is_the_quiet_part_between_the_loud_parts() {
        let mut s = LevelStats::new(48_000);
        s.add(&tone(0.5, 48_000));
        s.add(&tone(0.001, 48_000)); // -60 dB peak, so about -63 dB RMS
        s.add(&tone(0.5, 48_000));
        let (_, floor, silent) = s.finish(48_000);
        let f = floor.unwrap();
        assert!((f + 63.0).abs() < 0.5, "{f}");
        assert_eq!(silent, 0.0);
    }

    #[test]
    fn digital_silence_is_not_a_floor() {
        let mut s = LevelStats::new(48_000);
        s.add(&tone(0.5, 48_000));
        s.add(&vec![0.0; 2 * 48_000]);
        let (_, floor, silent) = s.finish(48_000);
        assert!(floor.is_none_or(|f| f > -20.0), "{floor:?}");
        assert!((silent - 1.0).abs() < 0.06, "{silent}");
    }

    #[test]
    fn a_file_with_no_quiet_half_second_has_no_floor_to_report() {
        let mut s = LevelStats::new(48_000);
        s.add(&tone(0.5, 12_000));
        assert_eq!(s.finish(48_000).1, None);
    }
}

#[cfg(test)]
mod channel_tests {
    use super::*;

    fn two_tones(left: f32, right: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let s = (2.0 * std::f32::consts::PI * 997.0 * i as f32 / 48_000.0).sin();
                [left * s, right * s]
            })
            .collect()
    }

    #[test]
    fn each_side_is_measured_on_its_own() {
        let mut m = ChannelMeter::new(48_000).unwrap();
        m.add(&two_tones(0.5, 0.25, 96_000)).unwrap();
        let l = m.finish(false).unwrap();
        assert!((l.peak[0].unwrap() + 6.02).abs() < 0.05, "{l:?}");
        assert!((l.peak[1].unwrap() + 12.04).abs() < 0.05);
        assert!((l.rms[0].unwrap() + 9.03).abs() < 0.05);
        assert!((l.rms[1].unwrap() + 15.05).abs() < 0.05);
        // A side that is half as loud is 6 LU lower.
        assert!(
            (l.lufs[0].unwrap() - l.lufs[1].unwrap() - 6.02).abs() < 0.1,
            "{l:?}"
        );
        assert!((l.peak_both.unwrap() + 6.02).abs() < 0.05);
    }

    #[test]
    fn silence_has_no_levels() {
        let mut m = ChannelMeter::new(48_000).unwrap();
        m.add(&vec![0.0; 2 * 48_000]).unwrap();
        let l = m.finish(false).unwrap();
        assert_eq!(l.peak, [None, None]);
        assert_eq!(l.rms_both, None);
        assert_eq!(l.lufs_both, None);
    }

    #[test]
    fn one_silent_side_leaves_the_other_measured() {
        let mut m = ChannelMeter::new(48_000).unwrap();
        m.add(&two_tones(0.5, 0.0, 96_000)).unwrap();
        let l = m.finish(false).unwrap();
        assert!(l.lufs[0].is_some());
        assert_eq!(l.lufs[1], None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::model::{new_id, ChannelLayout, MediaRef, Track};
    use crate::session::ops::{apply, ClipSpec, Op};
    use std::path::Path;

    /// A 997 Hz sine at the given peak, the usual meter test tone.
    fn sine(dir: &Path, peak: f32, seconds: u32) -> std::path::PathBuf {
        let path = dir.join("sine.wav");
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..48_000 * seconds {
            let t = i as f32 / 48_000.0;
            w.write_sample(peak * (2.0 * std::f32::consts::PI * 997.0 * t).sin())
                .unwrap();
        }
        w.finalize().unwrap();
        path
    }

    #[test]
    fn measures_a_known_tone() {
        let dir = tempfile::tempdir().unwrap();
        let path = sine(dir.path(), 0.5, 10);
        let mut s = Session::new("t", 48_000);
        let m = MediaRef {
            id: new_id(),
            path,
            relative_path: None,
            sample_rate: 48_000,
            channels: 1,
            length: 480_000,
            stream: None,
        };
        let mid = m.id;
        s.media.push(m);
        s.tracks.push(Track::new("A", ChannelLayout::Mono));
        let tid = s.tracks[0].id;
        apply(
            &mut s,
            &Op::AddClips {
                track_id: tid,
                clips: vec![ClipSpec {
                    id: new_id(),
                    name: "c".into(),
                    media_id: mid,
                    start: 0,
                    source_in: 0,
                    source_out: 480_000,
                }],
            },
        )
        .unwrap();
        let r = measure(
            &s,
            &MixdownRequest::default(),
            &AtomicBool::new(false),
            |_, _| {},
        )
        .unwrap();
        // A sine peaking at -6 dBFS in both channels measures about
        // -6 dB - 3 dB (sine RMS) + 3 dB (two channels) = -6 LUFS, and the
        // same signal folded to mono about -9 LUFS.
        assert!((r.integrated + 6.0).abs() < 0.5, "stereo {}", r.integrated);
        assert!(
            (r.integrated_mono + 9.0).abs() < 0.5,
            "mono {}",
            r.integrated_mono
        );
        assert!((r.sample_peak + 6.0).abs() < 0.1, "peak {}", r.sample_peak);
        assert!(r.true_peak >= r.sample_peak - 0.01);
        assert!((r.seconds - 10.0).abs() < 1e-6);
        // The same tone: RMS is 3 dB under the -6 dBFS peak.
        assert!((r.rms.unwrap() + 9.0).abs() < 0.1, "rms {:?}", r.rms);
    }

    #[test]
    fn a_short_span_is_read_whole_and_a_long_one_in_slices() {
        let rate = 48_000u32;
        assert_eq!(
            quick_slices(0, 60 * u64::from(rate), rate),
            vec![(0, 60 * u64::from(rate))]
        );
        let end = 3600 * u64::from(rate);
        let v = quick_slices(0, end, rate);
        assert_eq!(v.len() as u64, QUICK_SLICES);
        assert_eq!(v[0].0, 0);
        assert_eq!(v[v.len() - 1].1, end);
        assert!(v.windows(2).all(|w| w[0].1 <= w[1].0));
        assert!(v
            .iter()
            .all(|(a, b)| b - a == QUICK_SLICE_SECONDS * u64::from(rate)));
    }
}
