// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The average level (RMS) shown inside the waveform. The core sends one RMS value per small
//! step of the file; this combines the steps under one pixel into the level to draw. The Rust
//! copy of `src/panels/editor/rms.ts`, tested against `shared-fixtures/rms.json`.

/// One value per step and channel, channels interleaved.
pub struct RmsOverview<'a> {
    pub channels: usize,
    /// Frames in one step.
    pub bucket: f64,
    pub data: &'a [f32],
}

/// The most steps read for one pixel; a very wide pixel samples evenly instead.
const MAX_STEPS: usize = 64;

/// The RMS of channel `ch` over frames `from` to `to`: the steps they cover are combined by
/// power. 0 outside the file. Sums run in `f64` over `f32` values, like JavaScript.
pub fn rms_over(o: &RmsOverview, ch: usize, from: f64, to: f64) -> f64 {
    let steps = o.data.len().checked_div(o.channels).unwrap_or(0);
    let first = (from / o.bucket).floor().max(0.0);
    let last = ((to / o.bucket).ceil().max(first + 1.0)).min(steps as f64);
    if first >= steps as f64 {
        return 0.0;
    }
    let (first, last) = (first as usize, last as usize);
    let c = ch.min(o.channels - 1);
    let stride = (last.saturating_sub(first)).div_ceil(MAX_STEPS).max(1);
    let (mut sum, mut n) = (0.0f64, 0u32);
    let mut i = first;
    while i < last {
        let v = f64::from(o.data.get(i * o.channels + c).copied().unwrap_or(0.0));
        sum += v * v;
        n += 1;
        i += stride;
    }
    if n == 0 {
        0.0
    } else {
        (sum / f64::from(n)).sqrt()
    }
}
