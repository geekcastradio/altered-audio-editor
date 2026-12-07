// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Mask to Frequency Range: the Rust copy of the box rules in
//! `src/panels/editor/clip-mask.ts`, tested against `shared-fixtures/clip-mask.json`.
//! Any typed entry gives a valid box: the ends are put in order and held inside the
//! clip and the audible range.

use crate::js_compat::{js_number_to_string, js_round, js_to_fixed};

/// The typed values: start and end in seconds from the clip's left edge, and a band in Hz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskFields {
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub low_hz: f64,
    pub high_hz: f64,
}

/// A box in samples from the clip's start, and a band in Hz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskBox {
    pub start: f64,
    pub end: f64,
    pub low_hz: f64,
    pub high_hz: f64,
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

fn num(v: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// The box for typed values. `clip_length` is in session samples at `rate`.
pub fn mask_box(f: MaskFields, clip_length: f64, rate: f64) -> MaskBox {
    let length = js_round(clip_length).max(1.0);
    let mut a = js_round(num(f.start_seconds) * rate);
    let mut b = js_round(num(f.end_seconds) * rate);
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    a = clamp(a, 0.0, length);
    b = clamp(b, 0.0, length);
    if b <= a {
        if a >= length {
            a = length - 1.0;
        }
        b = a + 1.0;
    }
    let top = (rate / 2.0).max(1.0);
    let mut low = clamp(num(f.low_hz), 0.0, top);
    let mut high = clamp(num(f.high_hz), 0.0, top);
    if low > high {
        std::mem::swap(&mut low, &mut high);
    }
    if high - low < 1.0 {
        if high >= top {
            low = top - 1.0;
        } else {
            high = low + 1.0;
        }
    }
    MaskBox {
        start: a,
        end: b,
        low_hz: low,
        high_hz: high,
    }
}

/// The typed values a box shows.
pub fn fields_of(b: MaskBox, rate: f64) -> MaskFields {
    MaskFields {
        start_seconds: b.start / rate,
        end_seconds: b.end / rate,
        low_hz: b.low_hz,
        high_hz: b.high_hz,
    }
}

/// `+n.toFixed(digits)` in JavaScript: rounded, then written without trailing zeros.
fn trimmed(n: f64, digits: usize) -> String {
    let v: f64 = js_to_fixed(n, digits).parse().unwrap_or(0.0);
    js_number_to_string(v)
}

/// One line for the dialog: what the mask covers.
pub fn describe_box(b: MaskBox, rate: f64) -> String {
    let s = |n: f64| js_to_fixed(n / rate, 2);
    let hz = |n: f64| {
        if n >= 1000.0 {
            format!("{} kHz", trimmed(n / 1000.0, 2))
        } else {
            format!("{} Hz", trimmed(n, 1))
        }
    };
    format!(
        "{} to {} s, {} to {}",
        s(b.start),
        s(b.end),
        hz(b.low_hz),
        hz(b.high_hz)
    )
}
