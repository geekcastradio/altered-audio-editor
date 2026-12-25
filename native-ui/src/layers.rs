// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Unfold Layers: a track whose clips lie over each other shows each layer in a band of its own.
//! The band rule is the app's own (`clip_layers`).

use crate::clip_layers::{place_in_bands, row_at_y, LayerClip};
use crate::multitrack::DemoTrack;

/// The bands of a track: the one each clip is in, from the top, and how many there are.
pub struct Layers {
    band: Vec<usize>,
    pub rows: usize,
}

fn bands(t: &DemoTrack) -> Layers {
    // The rule counts in whole steps; this many a second is finer than any sample rate in use.
    let whole = |s: f32| (f64::from(s) * 48_000.0).round() as i64;
    let clips: Vec<LayerClip> = t
        .clips
        .iter()
        .enumerate()
        .map(|(j, k)| LayerClip {
            id: j.to_string(),
            start: whole(k.start),
            length: whole(k.start + k.length) - whole(k.start),
        })
        .collect();
    let (row, rows) = place_in_bands(&clips);
    let band = clips.iter().map(|c| row.get(&c.id).copied().unwrap_or(0));
    Layers {
        band: band.collect(),
        rows,
    }
}

/// The bands `t` is drawn in; None when it is drawn as one lane.
pub fn of(t: &DemoTrack) -> Option<Layers> {
    (t.row.unfolded && !t.row.folded)
        .then(|| bands(t))
        .filter(|l| l.rows > 1)
}

/// Whether the header has the button: it is on, or there are layers to show.
pub fn offered(t: &DemoTrack) -> bool {
    !t.row.folded && t.midi.is_none() && (t.row.unfolded || bands(t).rows > 1)
}

impl Layers {
    /// How far down a lane `high` tall band `n` starts, and how tall it is.
    pub fn place_of(&self, n: usize, high: f32) -> (f32, f32) {
        let each = high / self.rows as f32;
        (each * n as f32, each)
    }

    /// The same for the band clip `j` is in.
    pub fn place(&self, j: usize, high: f32) -> (f32, f32) {
        self.place_of(self.band.get(j).copied().unwrap_or(0), high)
    }

    /// The band `y` down a row of `full` height, the break under it included.
    pub fn at(&self, y: f32, full: f32) -> usize {
        let high = full - crate::rows::GAP;
        row_at_y(f64::from(y), f64::from(high), self.rows)
    }

    /// Whether clip `j` is in the band there.
    pub fn holds(&self, j: usize, y: f32, full: f32) -> bool {
        self.band.get(j).copied().unwrap_or(0) == self.at(y, full)
    }
}
