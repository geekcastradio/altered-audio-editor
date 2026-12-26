// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A MIDI track's lane in the Multitrack editor: its clips with their notes, over a bar and beat
//! grid. Clips and notes are in beats, so they follow the session's tempo. What a press does is in
//! `midi_acts.rs`.

use egui::{pos2, vec2, Color32, Pos2, Rect, Shape, Stroke};

use crate::midi_edit::{Clip, Note};
use crate::model::mix;
use crate::multitrack::{DemoTrack, Slot};
use crate::shell::{r, P};
use crate::tempo_map::{beats_to_seconds, Tempo};
use crate::theme::*;
use crate::timeline::Timeline;

/// What makes a track a MIDI track.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Midi {
    pub clips: Vec<Clip>,
    /// The plug-in that plays the notes: one or none.
    pub instrument: Vec<Slot>,
}

/// What of the lanes is held.
#[derive(Clone, Debug, PartialEq)]
pub enum Grab {
    /// These clips, moved by this many beats.
    Move { ids: Vec<String>, by: f64 },
    /// A clip's end: its length now, and whether the notes stretch with it.
    Size { id: String, length: f64, free: bool },
    /// A clip's level handle: its level now, in dB.
    Level { id: String, db: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub track: usize,
    pub from: Pos2,
    pub grab: Grab,
    /// The clip as it was.
    pub was: Clip,
    /// The other MIDI track the clips would land on.
    pub over: Option<usize>,
}

/// What the lanes show besides the session.
#[derive(Clone, Debug, Default)]
pub struct Lanes {
    /// The chosen clips, by id.
    pub picked: Vec<String>,
    pub held: Option<Held>,
}

pub fn usual_tempo() -> Tempo {
    Tempo {
        bpm: 120.0,
        beats_per_bar: 4.0,
        beat_unit: None,
        changes: None,
    }
}

/// The bar and beat lines across `width` pixels: each one's place and whether a bar starts there.
/// Beats closer than `least` pixels are left out.
pub fn grid_lines(tl: Timeline, width: f32, t: &Tempo, least: f64) -> Vec<(f32, bool)> {
    // Any rate gives the same lines, so the usual one stands for the session's.
    let rate = 48_000.0;
    let v = crate::timeline::Viewport {
        spp: rate / f64::from(tl.pps),
        scroll: f64::from(tl.start) * rate,
    };
    crate::bar_ruler::grid_lines(v, f64::from(width), rate, t, least)
        .into_iter()
        .map(|(x, bar)| (x as f32, bar))
        .collect()
}

/// The pixel column of a beat.
pub fn x_of(tl: Timeline, lane_x: f32, t: &Tempo, beat: f64) -> f32 {
    lane_x + ((beats_to_seconds(t, beat) - f64::from(tl.start)) * f64::from(tl.pps)) as f32
}

/// Where a clip's notes go in it, each from 0 to 1: left, top, wide and high.
fn note_boxes(c: &Clip) -> Vec<[f32; 4]> {
    let (lo, hi) = crate::midi_edit::pitch_range(&c.notes);
    let span = (hi - lo + 1.0).max(12.0);
    let low = lo - ((span - (hi - lo + 1.0)) / 2.0).floor();
    let one = |n: &Note| {
        let long = n.length.min(c.length - n.start) / c.length;
        [
            (n.start / c.length) as f32,
            (1.0 - (n.pitch - low + 1.0) / span) as f32,
            long.max(0.004) as f32,
            (1.0 / span) as f32,
        ]
    };
    let heard = c.notes.iter().filter(|n| n.start < c.length);
    heard.map(one).collect()
}

/// What the header calls a track's instrument.
/// Whether there is an instrument to pick is looked up every other second.
fn none_picked() -> &'static str {
    #[cfg(all(feature = "media", not(test)))]
    {
        use std::time::{Duration, Instant};
        thread_local! {
            static ANY: std::cell::Cell<Option<(Instant, bool)>> = const { std::cell::Cell::new(None) };
        }
        let known = ANY.get().filter(|k| k.0.elapsed() < Duration::from_secs(2));
        let any = known.map_or_else(
            || {
                let reg = crate::plugins::snapshot();
                reg.plugins.iter().any(|p| p.info.instrument)
            },
            |k| k.1,
        );
        if known.is_none() {
            ANY.set(Some((Instant::now(), any)));
        }
        if !any {
            return "No instruments found";
        }
    }
    "No instrument"
}

pub fn instrument_name(m: &Midi) -> String {
    let Some(_slot) = m.instrument.first() else {
        return none_picked().into();
    };
    #[cfg(all(feature = "media", not(test)))]
    if let Some(f) = crate::plugins::find(&_slot.effect) {
        return match f.info.vendor.trim() {
            "" => f.info.name,
            v => format!("{} ({v})", f.info.name),
        };
    }
    "Missing instrument".into()
}

/// The level handle in a clip's lower left corner.
pub fn level_handle(clip: Rect) -> Rect {
    Rect::from_min_size(pos2(clip.min.x + 4.0, clip.max.y - 15.0), vec2(14.0, 12.0))
}

