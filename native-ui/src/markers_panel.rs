// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Markers panel (`src/panels/markers/MarkersPanel.svelte`): the session's markers, or the open
//! file's while the Waveform editor is in front, in a table whose columns can be sized. A press
//! picks a marker and goes there; its name, description and a chapter's links are typed in place.

use egui::{Color32, Pos2, Rect};

use crate::choices::readout;
use crate::form::{Face, Form};
use crate::multitrack::{DemoMarker, MarkKind};
use crate::shell::{layout, r, Scene, View};
use crate::text_rules::matches_words;
use crate::theme::*;

pub const ID: &str = "markers";
/// The box that asks for a marker's own colour.
pub(crate) const COLOUR_PROMPT: &str = "prompt:marker-colour";
/// The rows' box, which scrolls by itself.
const ROWS: &str = "markers:rows";
const HEAD: f32 = 22.0;
const ROW: f32 = 22.0;
/// A chapter's own lines: its name, then its link and its picture.
const CHAPTER: f32 = 20.0;
const NOTE: f32 = 23.0;
const TIP: f32 = 17.0;
/// How far an ad read may be from its agreed length, in seconds.
const AD_SLACK: f32 = 5.0;

#[cfg(all(feature = "media", not(test)))]
use crate::markers as rules;
/// Without the app's sources a title has no tips.
#[cfg(not(all(feature = "media", not(test))))]
mod rules {
    pub fn title_tips(_: &str) -> Vec<String> {
        Vec::new()
    }
    pub fn is_chapter_url(t: &str) -> bool {
        t.starts_with("http")
    }
    pub fn delete_label(n: usize) -> String {
        format!("Delete {n} Markers")
    }
}

/// The columns after the colour: name, narrowest width and the width they start with.
const COLS: [(&str, f32, f32); 6] = [
    ("Name", 70.0, 170.0),
    ("Start", 60.0, 84.0),
    ("End", 60.0, 84.0),
    ("Duration", 52.0, 76.0),
    ("Type", 64.0, 96.0),
    ("Description", 80.0, 240.0),
];

const COLOURS: [(&str, &str); 9] = [
    ("Red", "#d0453e"),
    ("Orange", "#d9822b"),
    ("Yellow", "#c9b33f"),
    ("Green", "#3d8f6a"),
    ("Teal", "#3fa3b8"),
    ("Blue", "#3f73b8"),
    ("Purple", "#8a5bb8"),
    ("Pink", "#b84f6e"),
    ("White", "#e6e6ea"),
];

/// What is held in the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    /// The edge of a column: which, where it was taken and how wide the column was.
    Edge(usize, f32, f32),
    /// The bar under the rows: where it was taken and how far across the table was.
    Bar(f32, f32),
}

/// What the panel remembers while the window is open.
#[derive(Clone, Debug, Default)]
pub struct Markers {
    pub query: String,
    /// How wide each column is; empty until one is sized or the kept ones are read.
    widths: Vec<f32>,
    /// How far across the table is.
    across: f32,
    held: Option<Held>,
    /// The row a run picked with Shift starts from.
    anchor: Option<String>,
    /// The picked marker last brought into view.
    seen: Option<String>,
    /// The marker a colour is being asked for.
    colouring: Option<String>,
}

/// A row: a marker of the session, or of the open file.
#[derive(Clone, Debug)]
struct Row {
    mark: DemoMarker,
    /// A file keeps plain and range markers, without a type of their own.
    plain: bool,
    attached: bool,
}

impl Row {
    fn high(&self) -> f32 {
        match self.mark.kind {
            MarkKind::Chapter if !self.plain => {
                CHAPTER + NOTE * 2.0 + TIP * rules::title_tips(&self.mark.name).len() as f32
            }
            _ => ROW,
        }
    }
}

impl Markers {
    fn wide(&self, i: usize) -> f32 {
        self.widths.get(i).copied().unwrap_or(COLS[i].2)
    }

