// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What Normalize measures about audio: the peak, average (RMS) and loudness (LUFS) of each side
//! and of both together, in the shape the app's own `normalize` rules take. Loudness is measured
//! with the `ebur128` crate, as the app does.

use crate::normalize::ChannelLevels;

fn db(x: f64) -> Option<f64> {
    (x > 0.0)
        .then(|| 20.0 * x.log10())
        .filter(|v| v.is_finite())
}

/// Measures audio that arrives a piece at a time: peak, average (RMS) and loudness (LUFS) of each
/// side and of both.
pub struct Measurer {
    peak: [f64; 2],
    sum: [f64; 2],
    frames: u64,
    left: Option<ebur128::EbuR128>,
    right: Option<ebur128::EbuR128>,
    both: Option<ebur128::EbuR128>,
}

impl Measurer {
    pub fn new(rate: u32) -> Self {
        use ebur128::{EbuR128, Mode};
        Self {
            peak: [0.0; 2],
            sum: [0.0; 2],
            frames: 0,
            left: EbuR128::new(1, rate, Mode::I).ok(),
            right: EbuR128::new(1, rate, Mode::I).ok(),
            both: EbuR128::new(2, rate, Mode::I).ok(),
        }
    }

    /// Adds interleaved stereo audio.
    pub fn add(&mut self, pcm: &[f32]) {
        let pairs = pcm.as_chunks::<2>().0;
        for f in pairs {
            for c in 0..2 {
                let v = f64::from(f[c]);
                self.peak[c] = self.peak[c].max(v.abs());
                self.sum[c] += v * v;
            }
        }
        self.frames += pairs.len() as u64;
        let side = |c: usize| -> Vec<f32> { pairs.iter().map(|f| f[c]).collect() };
        if let Some(m) = self.left.as_mut() {
            let _ = m.add_frames_f32(&side(0));
        }
        if let Some(m) = self.right.as_mut() {
            let _ = m.add_frames_f32(&side(1));
        }
        if let Some(m) = self.both.as_mut() {
            let _ = m.add_frames_f32(pcm);
        }
    }

    pub fn finish(self) -> ChannelLevels {
        let n = self.frames.max(1) as f64;
        let rms = [(self.sum[0] / n).sqrt(), (self.sum[1] / n).sqrt()];
        let both_rms = ((self.sum[0] + self.sum[1]) / (2.0 * n)).sqrt();
        let lufs = |m: Option<ebur128::EbuR128>| {
            m.and_then(|m| m.loudness_global().ok())
                .filter(|v| v.is_finite())
        };
        ChannelLevels {
            peak: [db(self.peak[0]), db(self.peak[1])],
            rms: [db(rms[0]), db(rms[1])],
            lufs: [lufs(self.left), lufs(self.right)],
            peak_both: db(self.peak[0].max(self.peak[1])),
            rms_both: db(both_rms),
            lufs_both: lufs(self.both),
        }
    }
}

/// Levels of stereo, interleaved audio.
pub fn measure(pcm: &[f32], rate: u32) -> ChannelLevels {
    let mut m = Measurer::new(rate);
    m.add(pcm);
    m.finish()
}

/// Levels of a stretch of the mix of `sources` (frames `a` to `b`), a second at a time.
pub fn measure_sources(
    sources: &[crate::sound::Source],
    a: u64,
    b: u64,
    rate: u32,
) -> ChannelLevels {
    let mut m = Measurer::new(rate);
    let step = u64::from(rate.max(1));
    let mut buf = vec![0.0f32; step as usize * 2];
    let mut read = Vec::new();
    let mut at = a;
    while at < b {
        let n = step.min(b - at) as usize;
        let piece = &mut buf[..n * 2];
        piece.fill(0.0);
        crate::sound::mix_into(sources, at, piece, &mut read, false);
        m.add(piece);
        at += n as u64;
    }
    m.finish()
}

/// Measures the mix of `sources` from the start to the end of the last one, a second at a time:
/// integrated loudness of the stereo mix, of the mix folded to mono, and the true peak.
pub fn check_mix(
    sources: &[crate::sound::Source],
    rate: u32,
) -> Option<crate::loudness_check::Report> {
    use ebur128::{EbuR128, Mode};
    let end = crate::sound::end_frame(sources);
    if end == 0 {
        return None;
    }
    let mode = Mode::I | Mode::TRUE_PEAK;
    let mut stereo = EbuR128::new(2, rate, mode).ok()?;
    let mut mono = EbuR128::new(1, rate, Mode::I).ok()?;
    let chunk = u64::from(rate.max(1));
    let mut buf = vec![0.0f32; chunk as usize * 2];
    let mut read = Vec::new();
    let mut at = 0;
    while at < end {
        let frames = chunk.min(end - at) as usize;
        let buf = &mut buf[..frames * 2];
        buf.fill(0.0);
        crate::sound::mix_into(sources, at, buf, &mut read, false);
        stereo.add_frames_f32(buf).ok()?;
        let folded: Vec<f32> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| (f[0] + f[1]) * 0.5)
            .collect();
        mono.add_frames_f32(&folded).ok()?;
        at += frames as u64;
    }
    let peak = stereo.true_peak(0).ok()?.max(stereo.true_peak(1).ok()?);
    Some(crate::loudness_check::Report {
        integrated: stereo.loudness_global().ok()?,
        integrated_mono: mono.loudness_global().ok()?,
        true_peak: if peak > 0.0 {
            20.0 * peak.log10()
        } else {
            f64::NEG_INFINITY
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_mix_is_measured_for_the_loudness_check() {
        let rate = 48_000u32;
        let sine: Vec<f32> = (0..rate as usize * 4)
            .flat_map(|i| {
                let v = 0.5 * (i as f32 * 997.0 * std::f32::consts::TAU / rate as f32).sin();
                [v, v]
            })
            .collect();
        let s =
            crate::sound::Source::plain(sine.clone().into(), 0, 0, (sine.len() / 2) as u64, 1.0);
        let r = check_mix(&[s], rate).unwrap();
        // A full-scale-halved 1 kHz sine in both channels: about -6 dBTP peak, -6 LUFS-ish loudness.
        assert!((r.true_peak + 6.0).abs() < 0.3, "{}", r.true_peak);
        assert!(
            r.integrated < -3.0 && r.integrated > -12.0,
            "{}",
            r.integrated
        );
        assert!(check_mix(&[], rate).is_none());
    }

    #[test]
    fn a_half_scale_sine_measures_as_expected() {
        let rate = 48_000u32;
        let pcm: Vec<f32> = (0..rate as usize * 3)
            .flat_map(|i| {
                let v = 0.5 * (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin();
                [v, 0.0]
            })
            .collect();
        let l = measure(&pcm, rate);
        assert!((l.peak[0].unwrap() + 6.02).abs() < 0.05);
        assert!(l.peak[1].is_none(), "a silent side has no level");
        // RMS of a sine is 3 dB under its peak.
        assert!((l.rms[0].unwrap() + 9.03).abs() < 0.1);
        assert!(l.lufs_both.is_some());
    }
}
