// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Edit Notes: a MIDI clip's notes on a piano roll. A press on empty space adds a note, a note's
//! middle moves it and its ends stretch it, a right press erases it, Shift picks several. The wheel
//! goes up and down the keys, with Shift along time, with Ctrl it zooms time and with Alt it makes
//! the keys taller. The bar under the roll is the part in view. Done keeps the changes as one step.

use std::collections::BTreeSet;

use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke};

use crate::form::{Face, Form};
use crate::midi_edit::{self as rules, Clip, Note, GRIDS, MIN_NOTE};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::model::mix;
use crate::shell::{r, View, P};
use crate::tempo_map::{bar_at, bar_beats, segment_at_beat, Tempo};
use crate::theme::*;

const KEYS: f32 = 46.0;
const RULER: f32 = 18.0;
const VELOCITY: f32 = 60.0;
const BAR: f32 = 14.0;
/// The two lines of settings above the roll.
const TOOLS: f32 = 62.0;
const ZOOM: (f64, f64) = (4.0, 600.0);
const ROW: (f32, f32) = (6.0, 36.0);
const STRENGTHS: [(&str, f64); 4] = [("100%", 1.0), ("75%", 0.75), ("50%", 0.5), ("25%", 0.25)];
const SWINGS: [(&str, f64); 4] = [
    ("None", 0.0),
    ("Light", 0.1),
    ("Medium", 0.25),
    ("Heavy", 0.5),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Move,
    Start,
    End,
}

/// What of the roll is held.
#[derive(Clone, Debug)]
enum Held {
    /// Picked notes: the ones there were, the one pressed, where, and the pitch last heard.
    Notes(Vec<Note>, usize, Pos2, Part, f64),
    /// A box that picks what it touches, and what was picked before it.
    Box(Pos2, Pos2, BTreeSet<usize>),
    Velocity,
    /// The bar under the roll: which part, where, and the beats in view then.
    Bar(Part, f32, f64, f64),
}

pub struct Roll {
    track: usize,
    was: Clip,
    pub clip: Clip,
    tempo: Tempo,
    colour: Color32,
    instrument: String,
    picked: BTreeSet<usize>,
    grid: f64,
    snap: bool,
    /// Where Paste puts notes, in beats.
    cursor: Option<f64>,
    /// Pixels a beat, and a key's height.
    zoom: f64,
    row: f32,
    /// What is scrolled away: beats at the left, pixels at the top.
    left: f64,
    top: f32,
    /// The length of the next note drawn.
    draw: f64,
    strength: f64,
    swing: f64,
    held: Option<Held>,
    /// The roll's own height, and its width when it was last fitted.
    high: f32,
    can_paste: bool,
}

struct Places {
    /// The notes, right of the keys and between the ruler and the velocities.
    grid: Rect,
    velocity: Rect,
    bar: Rect,
}

fn places(inside: Rect) -> Places {
    let all = r(
        inside.min.x,
        inside.min.y + TOOLS,
        inside.max.x,
        inside.max.y - BAR - 6.0,
    );
    Places {
        grid: r(
            all.min.x + KEYS,
            all.min.y + RULER,
            all.max.x,
            all.max.y - VELOCITY,
        ),
        velocity: r(all.min.x + KEYS, all.max.y - VELOCITY, all.max.x, all.max.y),
        bar: r(inside.min.x, inside.max.y - BAR, inside.max.x, inside.max.y),
    }
}

impl Roll {
    fn step(&self) -> f64 {
        if self.snap {
            rules::grid_beats(self.grid, &self.tempo, self.was.start)
        } else {
            0.0
        }
    }

    fn bar_len(&self) -> f64 {
        let s = segment_at_beat(&self.tempo, self.was.start);
        bar_beats(s.beats_per_bar, Some(s.beat_unit))
    }

    /// The beats there are to scroll over: two bars past the clip's end or its last note.
    fn total(&self, width: f32) -> f64 {
        let ends = self.clip.notes.iter().map(|n| n.start + n.length);
        let end = ends.fold(self.clip.length.max(self.cursor.unwrap_or(0.0)), f64::max);
        (end + 2.0 * self.bar_len()).max(f64::from(width) / self.zoom)
    }

    fn keep(&mut self, grid: Rect) {
        let seen = f64::from(grid.width()) / self.zoom;
        self.left = self
            .left
            .clamp(0.0, (self.total(grid.width()) - seen).max(0.0));
        self.top = self
            .top
            .clamp(0.0, (128.0 * self.row - grid.height()).max(0.0));
    }

