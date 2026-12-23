// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! How the Waveform and Multitrack editors turn peak blocks into pixel columns: the smoothed
//! read for a column narrower than a block, how many source frames a pixel may cover before exact
//! samples are drawn, and where a one pixel column sits so it lies on whole device pixels. The
//! Rust copy of `smoothPeakRange` and `exactSampleLimit` in `src/panels/editor/timeline.ts` and
//! `deviceColumn` in `src/panels/editor/canvas-size.ts`, tested against
//! `shared-fixtures/peak-columns.json`. Plain `peakRange` is `timeline::peak_range`.

use crate::timeline::peak_range;

/// Like `peak_range`, but for a column narrower than one block: it blends the two blocks around
/// the column's centre, so the outline changes a little with every column instead of in steps.
/// Columns as wide as a block or wider read the blocks as before. Min and max as -1 to 1.
pub fn smooth_peak_range(
    data: &[i16],
    block: f64,
    channels: usize,
    ch: usize,
    from: f64,
    to: f64,
) -> (f64, f64) {
    let width = (to - from).max(1.0);
    if block <= width {
        return peak_range(data, block, channels, ch, from, to);
    }
    let stride = channels * 2;
    let blocks = data.len() / stride;
    if blocks == 0 || (from / block).floor() >= blocks as f64 {
        return (0.0, 0.0);
    }
    // Position in units of blocks, where 0 is the centre of the first block.
    let pos = (from + width / 2.0) / block - 0.5;
    let b0 = pos.floor();
    let t = pos - b0;
    let pick = |b: f64| -> (f64, f64) {
        let last = (blocks - 1) as f64;
        let i = b.clamp(0.0, last) as usize * stride + ch * 2;
        (f64::from(data[i]), f64::from(data[i + 1]))
    };
    let (a_min, a_max) = pick(b0);
    let (b_min, b_max) = pick(b0 + 1.0);
    let lo = a_min * (1.0 - t) + b_min * t;
    let hi = a_max * (1.0 - t) + b_max * t;
    if lo > hi {
        return (0.0, 0.0);
    }
    (lo / 32767.0, hi / 32767.0)
}

/// How many source frames a pixel may cover before the Waveform editor stops drawing the exact
/// samples and draws peaks: the finest block, but never under 8 or over 64. `blocks` is each
/// level's frames per block.
pub fn exact_sample_limit(blocks: &[f64]) -> f64 {
    let finest = blocks.iter().copied().fold(f64::INFINITY, f64::min);
    let base = if finest.is_finite() { finest } else { 8.0 };
    64.0_f64.min(8.0_f64.max(base))
}

/// Where to draw the one pixel column `px` so it lies on whole device pixels at pixel ratio
/// `dpr`: the left edge and the width in CSS pixels. Columns on whole device pixels share their
/// edges exactly, so a waveform built from them has no gaps on a screen scaled to a fraction.
pub fn device_column(px: f64, dpr: f64) -> (f64, f64) {
    if dpr.is_nan() || dpr <= 0.0 || dpr.fract() == 0.0 {
        return (px, 1.0);
    }
    let a = crate::js_compat::js_round(px * dpr);
    let b = crate::js_compat::js_round((px + 1.0) * dpr);
    (a / dpr, 1.0_f64.max(b - a) / dpr)
}
