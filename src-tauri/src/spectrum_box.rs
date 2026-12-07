// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The spectral box in Rust: a rectangle in time (samples) and frequency (a position on
//! the edits' own log axis) that can be moved, resized by its edges and corners, typed in,
//! or made from a frequency band alone.
//!
//! It mirrors `src/panels/editor/spectrum-box.ts` and is tested against
//! `shared-fixtures/spectrum-box.json`, which the TypeScript test reads too.

use crate::js_compat::{js_number_to_string, js_round, js_string_to_number, js_to_fixed};
use crate::spectrum_view::{frac_of, freq_at};

/// Which part of a box a point is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxHit {
    Move,
    N,
    S,
    E,
    W,
    Ne,
    Nw,
    Se,
    Sw,
}

impl BoxHit {
    pub fn id(self) -> &'static str {
        match self {
            BoxHit::Move => "move",
            BoxHit::N => "n",
            BoxHit::S => "s",
            BoxHit::E => "e",
            BoxHit::W => "w",
            BoxHit::Ne => "ne",
            BoxHit::Nw => "nw",
            BoxHit::Se => "se",
            BoxHit::Sw => "sw",
        }
    }

    pub fn from_id(id: &str) -> Option<BoxHit> {
        Some(match id {
            "move" => BoxHit::Move,
            "n" => BoxHit::N,
            "s" => BoxHit::S,
            "e" => BoxHit::E,
            "w" => BoxHit::W,
            "ne" => BoxHit::Ne,
            "nw" => BoxHit::Nw,
            "se" => BoxHit::Se,
            "sw" => BoxHit::Sw,
            _ => return None,
        })
    }

    fn has(self, side: char) -> bool {
        self.id().contains(side)
    }
}

/// A box: samples across, and a position up the axis (0 bottom, 1 top).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxShape {
    pub start: f64,
    pub end: f64,
    pub bottom: f64,
    pub top: f64,
}

/// Pixel rectangle of a box on screen (top is smaller than bottom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PixelBox {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// How close, in pixels, a point must be to an edge to take hold of it.
pub const GRAB: f64 = 6.0;

/// What the pointer is on. Edges and corners win over the inside, so a thin box can still
/// be resized. A box too small to have an inside gives its edges the room.
pub fn hit_box(r: &PixelBox, x: f64, y: f64, grab: f64) -> Option<BoxHit> {
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    let gx = grab.min(w / 3.0);
    let gy = grab.min(h / 3.0);
    if x < r.left - grab || x > r.right + grab || y < r.top - grab || y > r.bottom + grab {
        return None;
    }
    let dw = (x - r.left).abs();
    let de = (x - r.right).abs();
    let kx = gx.max(2.0);
    let west = dw <= kx && (dw <= de || de > kx);
    let east = de <= kx && !west;
    let dn = (y - r.top).abs();
    let ds = (y - r.bottom).abs();
    let ky = gy.max(2.0);
    let north = dn <= ky && (dn <= ds || ds > ky);
    let south = ds <= ky && !north;
    if north && west {
        return Some(BoxHit::Nw);
    }
    if north && east {
        return Some(BoxHit::Ne);
    }
    if south && west {
        return Some(BoxHit::Sw);
    }
    if south && east {
        return Some(BoxHit::Se);
    }
    if north {
        return Some(BoxHit::N);
    }
    if south {
        return Some(BoxHit::S);
    }
    if west {
        return Some(BoxHit::W);
    }
    if east {
        return Some(BoxHit::E);
    }
    if x > r.left && x < r.right && y > r.top && y < r.bottom {
        return Some(BoxHit::Move);
    }
    None
}

/// Cursor for a hit.
pub fn cursor_for(hit: Option<BoxHit>) -> Option<&'static str> {
    match hit? {
        BoxHit::Move => Some("move"),
        BoxHit::N | BoxHit::S => Some("ns-resize"),
        BoxHit::E | BoxHit::W => Some("ew-resize"),
        BoxHit::Ne | BoxHit::Sw => Some("nesw-resize"),
        BoxHit::Nw | BoxHit::Se => Some("nwse-resize"),
    }
}

/// The smallest box a drag can make, in samples and in axis fraction.
const MIN_SAMPLES: f64 = 8.0;
const MIN_FRAC: f64 = 0.002;

fn boxed(start: f64, end: f64, bottom: f64, top: f64) -> BoxShape {
    BoxShape {
        start: js_round(start),
        end: js_round(end),
        bottom,
        top,
    }
}