    /// The whole clip in view.
    fn fit(&mut self, grid: Rect) {
        self.zoom =
            (f64::from(grid.width() - 16.0) / self.clip.length.max(0.25)).clamp(ZOOM.0, ZOOM.1);
        self.left = 0.0;
    }

    fn zoom_time(&mut self, grid: Rect, next: f64, at: f32) {
        let px = f64::from((at - grid.min.x).clamp(0.0, grid.width()));
        let beat = self.left + px / self.zoom;
        self.zoom = next.clamp(ZOOM.0, ZOOM.1);
        self.left = beat - px / self.zoom;
        self.keep(grid);
    }

    fn zoom_keys(&mut self, grid: Rect, next: f32, at: f32) {
        let py = (at - grid.min.y).clamp(0.0, grid.height());
        let key = (self.top + py) / self.row;
        self.row = next.clamp(ROW.0, ROW.1).round();
        self.top = key * self.row - py;
        self.keep(grid);
    }

    fn x(&self, grid: Rect, beat: f64) -> f32 {
        grid.min.x + ((beat - self.left) * self.zoom) as f32
    }

    fn y(&self, grid: Rect, pitch: f64) -> f32 {
        grid.min.y + (127.0 - pitch) as f32 * self.row - self.top
    }

    fn spot(&self, grid: Rect, at: Pos2) -> (f64, f64) {
        let beat = (self.left + f64::from(at.x - grid.min.x) / self.zoom).max(0.0);
        let down = ((at.y - grid.min.y + self.top) / self.row).floor();
        (beat, f64::from(127.0 - down).clamp(0.0, 127.0))
    }

    fn note_at(&self, (beat, pitch): (f64, f64)) -> Option<usize> {
        let on = |n: &Note| n.pitch == pitch && beat >= n.start && beat < n.start + n.length;
        self.clip.notes.iter().rposition(on)
    }

    /// Notes are kept in order; the same ones stay picked.
    fn put(&mut self, next: &[Note], keep: &[Note]) {
        let notes = rules::sort_notes(next);
        self.picked = keep
            .iter()
            .filter_map(|k| notes.iter().position(|n| n == k))
            .collect();
        self.clip.notes = notes;
    }

    fn picked_notes(&self) -> Vec<Note> {
        let on = self.picked.iter().filter_map(|i| self.clip.notes.get(*i));
        on.cloned().collect()
    }

    fn velocity_now(&self) -> Option<f64> {
        let on = self.picked_notes();
        let sum: f64 = on.iter().map(|n| n.velocity).sum();
        (!on.is_empty()).then(|| (sum / on.len() as f64).round())
    }

    fn velocity_note(&self, beat: f64) -> Option<usize> {
        let wide = 4.0 / self.zoom;
        let on = |n: &Note| beat >= n.start && beat < n.start + n.length.max(wide);
        self.clip.notes.iter().position(on)
    }

    fn drag_velocity(&mut self, p: &Places, at: Pos2) -> Option<usize> {
        let i = self.velocity_note(self.spot(p.grid, at).0)?;
        let v = (1.0 - (at.y - p.velocity.min.y) / p.velocity.height()) * 127.0;
        let which = if self.picked.contains(&i) {
            self.picked.clone()
        } else {
            BTreeSet::from([i])
        };
        self.clip.notes = rules::set_velocity(&self.clip.notes, &which, f64::from(v).round());
        Some(i)
    }

    /// How long a note is heard when it is touched.
    fn heard_for(&self, n: &Note) -> f64 {
        let bpm = segment_at_beat(&self.tempo, self.was.start + n.start).bpm;
        (n.length * 60.0 / bpm).clamp(0.15, 1.0)
    }

    pub(crate) fn list(which: &str) -> Vec<(String, String)> {
        let rows = |all: &[(&str, f64)], act: &str| {
            let row = |a: &(&str, f64)| (a.0.to_string(), format!("{act}:{}", a.1));
            all.iter().filter(|g| g.1 >= 0.0).map(row).collect()
        };
        match which {
            "grid" => rows(&GRIDS, "grid"),
            "strength" => rows(&STRENGTHS, "strength"),
            _ => rows(&SWINGS, "swing"),
        }
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        let number = crate::dial_input::parse_number(text);
        match (what, number) {
            ("name", _) if !text.trim().is_empty() => self.clip.name = text.trim().to_string(),
            ("length", Some(v)) if v > 0.0 => self.clip.length = v.max(0.25),
            ("velocity", Some(v)) => {
                self.clip.notes = rules::set_velocity(&self.clip.notes, &self.picked, v);
            }
            _ => {}
        }
    }

