// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The rows under the Multitrack ruler that count in beats: the Metronome track, while it is on,
//! and the tempo strip with a flag at each tempo and time signature change. Both are music tools:
//! without View > Music Mode there is no metronome, and the strip only shows for a session that
//! has changes. What a press does is in `tempo_acts.rs`.

use egui::{Pos2, Rect};

use crate::midi_lane::grid_lines;
use crate::model::mix;
use crate::shell::{r, View, P};
use crate::tempo_map::{bpm_text, meter_text, segment_at_seconds, segments, Segment, Tempo};
use crate::theme::*;
use crate::timeline::Timeline;

pub const ID: &str = "tempo";
/// The rows' heights.
pub const METRONOME: f32 = 62.0;
pub const STRIP: f32 = 17.0;

pub const SOUNDS: [(&str, &str); 4] = [
    ("tick", "Tick"),
    ("wood", "Wood"),
    ("beep", "Beep"),
    ("shaker", "Shaker"),
];
pub const BETWEEN: [(&str, &str); 4] = [
    ("none", "Beats only"),
    ("halves", "Halves"),
    ("triplets", "Triplets"),
    ("quarters", "Quarters"),
];

/// The metronome as the settings keep it, and what of these rows is held.
#[derive(Clone, Debug)]
pub struct Beat {
    /// View > Music Mode.
    pub music: bool,
    pub on: bool,
    pub muted: bool,
    /// It clicks only while recording.
    pub recording_only: bool,
    pub level: f32,
    pub sound: String,
    pub accent: bool,
    pub between: String,
    pub held: Option<Held>,
    /// What the open menu is for: a change's id, or a bar to add one at.
    pub menu: Option<(Option<String>, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Held {
    /// The click's level: where it was pressed and the level it had.
    Level(Pos2, f32),
    /// A change's flag: its id, where it was pressed, and the bar it would land on.
    Flag(String, Pos2, Option<f64>),
}

impl Default for Beat {
    fn default() -> Self {
        Self {
            music: false,
            on: false,
            muted: false,
            recording_only: false,
            level: -6.0,
            sound: "tick".into(),
            accent: true,
            between: "none".into(),
            held: None,
            menu: None,
        }
    }
}

impl Beat {
    pub fn shows(&self) -> bool {
        self.music && self.on
    }
}

/// The boxes in the Metronome's header at (`x0`, `y`): mute, settings, the level, the sound, the
/// tempo and the time signature.
pub fn head_boxes(x0: f32, y: f32) -> [Rect; 6] {
    let b = |x: f32, dy: f32, w: f32| r(x0 + x, y + dy, x0 + x + w, y + dy + 17.0);
    let e = crate::multitrack::wider();
    [
        b(159.0 + e, 3.0, 20.0),
        b(185.0 + e, 3.0, 20.0),
        b(14.0, 22.0, 78.0),
        b(97.0, 22.0, 90.0 + e),
        b(59.0, 41.0, 54.0),
        b(119.0, 41.0, 38.0),
    ]
}

pub(crate) fn text_of(what: &str, seg: &Segment) -> String {
    match what {
        "words:bpm" => bpm_text(seg.bpm),
        _ => meter_text(seg.beats_per_bar, Some(seg.beat_unit)),
    }
}

fn field(p: &P, view: &View, b: Rect, what: &str, seg: &Segment) {
    let typing = view.small.typing.as_ref();
    let typed = typing.filter(|t| t.0 == ID && t.1 == what);
    p.rect(b, SURFACE_1);
    p.outline(b, if typed.is_some() { ACCENT } else { BORDER });
    let text = typed.map_or_else(|| text_of(what, seg), |t| t.2.clone());
    if typed.is_some() {
        let font = egui::FontId::monospace(11.0);
        crate::typing::line(p, b, b.min.x + 5.0, b.center().y, &text, font, VALUE);
    } else {
        let font = egui::FontId::monospace(11.0);
        let words = p.p.layout_no_wrap(text, font, VALUE);
        // The tempo ends at the right, the signature is in the middle.
        let x = match what {
            "words:bpm" => b.max.x - 5.0 - words.size().x,
            _ => b.center().x - words.size().x / 2.0,
        };
        p.p.galley(
            egui::pos2(x, b.center().y - words.size().y / 2.0),
            words,
            VALUE,
        );
    }
}

/// Draws both rows, whichever show.
pub(crate) fn draw(p: &P, rect: Rect, view: &View, tl: Timeline) {
    let tempo = view.tempo_now();
    let (x0, x1) = (rect.min.x, rect.max.x - 14.0);
    let lane_x = x1 - crate::multitrack::lane_width(rect);
    let mut y = rect.min.y + 96.0;
    if tl.met > 0.0 {
        metronome(p, view, x0, r(lane_x, y, x1, y + METRONOME), tl, &tempo);
        y += tl.met;
    }
    if tl.strip > 0.0 {
        p.rect(r(x0, y, lane_x, y + STRIP), SURFACE_2);
        p.text(x0 + 14.0, y + STRIP / 2.0, "TEMPO", 10.0, TEXT_FAINT);
        strip(p, view, r(lane_x, y, x1, y + STRIP), tl, &tempo);
        p.hline(y + STRIP - 1.0, x0, x1, BORDER);
    }
}

fn metronome(p: &P, view: &View, x0: f32, lane: Rect, tl: Timeline, tempo: &Tempo) {
    let m = &view.beat;
    let y = lane.min.y;
    let high = METRONOME - crate::rows::GAP;
    p.rect(
        r(x0, y, x0 + 211.0 + crate::multitrack::wider(), y + high),
        SURFACE_2,
    );
    p.rect(r(x0, y, x0 + 4.0, y + high), TEXT.gamma_multiply(0.35));
    crate::icons::draw(p, "ep5", x0 + 21.0, y + 11.0, 13.0, TEXT_DIM);
    p.text(x0 + 32.0, y + 11.0, "Metronome", FONT_SIZE_SMALL, TEXT);
    let [mute, more, level, sound, bpm, meter] = head_boxes(x0, y);
    crate::multitrack::toggle(p, mute.min.x, mute.min.y, 20.0, 17.0, "M", 0, m.muted);
    crate::multitrack::toggle(p, more.min.x, more.min.y, 20.0, 17.0, "", 0, false);
    for k in [-1.0, 0.0, 1.0] {
        let at = more.center() + egui::vec2(k * 3.0, 0.0);
        p.p.circle_filled(at, 1.0, TEXT_DIM);
    }
    let turned = crate::dials::angle(m.level, -40.0, 6.0);
    crate::multitrack::ramp(p, x0, level.center().y - 35.0);
    crate::multitrack::knob(p, level.min.x + 27.0, level.center().y, turned);
    let text = format!("{:.1}", m.level);
    p.mono(level.min.x + 40.0, level.center().y, &text, 11.0, VALUE);
    let named = SOUNDS
        .iter()
        .find(|s| s.0 == m.sound)
        .map_or("Tick", |s| s.1);
    crate::multitrack::picker(p, sound, "", named, false);
    p.text(
        x0 + 14.0,
        bpm.center().y,
        "Tempo",
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
    let seg = segment_at_seconds(tempo, f64::from(view.playhead.max(0.0)));
    field(p, view, bpm, "words:bpm", &seg);
    field(p, view, meter, "words:meter", &seg);
    // The beats it clicks on.
    p.rect(
        r(lane.min.x, y, lane.max.x, y + high),
        mix(SURFACE_1, TEXT, 0.03),
    );
    for (x, bar) in grid_lines(tl, lane.width(), tempo, 5.0) {
        let x = (lane.min.x + x).round();
        let faint = if m.muted { 0.4 } else { 1.0 };
        if bar {
            let ink = ACCENT.gamma_multiply(0.7 * faint);
            p.rect(r(x, y + 8.0, x + 2.0, y + high - 8.0), ink);
        } else {
            let ink = TEXT.gamma_multiply(0.45 * faint);
            p.vline(x + 0.5, y + 26.0, y + high - 8.0, ink);
        }
    }
    p.rect(
        r(x0, y + high, lane.max.x, y + METRONOME),
        crate::multitrack::BELOW,
    );
}

/// The flags of the strip: each change with the box it is drawn in.
pub(crate) fn flags(
    p: Option<&P>,
    lane: Rect,
    tl: Timeline,
    tempo: &Tempo,
) -> Vec<(Segment, Rect)> {
    let one = |s: Segment| {
        let x = tl.x(lane.min.x, s.seconds as f32);
        let text = flag_text(&s);
        let wide = p.map_or(text.len() as f32 * 6.0, |p| p.width(&text, 10.0)) + 12.0;
        let b = r(x, lane.min.y + 1.0, x + wide, lane.max.y - 2.0);
        (s, b)
    };
    segments(tempo).into_iter().skip(1).map(one).collect()
}

fn flag_text(s: &Segment) -> String {
    let meter = meter_text(s.beats_per_bar, Some(s.beat_unit));
    format!("{}  {meter}", bpm_text(s.bpm))
}

fn strip(p: &P, view: &View, lane: Rect, tl: Timeline, tempo: &Tempo) {
    p.rect(lane, SURFACE_1);
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(lane));
    let p = &P { p: &inside };
    let moved = match &view.beat.held {
        Some(Held::Flag(id, _, Some(bar))) => crate::tempo_map::move_change(tempo, id, *bar),
        _ => tempo.clone(),
    };
    for (s, b) in flags(Some(p), lane, tl, &moved) {
        p.rect(b, mix(SURFACE_2, ACCENT, 0.2));
        p.rect(r(b.min.x, b.min.y, b.min.x + 2.0, b.max.y), ACCENT);
        p.text(b.min.x + 6.0, b.center().y, &flag_text(&s), 10.0, TEXT);
    }
}

impl View {
    pub fn tempo_now(&self) -> Tempo {
        let own = self.master.tempo.clone();
        own.unwrap_or_else(crate::midi_lane::usual_tempo)
    }

    /// The heights of the Metronome track and of the tempo strip, 0 for one that does not show.
    pub(crate) fn beat_rows(&self) -> (f32, f32) {
        let changes = self.master.tempo.as_ref().and_then(|t| t.changes.as_ref());
        let strip = changes.is_some_and(|c| !c.is_empty())
            || self.choices.format == crate::choices::TimeFormat::Bars;
        (
            if self.beat.shows() { METRONOME } else { 0.0 },
            if strip { STRIP } else { 0.0 },
        )
    }

    /// Music Mode's own rows in the menus, which the menus leave out while it is off.
    pub(crate) fn music_rows(&self, menus: &mut [crate::menus::Menu]) {
        let bars = self.beat.music || self.choices.format == crate::choices::TimeFormat::Bars;
        for menu in menus.iter_mut() {
            for sub in menu.subs.values_mut() {
                if bars {
                    add_after(sub, "Timecode", "Bars and Beats");
                }
                if self.beat.music {
                    add_after(sub, "Stereo Track", "MIDI Track");
                }
            }
        }
    }
}

/// Puts a row called `label` under the one called `after`, when there is one.
fn add_after(d: &mut crate::menus::Dropdown, after: &str, label: &str) {
    if d.rows.iter().any(|w| w.label == label) {
        return;
    }
    let Some(i) = d.rows.iter().position(|w| w.label == after) else {
        return;
    };
    let mut row = d.rows[i].clone();
    let high = row.h;
    row.y += high;
    row.label = label.into();
    row.shortcut.clear();
    row.check.clear();
    row.disabled = false;
    for below in &mut d.rows[i + 1..] {
        below.y += high;
    }
    d.rows.insert(i + 1, row);
    d.h += high;
}