    /// Where column `i` starts, from the table's left edge.
    fn from(&self, i: usize) -> f32 {
        22.0 + (0..i).map(|k| self.wide(k) + 6.0).sum::<f32>()
    }

    fn whole(&self) -> f32 {
        self.from(COLS.len()) + 24.0
    }
}

/// `text` as it is kept for an address: the reason it cannot be one, or the address.
fn address(text: &str, what: &str) -> Result<String, String> {
    let t = text.trim();
    if t.is_empty() || rules::is_chapter_url(t) {
        return Ok(t.to_string());
    }
    Err(format!(
        "A chapter {what} starts with http:// or https:// and has no spaces."
    ))
}

/// The file number in the id of a row of the open file.
fn cue_number(id: &str) -> Option<usize> {
    id.strip_prefix("cue:")?.parse().ok()
}

impl View {
    /// The Waveform editor is in front with a file: the panel shows that file's markers.
    fn markers_of_file(&self) -> bool {
        self.scene == Scene::Waveform && self.wave_doc.is_some()
    }

    fn marker_rows_all(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = match self.wave_doc.as_ref().filter(|_| self.markers_of_file()) {
            Some(d) => {
                let rate = f64::from(self.wave.rate.max(1));
                let secs = |v: u64| (v as f64 / rate) as f32;
                let row = |(i, c): (usize, (u64, u64, String))| Row {
                    mark: DemoMarker {
                        id: format!("cue:{i}"),
                        position: secs(c.0),
                        duration: secs(c.1),
                        kind: d
                            .cue_kind(&c.2)
                            .map_or_else(Default::default, |k| MarkKind::from_file(&k)),
                        name: c.2,
                        ..Default::default()
                    },
                    plain: true,
                    attached: false,
                };
                d.cues().into_iter().enumerate().map(row).collect()
            }
            None => {
                let row = |m: &DemoMarker| Row {
                    mark: m.clone(),
                    plain: false,
                    attached: self.marker_clip(m).1,
                };
                self.master.markers.iter().map(row).collect()
            }
        };
        rows.sort_by(|a, b| a.mark.position.total_cmp(&b.mark.position));
        rows
    }

