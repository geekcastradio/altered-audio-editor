// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The rows of the Multitrack editor: which track or bus is where. Tracks have heights of their
//! own, can be folded to their name and hidden; buses sit among them. Everything that draws or
//! presses a row asks here, so they agree.

use crate::multitrack::{DemoBus, DemoTrack};

/// The break under each row.
pub const GAP: f32 = 3.0;
/// The Master row.
pub const MASTER_H: f32 = 72.0;
pub const FOLDED: f32 = 30.0;
pub const SHORTEST: f32 = 48.0;
pub const TALLEST: f32 = 600.0;
/// Heights at which a header has room for its input, its output and its automation mode.
pub const ROW_INPUT: f32 = 76.0;
pub const ROW_OUTPUT: f32 = 98.0;
pub const ROW_AUTO: f32 = 120.0;

/// How a track's row shows, and what its header sets besides the mix.
#[derive(Clone, Debug, PartialEq)]
pub struct RowLook {
    /// With the break under it.
    pub height: f32,
    pub folded: bool,
    /// Clips that overlap are shown in bands of their own (Unfold Layers). Not saved.
    pub unfolded: bool,
    pub hidden: bool,
    pub monitor: bool,
    pub sync_lock: bool,
    /// Plays its clips and Voice Chain from a file made ahead of time.
    pub pre_render: bool,
    /// Plays with its polarity flipped.
    pub inverted: bool,
    /// The bus its sound goes to, by id; empty is the master and "none" nowhere.
    pub output: String,
    /// Its input, empty for the default one.
    pub input: String,
    /// off, read, write, latch or touch.
    pub auto: String,
}

impl Default for RowLook {
    fn default() -> Self {
        Self {
            height: 96.0,
            folded: false,
            unfolded: false,
            hidden: false,
            monitor: false,
            sync_lock: false,
            pre_render: false,
            inverted: false,
            output: String::new(),
            input: String::new(),
            auto: "read".into(),
        }
    }
}

impl RowLook {
    pub fn shown_height(&self) -> f32 {
        if self.folded {
            FOLDED
        } else {
            self.height.max(SHORTEST)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Track(usize),
    Bus(usize),
    /// An automation lane of a track.
    Auto(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub what: What,
    /// From the top of the first row.
    pub top: f32,
    /// With the break under it.
    pub high: f32,
    /// Which of the shown tracks it is, for the two shades of lanes.
    pub nth: usize,
}

/// The rows from top to bottom.
pub fn places(tracks: &[DemoTrack], buses: &[DemoBus]) -> Vec<Place> {
    let mut out = Vec::with_capacity(tracks.len() + buses.len());
    let (mut top, mut nth) = (0.0, 0);
    let mut put = |what, high: f32, nth| {
        out.push(Place {
            what,
            top,
            high,
            nth,
        });
        top += high;
    };
    for k in 0..=tracks.len() {
        for (b, bus) in buses.iter().enumerate() {
            if bus.position.unwrap_or(tracks.len()).min(tracks.len()) == k {
                put(What::Bus(b), bus.height.max(MASTER_H), 0);
            }
        }
        if let Some(t) = tracks.get(k).filter(|t| !t.row.hidden) {
            put(What::Track(k), t.row.shown_height(), nth);
            for (n, high) in crate::auto_rows::heights(t).into_iter().enumerate() {
                put(What::Auto(k, n), high, nth);
            }
            nth += 1;
        }
    }
    out
}

/// How high the rows are together, without the Master.
pub fn length(tracks: &[DemoTrack], buses: &[DemoBus]) -> f32 {
    places(tracks, buses).last().map_or(0.0, |p| p.top + p.high)
}

/// The row at `y` from the top of the first, and how far down it `y` is.
pub fn at(tracks: &[DemoTrack], buses: &[DemoBus], y: f32) -> Option<(Place, f32)> {
    places(tracks, buses)
        .into_iter()
        .find(|p| y >= p.top && y < p.top + p.high)
        .map(|p| (p, y - p.top))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::{Scene, View};

    #[test]
    fn folded_hidden_and_bus_rows_are_where_they_should_be() {
        let v = View::demo(Scene::Multitrack);
        let mut t = v.tracks.clone();
        t[0].row.folded = true;
        t[1].row.hidden = true;
        t[2].row.height = 20.0;
        let bus = DemoBus {
            name: "Voices".into(),
            position: Some(1),
            ..Default::default()
        };
        let p = places(&t, std::slice::from_ref(&bus));
        let got: Vec<_> = p.iter().map(|p| (p.what, p.top, p.high)).collect();
        assert_eq!(
            got,
            [
                (What::Track(0), 0.0, FOLDED),
                (What::Bus(0), 30.0, 72.0),
                (What::Track(2), 102.0, SHORTEST),
            ]
        );
        assert_eq!(length(&t, &[bus]), 150.0);
        assert_eq!(p[2].nth, 1, "the second shown track");
        assert_eq!(at(&t, &[], 29.0).unwrap().0.what, What::Track(0));
        assert_eq!(at(&t, &[], 200.0), None);
    }
}
