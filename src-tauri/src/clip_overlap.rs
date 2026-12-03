// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Where clips on one track lie on top of each other, so the lane can mark it.
//! The Rust copy of `src/panels/editor/clip-overlap.ts`, tested against
//! `shared-fixtures/clip-overlap.json`. The caller gives each clip's length on
//! the timeline (the interface already works that out), so this holds only the
//! overlap rule.

use std::collections::BTreeMap;

/// One clip as the overlap rule sees it, all in session samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapClip {
    pub id: String,
    pub start: i64,
    pub length: i64,
    pub fade_in: i64,
    pub fade_out: i64,
}

/// Per clip id, the timeline spans (start, end) that another clip covers, in the
/// order they were found. An overlap that both clips fade through is a
/// crossfade, done on purpose, and is not reported.
pub fn overlap_spans(clips: &[OverlapClip]) -> BTreeMap<String, Vec<(i64, i64)>> {
    let mut out: BTreeMap<String, Vec<(i64, i64)>> = BTreeMap::new();
    let mut sorted: Vec<&OverlapClip> = clips.iter().collect();
    sorted.sort_by_key(|c| c.start);
    for (i, a) in sorted.iter().enumerate() {
        let a_end = a.start + a.length;
        for b in &sorted[i + 1..] {
            if b.start >= a_end {
                break;
            }
            let from = a.start.max(b.start);
            let to = a_end.min(b.start + b.length);
            let len = to - from;
            if len <= 0 {
                continue;
            }
            // Whichever starts first fades out into the one that starts later.
            if a.fade_out >= len && b.fade_in >= len {
                continue;
            }
            for id in [&a.id, &b.id] {
                out.entry((*id).clone()).or_default().push((from, to));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(id: &str, start: i64, length: i64, fade: i64) -> OverlapClip {
        OverlapClip {
            id: id.into(),
            start,
            length,
            fade_in: fade,
            fade_out: fade,
        }
    }

    #[test]
    fn clips_that_only_touch_are_not_marked() {
        assert!(overlap_spans(&[clip("a", 0, 1000, 0), clip("b", 1000, 1000, 0)]).is_empty());
    }

    #[test]
    fn a_covered_span_is_marked_on_both() {
        let r = overlap_spans(&[clip("a", 0, 1000, 0), clip("b", 600, 1000, 0)]);
        assert_eq!(r["a"], vec![(600, 1000)]);
        assert_eq!(r["b"], vec![(600, 1000)]);
    }

    #[test]
    fn a_crossfade_is_left_alone() {
        assert!(overlap_spans(&[clip("a", 0, 1000, 400), clip("b", 600, 1000, 400)]).is_empty());
    }
}
