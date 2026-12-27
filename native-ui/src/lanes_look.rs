// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The strip over the ruler that shows the whole session, and the tracks' scroll bar beside the
//! lanes: how they look and what a press on them does. The rules are those of
//! `src/panels/editor/OverviewStrip.svelte` and `overviewWindow` in `timeline.ts`.

use crate::multitrack::{lane_width, max_down, DemoBus, DemoTrack};
use crate::shell::{r, P};
use crate::skin::{as_drawn, is_light, tint};
use crate::theme::*;
use crate::timeline::{Timeline, MAX_PPS, MIN_PPS};
use egui::{pos2, Color32, Pos2, Rect, Stroke};

const LIGHT: Color32 = Color32::from_rgb(0xb4, 0xb4, 0xbc);

/// What part of the overview or the scroll bar is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// The overview's window: the pointer's distance from its left edge.
    Body(f32),
    Left,
    Right,
    /// The tracks' scroll bar: the pointer's distance from the thumb's top.
    Bar(f32),
}

/// The strip's box in the Editor panel `rect`.
pub fn strip(rect: Rect) -> Rect {
    r(
        rect.min.x,
        rect.min.y + 51.0,
        rect.max.x - 28.0,
        rect.min.y + 73.0,
    )
}

/// How much time the strip shows: the session with room to spare, all of the view, and never less
/// than a minute.
pub fn total(rect: Rect, tl: Timeline, end: f32) -> f32 {
    (end * 1.1)
        .max(tl.start + lane_width(rect) / tl.pps)
        .max(60.0)
}

/// The overview window's left edge and width, in pixels from the strip's left.
pub fn window(rect: Rect, tl: Timeline, end: f32) -> (f32, f32) {
    let k = strip(rect).width() / total(rect, tl, end);
    let shown = lane_width(rect) / tl.pps;
    (tl.start * k, (shown * k).max(6.0))
}

/// The scroll bar's box and its thumb.
pub fn bar(rect: Rect, length: f32, tl: Timeline) -> (Rect, Rect) {
    let track = r(
        rect.max.x - 13.0,
        rect.min.y + 96.0 + tl.head,
        rect.max.x - 1.0,
        rect.max.y - crate::transport_bar::high(rect.width()),
    );
    let max = max_down(rect, length, tl.head);
    let h = track.height();
    let share = h / (h + max);
    let top = track.min.y + tl.down.clamp(0.0, max) / (h + max) * h;
    (
        track,
        r(track.min.x, top, track.max.x, top + (h * share).max(24.0)),
    )
}

pub(crate) fn draw(
    p: &P,
    rect: Rect,
    list: &[DemoTrack],
    buses: &[DemoBus],
    tl: Timeline,
    playhead: f32,
    end: f32,
) {
    let s = strip(rect);
    p.rect(r(s.min.x, s.min.y, rect.max.x, s.max.y), SURFACE_0);
    let k = s.width() / total(rect, tl, end);
    let row = if list.is_empty() {
        0.0
    } else {
        ((s.height() - 4.0) / list.len() as f32).clamp(1.0, 4.0)
    };
    as_drawn(p.p, || {
        for (i, t) in list.iter().enumerate() {
            let y = s.min.y + 2.0 + i as f32 * row;
            for c in &t.clips {
                let x = s.min.x + c.start * k;
                p.rect(
                    r(x, y, x + (c.length * k).max(1.0), y + (row - 1.0).max(1.0)),
                    t.colour,
                );
            }
        }
    });
    let (x, w) = window(rect, tl, end);
    let b = r(
        s.min.x + x,
        s.min.y + 1.0,
        (s.min.x + x + w).min(s.max.x),
        s.max.y - 1.0,
    );
    as_drawn(p.p, || {
        p.outline_round(b.expand(1.0), Color32::from_black_alpha(153), 5.0);
        p.p.rect_filled(b, 4.0, Color32::from_white_alpha(20));
        p.outline_round(b, LIGHT, 4.0);
        for gx in [b.min.x + 3.0, b.max.x - 6.0] {
            p.vline(gx, b.min.y + 4.0, b.max.y - 4.0, LIGHT);
            p.vline(gx + 2.0, b.min.y + 4.0, b.max.y - 4.0, LIGHT);
        }
    });
    let head = (s.min.x + playhead * k).round();
    if head < s.max.x {
        p.vline(head, s.min.y, s.max.y, PLAYHEAD);
    }
    // The button at the end that shows the whole session.
    let c = pos2(rect.max.x - 15.0, s.center().y);
    let pen = Stroke::new(1.2, TEXT_DIM);
    p.p.circle_stroke(c, 4.5, pen);
    p.p.line_segment(
        [pos2(c.x + 3.5, c.y + 3.5), pos2(c.x + 7.0, c.y + 7.0)],
        pen,
    );
    p.p.line_segment([pos2(c.x - 2.0, c.y), pos2(c.x + 2.0, c.y)], pen);
    // The scroll bar: the tracks' colours, and the thumb over the part in view.
    let length = crate::rows::length(list, buses);
    let (track, thumb) = bar(rect, length, tl);
    p.rect(
        r(
            track.min.x - 1.0,
            track.min.y,
            track.max.x + 1.0,
            track.max.y,
        ),
        SURFACE_0,
    );
    let all = track.height() + max_down(rect, length, tl.head);
    let scale = track.height() / all;
    let share = if is_light() { 0.7 } else { 0.55 };
    as_drawn(p.p, || {
        for place in crate::rows::places(list, buses) {
            let y = track.min.y + place.top * scale;
            let colour = match place.what {
                crate::rows::What::Track(i) => tint(SURFACE_0, list[i].colour, share),
                crate::rows::What::Bus(b) => tint(SURFACE_0, buses[b].colour, share),
                crate::rows::What::Auto(i, _) => list[i].colour.gamma_multiply(0.4),
            };
            p.rect(
                r(
                    track.min.x + 2.0,
                    y,
                    track.max.x - 2.0,
                    y + (place.high * scale - 1.0).max(1.0),
                ),
                colour,
            );
        }
    });
    // With nothing to show there is nothing to scroll.
    if list.is_empty() && buses.is_empty() {
        return;
    }
    as_drawn(p.p, || {
        p.p.rect_filled(thumb, 4.0, Color32::from_white_alpha(20));
        p.outline_round(thumb, LIGHT, 4.0);
        for i in 0..3 {
            let d = 3.0 + i as f32 * 2.0;
            for y in [thumb.min.y + d, thumb.max.y - d - 1.0] {
                p.hline(y, thumb.min.x + 3.0, thumb.max.x - 3.0, LIGHT);
            }
        }
    });
}