    /// Every marker of what is in front, the session or the open file, in time.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn markers_here(&self) -> Vec<DemoMarker> {
        let rows = self.marker_rows_all();
        rows.into_iter().map(|r| r.mark).collect()
    }

    /// The rows the search keeps: a word can be in the name, the description or the type.
    fn marker_rows_shown(&self) -> Vec<Row> {
        let q = self.marks.query.trim().to_lowercase();
        let mut rows = self.marker_rows_all();
        if !q.is_empty() {
            rows.retain(|r| {
                let m = &r.mark;
                matches_words(&q, &[&m.name, &m.description, m.kind.label()])
            });
        }
        rows
    }

    /// The names the panel lists now, in order.
    pub fn listed_markers(&self) -> Vec<String> {
        let rows = self.marker_rows_shown().into_iter();
        rows.map(|r| r.mark.name).collect()
    }

    fn marker_range_ready(&self) -> bool {
        match self.markers_of_file() {
            true => self.selection.is_some(),
            false => self.mt_selection.is_some(),
        }
    }

    pub(crate) fn markers_form(&self, f: &mut Form) {
        let all = self.marker_rows_all();
        let picked = all.iter().any(|r| self.picked_markers.contains(&r.mark.id));
        let line = f.toolbar();
        let mut x = line.min.x;
        for (label, w, on, act) in [
            ("+ Cue", 47.0, true, "add:cue"),
            ("+ Range", 61.0, self.marker_range_ready(), "add:range"),
            ("Delete", 49.0, picked, "delete:picked"),
            ("Delete All", 64.0, !all.is_empty(), "delete:all"),
        ] {
            let b = r(x, line.min.y, x + w, line.max.y);
            f.button(b, label, on, act);
            x += w + 4.0;
        }
        let b = match line.max.x - x {
            // Beside the buttons when there is room for it, else under them.
            room if room >= 60.0 => {
                let w = room.min(220.0);
                r(line.max.x - w, line.min.y, line.max.x, line.max.y)
            }
            _ => {
                f.gap(3.0);
                let b = r(line.min.x, f.y, line.max.x, f.y + 20.0);
                f.gap(24.0);
                b
            }
        };
        self.hinted(f, b, &self.marks.query, "Search", "words:query");
        if all.is_empty() {
            f.empty("No markers yet. Add one at the playhead with Edit > Markers, or right-click the ruler.");
            return;
        }
        let rows = self.marker_rows_shown();
        let wide = r(f.body.min.x - 8.0, f.y, f.body.max.x + 8.0, f.body.max.y);
        let across = self.table_across(wide.width());
        let bar = self.marks.whole() > wide.width();
        let under = if bar { 9.0 } else { 0.0 };
        let table = r(
            wide.min.x,
            wide.min.y + HEAD,
            wide.max.x,
            (wide.max.y - under).max(wide.min.y + HEAD),
        );
        let scroll = self.small.scroll.get(ROWS).copied().unwrap_or(0.0);
        f.pane(ROWS, table, 0.0, scroll, |f| {
            for row in &rows {
                self.marker_row(f, row, across);
            }
            if rows.is_empty() {
                f.gap(8.0);
                f.empty("No markers match.");
            }
        });
        let head = r(wide.min.x, wide.min.y, wide.max.x, wide.min.y + HEAD);
        f.pane("markers:head", head, 0.0, 0.0, |f| {
            f.fill(head, SURFACE_2);
            for (i, (name, _, _)) in COLS.iter().enumerate() {
                let (x, w) = (self.marks.from(i) - across, self.marks.wide(i));
                let b = f.at(x, w, HEAD);
                match i {
                    1..=3 => f.text_right(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain),
                    _ => f.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain),
                }
                let grip = f.at(x + w - 2.0, 9.0, HEAD);
                f.press(grip, &format!("edge:{i}"));
            }
        });
        if bar {
            let (long, whole) = (wide.width(), self.marks.whole());
            let y = wide.max.y - 8.0;
            let from = wide.min.x + long * across / whole;
            f.press(r(wide.min.x, y - 1.0, wide.max.x, wide.max.y), "across:");
            f.fill(r(from, y, from + long * long / whole, y + 6.0), SURFACE_3);
        }
    }

    /// How far across the table is, no further than it goes.
    fn table_across(&self, wide: f32) -> f32 {
        let most = (self.marks.whole() - wide).max(0.0);
        self.marks.across.clamp(0.0, most)
    }

    /// A field with small faint words while it is empty.
    fn hinted(&self, f: &mut Form, b: Rect, value: &str, hint: &str, act: &str) {
        f.field(b, value, act);
        if f.field_text(act).is_empty() && !f.is_typing(act) {
            let b = r(b.min.x + 6.0, b.min.y, b.max.x - 4.0, b.max.y);
            let ink = if f.bare.iter().any(|b| b == act) {
                TEXT_DIM
            } else {
                TEXT_FAINT
            };
            f.text(b, hint, FONT_SIZE_SMALL, ink, Face::Plain);
        }
    }

    fn marker_row(&self, f: &mut Form, row: &Row, across: f32) {
        let m = &row.mark;
        let id = &m.id;
        let high = row.high();
        let line = f.at(0.0, f.width(), high);
        if self.picked_markers.contains(id) {
            f.fill(line, ACCENT_DIM);
        }
        // A chapter's first line is as high as what is in it.
        let notes = m.kind == MarkKind::Chapter && !row.plain;
        let first = if notes { CHAPTER } else { ROW };
        let low = line.max.y;
        f.fill(r(line.min.x, low - 1.0, line.max.x, low), SURFACE_0);
        f.press(line, &format!("row:{id}"));
        let cell = |f: &Form, i: usize| {
            let (x, w) = (self.marks.from(i) - across, self.marks.wide(i));
            f.at(x, w, first)
        };
        let b = f
            .at(6.0 - across, 10.0, 10.0)
            .translate(egui::vec2(0.0, first / 2.0 - 5.0));
        f.round(b, 2.0, m.shown_colour());
        if !row.plain {
            f.press(b.expand(2.0), &format!("list:colour:{id}"));
        }
        let b = cell(f, 0);
        let naming = format!("words:name:{id}");
        if f.is_typing(&naming) {
            f.field(
                b.shrink2(egui::vec2(0.0, (first - 18.0) / 2.0)),
                &m.name,
                &naming,
            );
        } else {
            f.press(b, &format!("name:{id}"));
            let mut at = b;
            if row.attached {
                f.text(b, "clip", 9.0, ACCENT, Face::Plain);
                at.min.x += 20.0;
            }
            f.text(at, &m.name, FONT_SIZE_SMALL, TEXT, Face::Plain);
        }
        let time = |f: &mut Form, i: usize, seconds: Option<f32>, colour: Color32| {
            let shown = seconds.map_or("-".to_string(), |s| readout(f64::from(s)));
            let b = cell(f, i);
            f.text_right(b, &shown, 11.0, colour, Face::Number);
        };
        let long = (m.duration > 0.0).then_some(m.duration);
        time(f, 1, Some(m.position), VALUE);
        time(f, 2, long.map(|d| m.position + d), VALUE);
        // An ad read that is not as long as was agreed.
        let off = m.kind == MarkKind::AdSlot
            && m.contracted
                .is_some_and(|c| (m.duration - c).abs() > AD_SLACK);
        time(f, 3, long, if off { DANGER } else { VALUE });
        let b = cell(f, 4);
        if row.plain {
            let kind = if m.duration > 0.0 { "Range" } else { "Cue" };
            f.text(b, kind, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        } else {
            let b = b.shrink2(egui::vec2(0.0, (first - 18.0) / 2.0));
            f.pick(b, m.kind.label(), true, &format!("list:kind:{id}"));
            let b = cell(f, 5).shrink2(egui::vec2(0.0, (first - 18.0) / 2.0));
            let act = format!("words:description:{id}");
            self.hinted(f, b, &m.description, "Description", &act);
        }
        let x = self.marks.from(COLS.len()) - across;
        let b = f
            .at(x, 18.0, 18.0)
            .translate(egui::vec2(0.0, first / 2.0 - 9.0));
        f.text(
            b.translate(egui::vec2(5.0, 0.0)),
            "×",
            FONT_SIZE,
            TEXT_DIM,
            Face::Plain,
        );
        f.press(b, &format!("delete:one:{id}"));
        f.gap(first);
        if notes {
            let wide = self.marks.from(COLS.len()) - 28.0;
            for (what, value, hint) in [
                (
                    "url",
                    &m.url,
                    "Link (optional; MP3 files carry it, chapters.json always does)",
                ),
                (
                    "image",
                    &m.image,
                    "Picture web address (optional; chapters.json carries it as img)",
                ),
            ] {
                let b = f.at(22.0 - across, wide, 18.0);
                let act = format!("words:{what}:{id}");
                f.bare.push(act.clone());
                self.hinted(f, b, value, hint, &act);
                f.gap(NOTE);
            }
            for tip in rules::title_tips(&m.name) {
                let b = f.at(22.0 - across, wide, TIP);
                f.text(b, &tip, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
                f.gap(TIP);
            }
        }
    }

    /// The rows of a list in the panel.
    pub(crate) fn marker_lists(&self, which: &str) -> Option<Vec<(String, String)>> {
        let (what, id) = which.split_once(':')?;
        Some(match what {
            "kind" => {
                let row =
                    |(i, k): (usize, &MarkKind)| (k.label().to_string(), format!("kind:{i}:{id}"));
                MarkKind::ALL.iter().enumerate().map(row).collect()
            }
            "colour" => {
                let mut rows = vec![("The type's color".to_string(), format!("colour::{id}"))];
                let one = |(n, c): &(&str, &str)| (n.to_string(), format!("colour:{c}:{id}"));
                rows.extend(COLOURS.iter().map(one));
                rows.push(("Other Color...".into(), format!("colour:other:{id}")));
                rows
            }
            _ => return None,
        })
    }

    /// What a press in the panel asks for.
    pub(crate) fn markers_act(&mut self, act: &str, w: f32, h: f32) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        match (what, rest) {
            ("add", "cue") => self.choose("Edit > Markers > Add Cue Marker", w, h),
            ("add", _) => self.choose("Edit > Markers > Add Range Marker", w, h),
            ("delete", "all") => self.choose("Edit > Markers > Delete All Markers", w, h),
            ("delete", "picked") => self.choose("Edit > Markers > Delete Selected Markers", w, h),
            ("delete", one) => {
                let id = one.trim_start_matches("one:").to_string();
                self.delete_markers(&[id]);
            }
            ("row" | "name", id) => self.marker_picked(id, w, h),
            ("kind", rest) => {
                let Some((i, id)) = rest.split_once(':') else {
                    return;
                };
                if let Some(k) = i.parse().ok().and_then(|i: usize| MarkKind::ALL.get(i)) {
                    self.set_marker_kind(id, *k);
                }
            }
            ("colour", rest) => {
                let Some((c, id)) = rest.split_once(':') else {
                    return;
                };
                if c == "other" {
                    self.marks.colouring = Some(id.to_string());
                    let now = self.master.markers.iter().find(|m| m.id == id);
                    let [r, g, b, _] = now
                        .map_or(TEXT, DemoMarker::shown_colour)
                        .to_srgba_unmultiplied();
                    let now = format!("#{r:02x}{g:02x}{b:02x}");
                    return self.ask_text(COLOUR_PROMPT, "Marker Color", "Color", "Use", now);
                }
                let colour = crate::model::parse_hex(c);
                self.change_marker("Marker Color", id, |m| m.colour = colour);
            }
            _ => {}
        }
    }

    /// The colour typed for a marker, as `#rrggbb`.
    pub(crate) fn marker_coloured(&mut self, text: &str) {
        let Some(id) = self.marks.colouring.take() else {
            return;
        };
        let t = text.trim();
        let hex = if t.starts_with('#') {
            t.to_string()
        } else {
            format!("#{t}")
        };
        match crate::model::parse_hex(&hex) {
            Some(c) => self.change_marker("Marker Color", &id, |m| m.colour = Some(c)),
            None => {
                self.chosen = Some("Write a color as # and six digits, such as #3d8f6a.".into())
            }
        }
    }

    /// A marker's new type. Only ad slots carry an agreed length.
    pub(crate) fn set_marker_kind(&mut self, id: &str, kind: MarkKind) {
        self.change_marker("Marker Type", id, |m| {
            m.kind = kind;
            m.contracted = (kind == MarkKind::AdSlot).then(|| {
                let own = if m.duration > 0.0 { m.duration } else { 30.0 };
                m.contracted.unwrap_or(own)
            });
        });
    }

    /// A press on a row picks that marker and goes there. Ctrl adds or takes out one, Shift picks
    /// every marker from the last plain press.
    fn marker_picked(&mut self, id: &str, w: f32, h: f32) {
        let rows = self.marker_rows_all();
        if self.ctrl {
            match self.picked_markers.iter().position(|p| p == id) {
                Some(i) => {
                    self.picked_markers.remove(i);
                }
                None => self.picked_markers.push(id.to_string()),
            }
            self.marks.anchor = Some(id.to_string());
            return;
        }
        let place = |id: &str| rows.iter().position(|r| r.mark.id == id);
        let from = self.marks.anchor.as_deref().and_then(place);
        if let (true, Some(a), Some(b)) = (self.shift, from, place(id)) {
            let run = &rows[a.min(b)..=a.max(b)];
            self.picked_markers = run.iter().map(|r| r.mark.id.clone()).collect();
            return;
        }
        self.marks.anchor = Some(id.to_string());
        self.marks.seen = Some(id.to_string());
        self.picked_markers = vec![id.to_string()];
        let Some(m) = place(id).map(|i| rows[i].mark.clone()) else {
            return;
        };
        // A range's whole length is selected; another marker lets go of the selection, so playback
        // starts from the marker.
        if self.markers_of_file() {
            let rate = f64::from(self.wave.rate);
            let from = f64::from(m.position) * rate;
            let span = (from.round(), (from + f64::from(m.duration) * rate).round());
            self.selection = (m.duration > 0.0).then_some(span);
            self.playhead = m.position;
            self.seek_sound(m.position);
        } else {
            let span = (m.position, m.position + m.duration);
            self.mt_selection = (m.duration > 0.0).then_some(span);
            self.go_to(w, h, m.position);
        }
    }

    /// Takes markers out as one step, of the session or of the open file.
    pub(crate) fn delete_markers(&mut self, ids: &[String]) {
        if !self.markers_of_file() {
            self.picked_markers = ids.to_vec();
            return self.delete_picked_markers();
        }
        let gone: Vec<usize> = ids.iter().filter_map(|i| cue_number(i)).collect();
        let cues = self.wave_doc.as_ref().map(|d| d.cues()).unwrap_or_default();
        let before = cues.len();
        let kept: Vec<_> = cues
            .into_iter()
            .enumerate()
            .filter(|(i, _)| !gone.contains(i))
            .map(|(_, c)| c)
            .collect();
        self.picked_markers.clear();
        let label = rules::delete_label(before - kept.len());
        if kept.len() < before {
            self.put_cues(crate::fx_line::kept(label), kept);
        }
    }

    /// Opens the name of the picked marker for typing, in its row.
    pub(crate) fn rename_picked_marker(&mut self) {
        let [id] = self.picked_markers.as_slice() else {
            return;
        };
        let id = id.clone();
        self.show_panel(ID);
        self.marker_rename(&id);
    }

    fn marker_rename(&mut self, id: &str) {
        let rows = self.marker_rows_all();
        let Some(row) = rows.iter().find(|r| r.mark.id == id) else {
            return;
        };
        if !self.listed_markers().contains(&row.mark.name) {
            self.marks.query.clear();
        }
        self.marks.across = 0.0;
        self.show_marker_row(id);
        let name = row.mark.name.clone();
        self.small.typing = Some((ID, format!("words:name:{id}"), name, true));
    }

    /// Enter, or a press elsewhere, in a field of the panel.
    pub(crate) fn marker_typed(&mut self, what: &str, text: &str) {
        let what = what.trim_start_matches("words:");
        let Some((what, id)) = what.split_once(':') else {
            self.marks.query = text.to_string();
            return;
        };
        let trimmed = text.trim().to_string();
        match what {
            "name" if trimmed.is_empty() => {}
            "name" => match cue_number(id) {
                Some(n) if self.markers_of_file() => {
                    self.cue_menu = Some(n);
                    self.cue_named(&trimmed);
                }
                _ => self.change_marker("Rename Marker", id, |m| m.name = trimmed.clone()),
            },
            "description" => {
                self.change_marker("Marker Description", id, |m| m.description = text.into());
            }
            "url" => match address(text, "link") {
                Ok(t) => self.change_marker("Chapter Link", id, |m| m.url = t.clone()),
                Err(e) => self.chosen = Some(e),
            },
            "image" => match address(text, "picture address") {
                Ok(t) => self.change_marker("Chapter Picture", id, |m| m.image = t.clone()),
                Err(e) => self.chosen = Some(e),
            },
            _ => {}
        }
    }

    /// A double press on a marker's name opens it for typing. False when it is not on one.
    pub(crate) fn marker_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = layout(w, h).markers;
        if !rect.contains(at) {
            return false;
        }
        let act = self.small_form(ID, rect).hit(at).unwrap_or_default();
        if let Some(id) = act.strip_prefix("name:") {
            self.marker_rename(id);
        }
        true
    }

    /// The marker of the row under the pointer.
    pub(crate) fn marker_under(&self, rect: Rect, at: Pos2) -> Option<String> {
        let form = self.small_form(ID, rect);
        let act = form.hit(at)?;
        let id = act
            .strip_prefix("row:")
            .or_else(|| act.strip_prefix("name:"))?;
        Some(id.to_string())
    }

    /// A press on a column's edge or the bar under the table holds it. False for anything else.
    pub(crate) fn marker_held(&mut self, act: &str, at: Pos2) -> bool {
        if let Some(i) = act.strip_prefix("edge:").and_then(|i| i.parse().ok()) {
            self.marks.held = Some(Held::Edge(i, at.x, self.marks.wide(i)));
            return true;
        }
        if act == "across:" {
            self.marks.held = Some(Held::Bar(at.x, self.marks.across));
            return true;
        }
        false
    }

    pub(crate) fn marker_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        match self.marks.held {
            None => return false,
            Some(Held::Edge(i, from, was)) => {
                let mut all: Vec<f32> = (0..COLS.len()).map(|k| self.marks.wide(k)).collect();
                all[i] = (was + at.x - from).round().clamp(COLS[i].1, 900.0);
                self.marks.widths = all;
            }
            Some(Held::Bar(from, was)) => {
                let wide = layout(w, h).markers.width();
                let by = (at.x - from) * self.marks.whole() / wide.max(1.0);
                self.marks.across = was + by;
                self.marks.across = self.table_across(wide);
            }
        }
        true
    }

    pub(crate) fn marker_let_go(&mut self) {
        if let Some(Held::Edge(..)) = self.marks.held.take() {
            let widths = self.marks.widths.clone();
            self.save_value("markers.columns", serde_json::json!(widths));
        }
    }

    pub fn load_marker_columns(&mut self, saved: &serde_json::Value) {
        let list = saved.as_array().filter(|l| l.len() == COLS.len());
        let read = |(i, v): (usize, &serde_json::Value)| {
            Some((v.as_f64()? as f32).clamp(COLS[i].1, 900.0))
        };
        let all = list.and_then(|l| l.iter().enumerate().map(read).collect());
        self.marks.widths = all.unwrap_or_default();
    }

    /// The wheel with Shift held moves the table across.
    pub(crate) fn markers_wheel(&mut self, wide: f32, lines: f32) -> bool {
        if !self.shift {
            return false;
        }
        self.marks.across = self.table_across(wide) - lines;
        self.marks.across = self.table_across(wide);
        true
    }

    /// A marker picked somewhere else, on the ruler say, scrolls into view here.
    pub(crate) fn markers_follow(&mut self) {
        let one = match self.picked_markers.as_slice() {
            [id] => Some(id.clone()),
            _ => None,
        };
        if one != self.marks.seen {
            if let Some(id) = &one {
                self.show_marker_row(id);
            }
            self.marks.seen = one;
        }
    }

    fn show_marker_row(&mut self, id: &str) {
        let rect = self.dock.rect(self.size.0, self.size.1, ID);
        let form = self.small_form(ID, rect);
        let Some(pane) = form.panes.iter().find(|p| p.id == ROWS) else {
            return;
        };
        let high = pane.rect.height();
        let mut top = 0.0;
        for row in self.marker_rows_shown() {
            if row.mark.id == id {
                let now = self.small.scroll.entry(ROWS.into()).or_default();
                *now = now.clamp((top + row.high() - high).clamp(0.0, top), top);
                return;
            }
            top += row.high();
        }
    }
}
