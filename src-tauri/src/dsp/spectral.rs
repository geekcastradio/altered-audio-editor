// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Spectral view and spectral edits for the Waveform editor.
//!
//! The view is a short-time Fourier transform drawn on a log frequency
//! axis. An edit scales a time by frequency rectangle: the audio is cut
//! into overlapping windowed frames, the bins inside the rectangle are
//! turned down (with soft edges so nothing clicks), and the frames are
//! added back together. Outside the rectangle the audio comes back
//! unchanged.

use std::sync::Arc;

use realfft::num_complex::Complex32;
use realfft::{RealFftPlanner, RealToComplex};

/// Frame length for the view and for edits.
pub const FFT_SIZE: usize = 2048;
/// The bottom of the frequency axis, in Hz.
pub const MIN_HZ: f32 = 30.0;
/// The view's colors cover this many dB below full scale.
pub const RANGE_DB: f32 = 100.0;

/// Frequency at `frac` up the axis (0 bottom, 1 top), log spaced.
pub fn freq_at(frac: f32, nyquist: f32) -> f32 {
    let top = nyquist.max(MIN_HZ * 2.0);
    MIN_HZ * (top / MIN_HZ).powf(frac.clamp(0.0, 1.0))
}

/// Periodic Hann window.
fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect()
}

struct Fft {
    fwd: Arc<dyn RealToComplex<f32>>,
    inv: Arc<dyn realfft::ComplexToReal<f32>>,
}

impl Fft {
    fn new(n: usize) -> Self {
        let mut p = RealFftPlanner::<f32>::new();
        Self {
            fwd: p.plan_fft_forward(n),
            inv: p.plan_fft_inverse(n),
        }
    }
}

/// Spectrogram of `mono`, where sample 0 is timeline sample `origin`.
/// One column per output pixel between `start` and `end`; `rows` from
/// the top (highest frequency) down. Each cell is 0 (silent) to 255
/// (full scale).
pub fn spectrogram(
    mono: &[f32],
    origin: i64,
    rate: u32,
    start: u64,
    end: u64,
    columns: usize,
    rows: usize,
) -> Vec<u8> {
    let nyquist = rate as f32 / 2.0;
    let hz: Vec<f32> = (0..=rows)
        .map(|r| freq_at(1.0 - r as f32 / rows.max(1) as f32, nyquist))
        .collect();
    spectrogram_rows(mono, origin, rate, start, end, columns, &hz, FFT_SIZE)
}

/// What one row of the picture reads from the spectrum.
#[derive(Clone, Copy)]
enum Row {
    /// The loudest bin from the first up to, not including, the second.
    Span(usize, usize),
    /// A blend of two neighbouring bins (the weight is how far toward the second).
    Between(usize, usize, f32),
}

/// A frame length (a power of two) for a view where one column covers `samples_per_column`
/// samples: about six columns wide, so a zoomed-in view stays sharp in time, and never longer
/// than 4096 so a zoomed-out view keeps fine pitch detail.
pub fn auto_frame(samples_per_column: f64) -> usize {
    ((samples_per_column * 6.0).ceil().max(1.0) as usize)
        .next_power_of_two()
        .clamp(256, 4096)
}

