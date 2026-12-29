// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Time Info (`src/panels/time-info`): the playhead, the time selection or the span of the picked
//! clips, the part of the timeline in view, and the length, format and size of a mixdown. A time
//! is moved by dragging it sideways or turning the wheel over it, and a press opens it for typing.

use egui::{Pos2, Rect};

use crate::choices::readout;
use crate::form::{Face, Form};
use crate::shell::{layout, Scene, View};
use crate::theme::*;

pub const ID: &str = "time-info";
/// Wide enough for the three times beside each other.
const WIDE: f32 = 340.0;

/// What is held: which time, where it was pressed, its value then, and whether it moved.
#[derive(Clone, Debug)]
struct Held {
    what: String,
    from: f32,
    was: f64,
    moved: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Times {
    held: Option<Held>,
    /// The bit depth in the session file that is open, and which file it was read from.
    depth: std::cell::RefCell<Option<(std::path::PathBuf, u32)>>,
}

type Span = (f64, f64);

/// The part of a span a field shows.
fn part(s: Span, which: &str) -> f64 {
    match which {
        "start" => s.0,
        "end" => s.1,
        _ => s.1 - s.0,
    }
}

/// `n` with a comma between thousands.
fn thousands(n: u32) -> String {
    let t = n.to_string();
    let mut out = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A file's size in words.
pub(crate) fn size_text(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64 / 1024.0;
    let mut unit = "KB";
    for next in ["MB", "GB"] {
        if v >= 1024.0 {
            v /= 1024.0;
            unit = next;
        }
    }
    match v < 10.0 {
        true => format!("{v:.1} {unit}"),
        false => format!("{v:.0} {unit}"),
    }
}

impl View {
    /// The samples in a second of what is in front.
    fn time_rate(&self) -> f64 {
        match self.scene {
            Scene::Waveform => f64::from(self.wave.rate.max(1)),
            _ => f64::from(self.session_rate.max(1)),
        }
    }

    /// The samples under one pixel of the editor in front, and how many pixels wide it is.
    fn time_zoom(&self) -> (f64, f64) {
        let editor = layout(self.size.0, self.size.1).editor;
        if self.scene == Scene::Waveform {
            let (_, wide, _, _) = crate::waveform::lane_box(editor);
            return (
                self.wave_view().resolved(self.wave.length, wide).1,
                wide as f64,
            );
        }
        let wide = f64::from(crate::multitrack::lane_width(editor));
        (self.time_rate() / f64::from(self.mt_view.pps), wide)
    }

    fn time_view(&self) -> Span {
        let (step, wide) = self.time_zoom();
        let from = match self.scene {
            Scene::Waveform => self.wave_view().resolved(self.wave.length, wide as usize).0,
            _ => f64::from(self.mt_view.start) * self.time_rate(),
        };
        (from, from + step * wide)
    }

    /// The time selection, in samples.
    fn time_selected(&self) -> Option<Span> {
        let rate = self.time_rate();
        match self.scene {
            Scene::Waveform => self.selection,
            _ => self
                .mt_selection
                .map(|(a, b)| (f64::from(a) * rate, f64::from(b) * rate)),
        }
    }

    /// From the first of the picked clips to the end of the last.
    fn time_of_clips(&self) -> Option<Span> {
        if self.scene == Scene::Waveform {
            return None;
        }
        let rate = self.time_rate();
        let all = self.chosen_clips();
        let clips = all
            .iter()
            .filter_map(|(i, j)| self.tracks.get(*i)?.clips.get(*j));
        clips.fold(None, |now, c| {
            let (a, b) = (f64::from(c.start), f64::from(c.start + c.length));
            let (a, b) = (a * rate, b * rate);
            Some(now.map_or((a, b), |(x, y): Span| (x.min(a), y.max(b))))
        })
    }

    pub fn time_info_selection(&self) -> Option<(f32, f32)> {
        let rate = self.time_rate();
        let one = |v: f64| (v / rate) as f32;
        let span = self.time_selected().or_else(|| self.time_of_clips());
        span.map(|(a, b)| (one(a), one(b)))
    }

    fn editor_shows(&self) -> bool {
        self.dock.is_front("editor") || self.dock.is_front("mixer")
    }

    /// The time a field shows, in samples.
    fn time_value(&self, what: &str) -> Option<f64> {
        match what.split_once(':') {
            Some(("sel", p)) => {
                let span = self.time_selected().or_else(|| self.time_of_clips());
                span.map(|s| part(s, p))
            }
            // While another tab covers the Editor there is no view to tell of.
            Some((_, _)) if self.scene != Scene::Empty && !self.editor_shows() => None,
            Some((_, p)) => Some(part(self.time_view(), p)),
            None => Some(f64::from(self.playhead) * self.time_rate()),
        }
    }

    /// Whether a field can be changed: the span of picked clips is only shown.
    fn time_open(&self, what: &str) -> bool {
        let selected = self.time_selected().is_some();
        match what.split_once(':') {
            Some(("sel", "duration")) => selected,
            Some(("sel", _)) => selected || self.time_of_clips().is_none(),
            _ => true,
        }
    }

    fn put_time(&mut self, what: &str, samples: f64) {
        let rate = self.time_rate();
        let v = samples.round().max(0.0);
        let wave = self.scene == Scene::Waveform;
        match what.split_once(':') {
            Some(("sel", p)) => {
                let at = f64::from(self.playhead) * rate;
                let now = self.time_selected().unwrap_or((at, at));
                let (a, b) = crate::time_input::edit_selection(now, p, v);
                if wave {
                    let long = self.wave.length as f64;
                    self.selection = Some((a.min(long), b.min(long)));
                } else {
                    self.mt_selection = Some(((a / rate) as f32, (b / rate) as f32));
                }
            }
            Some((_, p)) => {
                let (from, to) = self.time_view();
                let (a, b) = match p {
                    "start" => (v, v + (to - from)),
                    "end" => (from, v.max(from + 1.0)),
                    _ => (from, from + v.max(1.0)),
                };
                let wide = self.time_zoom().1.max(1.0);
                let step = ((b - a) / wide).max(1.0 / 64.0);
                if wave {
                    let whole = self.wave.length as f64 / wide;
                    let step = step.min(whole.max(1.0 / 64.0));
                    let most = (self.wave.length as f64 - step * wide).max(0.0);
                    self.zoom = Some((a.min(most), step));
                } else {
                    let pps = (rate / step) as f32;
                    use crate::timeline::{MAX_PPS, MIN_PPS};
                    self.mt_view.pps = pps.clamp(MIN_PPS, MAX_PPS);
                    self.mt_view.start = (a / rate) as f32;
                }
            }
            None => self.seek_sound((v / rate) as f32),
        }
    }

    fn time_field(&self, f: &mut Form, b: Rect, what: &str, big: bool) {
        let act = format!("words:{what}");
        let now = self.time_value(what);
        let shown = now.map_or("-".to_string(), |v| readout(v / self.time_rate()));
        if f.is_typing(&act) {
            f.field(b, &shown, &act);
            return;
        }
        let open = self.time_open(what);
        let ink = if open && now.is_some() {
            VALUE
        } else {
            TEXT_DIM
        };
        let size = if big { 14.0 } else { 12.0 };
        let inside = b.shrink2(egui::vec2(3.0, 0.0));
        f.text_right(inside, &shown, size, ink, Face::Number);
        if open {
            f.press(b, &format!("time:{what}"));
        }
    }

    pub(crate) fn time_form(&self, f: &mut Form) {
        f.y -= 5.0;
        let w = f.width();
        let empty = self.scene == Scene::Empty;
        let b = f.at(2.0, 80.0, 22.0);
        f.text(b, "Playhead", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let b = f.at(80.0, w - 80.0, 22.0);
        if empty {
            let b = b.shrink2(egui::vec2(3.0, 0.0));
            f.text_right(b, "0:00.000", 14.0, TEXT_DIM, Face::Number);
        } else {
            self.time_field(f, b, "playhead", true);
        }
        f.gap(22.0);
        let clips = self.time_selected().is_none() && self.time_of_clips().is_some();
        let names = [
            ("sel", if clips { "Clips" } else { "Selection" }),
            ("view", "View"),
        ];
        let parts = [("Start", "start"), ("End", "end"), ("Duration", "duration")];
        // The times go across when there is room, and down when there is not.
        let across = w > WIDE;
        let (head, step, high) = match across {
            true => (62.0, (w - 62.0) / 3.0, 17.0),
            false => (54.0, (w - 54.0) / 2.0, 17.0),
        };
        let top = f.y;
        let cell = |f: &Form, column: usize, row: usize| {
            let x = if column == 0 {
                2.0
            } else {
                head + (column - 1) as f32 * step
            };
            let wide = if column == 0 { head } else { step };
            f.at(x, wide, high)
                .translate(egui::vec2(0.0, row as f32 * 18.0))
        };
        for (n, (_, name)) in names.iter().enumerate() {
            let b = if across {
                cell(f, 0, n + 1)
            } else {
                cell(f, n + 1, 0)
            };
            let (b, right) = (b.shrink2(egui::vec2(4.0, 0.0)), !across);
            match right {
                true => f.text_right(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain),
                false => {
                    let b = b.translate(egui::vec2(-4.0, 0.0));
                    f.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
                }
            }
        }
        for (k, (name, which)) in parts.iter().enumerate() {
            match across {
                true => {
                    let b = cell(f, k + 1, 0).shrink2(egui::vec2(4.0, 0.0));
                    f.text_right(b, name, 10.0, TEXT_FAINT, Face::Plain);
                }
                false => {
                    let b = cell(f, 0, k + 1);
                    f.text(b, name, 10.0, TEXT_FAINT, Face::Plain);
                }
            }
            for (n, (of, _)) in names.iter().enumerate() {
                let b = match across {
                    true => cell(f, k + 1, n + 1),
                    false => cell(f, n + 1, k + 1),
                };
                if empty {
                    let b = b.shrink2(egui::vec2(3.0, 0.0));
                    f.text_right(b, "\u{2013}", 12.0, TEXT_FAINT, Face::Number);
                } else {
                    self.time_field(f, b, &format!("{of}:{which}"), false);
                }
            }
        }
        f.y = top + if across { 3.0 } else { 4.0 } * 18.0 + 3.0;
        let b = f.at(0.0, w, 1.0);
        f.fill(b, BORDER);
        f.gap(3.0);
        let rate = self.time_rate();
        let long = match self.scene {
            Scene::Empty => 0.0,
            Scene::Waveform => self.wave.length as f64,
            _ => {
                let ends = self.tracks.iter().flat_map(|t| &t.clips);
                let last = ends.map(|c| c.start + c.length).fold(0.0, f32::max);
                f64::from(last) * rate
            }
        };
        let depth = self.time_depth();
        let kind = match depth {
            32 => "32-bit float".to_string(),
            n => format!("{n}-bit"),
        };
        let size = size_text((long * 2.0 * f64::from(depth) / 8.0) as u64);
        let said = [
            readout(long / rate),
            format!("{} Hz", thousands(rate as u32)),
            kind,
            size,
        ];
        let mut x = 2.0;
        for s in said {
            let wide = crate::form::measure(&s, 10.0, false) + 2.0;
            if x > 2.0 && x + wide > w {
                x = 2.0;
                f.gap(14.0);
            }
            let b = f.at(x, wide + 4.0, 14.0);
            f.text(b, &s, 10.0, TEXT_FAINT, Face::Plain);
            x += wide + 10.0;
        }
        f.gap(12.0);
    }

    /// The bit depth of what is in front; an open file is worked on in 32 bits.
    fn time_depth(&self) -> u32 {
        match self.scene {
            Scene::Waveform => 32,
            _ => self.session_depth(),
        }
    }

    pub(crate) fn session_depth(&self) -> u32 {
        #[cfg(all(feature = "media", not(test)))]
        if let Some(b) = &self.master.base {
            return u32::from(b.bit_depth);
        }
        let Some((path, text)) = &self.session_source else {
            return 32;
        };
        let mut kept = self.times.depth.borrow_mut();
        if let Some((_, depth)) = kept.as_ref().filter(|k| k.0 == *path) {
            return *depth;
        }
        let read = || {
            let after = text.split_once("\"bit_depth\"")?.1;
            let digits = after.trim_start_matches([':', ' ']);
            let n = digits.find(|c: char| !c.is_ascii_digit())?;
            digits[..n].parse().ok()
        };
        let depth = read().unwrap_or(32);
        *kept = Some((path.clone(), depth));
        depth
    }

    /// A press on a time holds it. False for anything else.
    pub(crate) fn time_pressed(&mut self, act: &str, at: Pos2) -> bool {
        let Some(what) = act.strip_prefix("time:") else {
            return false;
        };
        self.times.held = Some(Held {
            what: what.into(),
            from: at.x,
            was: self.time_value(what).unwrap_or(0.0),
            moved: false,
        });
        true
    }

    pub(crate) fn time_dragged(&mut self, at: Pos2) -> bool {
        let Some(mut held) = self.times.held.clone() else {
            return false;
        };
        let by = f64::from(at.x - held.from);
        if (held.moved || by.abs() >= 3.0) && self.time_value(&held.what).is_some() {
            held.moved = true;
            let scale = match (self.ctrl, self.shift) {
                (true, _) => 0.1,
                (_, true) => 10.0,
                _ => 1.0,
            };
            // The view's own times change its zoom, so a drag of them goes by where it began.
            let to = held.was + by * self.time_zoom().0 * scale;
            let live = held.what.starts_with("view:");
            if live {
                let step = self.time_zoom().0;
                held.was += by * step * scale;
                held.from = at.x;
                self.put_time(&held.what, held.was);
            } else {
                self.put_time(&held.what, to);
            }
            self.times.held = Some(held);
        }
        true
    }

    /// Let go without moving: the time opens for typing.
    pub(crate) fn time_let_go(&mut self) {
        let Some(held) = self.times.held.take().filter(|h| !h.moved) else {
            return;
        };
        let now = self.time_value(&held.what);
        let text = now.map_or(String::new(), |v| readout(v / self.time_rate()));
        self.small.typing = Some((ID, format!("words:{}", held.what), text, true));
    }

    pub(crate) fn time_typed(&mut self, what: &str, text: &str) {
        let what = what.trim_start_matches("words:");
        let rate = self.time_rate();
        let (format, fps) = self.time_reading();
        let read = self.bars_typed(text, rate);
        let read = read.or_else(|| crate::time_input::parse_time(text, rate, format, fps));
        if let Some(v) = read {
            self.put_time(what, v);
        }
    }

    /// The wheel over a time moves it. False when it is not over one.
    pub(crate) fn time_wheel(&mut self, rect: Rect, at: Pos2, up: bool) -> bool {
        let act = self.small_form(ID, rect).hit(at).unwrap_or_default();
        let Some(what) = act.strip_prefix("time:") else {
            return false;
        };
        if let Some(now) = self.time_value(what) {
            let scale = if self.shift { 100.0 } else { 10.0 };
            let by = self.time_zoom().0 * scale;
            self.put_time(what, now + if up { by } else { -by });
        }
        true
    }
}
