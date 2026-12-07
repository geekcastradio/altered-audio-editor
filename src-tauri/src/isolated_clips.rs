// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Short clips that sit alone on their track after QuickPass: the Rust copy of
//! `src/panels/quickpass/isolated-clips.ts`, tested against
//! `shared-fixtures/isolated-clips.json`. Values are session samples. Ties in the
//! final order compare track names as plain text, so the fixture uses plain ASCII names.

use crate::clip_math::{clip_end, ClipSpan};

#[derive(Debug, Clone)]
pub struct ClipIn {
    pub id: String,
    pub name: String,
    pub span: ClipSpan,
    /// The file's sample rate, when known.
    pub media_rate: Option<f64>,
    pub locked: bool,
    pub muted: bool,
}

#[derive(Debug, Clone)]
pub struct TrackIn {
    pub id: String,
    pub name: String,
    pub clips: Vec<ClipIn>,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// A clip shorter than this counts as short.
    pub max_len: f64,
    /// A short clip is isolated when the clips next to it are at least this far away.
    pub gap: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Isolated {
    pub id: String,
    pub track_id: String,
    pub track_name: String,
    pub clip_name: String,
    pub start: f64,
    pub end: f64,
    /// Another track has audio under it.
    pub overlaps_others: bool,
}

struct Span<'a> {
    c: &'a ClipIn,
    start: f64,
    end: f64,
}

/// Short clips with room on both sides of their own track, in timeline order.
/// Locked and muted clips are skipped.
pub fn isolated_clips(tracks: &[TrackIn], session_rate: f64, o: Options) -> Vec<Isolated> {
    let spans: Vec<Vec<Span>> = tracks
        .iter()
        .map(|t| {
            let mut v: Vec<Span> = t
                .clips
                .iter()
                .map(|c| Span {
                    c,
                    start: c.span.start,
                    end: clip_end(&c.span, c.media_rate, session_rate),
                })
                .collect();
            v.sort_by(|a, b| a.start.total_cmp(&b.start));
            v
        })
        .collect();
    let mut out = Vec::new();
    for (ti, t) in tracks.iter().enumerate() {
        let mine = &spans[ti];
        for (i, s) in mine.iter().enumerate() {
            if s.c.locked || s.c.muted || s.end - s.start >= o.max_len {
                continue;
            }
            let before = mine[..i]
                .iter()
                .map(|x| x.end)
                .fold(f64::NEG_INFINITY, f64::max);
            let after = mine.get(i + 1).map_or(f64::INFINITY, |x| x.start);
            if s.start - before < o.gap || after - s.end < o.gap {
                continue;
            }
            let overlaps_others = spans.iter().enumerate().any(|(oi, other)| {
                oi != ti && other.iter().any(|x| x.start < s.end && x.end > s.start)
            });
            out.push(Isolated {
                id: s.c.id.clone(),
                track_id: t.id.clone(),
                track_name: t.name.clone(),
                clip_name: s.c.name.clone(),
                start: s.start,
                end: s.end,
                overlaps_others,
            });
        }
    }
    out.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.track_name.cmp(&b.track_name))
    });
    out
}
