// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Breath finder. Tells a breath from quiet speech by what the sound is like,
//! not only how loud it is. A breath is airy noise: no steady pitch, energy
//! spread high up the spectrum. Quiet speech has a pitch, so its autocorrelation
//! peaks and most of its energy sits low. A frame is a breath candidate when it
//! is well under the speaker's usual level, has no pitch, and is airy; runs of
//! such frames that last long enough and sit next to speech become findings.
//!
//! Original code written for this project from the plain description above;
//! the thresholds are starting values to be tuned by ear.

use realfft::RealFftPlanner;

/// What the finder looks at, with values that suit close-miked speech.
#[derive(Clone, Debug)]
pub struct Params {
    /// A breath is at least this many dB under the speaker's usual level.
    pub min_below_db: f64,
    /// A breath is at most this many dB under the speaker's usual level.
    pub max_below_db: f64,
    /// Shortest breath kept, in seconds.
    pub min_sec: f64,
    /// Longest breath kept, in seconds.
    pub max_sec: f64,
    /// Autocorrelation peak above this means a steady pitch, so not a breath.
    pub max_pitch: f64,
    /// Share of energy above 2 kHz needed for "airy".
    pub min_air: f64,
    /// A breath must have speech within this many seconds on one side.
    pub speech_near_sec: f64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            min_below_db: 12.0,
            max_below_db: 40.0,
            min_sec: 0.15,
            max_sec: 1.5,
            max_pitch: 0.35,
            min_air: 0.30,
            speech_near_sec: 0.5,
        }
    }
}

const FRAME_SEC: f64 = 0.025;
const HOP_SEC: f64 = 0.010;

#[derive(Clone, Copy, Default)]
struct Frame {
    db: f64,
    pitch: f64,
    air: f64,
}

fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos())
        .collect()
}

/// Strongest normalised autocorrelation for pitches from 70 to 400 Hz.
fn pitch_strength(x: &[f32], rate: f64) -> f64 {
    let lo = (rate / 400.0) as usize;
    let hi = ((rate / 70.0) as usize).min(x.len().saturating_sub(1));
    let e0: f64 = x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum();
    if e0 <= 1e-12 || lo >= hi {
        return 0.0;
    }
    let mut best = 0.0f64;
    for lag in lo..=hi {
        let mut s = 0.0f64;
        for i in 0..x.len() - lag {
            s += f64::from(x[i]) * f64::from(x[i + lag]);
        }
        best = best.max(s / e0);
    }
    best.clamp(0.0, 1.0)
}

fn frames(mono: &[f32], rate: f64) -> Vec<Frame> {
    let len = ((FRAME_SEC * rate) as usize).max(32);
    let hop = ((HOP_SEC * rate) as usize).max(1);
    let size = len.next_power_of_two();
    let plan = RealFftPlanner::<f32>::new().plan_fft_forward(size);
    let win = hann(len);
    let mut out = Vec::new();
    let mut at = 0usize;
    // The pitch check uses a longer view so a low voice still shows a period.
    let long = ((0.040 * rate) as usize).max(len);
    while at + len <= mono.len() {
        let chunk = &mono[at..at + len];
        let ms: f64 = chunk
            .iter()
            .map(|v| f64::from(*v) * f64::from(*v))
            .sum::<f64>()
            / len as f64;
        let db = if ms <= 1e-12 {
            -120.0
        } else {
            10.0 * ms.log10()
        };
        let mut buf = vec![0.0f32; size];
        for i in 0..len {
            buf[i] = chunk[i] * win[i];
        }
        let mut spec = plan.make_output_vec();
        let _ = plan.process(&mut buf, &mut spec);
        let bin_hz = rate / size as f64;
        let (mut total, mut high) = (0.0f64, 0.0f64);
        for (k, c) in spec.iter().enumerate() {
            let f = k as f64 * bin_hz;
            if !(100.0..=8000.0).contains(&f) {
                continue;
            }
            let p = f64::from(c.re) * f64::from(c.re) + f64::from(c.im) * f64::from(c.im);
            total += p;
            if f >= 2000.0 {
                high += p;
            }
        }
        let air = if total > 0.0 { high / total } else { 0.0 };
        let end = (at + long).min(mono.len());
        let pitch = pitch_strength(&mono[at..end], rate);
        out.push(Frame { db, pitch, air });
        at += hop;
    }
    out
}