/// The same with the frequency axis given row by row: `hz` holds each
/// row's edges from the top down (one more than the rows), so the view
/// can show any range on any scale. `n` is the frame length (a power of
/// two): longer frames resolve frequency finer and time coarser.
#[allow(clippy::too_many_arguments)]
pub fn spectrogram_rows(
    mono: &[f32],
    origin: i64,
    rate: u32,
    start: u64,
    end: u64,
    columns: usize,
    hz: &[f32],
    n: usize,
) -> Vec<u8> {
    let rows = hz.len().saturating_sub(1);
    let mut out = vec![0u8; columns * rows];
    if columns == 0 || rows == 0 || end <= start {
        return out;
    }
    let n = n.clamp(256, 32_768).next_power_of_two();
    let bin_hz = rate as f32 / n as f32;
    // Per row, top row first: the bins it covers, or, for a row narrower than one bin
    // (the low rows of a log axis), the two bins either side of its center to blend between.
    let edges: Vec<Row> = hz
        .windows(2)
        .map(|w| {
            let (hi, lo) = (w[0].max(w[1]), w[0].min(w[1]));
            if hi - lo < bin_hz {
                let p = ((lo + hi) * 0.5 / bin_hz).max(0.0);
                let i0 = (p.floor() as usize).min(n / 2);
                Row::Between(i0, (i0 + 1).min(n / 2), p - p.floor())
            } else {
                let b0 = (lo / bin_hz).floor().max(0.0) as usize;
                let b1 = ((hi / bin_hz).ceil() as usize).max(b0 + 1);
                Row::Span(b0.min(n / 2), b1.min(n / 2 + 1))
            }
        })
        .collect();
    let job = Columns {
        mono,
        origin,
        start,
        end,
        columns,
        n,
        edges: &edges,
    };
    // Each column is its own transform, so runs of columns go to separate threads. The pieces
    // are the same bytes a single pass makes, only sooner.
    let threads = std::thread::available_parallelism()
        .map_or(1, |t| t.get())
        .min(columns.div_ceil(PER_THREAD_MIN))
        .max(1);
    if threads == 1 {
        job.fill(0, columns, &mut out, columns, 0);
        return out;
    }
    let step = columns.div_ceil(threads);
    let parts: Vec<(usize, usize, Vec<u8>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|t| (t * step, ((t + 1) * step).min(columns)))
            .filter(|&(c0, c1)| c1 > c0)
            .map(|(c0, c1)| {
                let job = &job;
                scope.spawn(move || {
                    let mut piece = vec![0u8; rows * (c1 - c0)];
                    job.fill(c0, c1, &mut piece, c1 - c0, c0);
                    (c0, c1, piece)
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    for (c0, c1, piece) in parts {
        let w = c1 - c0;
        for r in 0..rows {
            out[r * columns + c0..r * columns + c1].copy_from_slice(&piece[r * w..(r + 1) * w]);
        }
    }
    out
}

/// Columns a thread should have at least, so a narrow view does not pay for spawning.
const PER_THREAD_MIN: usize = 96;

/// What the columns of one spectrogram read from.
struct Columns<'a> {
    mono: &'a [f32],
    origin: i64,
    start: u64,
    end: u64,
    columns: usize,
    n: usize,
    edges: &'a [Row],
}

impl Columns<'_> {
    /// Columns `c0..c1` into `out`, whose rows are `stride` wide and whose first column is `base`.
    fn fill(&self, c0: usize, c1: usize, out: &mut [u8], stride: usize, base: usize) {
        let n = self.n;
        let fft = Fft::new(n);
        let win = hann(n);
        let mut frame = vec![0f32; n];
        let mut spec = vec![Complex32::new(0.0, 0.0); n / 2 + 1];
        let mut mags = vec![0f32; n / 2 + 1];
        // Hann's coherent gain is 0.5, so a full-scale sine peaks at n / 4.
        let full = n as f32 / 4.0;
        let span = (self.end - self.start) as f64;
        for c in c0..c1 {
            let center = self.start as f64 + (c as f64 + 0.5) * span / self.columns as f64;
            let first = center as i64 - (n / 2) as i64 - self.origin;
            for (i, (f, w)) in frame.iter_mut().zip(&win).enumerate() {
                let idx = first + i as i64;
                let s = if idx >= 0 {
                    self.mono.get(idx as usize).copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                *f = s * w;
            }
            if fft.fwd.process(&mut frame, &mut spec).is_err() {
                continue;
            }
            for (m, s) in mags.iter_mut().zip(&spec) {
                *m = s.norm();
            }
            for (r, row) in self.edges.iter().enumerate() {
                let m = match *row {
                    Row::Span(b0, b1) => mags[b0..b1.max(b0 + 1).min(mags.len())]
                        .iter()
                        .fold(0f32, |a, &v| a.max(v)),
                    Row::Between(i0, i1, t) => mags[i0] * (1.0 - t) + mags[i1] * t,
                };
                let db = 20.0 * (m / full).max(1e-9).log10();
                let v = ((db + RANGE_DB) / RANGE_DB).clamp(0.0, 1.0);
                out[r * stride + (c - base)] = (v * 255.0).round() as u8;
            }
        }
    }
}

/// Where a spectral edit applies: a grid of weights (0 to 255) over
/// time and the log frequency axis, as painted or drawn in the view.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Mask {
    /// Timeline sample at the left edge of column 0.
    pub start: f64,
    /// Samples per column.
    pub spc: f64,
    pub cols: usize,
    pub rows: usize,
    /// Axis position (0 bottom, 1 top) of the top edge of row 0.
    pub frac_top: f32,
    /// Axis height of one row.
    pub frac_per_row: f32,
    /// `rows` rows of `cols` weights, top row first.
    pub data: Vec<u8>,
}

impl Mask {
    /// A box from `start..end` and `low_hz..high_hz`, fully selected.
    pub fn rect(start: f64, end: f64, low_hz: f32, high_hz: f32, nyquist: f32) -> Self {
        let top = frac_of(high_hz, nyquist);
        let bottom = frac_of(low_hz, nyquist);
        let rows = 64;
        Self {
            start,
            spc: (end - start).max(1.0),
            cols: 1,
            rows,
            frac_top: top,
            frac_per_row: ((top - bottom) / rows as f32).max(1e-6),
            data: vec![255; rows],
        }
    }

    /// Weight 0 to 1 at timeline sample `t` and axis position `frac`.
    pub fn weight(&self, t: f64, frac: f32) -> f32 {
        if self.cols == 0 || self.rows == 0 || self.data.len() < self.cols * self.rows {
            return 0.0;
        }
        let c = ((t - self.start) / self.spc).floor();
        let mut r = ((self.frac_top - frac) / self.frac_per_row).floor();
        // The axis starts at MIN_HZ. A mask that reaches that floor also takes
        // everything below it, down to 0 Hz.
        let bottom = self.frac_top - self.frac_per_row * self.rows as f32;
        if frac <= 0.0 && bottom <= 1e-4 {
            r = self.rows as f32 - 1.0;
        }
        if c < 0.0 || r < 0.0 || c >= self.cols as f64 || r >= self.rows as f32 {
            return 0.0;
        }
        f32::from(self.data[r as usize * self.cols + c as usize]) / 255.0
    }

    /// First and last timeline sample the mask covers.
    pub fn span(&self) -> (f64, f64) {
        (self.start, self.start + self.spc * self.cols as f64)
    }
}

/// Axis position of `hz`, 0 to 1. The inverse of [`freq_at`].
pub fn frac_of(hz: f32, nyquist: f32) -> f32 {
    let top = nyquist.max(MIN_HZ * 2.0);
    if hz <= MIN_HZ {
        return 0.0;
    }
    ((hz / MIN_HZ).ln() / (top / MIN_HZ).ln()).min(1.0)
}

/// What to do inside the mask.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Scale by a linear gain: 0 removes, 0.25 is -12 dB.
    Gain(f32),
    /// Fill from the audio just before and after, bin by bin. The number
    /// is the strength, 0 (leave as is) to 1 (fill completely).
    Repair(f32),
}

/// Three-tap smoothing along one axis of a frames x bins grid, so mask
/// edges fade instead of cutting.
fn smooth(w: &mut [Vec<f32>], along_frames: bool) {
    let frames = w.len();
    if frames == 0 {
        return;
    }
    let bins = w[0].len();
    let src: Vec<Vec<f32>> = w.to_vec();
    for k in 0..frames {
        for b in 0..bins {
            let (prev, next) = if along_frames {
                (src[k.saturating_sub(1)][b], src[(k + 1).min(frames - 1)][b])
            } else {
                (src[k][b.saturating_sub(1)], src[k][(b + 1).min(bins - 1)])
            };
            // Keep fully selected cells fully selected; only soften edges outward.
            w[k][b] = src[k][b].max((prev + 2.0 * src[k][b] + next) / 4.0);
        }
    }
}

/// Applies `action` inside `mask` to one channel in place. Sample 0 of
/// `samples` is timeline sample `origin`.
pub fn process_channel(samples: &mut [f32], rate: u32, origin: f64, mask: &Mask, action: Action) {
    let n = FFT_SIZE;
    let hop = n / 4;
    let len = samples.len();
    if len == 0 {
        return;
    }
    let fft = Fft::new(n);
    // Square-root Hann for analysis and synthesis: together a Hann.
    let win: Vec<f32> = hann(n).into_iter().map(f32::sqrt).collect();
    let bins = n / 2 + 1;
    let nyquist = rate as f32 / 2.0;
    let bin_frac: Vec<f32> = (0..bins)
        .map(|b| frac_of(b as f32 * rate as f32 / n as f32, nyquist))
        .collect();

    // Analysis.
    let mut positions = Vec::new();
    let mut specs: Vec<Vec<Complex32>> = Vec::new();
    let mut frame = vec![0f32; n];
    let mut pos: i64 = -(n as i64);
    while pos < len as i64 {
        for (i, (f, w)) in frame.iter_mut().zip(&win).enumerate() {
            let idx = pos + i as i64;
            *f = if idx >= 0 && (idx as usize) < len {
                samples[idx as usize] * w
            } else {
                0.0
            };
        }
        let mut spec = vec![Complex32::new(0.0, 0.0); bins];
        if fft.fwd.process(&mut frame, &mut spec).is_err() {
            spec.fill(Complex32::new(0.0, 0.0));
        }
        positions.push(pos);
        specs.push(spec);
        pos += hop as i64;
    }

    // Weights per frame and bin, softened at the edges.
    let mut w: Vec<Vec<f32>> = positions
        .iter()
        .map(|&p| {
            let t = origin + p as f64 + n as f64 / 2.0;
            bin_frac.iter().map(|&fr| mask.weight(t, fr)).collect()
        })
        .collect();
    smooth(&mut w, true);
    smooth(&mut w, false);
    smooth(&mut w, false);

    match action {
        Action::Gain(g) => {
            for (spec, wk) in specs.iter_mut().zip(&w) {
                for (s, &wb) in spec.iter_mut().zip(wk) {
                    if wb > 0.0 {
                        *s *= 1.0 - wb * (1.0 - g);
                    }
                }
            }
        }
        Action::Repair(strength) => repair(&mut specs, &w, strength.clamp(0.0, 1.0)),
    }

    // Synthesis.
    let mut out = vec![0f32; len];
    let mut norm = vec![0f32; len];
    let mut back = vec![0f32; n];
    for (&p, spec) in positions.iter().zip(specs.iter_mut()) {
        spec[0].im = 0.0;
        let last = spec.len() - 1;
        spec[last].im = 0.0;
        if fft.inv.process(spec, &mut back).is_err() {
            continue;
        }
        for i in 0..n {
            let idx = p + i as i64;
            if idx >= 0 && (idx as usize) < len {
                let wv = win[i];
                out[idx as usize] += back[i] * wv / n as f32;
                norm[idx as usize] += wv * wv;
            }
        }
    }
    for ((s, o), wv) in samples.iter_mut().zip(&out).zip(&norm) {
        if *wv > 1e-6 {
            *s = o / wv;
        }
    }
}

/// Fills masked cells from the frames around them: for each bin, the
/// level runs in a straight line (in dB) from the last clean frame
/// before to the first clean frame after, keeping each cell's phase.
/// `strength` scales how far each cell moves toward that fill.
fn repair(specs: &mut [Vec<Complex32>], w: &[Vec<f32>], strength: f32) {
    let frames = specs.len();
    if frames == 0 {
        return;
    }
    let bins = specs[0].len();
    let level = |s: &Complex32| s.norm().max(1e-9).ln();
    for b in 0..bins {
        let mut k = 0;
        while k < frames {
            if w[k][b] <= 0.01 {
                k += 1;
                continue;
            }
            let k0 = k;
            while k < frames && w[k][b] > 0.01 {
                k += 1;
            }
            let k1 = k; // first clean frame after, or frames
                        // Average a few clean frames each side for a steadier level.
            let before: Vec<f32> = (k0.saturating_sub(3)..k0)
                .map(|j| level(&specs[j][b]))
                .collect();
            let after: Vec<f32> = (k1..(k1 + 3).min(frames))
                .map(|j| level(&specs[j][b]))
                .collect();
            let avg = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
            let (a, z) = match (before.is_empty(), after.is_empty()) {
                (false, false) => (avg(&before), avg(&after)),
                (false, true) => (avg(&before), avg(&before)),
                (true, false) => (avg(&after), avg(&after)),
                (true, true) => continue,
            };
            let span = (k1 - k0 + 1) as f32;
            for (i, j) in (k0..k1).enumerate() {
                let t = (i + 1) as f32 / span;
                let target = (a + (z - a) * t).exp();
                let s = specs[j][b];
                let m = s.norm();
                let unit = if m > 1e-12 {
                    s / m
                } else {
                    Complex32::new(1.0, 0.0)
                };
                let wb = w[j][b] * strength;
                specs[j][b] = s * (1.0 - wb) + unit * target * wb;
            }
        }
    }
}

/// Second-order low-pass (Butterworth, bilinear transform).
fn lowpass(x: &[f32], rate: u32, cutoff: f32) -> Vec<f32> {
    let w = (std::f32::consts::PI * cutoff / rate as f32).tan();
    let q = std::f32::consts::FRAC_1_SQRT_2;
    let norm = 1.0 / (1.0 + w / q + w * w);
    let b0 = w * w * norm;
    let b1 = 2.0 * b0;
    let b2 = b0;
    let a1 = 2.0 * (w * w - 1.0) * norm;
    let a2 = (1.0 - w / q + w * w) * norm;
    let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
    x.iter()
        .map(|&v| {
            let y = b0 * v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = v;
            y2 = y1;
            y1 = y;
            y
        })
        .collect()
}

/// Pitch (fundamental frequency) of `mono` at `columns` points between
/// `start` and `end`, in Hz, or 0 where there is no clear pitch. A
/// difference-function estimate on audio thinned to about 11 kHz,
/// searching 60 Hz to 1 kHz.
pub fn pitch_track(
    mono: &[f32],
    origin: i64,
    rate: u32,
    start: u64,
    end: u64,
    columns: usize,
) -> Vec<f32> {
    let mut out = vec![0f32; columns];
    if columns == 0 || end <= start {
        return out;
    }
    let decim = ((rate as f32 / 11_025.0).floor() as usize).max(1);
    let r = rate as f32 / decim as f32;
    let frame = ((r * 0.046) as usize).max(256); // about 46 ms
    let tau_min = (r / 1000.0).floor() as usize;
    let tau_max = ((r / 60.0).ceil() as usize).min(frame - 1);
    // Low-pass at about 1 kHz before thinning, so high sounds (a whistle,
    // sibilance) cannot fold down and pass for a pitch.
    let filtered = lowpass(&lowpass(mono, rate, 1_100.0), rate, 1_100.0);
    let mut x = vec![0f32; frame + tau_max + 1];
    let mut d = vec![0f32; tau_max + 1];
    let span = (end - start) as f64;
    for (c, o) in out.iter_mut().enumerate() {
        let center = start as f64 + (c as f64 + 0.5) * span / columns as f64;
        let first = center as i64 - ((x.len() * decim) / 2) as i64 - origin;
        let mut energy = 0f32;
        for (i, v) in x.iter_mut().enumerate() {
            let idx = first + (i * decim) as i64;
            *v = if idx >= 0 {
                filtered.get(idx as usize).copied().unwrap_or(0.0)
            } else {
                0.0
            };
            energy += *v * *v;
        }
        if energy / (x.len() as f32) < 1e-6 {
            continue; // too quiet
        }
        // Cumulative mean normalized difference.
        d[0] = 1.0;
        let mut running = 0f32;
        for tau in 1..=tau_max {
            let mut sum = 0f32;
            for i in 0..frame {
                let e = x[i] - x[i + tau];
                sum += e * e;
            }
            running += sum;
            d[tau] = if running > 0.0 {
                sum * tau as f32 / running
            } else {
                1.0
            };
        }
        let mut best = None;
        let mut tau = tau_min.max(2);
        while tau < tau_max {
            if d[tau] < 0.12 {
                while tau + 1 < tau_max && d[tau + 1] < d[tau] {
                    tau += 1;
                }
                best = Some(tau);
                break;
            }
            tau += 1;
        }
        if let Some(t) = best {
            // Parabolic refinement.
            let (a, b, cc) = (d[t - 1], d[t], d[t + 1]);
            let den = a - 2.0 * b + cc;
            let shift = if den.abs() > 1e-9 {
                0.5 * (a - cc) / den
            } else {
                0.0
            };
            *o = r / (t as f32 + shift.clamp(-1.0, 1.0));
        }
    }
    out
}

/// Only what lies inside `mask`: the audio minus the same audio with the mask
/// removed. The edit is linear, so what is left is exactly what a removal takes out.
pub fn keep_inside(samples: &[f32], rate: u32, origin: f64, mask: &Mask) -> Vec<f32> {
    let mut removed = samples.to_vec();
    process_channel(&mut removed, rate, origin, mask, Action::Gain(0.0));
    samples.iter().zip(&removed).map(|(a, b)| a - b).collect()
}

/// `original` with the change that turned it into `processed` made only inside `mask`:
/// each time and frequency cell moves from the original toward the processed sound by
/// its weight. The edit is linear, so this is `original + keep_inside(processed - original)`.
/// Outside the mask the result is the original; inside it is the processed sound. Both
/// slices must be the same length.
pub fn apply_inside(
    original: &[f32],
    processed: &[f32],
    rate: u32,
    origin: f64,
    mask: &Mask,
) -> Vec<f32> {
    let diff: Vec<f32> = processed.iter().zip(original).map(|(p, o)| p - o).collect();
    let inside = keep_inside(&diff, rate, origin, mask);
    original.iter().zip(&inside).map(|(o, d)| o + d).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_make_the_same_picture_as_one_pass() {
        let rate = 44_100u32;
        let mono: Vec<f32> = (0..200_000)
            .map(|i| {
                0.4 * (std::f32::consts::TAU * (200.0 + i as f32 * 0.01) * i as f32 / rate as f32)
                    .sin()
            })
            .collect();
        let rows = 48;
        let hz: Vec<f32> = (0..=rows)
            .map(|r| freq_at(1.0 - r as f32 / rows as f32, 22_050.0))
            .collect();
        let columns = 500;
        let many = spectrogram_rows(&mono, 0, rate, 10_000, 190_000, columns, &hz, 2048);
        // The same picture one narrow strip at a time, none of which uses a second thread.
        let mut one = vec![0u8; columns * rows];
        for c in 0..columns {
            let strip = spectrogram_rows(
                &mono,
                0,
                rate,
                10_000 + (180_000 * c / columns) as u64,
                10_000 + (180_000 * (c + 1) / columns) as u64,
                1,
                &hz,
                2048,
            );
            for r in 0..rows {
                one[r * columns + c] = strip[r];
            }
        }
        // Strips centre where the column does, so they agree to within one level.
        assert_eq!(many.len(), one.len());
        let worst = many
            .iter()
            .zip(&one)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(worst <= 1, "worst difference {worst}");
    }

    #[test]
    fn low_rows_of_a_log_axis_follow_a_tone_instead_of_blocking() {
        // At 96 kHz a 2048 frame has 47 Hz bins, wider than the low rows of a log axis.
        let rate = 96_000u32;
        let tone: Vec<f32> = (0..16_384)
            .map(|i| 0.5 * (std::f32::consts::TAU * 100.0 * i as f32 / rate as f32).sin())
            .collect();
        let rows = 64;
        let hz: Vec<f32> = (0..=rows)
            .map(|r| freq_at(1.0 - r as f32 / rows as f32, 48_000.0))
            .collect();
        let out = spectrogram_rows(&tone, 0, rate, 8_000, 8_001, 1, &hz, 2048);
        let (top, peak) = out
            .iter()
            .enumerate()
            .max_by_key(|&(r, &v)| (v, std::cmp::Reverse(r)))
            .unwrap();
        let centre = (hz[top] + hz[top + 1]) * 0.5;
        assert!(*peak > 150, "the tone is loud: {peak}");
        assert!((85.0..=125.0).contains(&centre), "peak row at {centre} Hz");
        // Neighbouring low rows differ; a block of equal rows is what this fixes.
        let low: Vec<u8> = (0..rows)
            .filter(|&r| hz[r] < 200.0)
            .map(|r| out[r])
            .collect();
        let distinct = low.iter().collect::<std::collections::HashSet<_>>().len();
        assert!(low.len() >= 6 && distinct * 2 > low.len(), "{low:?}");
    }

    #[test]
    fn automatic_frame_follows_the_zoom() {
        assert_eq!(auto_frame(9.0), 256);
        assert_eq!(auto_frame(100.0), 1024);
        assert_eq!(auto_frame(10_000.0), 4096);
        assert_eq!(auto_frame(0.0), 256);
    }

    fn sine(freq: f32, rate: u32, len: usize, amp: f32) -> Vec<f32> {
        (0..len)
            .map(|i| amp * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin())
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    #[test]
    fn keep_inside_plays_only_the_selected_tone() {
        let rate = 48_000;
        let low = sine(1_000.0, rate, 30_000, 0.4);
        let high = sine(6_000.0, rate, 30_000, 0.4);
        let both: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
        let m = Mask::rect(5_000.0, 25_000.0, 500.0, 2_000.0, 24_000.0);
        let kept = keep_inside(&both, rate, 0.0, &m);
        let mid = 10_000..20_000;
        let want = rms(&low[mid.clone()]);
        let got = rms(&kept[mid.clone()]);
        assert!((got - want).abs() < want * 0.1, "kept {got}, wanted {want}");
        let leak: Vec<f32> = kept[mid.clone()]
            .iter()
            .zip(&low[mid])
            .map(|(a, b)| a - b)
            .collect();
        assert!(
            rms(&leak) < want * 0.15,
            "the high tone leaked: {}",
            rms(&leak)
        );
    }

    #[test]
    fn unity_region_leaves_audio_unchanged() {
        let rate = 48_000;
        let orig = sine(440.0, rate, 20_000, 0.5);
        let mut x = orig.clone();
        let m = Mask::rect(5_000.0, 15_000.0, 200.0, 2_000.0, 24_000.0);
        process_channel(&mut x, rate, 0.0, &m, Action::Gain(1.0));
        let err = orig
            .iter()
            .zip(&x)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(err < 1e-3, "max error {err}");
    }

    #[test]
    fn removes_a_tone_inside_the_rectangle_only() {
        let rate = 48_000;
        let len = 48_000;
        let low = sine(300.0, rate, len, 0.3);
        let high = sine(3_000.0, rate, len, 0.3);
        let mut x: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
        // Remove 2-4 kHz between 0.25 s and 0.75 s.
        let m = Mask::rect(12_000.0, 36_000.0, 2_000.0, 4_000.0, 24_000.0);
        process_channel(&mut x, rate, 0.0, &m, Action::Gain(0.0));
        // In the middle only the 300 Hz tone is left.
        let mid = 20_000..28_000;
        let residual: Vec<f32> = x[mid.clone()]
            .iter()
            .zip(&low[mid.clone()])
            .map(|(a, b)| a - b)
            .collect();
        assert!(rms(&residual) < 0.01, "residual {}", rms(&residual));
        // Well outside the rectangle nothing changed.
        let before: Vec<f32> = x[..6_000]
            .iter()
            .zip(low[..6_000].iter().zip(&high[..6_000]))
            .map(|(a, (l, h))| a - l - h)
            .collect();
        assert!(rms(&before) < 1e-3);
    }

    #[test]
    fn repair_fills_a_click_from_the_audio_around_it() {
        let rate = 48_000;
        let len = 48_000;
        let tone = sine(500.0, rate, len, 0.3);
        let mut x = tone.clone();
        // A loud click in the middle.
        for (i, v) in x[24_000..24_040].iter_mut().enumerate() {
            *v += if i % 2 == 0 { 0.9 } else { -0.9 };
        }
        let m = Mask::rect(23_500.0, 24_540.0, MIN_HZ, 24_000.0, 24_000.0);
        process_channel(&mut x, rate, 0.0, &m, Action::Repair(1.0));
        let around = 23_000..25_000;
        let residual: Vec<f32> = x[around.clone()]
            .iter()
            .zip(&tone[around])
            .map(|(a, b)| a - b)
            .collect();
        assert!(rms(&residual) < 0.03, "residual {}", rms(&residual));
    }

    #[test]
    fn repair_strength_scales_the_fix() {
        let rate = 48_000;
        let len = 48_000;
        let tone = sine(500.0, rate, len, 0.3);
        let mut clicked = tone.clone();
        for (i, v) in clicked[24_000..24_040].iter_mut().enumerate() {
            *v += if i % 2 == 0 { 0.9 } else { -0.9 };
        }
        let m = Mask::rect(23_500.0, 24_540.0, MIN_HZ, 24_000.0, 24_000.0);
        let around = 23_000..25_000;
        let error = |strength: f32| {
            let mut x = clicked.clone();
            process_channel(&mut x, rate, 0.0, &m, Action::Repair(strength));
            let r: Vec<f32> = x[around.clone()]
                .iter()
                .zip(&tone[around.clone()])
                .map(|(a, b)| a - b)
                .collect();
            rms(&r)
        };
        let (none, half, full) = (error(0.0), error(0.5), error(1.0));
        // No strength leaves the click; half fixes part of it; full fixes it.
        assert!(none > half && half > full, "{none} {half} {full}");
        assert!(full < 0.03, "full {full}");
    }

    #[test]
    fn pitch_track_finds_a_steady_tone() {
        let rate = 44_100;
        let x = sine(220.0, rate, 44_100, 0.5);
        let p = pitch_track(&x, 0, rate, 5_000, 40_000, 8);
        for hz in &p {
            assert!((hz - 220.0).abs() < 3.0, "pitch {hz}");
        }
        let quiet = pitch_track(&vec![0.0; 44_100], 0, rate, 0, 44_100, 4);
        assert!(quiet.iter().all(|v| *v == 0.0));
        // A high whistle alone has no voice pitch.
        let whistle = sine(6_000.0, rate, 44_100, 0.5);
        let w = pitch_track(&whistle, 0, rate, 5_000, 40_000, 8);
        assert!(w.iter().all(|v| *v == 0.0), "{w:?}");
    }

    #[test]
    fn a_mask_on_the_axis_floor_takes_everything_below_it() {
        // A box from 30 Hz up reaches the floor: sound below 30 Hz is inside it too.
        let floor = Mask::rect(0.0, 100.0, MIN_HZ, 1_000.0, 24_000.0);
        assert_eq!(floor.weight(50.0, 0.0), 1.0);
        // A box that starts above the floor leaves it alone.
        let above = Mask::rect(0.0, 100.0, 200.0, 1_000.0, 24_000.0);
        assert_eq!(above.weight(50.0, 0.0), 0.0);
    }

    #[test]
    fn mask_weights_follow_the_painted_cells() {
        let m = Mask {
            start: 100.0,
            spc: 10.0,
            cols: 2,
            rows: 2,
            frac_top: 0.8,
            frac_per_row: 0.1,
            data: vec![255, 0, 0, 128],
        };
        assert_eq!(m.weight(105.0, 0.75), 1.0);
        assert_eq!(m.weight(115.0, 0.75), 0.0);
        assert!((m.weight(115.0, 0.65) - 0.502).abs() < 0.01);
        assert_eq!(m.weight(95.0, 0.75), 0.0);
        assert_eq!(m.weight(105.0, 0.85), 0.0);
    }

    #[test]
    fn spectrogram_shows_a_tone_in_the_right_row() {
        let rate = 48_000;
        let x = sine(1_000.0, rate, 48_000, 0.9);
        let rows = 100;
        let img = spectrogram(&x, 0, rate, 10_000, 30_000, 10, rows);
        // Row of 1 kHz on the log axis from the top.
        let frac = (1_000f32 / MIN_HZ).ln() / (24_000f32 / MIN_HZ).ln();
        let row = ((1.0 - frac) * rows as f32) as usize;
        let col: Vec<u8> = (0..rows).map(|r| img[r * 10 + 5]).collect();
        let best = col
            .iter()
            .enumerate()
            .max_by_key(|(_, v)| **v)
            .map(|(i, _)| i)
            .unwrap();
        assert!(
            best.abs_diff(row) <= 1,
            "loudest row {best}, expected {row}"
        );
        assert!(col[best] > 240);
        // Silence is dark.
        let quiet = spectrogram(&vec![0.0; 48_000], 0, rate, 0, 48_000, 4, rows);
        assert!(quiet.iter().all(|v| *v == 0));
    }

    #[test]
    fn a_change_made_inside_the_mask_stays_inside_it() {
        let rate = 48_000u32;
        let n = 48_000usize;
        // Two tones: 300 Hz (outside the mask) and 3 kHz (inside it).
        let tone =
            |hz: f32, i: usize| 0.3 * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin();
        let original: Vec<f32> = (0..n).map(|i| tone(300.0, i) + tone(3000.0, i)).collect();
        // The "effect" turns everything down by half.
        let processed: Vec<f32> = original.iter().map(|v| v * 0.5).collect();
        let mask = Mask::rect(0.0, n as f64, 2000.0, 4000.0, rate as f32 / 2.0);
        let out = apply_inside(&original, &processed, rate, 0.0, &mask);
        let level = |x: &[f32], hz: f32| {
            let (mut re, mut im) = (0f64, 0f64);
            for (i, v) in x.iter().enumerate().skip(8_000).take(32_000) {
                let a = std::f64::consts::TAU * f64::from(hz) * i as f64 / f64::from(rate);
                re += f64::from(*v) * a.cos();
                im += f64::from(*v) * a.sin();
            }
            (re * re + im * im).sqrt() / 16_000.0
        };
        let (low_in, low_out) = (level(&original, 300.0), level(&out, 300.0));
        let (high_in, high_out) = (level(&original, 3000.0), level(&out, 3000.0));
        assert!(
            (low_out / low_in - 1.0).abs() < 0.05,
            "outside the mask is unchanged: {}",
            low_out / low_in
        );
        assert!(
            (high_out / high_in - 0.5).abs() < 0.05,
            "inside the mask is processed: {}",
            high_out / high_in
        );
    }

    #[test]
    fn an_empty_mask_changes_nothing() {
        let rate = 48_000u32;
        let original: Vec<f32> = (0..20_000).map(|i| (i as f32 * 0.01).sin() * 0.4).collect();
        let processed: Vec<f32> = original.iter().map(|v| v * 0.1).collect();
        let mut mask = Mask::rect(0.0, 20_000.0, 2000.0, 4000.0, 24_000.0);
        mask.data.fill(0);
        let out = apply_inside(&original, &processed, rate, 0.0, &mask);
        assert!(out.iter().zip(&original).all(|(a, b)| (a - b).abs() < 1e-4));
    }
}