/// Moves or resizes `b` by a drag of `d_samples` across and `d_frac` up the axis. Moving
/// keeps the size and stops at the file's edges; resizing moves only the grabbed sides and
/// cannot turn the box inside out.
pub fn adjust_box(b: &BoxShape, hit: BoxHit, d_samples: f64, d_frac: f64, total: f64) -> BoxShape {
    let (mut start, mut end, mut bottom, mut top) = (b.start, b.end, b.bottom, b.top);
    if hit == BoxHit::Move {
        let w = end - start;
        let h = top - bottom;
        start = f64::max(0.0, f64::min(total - w, start + d_samples));
        end = start + w;
        bottom = f64::max(0.0, f64::min(1.0 - h, bottom + d_frac));
        top = bottom + h;
        return boxed(start, end, bottom, top);
    }
    if hit.has('w') {
        start = f64::max(0.0, f64::min(end - MIN_SAMPLES, start + d_samples));
    }
    if hit.has('e') {
        end = f64::min(total, f64::max(start + MIN_SAMPLES, end + d_samples));
    }
    if hit.has('n') {
        top = f64::min(1.0, f64::max(bottom + MIN_FRAC, top + d_frac));
    }
    if hit.has('s') {
        bottom = f64::max(0.0, f64::min(top - MIN_FRAC, bottom + d_frac));
    }
    boxed(start, end, bottom, top)
}

/// Moves a box by a drag, keeping its size as it looks on screen. When the whole box is in
/// view it is moved in view units (`d_view` up the view, 0 to 1) and converted back; a box
/// partly out of view falls back to the edit axis step `d_frac`.
pub fn move_box(
    b: &BoxShape,
    d_samples: f64,
    d_frac: f64,
    d_view: f64,
    total: f64,
    to_view: &dyn Fn(f64) -> f64,
    from_view: &dyn Fn(f64) -> f64,
) -> BoxShape {
    let vb = to_view(b.bottom);
    let vt = to_view(b.top);
    if !(vb >= -1e-9 && vt <= 1.0 + 1e-9) {
        return adjust_box(b, BoxHit::Move, d_samples, d_frac, total);
    }
    let w = b.end - b.start;
    let start = f64::max(0.0, f64::min(total - w, b.start + d_samples));
    let dv = f64::max(-vb, f64::min(1.0 - vt, d_view));
    let bottom = if dv == -vb { 0.0 } else { from_view(vb + dv) };
    let top = if dv == 1.0 - vt {
        1.0
    } else {
        from_view(vt + dv)
    };
    boxed(start, start + w, f64::max(0.0, bottom), f64::min(1.0, top))
}

/// The numbers a person reads and types for a box: seconds across, hertz up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxValues {
    pub start: f64,
    pub end: f64,
    pub low: f64,
    pub high: f64,
}

pub fn box_values(b: &BoxShape, rate: f64, nyquist: f64) -> BoxValues {
    BoxValues {
        start: b.start / rate,
        end: b.end / rate,
        // The axis starts at its lowest mark; a box on the floor reaches down to 0 Hz.
        low: if b.bottom <= 1e-4 {
            0.0
        } else {
            freq_at(b.bottom, nyquist)
        },
        high: freq_at(b.top, nyquist),
    }
}

/// A box from typed numbers. Values are held inside the file and the frequency axis, and
/// the ends are put in order, so any entry gives a valid box. None when a number is not a number.
pub fn box_from_values(v: &BoxValues, rate: f64, total: f64, nyquist: f64) -> Option<BoxShape> {
    if ![v.start, v.end, v.low, v.high]
        .iter()
        .all(|x| x.is_finite())
    {
        return None;
    }
    let a = js_round(f64::min(v.start, v.end) * rate);
    let b = js_round(f64::max(v.start, v.end) * rate);
    let start = f64::max(0.0, f64::min(total, a));
    let end = f64::max(start + 1.0, f64::min(total, b));
    let lo = frac_of(f64::max(0.0, f64::min(v.low, v.high)), nyquist);
    let hi = frac_of(f64::max(v.low, v.high), nyquist);
    Some(BoxShape {
        start,
        end,
        bottom: lo,
        top: f64::max(hi, f64::min(1.0, lo + MIN_FRAC)),
    })
}

/// A frequency band across time: from `frac_a` to `frac_b` on the axis (either order), over
/// the time selection when there is one, else the whole file.
pub fn band_box(frac_a: f64, frac_b: f64, time: Option<(f64, f64)>, total: f64) -> BoxShape {
    let lo = f64::min(frac_a, frac_b).clamp(0.0, 1.0);
    let hi = f64::max(frac_a, frac_b).clamp(0.0, 1.0);
    let (start, end) = match time {
        Some((s, e)) => (
            f64::max(0.0, f64::min(s, e)),
            f64::min(total, f64::max(s, e)),
        ),
        None => (0.0, total),
    };
    BoxShape {
        start,
        end,
        bottom: lo,
        top: f64::max(hi, f64::min(1.0, lo + MIN_FRAC)),
    }
}

/// The range line for a box: "low to high Hz, range Hz".
pub fn range_text(v: &BoxValues) -> String {
    let f = |hz: f64| {
        if hz >= 1000.0 {
            let n = js_string_to_number(&js_to_fixed(hz / 1000.0, 2)).unwrap_or(0.0);
            format!("{} kHz", js_number_to_string(n))
        } else {
            let digits = if hz < 100.0 { 1 } else { 0 };
            let n = js_string_to_number(&js_to_fixed(hz, digits)).unwrap_or(0.0);
            format!("{} Hz", js_number_to_string(n))
        }
    };
    format!("{} to {}, range {}", f(v.low), f(v.high), f(v.high - v.low))
}
