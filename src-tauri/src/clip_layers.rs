// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Unfold Layers: which band each clip on a track is drawn in. The Rust copy of the band rule in
//! `src/panels/editor/clip-layers.ts`, tested against `shared-fixtures/clip-layers.json`.

use std::collections::BTreeMap;

/// A clip as the band rule sees it: where it starts and how long it is on the timeline (session samples).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerClip {
    pub id: String,
    pub start: i64,
    pub length: i64,
}

/// Places clips, given in stacking order (first is the bottom), each in the first band where it does not
/// overlap a clip already placed. Returns the band of each clip (0 is the top band) and the band count.
pub fn place_in_bands(clips: &[LayerClip]) -> (BTreeMap<String, usize>, usize) {
    let mut row = BTreeMap::new();
    let mut ends: Vec<i64> = Vec::new();
    for c in clips {
        let end = c.start + c.length;
        match ends.iter().position(|e| *e <= c.start) {
            Some(r) => {
                ends[r] = end;
                row.insert(c.id.clone(), r);
            }
            None => {
                row.insert(c.id.clone(), ends.len());
                ends.push(end);
            }
        }
    }
    (row, ends.len().max(1))
}

/// The band a y position (pixels from the lane top) falls in, for `rows` bands in `height` pixels.
pub fn row_at_y(y: f64, height: f64, rows: usize) -> usize {
    if rows <= 1 || height <= 0.0 {
        return 0;
    }
    let r = ((y / height) * rows as f64).floor();
    if r < 0.0 {
        0
    } else {
        (r as usize).min(rows - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(id: &str, start: i64, length: i64) -> LayerClip {
        LayerClip {
            id: id.into(),
            start,
            length,
        }
    }

    #[test]
    fn an_overlap_makes_a_second_band() {
        let (row, rows) = place_in_bands(&[clip("a", 0, 100), clip("b", 50, 100)]);
        assert_eq!(rows, 2);
        assert_eq!(row["a"], 0);
        assert_eq!(row["b"], 1);
    }
}