    pub(crate) fn body(&self, f: &mut Form) {
        let top = f.body.min;
        let line = |x: f32, k: f32, w: f32| {
            let y = top.y + k * 29.0;
            r(top.x + x, y, top.x + x + w, y + 22.0)
        };
        let word = |f: &mut Form, x: f32, k: f32, w: f32, text: &str| {
            f.text(line(x, k, w), text, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        };
        let some = !self.picked.is_empty();
        word(f, 0.0, 0.0, 36.0, "Name");
        f.field(line(38.0, 0.0, 150.0), &self.clip.name, "words:name");
        word(f, 200.0, 0.0, 42.0, "Length");
        f.field(
            line(244.0, 0.0, 52.0),
            &short(self.clip.length),
            "number:length",
        );
        word(f, 301.0, 0.0, 36.0, "beats");
        f.tick(line(346.0, 0.0, 56.0), self.snap, "Snap", "snap");
        word(f, 414.0, 0.0, 28.0, "Grid");
        let grid = GRIDS.iter().find(|g| g.1 == self.grid).map_or("", |g| g.0);
        f.pick(line(444.0, 0.0, 104.0), grid, self.snap, "list:grid");
        word(f, 562.0, 0.0, 50.0, "Velocity");
        let v = self.velocity_now().map(short).unwrap_or_default();
        f.field(line(614.0, 0.0, 44.0), &v, "number:velocity");
        for (k, (label, act)) in [
            ("\u{2212}", "out"),
            ("+", "in"),
            ("Fit", "fit"),
            ("Shorter", "low"),
            ("Taller", "tall"),
        ]
        .iter()
        .enumerate()
        {
            let (x, w) = [
                (0.0, 26.0),
                (30.0, 26.0),
                (60.0, 36.0),
                (100.0, 58.0),
                (162.0, 52.0),
            ][k];
            f.small_button(line(x, 1.0, w), label, true, act);
        }
        f.small_button(line(230.0, 1.0, 48.0), "Copy", some, "copy");
        f.small_button(line(282.0, 1.0, 48.0), "Paste", self.can_paste, "paste");
        f.small_button(line(334.0, 1.0, 54.0), "Delete", some, "delete");
        word(f, 404.0, 1.0, 50.0, "Strength");
        let of =
            |all: &[(&'static str, f64)], v: f64| all.iter().find(|s| s.1 == v).map_or("", |s| s.0);
        f.pick(
            line(456.0, 1.0, 66.0),
            of(&STRENGTHS, self.strength),
            true,
            "list:strength",
        );
        word(f, 532.0, 1.0, 36.0, "Swing");
        f.pick(
            line(570.0, 1.0, 80.0),
            of(&SWINGS, self.swing),
            true,
            "list:swing",
        );
        let can = self.step() > 0.0 && !self.clip.notes.is_empty();
        f.small_button(line(658.0, 1.0, 70.0), "Quantize", can, "quantize");
        let n = self.clip.notes.len();
        let said = format!(
            "{} \u{b7} {n} {}",
            self.instrument,
            if n == 1 { "note" } else { "notes" }
        );
        f.text_right(
            r(top.x + 740.0, top.y + 29.0, f.body.max.x, top.y + 51.0),
            &said,
            FONT_SIZE_SMALL,
            TEXT_DIM,
            Face::Plain,
        );
        f.y += self.high;
    }

    pub(crate) fn feet() -> Vec<Foot> {
        vec![foot("Cancel", "close"), foot("Done", "done").main()]
    }

    pub(crate) fn draw(&self, p: &P, inside: Rect) {
        let at = places(inside);
        let g = at.grid;
        let all = r(
            inside.min.x,
            g.min.y - RULER,
            inside.max.x,
            at.velocity.max.y,
        );
        p.rect(all, SURFACE_1);
        let within = |b: Rect| p.p.with_clip_rect(p.p.clip_rect().intersect(b));
        // The keys.
        let keys = r(inside.min.x, g.min.y, g.min.x, g.max.y);
        {
            let inner = within(keys);
            let p = &P { p: &inner };
            for pitch in 0..128i64 {
                let y = self.y(g, pitch as f64);
                if y > keys.max.y || y + self.row < keys.min.y {
                    continue;
                }
                let b = r(keys.min.x, y, keys.max.x, y + self.row);
                let black = rules::is_black_key(pitch);
                p.rect(
                    b,
                    if black {
                        Color32::from_gray(42)
                    } else {
                        Color32::from_gray(232)
                    },
                );
                p.hline(b.max.y - 1.0, b.min.x, b.max.x, BORDER);
                if pitch % 12 == 0 && self.row >= 9.0 {
                    let name = rules::note_name(pitch);
                    p.text(
                        b.min.x + 4.0,
                        b.center().y,
                        &name,
                        9.0,
                        Color32::from_gray(51),
                    );
                }
            }
        }
        // The ruler: bars, counted as in the session.
        let ruler = r(g.min.x, g.min.y - RULER, g.max.x, g.min.y);
        p.rect(
            r(inside.min.x, ruler.min.y, ruler.max.x, ruler.max.y),
            SURFACE_2,
        );
        let bar = self.bar_len();
        let first = bar_at(&self.tempo, self.was.start).bar;
        let every = (34.0 / (bar * self.zoom)).max(1.0).log2().ceil().exp2() as i64;
        let seen = self.left + f64::from(g.width()) / self.zoom;
        let from = (self.left / bar).floor() as i64;
        {
            let inner = within(ruler);
            let p = &P { p: &inner };
            for k in from..=(seen / bar).ceil() as i64 {
                let x = self.x(g, k as f64 * bar).round() + 0.5;
                let named = k % every.max(1) == 0;
                let y = ruler.min.y + if named { 0.0 } else { 10.0 };
                p.vline(x, y, ruler.max.y, TEXT.gamma_multiply(0.18));
                if named {
                    let label = format!("{}", first as i64 + k + 1);
                    p.mono(x + 3.0, ruler.center().y, &label, 10.0, TEXT_DIM);
                }
            }
        }
        p.hline(ruler.max.y - 1.0, inside.min.x, ruler.max.x, BORDER_STRONG);
        self.draw_notes(p, g);
        // The velocities.
        p.rect(
            r(inside.min.x, at.velocity.min.y, all.max.x, all.max.y),
            SURFACE_2,
        );
        p.hline(at.velocity.min.y, inside.min.x, all.max.x, BORDER_STRONG);
        {
            let inner = within(at.velocity);
            let p = &P { p: &inner };
            for (i, n) in self.clip.notes.iter().enumerate() {
                let x = self.x(g, n.start);
                let y = at.velocity.max.y - (n.velocity / 127.0) as f32 * (VELOCITY - 1.0);
                let ink = if self.picked.contains(&i) {
                    TEXT
                } else {
                    self.colour
                };
                p.rect(r(x, y, x + 4.0, at.velocity.max.y), ink);
            }
        }
        p.outline(all, BORDER);
        // The bar: the part in view.
        p.p.rect_filled(at.bar, 3.0, SURFACE_1);
        p.outline_round(at.bar, BORDER, 3.0);
        let t = self.thumb(&at);
        p.p.rect_filled(t, 3.0, mix(SURFACE_3, ACCENT, 0.3));
        p.outline_round(t, BORDER_STRONG, 3.0);
        for x in [t.min.x, t.max.x - 6.0] {
            p.rect(r(x, t.min.y, x + 6.0, t.max.y), TEXT.gamma_multiply(0.25));
        }
    }

    fn thumb(&self, at: &Places) -> Rect {
        let total = self.total(at.grid.width());
        let wide = f64::from(at.bar.width());
        let a = at.bar.min.x + (self.left / total * wide) as f32;
        let seen = f64::from(at.grid.width()) / self.zoom;
        let b = a + ((seen / total * wide) as f32).max(14.0);
        r(
            a,
            at.bar.min.y + 1.0,
            b.min(at.bar.max.x),
            at.bar.max.y - 1.0,
        )
    }

    fn draw_notes(&self, p: &P, g: Rect) {
        let inner = p.p.with_clip_rect(p.p.clip_rect().intersect(g));
        let p = &P { p: &inner };
        for pitch in 0..128i64 {
            let y = self.y(g, pitch as f64);
            if y > g.max.y || y + self.row < g.min.y {
                continue;
            }
            if rules::is_black_key(pitch) {
                p.rect(
                    r(g.min.x, y, g.max.x, y + self.row),
                    Color32::from_black_alpha(46),
                );
            }
            p.hline(y, g.min.x, g.max.x, TEXT.gamma_multiply(0.06));
        }
        let bar = self.bar_len();
        let seen = self.left + f64::from(g.width()) / self.zoom;
        let lines = |each: f64, ink: f32| {
            if each * self.zoom < 3.0 {
                return;
            }
            let mut k = (self.left / each).floor();
            while k * each <= seen {
                p.vline(
                    self.x(g, k * each).round() + 0.5,
                    g.min.y,
                    g.max.y,
                    TEXT.gamma_multiply(ink),
                );
                k += 1.0;
            }
        };
        lines(1.0, 0.08);
        lines(bar, 0.22);
        let end = self.x(g, self.clip.length);
        p.rect(
            r(end.max(g.min.x), g.min.y, g.max.x, g.max.y),
            Color32::from_black_alpha(76),
        );
        p.rect(r(end, g.min.y, end + 2.0, g.max.y), ACCENT);
        if let Some(c) = self.cursor {
            p.vline(self.x(g, c), g.min.y, g.max.y, TEXT.gamma_multiply(0.55));
        }
        for (i, n) in self.clip.notes.iter().enumerate() {
            let x = self.x(g, n.start);
            let y = self.y(g, n.pitch) + 1.0;
            let wide = ((n.length * self.zoom) as f32 - 1.0).max(3.0);
            let b = r(x, y, x + wide, y + self.row - 2.0);
            let past = |c: Color32| {
                if n.start >= self.clip.length {
                    c.gamma_multiply(0.35)
                } else {
                    c
                }
            };
            let hard = 0.45 + 0.55 * (n.velocity / 127.0) as f32;
            p.p.rect_filled(b, 2.0, past(mix(SURFACE_1, self.colour, hard)));
            let (w, ink) = if self.picked.contains(&i) {
                (2.0, TEXT)
            } else {
                (1.0, mix(Color32::BLACK, self.colour, 0.7))
            };
            let line = Stroke::new(w, past(ink));
            p.p.rect_stroke(b, 2.0, line, egui::StrokeKind::Inside);
        }
        if let Some(Held::Box(a, b, _)) = &self.held {
            let b = Rect::from_two_pos(*a, *b);
            p.rect(b, ACCENT.gamma_multiply(0.15));
            p.outline(b, TEXT);
        }
    }
}

fn short(v: f64) -> String {
    crate::js_compat::js_number_to_string((v * 1000.0).round() / 1000.0)
}

impl View {
    /// Opens the notes of the clip `id` on track `i`.
    pub fn open_roll(&mut self, i: usize, id: &str) {
        let Some(t) = self.tracks.get(i) else { return };
        let Some(m) = &t.midi else { return };
        let Some(c) = m.clips.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        let name = m.instrument.first().map(|s| {
            crate::plugins::find(&s.effect)
                .map_or("Missing instrument".to_string(), |f| f.info.name)
        });
        let (lo, hi) = rules::pitch_range(&c.notes);
        let mut roll = Roll {
            track: i,
            was: c.clone(),
            tempo: self.tempo(),
            colour: crate::midi_lane::colour_of(&c, t),
            instrument: name.unwrap_or_else(|| "No instrument: notes make no sound".into()),
            clip: c,
            picked: BTreeSet::new(),
            grid: 0.25,
            snap: true,
            cursor: None,
            zoom: 64.0,
            row: self.midi.row.unwrap_or(14.0),
            left: 0.0,
            top: 0.0,
            draw: 0.25,
            strength: 1.0,
            swing: 0.0,
            held: None,
            high: (self.size.1 * 0.86 - 92.0).clamp(260.0, 720.0),
            can_paste: !self.midi.copied.is_empty(),
        };
        // It opens on the notes there are, or around middle C, with the whole clip in view.
        let wide = 1180f32.min(self.size.0 * 0.94) - 30.0;
        let g = places(r(0.0, 0.0, wide, roll.high)).grid;
        roll.top = (127.0 - ((lo + hi) / 2.0) as f32) * roll.row - g.height() / 2.0;
        roll.fit(g);
        roll.keep(g);
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::Roll(Box::new(roll))));
    }

    fn roll(&mut self) -> Option<&mut Roll> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Roll(r)) => Some(r),
            _ => None,
        }
    }

    pub fn roll_open(&self) -> bool {
        matches!(self.modal.as_ref().map(|m| &m.kind), Some(Kind::Roll(_)))
    }

    fn roll_places(&self) -> Option<(Places, Rect)> {
        if !self.roll_open() {
            return None;
        }
        let p = self.modal_placed(self.size.0, self.size.1)?;
        Some((places(p.inside), p.outer))
    }

    fn hear(&mut self, n: &Note) {
        let Some((i, long)) = self.roll().map(|r| (r.track, r.heard_for(n))) else {
            return;
        };
        self.hear_note(i, n.pitch, n.velocity, long);
    }

    /// Done: the changes become the clip's.
    pub(crate) fn roll_done(&mut self) {
        let Some((i, was, clip)) = self
            .roll()
            .map(|r| (r.track, r.was.clone(), r.clip.clone()))
        else {
            return;
        };
        self.close_modal();
        if clip != was {
            let clips = self.tracks.get(i).and_then(|t| t.midi.as_ref());
            let next = rules::replace_clip(clips.map_or(&[], |m| &m.clips), &clip);
            self.set_midi_clips(i, &next, "Edit Notes");
        }
    }

    pub(crate) fn roll_act(&mut self, what: &str, rest: &str) {
        if what == "done" {
            return self.roll_done();
        }
        let Some((p, _)) = self.roll_places() else {
            return;
        };
        let copied = self.midi.copied.clone();
        let value = rest.parse::<f64>().ok();
        let Some(roll) = self.roll() else { return };
        let mid = p.grid.center();
        match (what, value) {
            ("snap", _) => roll.snap = !roll.snap,
            ("grid", Some(v)) => {
                let named = GRIDS.iter().find(|g| (g.1 - v).abs() < 1e-9);
                roll.grid = named.map_or(v, |g| g.1);
            }
            ("strength", Some(v)) => roll.strength = v,
            ("swing", Some(v)) => roll.swing = v,
            ("out", _) => roll.zoom_time(p.grid, roll.zoom / 1.5, mid.x),
            ("in", _) => roll.zoom_time(p.grid, roll.zoom * 1.5, mid.x),
            ("fit", _) => roll.fit(p.grid),
            ("low", _) => roll.zoom_keys(p.grid, roll.row - 2.0, mid.y),
            ("tall", _) => roll.zoom_keys(p.grid, roll.row + 2.0, mid.y),
            ("all", _) => roll.picked = (0..roll.clip.notes.len()).collect(),
            ("delete", _) => {
                let left = rules::remove_notes(&roll.clip.notes, &roll.picked);
                roll.put(&left, &[]);
            }
            ("copy" | "cut", _) if !roll.picked.is_empty() => {
                let notes = rules::copy_notes(&roll.clip.notes, &roll.picked);
                roll.can_paste = true;
                if what == "cut" {
                    let left = rules::remove_notes(&roll.clip.notes, &roll.picked);
                    roll.put(&left, &[]);
                }
                self.midi.copied = notes;
                return;
            }
            ("paste", _) if !copied.is_empty() => {
                let span = rules::span_of(&copied);
                let first = roll.picked_notes().iter().map(|n| n.start).reduce(f64::min);
                let at = roll.cursor.unwrap_or(first.unwrap_or(0.0) + span);
                let (notes, new) = rules::paste_notes(&roll.clip.notes, &copied, at);
                // Pasted past the end: the clip grows to the next bar line, so they play.
                let (end, bar) = (at + span, roll.bar_len());
                if end > roll.clip.length {
                    roll.clip.length = (end / bar - 1e-9).ceil() * bar;
                }
                roll.clip.notes = notes;
                roll.picked = new;
                roll.cursor = Some(end);
            }
            ("quantize", _) if roll.step() > 0.0 => {
                let some = !roll.picked.is_empty();
                let which = if some {
                    roll.picked.clone()
                } else {
                    (0..roll.clip.notes.len()).collect()
                };
                let (step, by, swing) = (roll.step(), roll.strength, roll.swing);
                let next = rules::quantize_notes(&roll.clip.notes, &which, step, by, swing);
                let keep: Vec<Note> = roll.picked.iter().map(|i| next[*i].clone()).collect();
                roll.put(&next, &keep);
            }
            _ => {}
        }
        let row = roll.row;
        self.midi.row = Some(row);
    }

    /// A press on the roll itself. False when it is on the dialog's own parts.
    pub(crate) fn roll_pressed(&mut self, at: Pos2) -> bool {
        let Some((p, outer)) = self.roll_places() else {
            return false;
        };
        if !outer.contains(at) {
            self.roll_done();
            return true;
        }
        let (shift, step) = (self.shift, self.roll().map_or(0.0, |r| r.step()));
        let Some(roll) = self.roll() else {
            return false;
        };
        if p.bar.contains(at) {
            let t = roll.thumb(&p);
            let seen = f64::from(p.grid.width()) / roll.zoom;
            if !t.contains(at) {
                // The pressed spot comes to the middle.
                let share = f64::from((at.x - p.bar.min.x) / p.bar.width());
                roll.left = share * roll.total(p.grid.width()) - seen / 2.0;
                roll.keep(p.grid);
                return true;
            }
            let part = if at.x < t.min.x + 6.0 {
                Part::Start
            } else if at.x >= t.max.x - 6.0 {
                Part::End
            } else {
                Part::Move
            };
            roll.held = Some(Held::Bar(part, at.x, roll.left, roll.left + seen));
            return true;
        }
        if p.velocity.contains(at) {
            roll.drag_velocity(&p, at);
            roll.held = Some(Held::Velocity);
            return true;
        }
        let keys = r(
            p.grid.min.x - KEYS,
            p.grid.min.y,
            p.grid.min.x,
            p.grid.max.y,
        );
        if keys.contains(at) {
            let (i, pitch) = (roll.track, roll.spot(p.grid, at).1);
            self.hear_note(i, pitch, 100.0, 0.4);
            return true;
        }
        if !p.grid.contains(at) {
            return false;
        }
        let (beat, pitch) = roll.spot(p.grid, at);
        roll.cursor = Some(if step > 0.0 {
            rules::snap_down(beat, step)
        } else {
            beat
        });
        let heard;
        match roll.note_at((beat, pitch)) {
            None if shift => {
                roll.held = Some(Held::Box(at, at, roll.picked.clone()));
                return true;
            }
            None => {
                let n = Note {
                    pitch,
                    velocity: 100.0,
                    start: rules::snap_down(beat, step),
                    length: roll.draw.max(step),
                };
                let notes = rules::add_note(&roll.clip.notes, &n);
                let i = notes
                    .iter()
                    .position(|x| x.start == n.start && x.pitch == n.pitch)
                    .unwrap_or(0);
                roll.clip.notes = notes.clone();
                roll.picked = BTreeSet::from([i]);
                roll.held = Some(Held::Notes(notes, i, at, Part::End, pitch));
                heard = n;
            }
            Some(i) if shift => {
                if !roll.picked.remove(&i) {
                    roll.picked.insert(i);
                }
                return true;
            }
            Some(i) => {
                let n = roll.clip.notes[i].clone();
                let (a, b) = (roll.x(p.grid, n.start), roll.x(p.grid, n.start + n.length));
                let zone = 6f32.min((b - a) / 3.0);
                let part = if b - at.x <= zone {
                    Part::End
                } else if at.x - a <= zone {
                    Part::Start
                } else {
                    Part::Move
                };
                if !roll.picked.contains(&i) {
                    roll.picked = BTreeSet::from([i]);
                }
                roll.held = Some(Held::Notes(roll.clip.notes.clone(), i, at, part, pitch));
                heard = n;
            }
        }
        self.hear(&heard);
        true
    }

    pub(crate) fn roll_dragged(&mut self, at: Pos2) -> bool {
        let Some((p, _)) = self.roll_places() else {
            return false;
        };
        let Some(roll) = self.roll() else {
            return false;
        };
        let step = roll.step();
        let mut heard = None;
        match roll.held.clone() {
            None => {}
            Some(Held::Velocity) => {
                roll.drag_velocity(&p, at);
            }
            Some(Held::Box(from, _, before)) => {
                let b = Rect::from_two_pos(from, at);
                let touched = roll.clip.notes.iter().enumerate().filter(|(_, n)| {
                    let (x, y) = (roll.x(p.grid, n.start), roll.y(p.grid, n.pitch));
                    let wide = (n.length * roll.zoom) as f32;
                    b.intersects(Rect::from_min_size(pos2(x, y), vec2(wide, roll.row)))
                });
                let picked = touched.map(|(i, _)| i).chain(before.clone()).collect();
                roll.picked = picked;
                roll.held = Some(Held::Box(from, at, before));
            }
            Some(Held::Bar(part, x, a0, b0)) => {
                let total = roll.total(p.grid.width());
                let by = f64::from((at.x - x) / p.bar.width()) * total;
                let room = f64::from(p.grid.width());
                match part {
                    Part::Move => roll.left = a0 + by,
                    _ => {
                        let (mut a, mut b) = (a0, b0);
                        if part == Part::Start {
                            a = (a0 + by).max(0.0).min(b0 - room / ZOOM.1);
                        } else {
                            b = (b0 + by).max(a0 + room / ZOOM.1);
                        }
                        roll.zoom = (room / (b - a)).clamp(ZOOM.0, ZOOM.1);
                        roll.left = if part == Part::Start {
                            b - room / roll.zoom
                        } else {
                            a
                        };
                    }
                }
                roll.keep(p.grid);
            }
            Some(Held::Notes(base, i, from, part, last)) => {
                let by = f64::from(at.x - from.x) / roll.zoom;
                let n = base[i].clone();
                let end = n.start + n.length;
                let sel = &roll.picked;
                roll.clip.notes = match part {
                    Part::Move => {
                        // The note held lands on the grid; the others keep their places around it.
                        let d = if step > 0.0 {
                            rules::snap(n.start + by, step) - n.start
                        } else {
                            by
                        };
                        let up = -f64::from(((at.y - from.y) / roll.row).round());
                        let now = (n.pitch + up).clamp(0.0, 127.0);
                        if now != last {
                            heard = Some(Note { pitch: now, ..n });
                            roll.held = Some(Held::Notes(base.clone(), i, from, part, now));
                        }
                        rules::move_notes(&base, sel, d, up)
                    }
                    Part::End => {
                        let to = if step > 0.0 {
                            rules::snap(end + by, step).max(n.start + step)
                        } else {
                            (end + by).max(n.start + MIN_NOTE)
                        };
                        rules::resize_notes(&base, sel, to - end)
                    }
                    Part::Start => {
                        let to = if step > 0.0 {
                            rules::snap(n.start + by, step).min(end - step)
                        } else {
                            (n.start + by).min(end - MIN_NOTE)
                        };
                        rules::resize_notes_start(&base, sel, to.max(0.0) - n.start)
                    }
                };
            }
        }
        if let Some(n) = heard {
            self.hear(&n);
        }
        true
    }

    pub(crate) fn roll_released(&mut self) {
        let Some(roll) = self.roll() else { return };
        match roll.held.take() {
            Some(Held::Notes(_, i, _, part, _)) => {
                if part != Part::Move {
                    roll.draw = roll.clip.notes.get(i).map_or(roll.draw, |n| n.length);
                }
                let (notes, keep) = (roll.clip.notes.clone(), roll.picked_notes());
                roll.put(&notes, &keep);
            }
            Some(Held::Velocity) => {
                // The changed note is heard as it is now.
                let n = roll.picked.first().and_then(|i| roll.clip.notes.get(*i));
                if let Some(n) = n.cloned() {
                    self.hear(&n);
                }
            }
            _ => {}
        }
    }

    /// A double press takes a note out, and on the bar fits the clip in view.
    pub(crate) fn roll_double(&mut self, at: Pos2) {
        let Some((p, _)) = self.roll_places() else {
            return;
        };
        if let Some(roll) = self.roll() {
            roll.held = None;
            if p.bar.contains(at) {
                roll.fit(p.grid);
            }
        }
        self.roll_right(at);
    }

    /// A right press erases the note under it.
    pub(crate) fn roll_right(&mut self, at: Pos2) {
        let Some((p, _)) = self.roll_places() else {
            return;
        };
        let Some(roll) = self.roll().filter(|_| p.grid.contains(at)) else {
            return;
        };
        if let Some(i) = roll.note_at(roll.spot(p.grid, at)) {
            let left = rules::remove_notes(&roll.clip.notes, &BTreeSet::from([i]));
            roll.put(&left, &[]);
        }
    }

    /// The wheel over the roll. False when the roll is not open.
    pub(crate) fn roll_wheel(&mut self, at: Pos2, lines: f32) -> bool {
        let (shift, alt) = (self.shift, self.alt);
        let Some((p, _)) = self.roll_places() else {
            return false;
        };
        let Some(roll) = self.roll() else {
            return false;
        };
        let up = lines > 0.0;
        let ruler = at.y < p.grid.min.y;
        if shift {
            roll.left -= f64::from(lines * 40.0) / roll.zoom;
        } else if alt {
            roll.zoom_keys(p.grid, roll.row + if up { 2.0 } else { -2.0 }, at.y);
        } else if ruler {
            let by = if up { 1.2 } else { 1.0 / 1.2 };
            roll.zoom_time(p.grid, roll.zoom * by, at.x);
        } else {
            roll.top -= lines * 40.0;
        }
        roll.keep(p.grid);
        let row = roll.row;
        self.midi.row = Some(row);
        true
    }

    pub(crate) fn roll_zoom(&mut self, at: Pos2, factor: f32) -> bool {
        let Some((p, _)) = self.roll_places() else {
            return false;
        };
        if let Some(roll) = self.roll() {
            roll.zoom_time(p.grid, roll.zoom * f64::from(factor), at.x);
        }
        true
    }

    pub(crate) fn roll_sideways(&mut self, pixels: f32) -> bool {
        let Some((p, _)) = self.roll_places() else {
            return false;
        };
        if let Some(roll) = self.roll() {
            roll.left -= f64::from(pixels) / roll.zoom;
            roll.keep(p.grid);
        }
        true
    }

    /// A key while the roll is open and nothing is typed in it.
    pub fn roll_key(&mut self, press: &crate::keys::Press) {
        if self.small.typing.is_some() || press.alt {
            return;
        }
        match (press.ctrl, press.key.as_str()) {
            (false, "Delete" | "Backspace") => self.roll_act("delete", ""),
            (true, "A") => self.roll_act("all", ""),
            (true, "C") => self.roll_act("copy", ""),
            (true, "X") => self.roll_act("cut", ""),
            (true, "V") => self.roll_act("paste", ""),
            _ => {}
        }
    }
}
