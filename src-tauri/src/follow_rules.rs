// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Follow Playhead and the waveform content picture: the Rust copy of the rules in
//! `src/panels/editor/follow.ts`, tested against `shared-fixtures/follow.json`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowEffect {
    Release,
    Hold,
    None,
}

/// The view as it was, and what the person changed. Fields that were not changed are `None`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ViewChange {
    pub spp: Option<f64>,
    pub scroll: Option<f64>,
    pub playhead: Option<f64>,
}

/// What a view change made by the person does to the following. Moving the playhead brings the
/// following back, a zoom changes nothing, a scroll holds it.
pub fn follow_effect(now_spp: f64, now_scroll: f64, change: ViewChange) -> FollowEffect {
    if change.playhead.is_some() {
        return FollowEffect::Release;
    }
    if change.spp.is_some_and(|s| s != now_spp) {
        return FollowEffect::None;
    }
    if change.scroll.is_some_and(|s| s != now_scroll) {
        return FollowEffect::Hold;
    }
    FollowEffect::None
}

/// The farthest the view may scroll. While recording, the end it may reach is the end of the live
/// audio; following a recording pages the view so the end sits `lead` pixels from the left edge.
pub fn max_scroll(
    total: f64,
    width: f64,
    spp: f64,
    live_end: Option<f64>,
    following: bool,
    lead: Option<f64>,
) -> f64 {
    let lead = lead.unwrap_or(20.0);
    let end = total.max(live_end.unwrap_or(0.0));
    let shown = if following && live_end.is_some() {
        lead
    } else {
        width
    };
    (end - shown * spp).max(0.0)
}

/// JavaScript's `Math.round`: halves go up, so -0.5 rounds to 0.
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Smooth following: the view stays put until the playhead reaches the middle, then scrolls so the
/// playhead stays in the middle. A playhead out of view is brought to the middle at once.
pub fn smooth_scroll(position: f64, scroll: f64, spp: f64, width: f64, max: f64) -> f64 {
    if spp.is_nan() || spp <= 0.0 || width.is_nan() || width <= 0.0 {
        return scroll;
    }
    let x = (position - scroll) / spp;
    if (0.0..width / 2.0).contains(&x) {
        return scroll;
    }
    js_round(position - (width / 2.0) * spp).clamp(0.0, max.max(0.0))
}

/// How far, in CSS pixels, the content picture is slid left so the view's scroll lines up with it,
/// rounded to a whole device pixel.
pub fn content_offset(scroll: f64, content_start: f64, spp: f64, dpr: f64) -> f64 {
    if spp.is_nan() || spp <= 0.0 || dpr.is_nan() || dpr <= 0.0 {
        return 0.0;
    }
    js_round(((scroll - content_start) / spp) * dpr) / dpr
}

/// The smallest number of CSS pixels that is a whole number of device pixels (1 at 100%, 4 at 125%,
/// 10 at 110%).
pub fn whole_device_pixels(dpr: f64) -> f64 {
    if dpr.is_nan() || dpr <= 0.0 {
        return 1.0;
    }
    for n in 1..=20 {
        let d = f64::from(n) * dpr;
        if (d - js_round(d)).abs() < 1e-6 {
            return f64::from(n);
        }
    }
    1.0
}

/// The stretch of the file the content picture covers: three views wide (never past what a canvas can
/// hold), with most of the extra room on the side the view is moving toward. It starts on a whole pixel
/// column of the file, in steps of a whole number of device pixels, and is itself a whole number of
/// device pixels wide, so each redraw lands its columns on the screen's pixels the same way and nothing
/// is stretched. `start` is in samples, `width` in CSS pixels.
pub fn content_plan(scroll: f64, spp: f64, width: f64, dir: f64, dpr: f64) -> (f64, f64) {
    let cap = width.max((8192.0 / dpr.max(1.0)).floor());
    let n = whole_device_pixels(dpr);
    let mut bw = js_round(width * 3.0).min(cap).max(1.0);
    if n > 1.0 {
        bw = ((bw / n).floor() * n).max((width / n).ceil() * n);
    }
    let room = (bw - width) * spp;
    let behind = if dir > 0.0 {
        0.25
    } else if dir < 0.0 {
        0.75
    } else {
        0.5
    };
    let raw = scroll - room * behind;
    let unit = spp * n;
    let start = if spp > 0.0 {
        (raw / unit).floor() * unit
    } else {
        raw
    };
    (start, bw)
}