pub fn colour_of(c: &Clip, t: &DemoTrack) -> Color32 {
    let own = c.color.as_deref().and_then(crate::model::parse_hex);
    own.unwrap_or(t.colour)
}

/// Draws the lane of `track`, number `i`, in `lane`.
pub(crate) fn draw(
    p: &P,
    lane: Rect,
    track: &DemoTrack,
    i: usize,
    look: &Lanes,
    tempo: &Tempo,
    tl: Timeline,
) {
    let Some(midi) = &track.midi else { return };
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(lane));
    let p = &P { p: &inside };
    for (x, bar) in grid_lines(tl, lane.width(), tempo, 6.0) {
        let ink = TEXT.gamma_multiply(if bar { 0.13 } else { 0.05 });
        p.vline((lane.min.x + x).round() + 0.5, lane.min.y, lane.max.y, ink);
    }
    let held = look.held.as_ref().filter(|h| h.track == i);
    for c in &midi.clips {
        let (mut start, mut length) = (c.start, c.length);
        let mut db = c.gain_db.unwrap_or(0.0);
        match held.map(|h| &h.grab) {
            Some(Grab::Move { ids, by }) if ids.contains(&c.id) => start = (start + by).max(0.0),
            Some(Grab::Size { id, length: l, .. }) if *id == c.id => length = *l,
            Some(Grab::Level { id, db: now }) if *id == c.id => db = *now,
            _ => {}
        }
        let a = x_of(tl, lane.min.x, tempo, start);
        let b = x_of(tl, lane.min.x, tempo, start + length).max(a + 2.0);
        if b < lane.min.x || a > lane.max.x {
            continue;
        }
        let body = r(a, lane.min.y + 1.0, b, lane.max.y - 1.0);
        let muted = c.muted == Some(true);
        let fade = |c: Color32| if muted { c.gamma_multiply(0.45) } else { c };
        let colour = colour_of(c, track);
        let picked = look.picked.contains(&c.id);
        p.p.rect_filled(body, 2.0, fade(mix(SURFACE_1, colour, 0.28)));
        let title = r(a, body.min.y, b, (body.min.y + 14.0).min(body.max.y));
        p.p.rect_filled(title, 2.0, fade(mix(SURFACE_1, colour, 0.55)));
        let name = p.p.with_clip_rect(p.p.clip_rect().intersect(title));
        let shown = if muted {
            format!("{} (muted)", c.name)
        } else {
            c.name.clone()
        };
        P { p: &name }.text(
            a.max(lane.min.x) + 4.0,
            title.center().y,
            &shown,
            10.0,
            fade(TEXT),
        );
        if lane.height() > 30.0 {
            let room = r(a + 2.0, body.min.y + 16.0, b - 2.0, body.max.y - 3.0);
            let line = Stroke::new(0.6, fade(mix(colour, Color32::WHITE, 0.65)));
            for [x, y, w, h] in note_boxes(c) {
                let at = room.min + vec2(x * room.width(), y * room.height());
                let size = vec2((w * room.width()).max(1.0), (h * room.height()).max(1.0));
                let n = Rect::from_min_size(at, size);
                p.p.rect_filled(n, 0.0, fade(colour));
                if n.height() > 2.5 && n.width() > 2.5 {
                    p.p.rect_stroke(n, 0.0, line, egui::StrokeKind::Inside);
                }
            }
            if b - a > 40.0 {
                let k = level_handle(body);
                p.p.rect_filled(k, 3.0, Color32::from_black_alpha(128));
                for s in [-1.0, 1.0] {
                    let tip = k.center() + vec2(0.0, 4.0 * s);
                    let side = |dx: f32| tip + vec2(dx, -2.5 * s);
                    let v = vec![side(-2.5), tip, side(2.5)];
                    p.p.add(Shape::line(v, Stroke::new(1.2, Color32::WHITE)));
                }
                if db != 0.0 {
                    let said = format!("{db:+.1} dB");
                    let wide = p.width(&said, 10.0) + 8.0;
                    let t = Rect::from_min_size(pos2(k.max.x + 3.0, k.min.y), vec2(wide, 12.0));
                    p.p.rect_filled(t, 3.0, Color32::from_black_alpha(140));
                    p.text(t.min.x + 4.0, t.center().y, &said, 10.0, Color32::WHITE);
                }
            }
        }
        let edge = if picked {
            TEXT
        } else {
            fade(mix(Color32::BLACK, colour, 0.8))
        };
        let wide = if picked { 2.0 } else { 1.0 };
        p.p.rect_stroke(body, 2.0, Stroke::new(wide, edge), egui::StrokeKind::Inside);
    }
    if midi.clips.is_empty() && lane.height() > 30.0 {
        let hint = if midi.instrument.is_empty() {
            "Pick an instrument in the track header, then double-click here to make a MIDI clip."
        } else {
            "Double-click to make a MIDI clip."
        };
        p.text(
            lane.min.x + 12.0,
            lane.center().y,
            hint,
            FONT_SIZE_SMALL,
            TEXT_FAINT,
        );
    }
    if look.held.as_ref().is_some_and(|h| h.over == Some(i)) {
        let line = Stroke::new(2.0, ACCENT);
        p.p.rect_stroke(lane, 0.0, line, egui::StrokeKind::Inside);
    }
}