/// Speaker's usual level: the 90th percentile of frames that are not silence.
fn usual_level(fr: &[Frame]) -> Option<f64> {
    let mut v: Vec<f64> = fr.iter().map(|f| f.db).filter(|d| *d > -60.0).collect();
    if v.len() < 20 {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(v[(v.len() as f64 * 0.9) as usize])
}

/// Breaths in a mono signal, as (start, end) in seconds.
pub fn find_breaths(mono: &[f32], rate: f64, p: &Params) -> Vec<(f64, f64)> {
    if rate <= 0.0 || mono.is_empty() {
        return vec![];
    }
    let fr = frames(mono, rate);
    let Some(usual) = usual_level(&fr) else {
        return vec![];
    };
    let speech = |f: &Frame| f.db >= usual - 15.0 && f.pitch >= 0.5;
    let candidate = |f: &Frame| {
        f.db <= usual - p.min_below_db
            && f.db >= usual - p.max_below_db
            && f.pitch <= p.max_pitch
            && f.air >= p.min_air
    };
    let hop = HOP_SEC;
    // Runs of candidate frames, bridging gaps of up to two frames.
    let mut runs: Vec<(usize, usize)> = vec![];
    let mut i = 0;
    while i < fr.len() {
        if candidate(&fr[i]) {
            let a = i;
            let mut b = i + 1;
            let mut gap = 0;
            while b < fr.len() && (candidate(&fr[b]) || gap < 2) {
                if candidate(&fr[b]) {
                    gap = 0;
                } else {
                    gap += 1;
                }
                b += 1;
            }
            let b = b - gap;
            runs.push((a, b));
            i = b + gap;
        } else {
            i += 1;
        }
    }
    let near = (p.speech_near_sec / hop) as usize;
    runs.into_iter()
        .filter(|&(a, b)| {
            let sec = (b - a) as f64 * hop;
            if sec < p.min_sec || sec > p.max_sec {
                return false;
            }
            let before = fr[a.saturating_sub(near)..a].iter().any(speech);
            let after = fr[b..(b + near).min(fr.len())].iter().any(speech);
            before || after
        })
        .map(|(a, b)| {
            let pad = 0.02;
            (
                (a as f64 * hop - pad).max(0.0),
                (b as f64 * hop + FRAME_SEC + pad).min(mono.len() as f64 / rate),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 44100.0;

    struct Rng(u32);
    impl Rng {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.0 >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        }
    }

    /// A voiced sound: a 130 Hz tone with harmonics, so it has a clear pitch.
    fn voice(sec: f64, amp: f32) -> Vec<f32> {
        (0..(sec * R) as usize)
            .map(|i| {
                let t = i as f64 / R;
                let mut s = 0.0;
                for h in 1..=8 {
                    s += (2.0 * std::f64::consts::PI * 130.0 * f64::from(h) * t).sin()
                        / f64::from(h);
                }
                amp * s as f32 * 0.35
            })
            .collect()
    }

    /// Airy noise: white noise with the low end taken out.
    fn air(sec: f64, amp: f32) -> Vec<f32> {
        let mut r = Rng(7);
        let mut prev = 0.0f32;
        (0..(sec * R) as usize)
            .map(|_| {
                let w = r.next();
                let hp = w - prev;
                prev = w;
                hp * amp * 0.5
            })
            .collect()
    }

    fn silence(sec: f64) -> Vec<f32> {
        vec![0.0; (sec * R) as usize]
    }

    fn cat(parts: &[Vec<f32>]) -> Vec<f32> {
        parts.iter().flatten().copied().collect()
    }

    #[test]
    fn finds_an_airy_breath_between_two_phrases() {
        let sig = cat(&[voice(1.5, 0.5), air(0.4, 0.04), voice(1.5, 0.5)]);
        let found = find_breaths(&sig, R, &Params::default());
        assert_eq!(found.len(), 1, "{found:?}");
        let (a, b) = found[0];
        assert!(a > 1.35 && b < 2.05, "{a} {b}");
    }

    #[test]
    fn quiet_speech_is_not_a_breath() {
        // Same level as the breath above, but voiced.
        let sig = cat(&[voice(1.5, 0.5), voice(0.4, 0.02), voice(1.5, 0.5)]);
        assert!(find_breaths(&sig, R, &Params::default()).is_empty());
    }

    #[test]
    fn room_noise_far_from_speech_is_ignored() {
        let sig = cat(&[voice(1.0, 0.5), silence(3.0), air(0.4, 0.04), silence(3.0)]);
        assert!(find_breaths(&sig, R, &Params::default()).is_empty());
    }

    #[test]
    fn empty_and_tiny_input_do_not_panic() {
        assert!(find_breaths(&[], R, &Params::default()).is_empty());
        assert!(find_breaths(&[0.1; 10], R, &Params::default()).is_empty());
        assert!(find_breaths(&[0.1; 1000], 0.0, &Params::default()).is_empty());
    }
}