/// What a press at `at` picks up, and the view it already asks for (a press beside the window
/// brings the window there).
pub fn pressed(
    rect: Rect,
    length: f32,
    tl: Timeline,
    end: f32,
    at: Pos2,
) -> Option<(Hold, Timeline)> {
    let s = strip(rect);
    if s.contains(at) {
        let (x, w) = window(rect, tl, end);
        let px = at.x - s.min.x;
        if (px - x).abs() <= 5.0 {
            return Some((Hold::Left, tl));
        }
        if (px - x - w).abs() <= 5.0 {
            return Some((Hold::Right, tl));
        }
        if px > x && px < x + w {
            return Some((Hold::Body(px - x), tl));
        }
        let start = (px - w / 2.0).max(0.0) * total(rect, tl, end) / s.width();
        return Some((Hold::Body(w / 2.0), Timeline { start, ..tl }));
    }
    let (track, thumb) = bar(rect, length, tl);
    if track.expand(1.0).contains(at) {
        let hold = if thumb.contains(at) {
            at.y - thumb.min.y
        } else {
            thumb.height() / 2.0
        };
        let hold = Hold::Bar(hold);
        return Some((
            hold,
            dragged(rect, length, tl, total(rect, tl, end), hold, at),
        ));
    }
    None
}

/// The view after the held part was dragged to `at`. `all` is how much time the strip showed when
/// it was picked up: the strip's own scale must not move under the pointer.
pub fn dragged(rect: Rect, length: f32, tl: Timeline, all: f32, hold: Hold, at: Pos2) -> Timeline {
    let s = strip(rect);
    let per_px = all / s.width();
    let lanes = lane_width(rect);
    let there = ((at.x - s.min.x) * per_px).max(0.0);
    let last = tl.start + lanes / tl.pps;
    match hold {
        Hold::Body(from) => Timeline {
            start: ((at.x - s.min.x - from) * per_px).max(0.0),
            ..tl
        },
        // The other edge stays put, which zooms the lanes.
        Hold::Left => {
            let a = there.min(last - lanes / MAX_PPS);
            let pps = (lanes / (last - a)).clamp(MIN_PPS, MAX_PPS);
            Timeline {
                start: (last - lanes / pps).max(0.0),
                pps,
                ..tl
            }
        }
        Hold::Right => {
            let b = there.max(tl.start + lanes / MAX_PPS);
            Timeline {
                pps: (lanes / (b - tl.start)).clamp(MIN_PPS, MAX_PPS),
                ..tl
            }
        }
        Hold::Bar(from) => {
            let (track, _) = bar(rect, length, tl);
            let max = max_down(rect, length, tl.head);
            let down = (at.y - from - track.min.y) / track.height() * (track.height() + max);
            Timeline {
                down: down.clamp(0.0, max),
                ..tl
            }
        }
    }
}
