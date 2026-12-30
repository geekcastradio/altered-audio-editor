// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Soundboard, Playlist, Review and Properties panels, with the web panels' words and rules
//! (`src/panels/soundboard`, `playlist`, `review`, `properties`). The rules themselves are the
//! app's own Rust ones: `pads_bins`, `playlist` and `review`.

use crate::choices::readout;
use crate::form::{Face, Form};
use crate::multitrack::{DemoClip, DemoMarker, Stretch};
use crate::pads_bins::{sanitize_pads, with_pad, Pad};
use crate::playlist as rules;
use crate::review::{review_counts, review_kind, review_marks, step_mark, ReviewKind};
use crate::shell::{r, Scene, View};
use crate::theme::*;
use egui::{Pos2, Rect};

/// Where the pads are saved, the same place the web interface uses.
pub const PADS_KEY: &str = "soundboard.pads";
/// The panels built here.
pub const BUILT: [&str; 20] = [
    crate::videoops::ID,
    crate::chain_panel::ID,
    crate::batch::ID,
    crate::quickpass::ID,
    crate::time_panel::ID,
    crate::history_panel::ID,
    crate::markers_panel::ID,
    "libraries",
    "drive-manager",
    "audio-fx",
    "sound-types",
    "soundboard",
    "playlist",
    "review",
    "properties",
    "takes",
    "metadata",
    "spectrum-controls",
    "loudness-match",
    "analysis",
];

/// The panel an open list belongs to, the box it hangs from, and its rows with what each does.
pub type OpenList = (&'static str, Rect, Vec<(String, String)>);

/// What these panels remember while the window is open.
#[derive(Clone, Debug, Default)]
pub struct Small {
    pub pads: Vec<Pad>,
    /// The pad waiting for a file to be picked.
    pub want_pad: Option<usize>,
    /// A pad was pressed: its file is to go on the session at the playhead.
    pub play_pad: Option<std::path::PathBuf>,
    /// Pads pressed while the session runs: heard at once, on the timeline after the stop.
    pub sound_pads: Vec<(usize, std::path::PathBuf)>,
    pub hits: Vec<crate::pads_bins::PadHit>,
    pub pads_changed: bool,
    /// The kinds of mark Review shows; none is all of them.
    pub filter: Option<ReviewKind>,
    /// The playlist item that is playing.
    pub playing: Option<usize>,
    /// How far each panel is scrolled.
    pub scroll: std::collections::BTreeMap<String, f32>,
    /// Sections of Properties that were opened or closed by hand.
    pub closed: Vec<String>,
    /// The field being typed in: its panel, what it is, its text, and whether the next letter
    /// replaces it.
    pub typing: Option<(&'static str, String, String, bool)>,
    pub list: Option<OpenList>,
    /// How far an open list is scrolled, in rows, and which one that is of.
    list_at: Option<(Rect, usize)>,
    /// Where the pointer is.
    pub(crate) over: Option<Pos2>,
    /// The slider being dragged.
    pub slide: Option<Rect>,
    /// The slider of an open dialog, by what it asks for.
    pub slide_act: Option<String>,
    /// How many steps the history had, and which it was at, when its panel last followed it.
    pub(crate) stepped: (usize, usize),
}

impl Small {
    /// The first row an open list shows.
    pub(crate) fn list_first(&self, from: Rect, n: usize, h: f32) -> usize {
        let shown = ((list_box(from, n, h).height() - 4.0) / ROW).round() as usize;
        let at = self.list_at.filter(|l| l.0 == from).map_or(0, |l| l.1);
        at.min(n.saturating_sub(shown))
    }

    /// The wheel while a list is open scrolls it, wherever the pointer is. False when none is.
    pub(crate) fn list_wheel(&mut self, h: f32, lines: f32) -> bool {
        let Some((_, from, rows)) = &self.list else {
            return false;
        };
        let now = self.list_first(*from, rows.len(), h);
        let to = match lines > 0.0 {
            true => now.saturating_sub(3),
            false => now + 3,
        };
        self.list_at = Some((*from, to));
        self.list_at = Some((*from, self.list_first(*from, rows.len(), h)));
        true
    }
}

/// Stretch's modes: as the list names them and as the section's head does.
const MODES: [(&str, &str); 3] = [
    ("Off", "Off"),
    ("Real-time", "Real-time"),
    ("Rendered (HQ)", "Rendered"),
];
const TYPES: [&str; 3] = ["Single voice", "Several notes", "Varispeed"];

fn default_open(section: &str) -> bool {
    section == "stretch"
}

/// A number with no zeros it does not need.
fn trimmed(v: f64) -> String {
    let t = format!("{:.2}", v);
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" {
        "0".into()
    } else {
        t.to_string()
    }
}

/// A clip's stretch and pitch as Properties shows them (`clip-props.ts`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Off, real-time or rendered.
    pub mode: usize,
    /// One voice, several notes, or pitch with speed.
    pub kind: usize,
    pub percent: f64,
    pub pitch: f64,
    pub fine: (f64, f64, bool, bool),
}

impl Settings {
    pub fn of(c: &DemoClip) -> Self {
        let fine = (30.0, 40.0, true, true);
        match c.stretch.filter(|_| c.looped.is_none()) {
            None => Self {
                mode: 0,
                kind: 0,
                percent: 100.0,
                pitch: 0.0,
                fine,
            },
            Some(s) => Self {
                mode: if s.rendered { 2 } else { 1 },
                kind: match (s.keep_pitch, s.polyphonic) {
                    (false, _) => 2,
                    (_, true) => 1,
                    _ => 0,
                },
                percent: (s.ratio * 10_000.0).round() / 100.0,
                pitch: if s.keep_pitch { s.pitch } else { 0.0 },
                fine: s.advanced.unwrap_or(fine),
            },
        }
    }

    /// Gives a clip these settings. It keeps the part of the file it plays; its length and fades
    /// follow the stretch.
    pub fn give(&self, c: &mut DemoClip) {
        if c.looped.is_some() {
            return;
        }
        let before = c.ratio();
        let natural = c.natural();
        c.stretch = (self.mode != 0).then(|| {
            let keep = self.kind != 2;
            Stretch {
                ratio: (self.percent / 100.0).clamp(0.25, 4.0),
                keep_pitch: keep,
                pitch: if keep {
                    (self.pitch * 100.0).round() / 100.0
                } else {
                    0.0
                },
                polyphonic: self.kind == 1,
                rendered: self.mode == 2,
                advanced: Some(self.fine),
            }
        });
        let by = c.ratio() / before;
        c.length = natural * c.ratio();
        c.look.fade_in.length = (c.look.fade_in.length * by).min(c.length);
        c.look.fade_out.length =
            (c.look.fade_out.length * by).min(c.length - c.look.fade_in.length);
    }
}

fn plain(m: &DemoMarker) -> rules::Marker {
    rules::Marker {
        id: m.id.clone(),
        name: m.name.clone(),
        position: f64::from(m.position),
        duration: f64::from(m.duration),
    }
}

fn kind_name(k: ReviewKind) -> &'static str {
    match k {
        ReviewKind::Cut => "Cut this",
        ReviewKind::Retake => "Retake",
        ReviewKind::Great => "Great bit",
    }
}

impl View {
    pub(crate) fn plain_markers(&self) -> Vec<rules::Marker> {
        self.master.markers.iter().map(plain).collect()
    }

    /// The panel `id` described for the box `rect`.
    pub fn small_form(&self, id: &str, rect: Rect) -> Form {
        let down = self.small.scroll.get(id).copied().unwrap_or(0.0);
        let mut rect = rect;
        let mut form = self.form_at(id, rect, down);
        // The scroll bar has a place of its own beside what scrolls, as in the browser.
        if form.panes.is_empty() && form.most() > 0.5 {
            rect.max.x -= crate::scroll_bars::ROOM;
            form = self.form_at(id, rect, down);
        }
        // The panel grew, or there is less in it: no further down than there is.
        match form.panes.is_empty() && down > form.most() {
            true => self.form_at(id, rect, form.most()),
            false => form,
        }
    }

    fn form_at(&self, id: &str, rect: Rect, down: f32) -> Form {
        let typing = self
            .small
            .typing
            .as_ref()
            .filter(|t| t.0 == id)
            .map(|t| (t.1.clone(), t.2.clone()));
        let mut f = Form::new(rect, down, typing);
        match id {
            "drive-manager" => self.drive_form(&mut f),
            crate::quickpass::ID => self.quickpass_form(&mut f),
            crate::batch::ID => self.batch_form(&mut f),
            crate::videoops::ID => self.video_form(&mut f),
            crate::chain_panel::ID => self.chain_form(&mut f),
            crate::libs::ID => self.library_form(&mut f),
            crate::markers_panel::ID => self.markers_form(&mut f),
            crate::history_panel::ID => self.history_form(&mut f),
            crate::time_panel::ID => self.time_form(&mut f),
            "soundboard" => self.soundboard(&mut f),
            "playlist" => self.playlist(&mut f),
            "review" => self.review(&mut f),
            "takes" => self.takes_form(&mut f),
            "audio-fx" => self.fx_form(&mut f),
            "sound-types" => self.sound_form(&mut f),
            "metadata" => self.metadata_form(&mut f),
            #[cfg(all(feature = "media", not(test)))]
            "spectrum-controls" => self.spectrum_form(&mut f),
            #[cfg(all(feature = "media", not(test)))]
            "loudness-match" => self.match_form(&mut f),
            #[cfg(all(feature = "media", not(test)))]
            "analysis" => self.analysis_form(&mut f),
            _ => self.properties(&mut f),
        }
        f
    }

    fn soundboard(&self, f: &mut Form) {
        f.note("Press a pad to put its sound on the session at the playhead. Pads are saved with the program, not with a session.");
        f.gap(8.0);
        let w = (f.width() - 12.0) / 3.0;
        for row in 0..3 {
            let mut tools = false;
            for col in 0..3 {
                let i = row * 3 + col;
                let x = col as f32 * (w + 6.0);
                let pad = self.small.pads.get(i).filter(|p| p.path.is_some());
                let b = f.at(x, w, 54.0);
                f.button(b, "", true, &format!("pad:{i}"));
                f.fill(b.shrink(1.0), SURFACE_3);
                let n = f.at(x + 7.0, w - 12.0, 24.0);
                f.text(
                    n.translate(egui::vec2(0.0, 5.0)),
                    &(i + 1).to_string(),
                    FONT_SIZE_SMALL,
                    TEXT_FAINT,
                    Face::Plain,
                );
                f.text(
                    n.translate(egui::vec2(0.0, 25.0)),
                    pad.map_or("Empty", |p| p.label.as_str()),
                    FONT_SIZE,
                    if pad.is_some() { TEXT } else { TEXT_FAINT },
                    Face::Plain,
                );
                if pad.is_some() {
                    tools = true;
                    let half = (w - 4.0) / 2.0;
                    for (k, (name, act)) in [("Change", "change"), ("Clear", "clear")]
                        .iter()
                        .enumerate()
                    {
                        let t = f
                            .at(x + k as f32 * (half + 4.0), half, 18.0)
                            .translate(egui::vec2(0.0, 56.0));
                        f.button(t, name, true, &format!("{act}:{i}"));
                    }
                }
            }
            f.gap(if tools { 80.0 } else { 60.0 });
        }
    }

    fn playlist(&self, f: &mut Form) {
        let markers = self.plain_markers();
        let items = rules::playlist_items(&markers, &self.master.playlist);
        let spare = rules::available(&markers, &self.master.playlist);
        let any = !items.is_empty();
        let on = self.small.playing.is_some() && self.playing;
        let b = f.at(0.0, 60.0, 22.0);
        f.button(b, if on { "Stop" } else { "Play All" }, any, "all");
        let b = f.at(66.0, 88.0, 22.0);
        f.button(b, "Export Each...", any, "each");
        let b = f.at(160.0, (f.width() - 160.0).max(60.0), 22.0);
        f.pick(
            b,
            if spare.is_empty() {
                "No more range markers"
            } else {
                "Add a range..."
            },
            !spare.is_empty(),
            "list:add",
        );
        f.gap(28.0);
        if !any {
            f.para("Add range markers to build a playlist: a highlight reel, a set of promos, or the parts to send a guest. Make a range marker by selecting time and choosing Edit > Markers > Add Range Marker.", TEXT_DIM);
            return;
        }
        for (i, m) in items.iter().enumerate() {
            let row = f.at(0.0, f.width(), 22.0);
            if on && self.small.playing == Some(i) {
                f.fill(row, SURFACE_3);
            }
            f.press(row, &format!("from:{i}"));
            let b = f.at(4.0, 10.0, 22.0);
            f.text(b, "▸", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let shown = self.master.markers.iter().find(|k| k.id == m.id);
            let b = f.at(18.0, 8.0, 8.0).translate(egui::vec2(0.0, 7.0));
            f.fill(b, shown.map_or(TEXT_DIM, DemoMarker::shown_colour));
            let w = f.width();
            let b = f.at(32.0, w - 32.0 - 132.0, 22.0);
            f.text(
                b,
                &format!("{}. {}", i + 1, m.name),
                FONT_SIZE_SMALL,
                TEXT,
                Face::Plain,
            );
            let b = f.at(w - 130.0, 68.0, 22.0);
            f.text_right(b, &readout(m.duration), 11.0, TEXT_DIM, Face::Number);
            for (k, (label, act, on)) in [
                ("↑", "up", i > 0),
                ("↓", "down", i + 1 < items.len()),
                ("×", "out", true),
            ]
            .iter()
            .enumerate()
            {
                let b = f
                    .at(w - 58.0 + k as f32 * 20.0, 18.0, 18.0)
                    .translate(egui::vec2(0.0, 2.0));
                f.button(b, label, *on, &format!("{act}:{}", m.id));
            }
            f.gap(24.0);
        }
        f.gap(4.0);
        let total: f64 = items.iter().map(|m| m.duration).sum();
        f.note(&format!(
            "{} {}, {} in all",
            items.len(),
            if items.len() == 1 { "range" } else { "ranges" },
            readout(total)
        ));
    }

    fn review(&self, f: &mut Form) {
        let markers = self.plain_markers();
        let (cut, retake, great) = review_counts(&markers);
        let marks = review_marks(&markers, self.small.filter);
        let at = f64::from(self.playhead);
        let line = f.toolbar();
        let part = |x: f32, w: f32| r(x, line.min.y, x + w, line.max.y);
        let can = |by| step_mark(&marks, at, by).is_some();
        f.button(part(line.min.x, 46.0), "‹ Prev", can(-1), "prev");
        f.button(part(line.min.x + 50.0, 46.0), "Next ›", can(1), "next");
        let shown = match self.small.filter {
            None => format!("All ({})", cut + retake + great),
            Some(k) => format!(
                "{} ({})",
                kind_name(k),
                match k {
                    ReviewKind::Cut => cut,
                    ReviewKind::Retake => retake,
                    ReviewKind::Great => great,
                }
            ),
        };
        // As wide as its longest choice.
        let wide = 96f32.min(line.width() - 104.0);
        f.pick(part(line.max.x - wide, wide), &shown, true, "list:filter");
        if cut + retake + great == 0 {
            f.gap(8.0);
            f.empty("No marks yet. While you record, drop them with Edit > Markers: Add Cut This Marker (Shift+F6), Add Retake Marker (F6) or Add Great Bit Marker (Ctrl+F6).");
            return;
        }
        if marks.is_empty() {
            f.gap(8.0);
            f.empty("No marks of this kind.");
            return;
        }
        for m in marks {
            let (x0, x1) = (f.body.min.x - 8.0, f.body.max.x + 8.0);
            let row = r(x0, f.y, x1, f.y + 22.0);
            let part = |a: f32, b: f32| r(a, row.min.y, b, row.max.y);
            if self.picked_markers.contains(&m.id) {
                f.fill(row, ACCENT_DIM);
            }
            f.fill(r(x0, row.max.y - 1.0, x1, row.max.y), SURFACE_0);
            f.press(row, &format!("go:{}", m.id));
            let shown = self.master.markers.iter().find(|k| k.id == m.id);
            let b = r(x0 + 6.0, f.y + 6.0, x0 + 16.0, f.y + 16.0);
            f.round(b, 2.0, shown.map_or(TEXT_DIM, DemoMarker::shown_colour));
            let kind = review_kind(&m.name).map_or("", kind_name);
            let b = part(x0 + 22.0, x0 + 92.0);
            f.text(b, kind, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let b = part(x0 + 98.0, x1 - 116.0);
            f.line(b, &m.name, FONT_SIZE_SMALL, TEXT);
            let b = part(x1 - 110.0, x1 - 30.0);
            f.text_right(b, &readout(m.position), 11.0, VALUE, Face::Number);
            let b = part(x1 - 24.0, x1 - 6.0);
            let cross = b.translate(egui::vec2(5.0, 0.0));
            f.text(cross, "×", 14.0, TEXT_DIM, Face::Plain);
            f.press(b, &format!("delete:{}", m.id));
            f.gap(22.0);
        }
    }

    fn properties(&self, f: &mut Form) {
        let picked = self
            .selected_clip
            .filter(|_| self.scene == Scene::Multitrack)
            .and_then(|(i, j)| Some((self.tracks.get(i)?, self.tracks.get(i)?.clips.get(j)?)));
        let Some((track, clip)) = picked else {
            f.note("Select a clip in the Multitrack editor to see its properties.");
            return;
        };
        let b = f.at(0.0, f.width(), 17.0);
        f.text(b, &clip.name, FONT_SIZE_SMALL, TEXT, Face::Strong);
        f.gap(17.0);
        let b = f.at(0.0, f.width(), 17.0);
        let n = self.chosen_clips().len();
        let under = if n > 1 {
            format!("{n} clips selected; changes apply to all of them")
        } else {
            track.name.clone()
        };
        f.text(b, &under, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        f.gap(25.0);
        let file = clip
            .media
            .and_then(|m| self.media.get(m))
            .and_then(|m| m.as_ref());
        f.fact("Start", &readout(f64::from(clip.start)), 78.0);
        f.fact("Length", &readout(f64::from(clip.length)), 78.0);
        f.fact("Natural length", &readout(f64::from(clip.natural())), 78.0);
        f.fact("File", file.map_or("Missing", |w| w.name.as_str()), 78.0);
        let open = |name: &str| self.small.closed.iter().any(|c| c == name) != default_open(name);
        let st = Settings::of(clip);
        let state = match (clip.looped.is_some(), st.mode) {
            (true, _) => "Off",
            (_, m) => MODES[m].1,
        };
        f.head("Stretch", state, open("stretch"), "section:stretch");
        if open("stretch") && clip.looped.is_some() {
            f.note("Looped clips cannot stretch. Turn off Loop Clip first.");
        } else if open("stretch") {
            self.stretch_rows(f, clip, &st);
        }
        #[cfg(all(feature = "media", not(test)))]
        {
            f.head("Remix", &self.remix_state(), open("remix"), "section:remix");
            if open("remix") {
                self.remix_section(f, clip);
            }
            self.source_section(f, !open("channels"));
        }
    }

    fn stretch_rows(&self, f: &mut Form, clip: &DemoClip, st: &Settings) {
        let left = 66.0;
        let row = |f: &mut Form, name: &str| {
            let b = f.at(0.0, left, 22.0);
            f.text(b, name, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        };
        let wide = f.width() - left;
        row(f, "Mode");
        let b = f.at(left, wide, 22.0);
        f.pick(b, MODES[st.mode].0, true, "list:mode");
        f.gap(28.0);
        row(f, "Type");
        let b = f.at(left, wide, 22.0);
        f.pick(b, TYPES[st.kind], true, "list:type");
        f.gap(28.0);
        let number = |f: &mut Form, value: String, unit: &str, act: &str| {
            let b = f.at(left, 72.0, 22.0);
            f.field(b, &value, act);
            let b = f.at(left + 76.0, 80.0, 22.0);
            f.text(b, unit, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            f.gap(28.0);
        };
        row(f, "Stretch");
        number(f, trimmed(st.percent), "%", "number:percent");
        row(f, "Pitch");
        if st.kind == 2 {
            let tone = -12.0 * (st.percent / 100.0).log2();
            let b = f.at(left, wide, 22.0);
            f.text(
                b,
                &format!(
                    "{}{tone:.2} semitones (follows speed)",
                    if tone > 0.0 { "+" } else { "" }
                ),
                FONT_SIZE_SMALL,
                TEXT_FAINT,
                Face::Plain,
            );
            f.gap(28.0);
        } else {
            number(f, trimmed(st.pitch), "semitones", "number:pitch");
        }
        if st.mode != 0 {
            let tuned = st.kind != 2;
            for (k, (label, on, act)) in [
                ("-1 st", tuned, "step:-1"),
                ("+1 st", tuned, "step:1"),
                ("Reset", true, "natural:"),
            ]
            .iter()
            .enumerate()
            {
                let b = f.at(k as f32 * 54.0, 48.0, 22.0);
                f.button(b, label, *on, act);
            }
            f.gap(28.0);
        }
        if let Some(s) = self
            .selection_seconds()
            .filter(|_| !clip.locked && self.chosen_clips().len() == 1)
        {
            let b = f.at(0.0, f.width().min(210.0), 22.0);
            f.button(
                b,
                &format!("Fit to Time Selection ({} s)", trimmed(s)),
                true,
                "fit:",
            );
            f.gap(28.0);
        }
        let fine = self.small.closed.iter().any(|c| c == "fine");
        let b = f.at(0.0, f.width(), 17.0);
        f.text(
            b,
            if fine { "▾ Advanced" } else { "▸ Advanced" },
            FONT_SIZE_SMALL,
            TEXT_DIM,
            Face::Plain,
        );
        f.press(b, "section:fine");
        f.gap(23.0);
        if fine {
            row(f, "Window");
            number(f, trimmed(st.fine.0), "ms", "number:window");
            row(f, "Transients");
            number(f, trimmed(st.fine.1), "", "number:transients");
            for (on, label, act) in [
                (st.fine.2, "Keep voice character", "fine:formants"),
                (st.fine.3, "High precision", "fine:precision"),
            ] {
                let b = f.at(left, wide, 17.0);
                f.tick(b, on, label, act);
                f.gap(22.0);
            }
            f.note("The window changes the sound now; the rest are kept with the clip for files that use them.");
        }
    }

    /// How long the time selection is.
    fn selection_seconds(&self) -> Option<f64> {
        self.mt_selection
            .map(|(a, b)| f64::from((b - a).abs()))
            .filter(|s| *s > 0.0)
    }

    /// Gives the selected clip these settings, as one undo step. Its fades keep their share of it.
    fn set_stretch(&mut self, label: &'static str, next: Settings) {
        self.change_clip(label, |c| next.give(c));
    }

    fn stretch_now(&self) -> Option<Settings> {
        let (i, j) = self.selected_clip?;
        Some(Settings::of(self.tracks.get(i)?.clips.get(j)?))
    }

    /// A number typed in Properties. What is not a number changes nothing.
    fn number_typed(&mut self, what: &str, text: &str) {
        let (Some(v), Some(mut s)) = (crate::dial_input::parse_number(text), self.stretch_now())
        else {
            return;
        };
        match what {
            "percent" if v > 0.0 => s.percent = v.clamp(25.0, 400.0),
            "pitch" => s.pitch = v.clamp(-24.0, 24.0),
            "window" => s.fine.0 = v.clamp(5.0, 200.0),
            "transients" => s.fine.1 = v.clamp(0.0, 100.0),
            _ => return,
        }
        if self.stretch_now() == Some(s) {
            return;
        }
        // A pitch or a length set from Off starts a live stretch.
        if s.mode == 0 && matches!(what, "percent" | "pitch") {
            s.mode = 1;
        }
        self.set_stretch("Clip Stretch", s);
    }

    /// A search box filters as it is typed in; the other fields wait for Enter or a press elsewhere.
    pub(crate) fn small_typed_live(&mut self) {
        if let Some((_id, what, text, _)) = &self.small.typing {
            #[cfg(all(feature = "media", not(test)))]
            if *_id == crate::modal::ID {
                if what == "words:query" {
                    let text = text.clone();
                    self.help_searched(&text);
                }
                return;
            }
            if *_id == crate::markers_panel::ID {
                if what == "words:query" {
                    self.marks.query = text.clone();
                }
                return;
            }
            if what == "number:query" {
                match *_id {
                    crate::drive_panel::ID => self.drive.query = text.clone(),
                    crate::libs::ID => self.libs.query = text.clone(),
                    crate::quick_controls::FILES => {
                        self.quick.query = text.clone();
                        self.quick.down = 0.0;
                    }
                    _ => self.meta.query = text.clone(),
                }
            }
        }
    }

    /// Enter, or a press elsewhere: the typed text is the field's.
    pub fn small_commit(&mut self) {
        let Some((id, what, text, _)) = self.small.typing.take() else {
            return;
        };
        // A dialog's field that was only visited asks for nothing.
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::modal::ID && self.modal_first.take() == Some((what.clone(), text.clone())) {
            return;
        }
        let what = what.trim_start_matches("number:").to_string();
        match id {
            #[cfg(all(feature = "media", not(test)))]
            crate::modal::ID => self.modal_typed(&what, &text),
            #[cfg(all(feature = "media", not(test)))]
            crate::tempo_rows::ID => self.tempo_typed(&what, &text),
            crate::transport_bar::CLOCK => {
                if !self.clock_typed(&text) {
                    self.clock_bad = true;
                    self.small.typing = Some((id, "number:clock".into(), text, false));
                }
            }
            crate::inline::ID => self.inline_done(&text),
            "metadata" => self.tag_typed(&what, &text),
            crate::markers_panel::ID => self.marker_typed(&what, &text),
            crate::quickpass::ID => self.quickpass_typed(&what, &text),
            crate::batch::ID => self.batch_typed(&what, &text),
            crate::videoops::ID => self.set_video_start(&text),
            #[cfg(all(feature = "media", not(test)))]
            crate::spectrum::ID => self.spectrum_typed(&what, &text),
            crate::chain_panel::ID => self.chain_typed(&what, &text),
            crate::time_panel::ID => self.time_typed(&what, &text),
            crate::drive_panel::ID => self.drive_typed(&what, &text),
            crate::libs::ID => self.library_field(&what, &text),
            #[cfg(all(feature = "media", not(test)))]
            crate::live_pages::ID => self.live_page_typed(&what, &text),
            #[cfg(all(feature = "media", not(test)))]
            "loudness-match" => self.match_panel_typed(&what, &text),
            #[cfg(all(feature = "media", not(test)))]
            crate::fx_window::ID => self.fx_typed(&what, &text),
            crate::quick_controls::FILES => self.quick.query = text,
            #[cfg(all(feature = "media", not(test)))]
            "properties" if what == "words:remix" => self.remix_typed(&text),
            #[cfg(all(feature = "media", not(test)))]
            "properties" if what.starts_with("send:") => self.mix_typed(&what[5..], &text),
            _ => self.number_typed(&what, &text),
        }
    }

    /// Escape: the field stays as it was.
    pub fn small_cancel(&mut self) {
        self.small.typing = None;
        self.small.list = None;
    }

    fn properties_act(&mut self, what: &str, rest: &str) {
        let Some(mut s) = self.stretch_now() else {
            return;
        };
        match what {
            "mode" => s.mode = rest.parse().unwrap_or(0).min(2),
            "type" => {
                s.kind = rest.parse().unwrap_or(0).min(2);
                if s.mode == 0 {
                    s.mode = 1;
                }
            }
            "step" => {
                s.pitch = (s.pitch + rest.parse::<f64>().unwrap_or(0.0)).clamp(-24.0, 24.0);
            }
            "natural" => {
                s.percent = 100.0;
                s.pitch = 0.0;
            }
            "fine" if rest == "formants" => s.fine.2 = !s.fine.2,
            "fine" => s.fine.3 = !s.fine.3,
            "fit" => {
                let Some((a, b)) = self.mt_selection else {
                    return;
                };
                let (a, long) = (a.min(b), (b - a).abs());
                if s.mode == 0 {
                    s.mode = 1;
                }
                self.change_clip("Stretch Clip", |c| {
                    s.percent = (f64::from(long) / f64::from(c.natural().max(0.001)) * 100.0)
                        .clamp(25.0, 400.0);
                    s.give(c);
                    c.start = a;
                });
                return;
            }
            _ => return,
        }
        self.set_stretch("Clip Stretch", s);
    }

    /// A press in one of these panels. True when it was in one.
    pub(crate) fn small_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        // An open list takes the press first: a row is picked, anywhere else closes it.
        if let Some((id, from, rows)) = self.small.list.take() {
            let b = list_box(from, rows.len(), h);
            if b.contains(at) {
                let first = self.small.list_first(from, rows.len(), h);
                let n = ((at.y - b.min.y - 2.0) / ROW).max(0.0) as usize + first;
                match rows.get(n.min(rows.len().saturating_sub(1))) {
                    // A heading is no choice: the list stays open.
                    Some((_, act)) if act.is_empty() => self.small.list = Some((id, from, rows)),
                    Some((_, act)) => self.small_act(id, act, w, h),
                    None => {}
                }
            }
            return true;
        }
        #[cfg(all(feature = "media", not(test)))]
        {
            if self.wheel_pressed(w, h, at) || self.space_pressed(w, h, at) {
                return true;
            }
        }
        for id in BUILT {
            let rect = self.dock.rect(w, h, id);
            if !rect.contains(at) {
                continue;
            }
            let form = self.small_form(id, rect);
            if let Some(act) = form.hit(at) {
                if id == crate::libs::ID && self.library_pressed(&act, at) {
                    return true;
                }
                if self.drive_pressed(&act, form.under(at), at) {
                    return true;
                }
                if id == crate::time_panel::ID && self.time_pressed(&act, at) {
                    return true;
                }
                if id == crate::markers_panel::ID && self.marker_held(&act, at) {
                    return true;
                }
                if ["number:", "words:", "area:"]
                    .iter()
                    .any(|k| act.starts_with(k))
                {
                    let now = form.field_text(&act);
                    self.small.typing = Some((id, act, now, true));
                    return true;
                }
                // A slider is set where it is pressed, and follows the pointer until it is let go.
                if act == "amount:" || act == "log:slide" || act == "strength:slide" {
                    self.small.slide = form.under(at);
                    self.small.slide_act = match act.as_str() {
                        "log:slide" => Some("slide:log".into()),
                        "strength:slide" => Some("slide:strength".into()),
                        _ => None,
                    };
                    self.small_slide(at);
                    return true;
                }
                match (act.strip_prefix("list:"), form.under(at)) {
                    (Some(which), Some(from)) => {
                        self.small.list = Some((id, from, self.list_of(which)));
                    }
                    _ => self.small_act(id, &act, w, h),
                }
                if act.starts_with("drive:row:") {
                    self.drive.drag = Some((self.drive.picked(), at));
                }
            }
            return true;
        }
        false
    }

    /// The Amount slider at the pointer. False when none is held.
    pub(crate) fn small_slide(&mut self, at: Pos2) -> bool {
        let Some(b) = self.small.slide else {
            return false;
        };
        let share = ((at.x - b.min.x - 6.0) / (b.width() - 12.0)).clamp(0.0, 1.0);
        #[cfg(all(feature = "media", not(test)))]
        if let Some(what) = self.small.slide_act.clone() {
            use crate::modal::Kind;
            use crate::modal_start::Start;
            let what = what.trim_start_matches("slide:");
            if what == "log" {
                self.spectrum_slid(share);
                return true;
            }
            if what == "strength" {
                self.strength_slid(share);
                return true;
            }
            match self.modal.as_mut().map(|m| &mut m.kind) {
                Some(Kind::Pitch(p)) => p.slid(what, share),
                Some(Kind::Output(o)) => {
                    crate::format_fields::mixed(&mut o.settings.format, what, share);
                }
                Some(Kind::Start(Start::Convert(c))) => {
                    crate::format_fields::mixed(&mut c.format, what, share);
                }
                _ => {}
            }
            return true;
        }
        self.sound_act("amount", "", share);
        true
    }

    /// The rows of a panel's list.
    fn list_of(&self, which: &str) -> Vec<(String, String)> {
        let row = |label: String, act: String| (label, act);
        if let Some(rows) = self.marker_lists(which) {
            return rows;
        }
        if which == "vc-owners" {
            return self.chain_owners();
        }
        if let Some(which) = which.strip_prefix("bc-") {
            return self.batch_lists(which);
        }
        if let Some(which) = which.strip_prefix("qp-") {
            return self.quickpass_lists(which);
        }
        match which {
            "places" => self.drive_places(),
            #[cfg(all(feature = "media", not(test)))]
            "basis" | "target" | "region" => self.match_panel_list(which),
            #[cfg(all(feature = "media", not(test)))]
            "fft" => Self::fft_rows(),
            "mode" => (0..3)
                .map(|i| row(MODES[i].0.into(), format!("mode:{i}")))
                .collect(),
            "type" => (0..3)
                .map(|i| row(TYPES[i].into(), format!("type:{i}")))
                .collect(),
            "filter" => {
                let (c, t, g) = review_counts(&self.plain_markers());
                vec![
                    row(format!("All ({})", c + t + g), "filter:all".into()),
                    row(format!("Cut This ({c})"), "filter:cut".into()),
                    row(format!("Retake ({t})"), "filter:retake".into()),
                    row(format!("Great Bit ({g})"), "filter:great".into()),
                ]
            }
            "sets" => self.set_rows(),
            #[cfg(all(feature = "media", not(test)))]
            "mixes" => self.mix_rows(),
            "presets" => self.sound_presets(),
            _ => {
                let markers = self.plain_markers();
                let spare = rules::available(&markers, &self.master.playlist);
                let mut out = Vec::new();
                if spare.len() > 1 {
                    out.push(row(
                        format!("All range markers ({})", spare.len()),
                        "add-all".into(),
                    ));
                }
                out.extend(spare.iter().map(|m| {
                    row(
                        format!("{} ({})", m.name, readout(m.duration)),
                        format!("add:{}", m.id),
                    )
                }));
                out
            }
        }
    }

    /// The wheel over one of these panels scrolls it.
    pub(crate) fn small_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        if self.space_wheel(w, h, at, lines) {
            return true;
        }
        for id in BUILT {
            let rect = self.dock.rect(w, h, id);
            if rect.contains(at) {
                if id == crate::time_panel::ID && self.time_wheel(rect, at, lines > 0.0) {
                    return true;
                }
                if id == crate::chain_panel::ID && self.chain_wheel(rect, at, lines > 0.0) {
                    return true;
                }
                if id == crate::markers_panel::ID && self.markers_wheel(rect.width(), lines) {
                    return true;
                }
                let form = self.small_form(id, rect);
                // The box under the pointer, or the panel's first, or the panel.
                let under = form.panes.iter().find(|p| p.rect.contains(at));
                let (what, most) = match under.or(form.panes.first()) {
                    Some(p) => (p.id.clone(), p.most),
                    None => (id.to_string(), form.most()),
                };
                let s = self.small.scroll.entry(what).or_default();
                *s = (*s - lines).clamp(0.0, most);
                return true;
            }
        }
        false
    }

    pub fn small_act(&mut self, id: &str, act: &str, w: f32, h: f32) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let n = rest.parse::<usize>().ok();
        if id == crate::fx_line::ID {
            return self.chip_act(act, w, h);
        }
        if id == crate::corner::ID {
            return self.corner_act(act, w, h);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::modal::ID {
            return self.modal_act(act);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::phase_wheel::ID {
            return self.wheel_act(what, rest);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::tempo_rows::ID {
            return self.tempo_act(act);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::auto_acts::ID {
            return self.auto_act(act);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::midi_acts::ID {
            return self.midi_act(act);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::space_panel::ID {
            return self.space_act(act, w, h);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::favs::ID {
            return self.favs_act(act, w, h);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::spectrum::ID {
            return self.spectral_act(act, w, h);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == "loudness-match" {
            return self.match_panel_act(act);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == "analysis" {
            return self.analysis_panel_act(act);
        }
        if id == crate::libs::ID {
            return self.library_act(act);
        }
        if id == crate::chain_panel::ID {
            let at = self.last_at.unwrap_or_default();
            return self.chain_act(act, at);
        }
        if id == crate::videoops::ID {
            return self.video_act(rest);
        }
        if id == crate::batch::ID {
            return self.batch_act(act);
        }
        if id == crate::quickpass::ID {
            return self.quickpass_act(act, w, h);
        }
        if id == crate::markers_panel::ID {
            return self.markers_act(act, w, h);
        }
        if id == crate::history_panel::ID {
            return self.history_act(act);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::live_pages::ID {
            return self.live_page_act(act, None);
        }
        #[cfg(all(feature = "media", not(test)))]
        if id == crate::fx_window::ID {
            return self.fx_does(act, egui::Rect::NOTHING);
        }
        if id == crate::drive_panel::ID {
            return self.drive_act(what, rest);
        }
        if id == crate::row_press::ID {
            match (what, n) {
                ("vis", _) => {
                    let n = rest.trim_end_matches(':').parse().unwrap_or(0);
                    self.vis_load(n);
                }
                ("ws", _) => {
                    self.choose(&format!("Window > Workspace > {rest}"), w, h);
                }
                _ => self.row_act(act),
            }
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if let ("properties", Some(act)) = (id, act.strip_prefix("mix:")) {
            return self.mix_act(act);
        }
        match (id, what) {
            ("soundboard", "pad") => {
                if let Some(i) = n {
                    self.press_pad(i);
                }
            }
            ("soundboard", "change") => self.small.want_pad = n,
            ("soundboard", "clear") => {
                if let Some(i) = n {
                    self.set_pad(i, None);
                }
            }
            ("playlist", "all") => {
                if self.small.playing.is_some() && self.playing {
                    self.small.playing = None;
                    self.press(crate::shell::Transport::Play);
                } else {
                    self.play_item(0);
                }
            }
            ("playlist", "each") => self.want_playlist = true,
            ("playlist", "from") => {
                if let Some(i) = n {
                    self.play_item(i);
                }
            }
            ("playlist", _) => {
                let markers = self.plain_markers();
                let list = &self.master.playlist;
                let spare: Vec<String> = rules::available(&markers, list)
                    .iter()
                    .map(|m| m.id.clone())
                    .collect();
                let (label, next) = match what {
                    "add" => (
                        "Add to Playlist",
                        rules::with_added(&markers, list, &[rest.to_string()]),
                    ),
                    "add-all" => (
                        "Add All to Playlist",
                        rules::with_added(&markers, list, &spare),
                    ),
                    "up" => (
                        "Move in Playlist",
                        rules::with_moved(&markers, list, rest, -1),
                    ),
                    "down" => (
                        "Move in Playlist",
                        rules::with_moved(&markers, list, rest, 1),
                    ),
                    _ => (
                        "Remove from Playlist",
                        rules::with_removed(&markers, list, rest),
                    ),
                };
                self.change_playlist(label, next);
            }
            ("review", "prev" | "next") => {
                let markers = self.plain_markers();
                let marks = review_marks(&markers, self.small.filter);
                let dir = if what == "prev" { -1 } else { 1 };
                let to = step_mark(&marks, f64::from(self.playhead), dir)
                    .and_then(|i| marks.get(i))
                    .map(|m| m.id.clone());
                if let Some(id) = to {
                    self.go_to_marker(&id, w, h);
                }
            }
            ("review", "filter") => {
                self.small.filter = match rest {
                    "cut" => Some(ReviewKind::Cut),
                    "retake" => Some(ReviewKind::Retake),
                    "great" => Some(ReviewKind::Great),
                    _ => None,
                };
            }
            ("review", "go") => self.go_to_marker(rest, w, h),
            ("review", "delete") => {
                let after = self
                    .master
                    .markers
                    .iter()
                    .filter(|m| m.id != rest)
                    .cloned()
                    .collect();
                self.change_markers("Delete Marker", after);
            }
            ("properties", "section") => {
                if let Some(i) = self.small.closed.iter().position(|c| c == rest) {
                    self.small.closed.remove(i);
                } else {
                    self.small.closed.push(rest.to_string());
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            ("properties", "remix") => self.remix_press(rest),
            ("properties", _) => self.properties_act(what, rest),
            ("takes", _) => self.takes_act(what, rest),
            ("audio-fx", _) => self.fx_act(what, rest),
            ("sound-types", _) => self.sound_act(what, rest, 0.0),
            ("metadata", _) => self.metadata_act(what, rest),
            _ => {}
        }
    }

    fn go_to_marker(&mut self, id: &str, w: f32, h: f32) {
        if let Some(t) = self
            .master
            .markers
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.position)
        {
            self.picked_markers = vec![id.to_string()];
            self.go_to(w, h, t);
        }
    }

    /// Pad `i` was pressed: its sound goes on the session, or an empty pad asks for one.
    pub fn press_pad(&mut self, i: usize) {
        match self.small.pads.get(i).and_then(|p| p.path.clone()) {
            None => self.small.want_pad = Some(i),
            Some(_) if self.scene != Scene::Multitrack => {
                self.chosen = Some("Open a session in the Multitrack editor first".into());
            }
            Some(path) if self.playing || self.recording => {
                let at = f64::from(self.playhead.max(0.0));
                crate::pads_bins::add_hit(&mut self.small.hits, i, &path, at);
                self.small.sound_pads.push((i, path.into()));
            }
            Some(path) => self.small.play_pad = Some(path.into()),
        }
    }

    pub fn set_pad(&mut self, i: usize, path: Option<&str>) {
        let pads = if self.small.pads.is_empty() {
            sanitize_pads(&serde_json::Value::Null)
        } else {
            self.small.pads.clone()
        };
        self.small.pads = with_pad(&pads, i, path);
        self.small.pads_changed = true;
    }

    pub fn load_pads(&mut self, saved: &serde_json::Value) {
        self.small.pads = sanitize_pads(saved);
    }

    /// The pads as both interfaces save them.
    pub fn pads_json(&self) -> serde_json::Value {
        self.small
            .pads
            .iter()
            .map(|p| serde_json::json!({ "path": p.path, "label": p.label }))
            .collect()
    }

    /// The Soundboard's menu rows say what each pad holds.
    pub(crate) fn pad_rows(&self, menu: &mut crate::menus::Menu) {
        for row in menu.subs.values_mut().flat_map(|s| &mut s.rows) {
            let Some(n) = row.label.strip_prefix("Pad ").and_then(|r| {
                let n = r.split([' ', ':']).next()?;
                n.parse::<usize>().ok()
            }) else {
                continue;
            };
            let pad = self.small.pads.get(n.wrapping_sub(1));
            row.label = match pad.filter(|p| p.path.is_some()) {
                Some(p) => format!("Pad {n}: {}", p.label),
                None => format!("Pad {n} (empty)"),
            };
        }
    }

    /// The menu rows that belong to these panels. False when `path` is not one.
    pub(crate) fn small_command(&mut self, path: &str) -> bool {
        if let Some(n) = path
            .strip_prefix("Multitrack > Soundboard > Pad ")
            .and_then(|n| {
                n.split(' ')
                    .next()?
                    .trim_end_matches(':')
                    .parse::<usize>()
                    .ok()
            })
        {
            self.press_pad(n.saturating_sub(1));
            return true;
        }
        if self.scene != Scene::Multitrack {
            return false;
        }
        match path {
            "Clip > Time Stretch..." | "clip > Time Stretch..." => {
                if self.stretch_now().is_none() {
                    self.chosen = Some("Select a clip first".into());
                    return true;
                }
                self.small.closed.retain(|c| c != "stretch");
                self.show_panel("properties");
            }
            "Clip > Remove Stretch" | "clip > Remove Stretch" => match self.stretch_now() {
                Some(s) if s.mode != 0 => {
                    let off = Settings { mode: 0, ..s };
                    self.set_stretch("Remove Stretch", off);
                }
                _ => self.chosen = Some("The clip is not stretched".into()),
            },
            _ => return false,
        }
        true
    }

    fn change_playlist(&mut self, label: &'static str, after: Vec<String>) {
        let before = self.master.playlist.clone();
        if before != after {
            self.edit(crate::edits::Edit::Playlist {
                before,
                after,
                label,
            });
        }
    }

    fn play_item(&mut self, i: usize) {
        let markers = self.plain_markers();
        let Some(at) = rules::playlist_items(&markers, &self.master.playlist)
            .get(i)
            .map(|m| m.position)
        else {
            return;
        };
        self.small.playing = Some(i);
        if !self.playing {
            self.playhead = at as f32;
            self.press(crate::shell::Transport::Play);
        } else {
            self.seek_sound(at as f32);
        }
    }

    /// While the playlist plays: past the end of an item it goes to the next, and stops after the
    /// last.
    pub(crate) fn playlist_tick(&mut self) {
        let Some(i) = self.small.playing else { return };
        if !self.playing {
            self.small.playing = None;
            return;
        }
        let markers = self.plain_markers();
        let items = rules::playlist_items(&markers, &self.master.playlist);
        let end = items.get(i).map(|m| m.position + m.duration);
        let next = rules::next_start(&items, i);
        match end {
            Some(end) if f64::from(self.playhead) < end => {}
            Some(_) => match next {
                Some((k, at)) => {
                    self.small.playing = Some(k);
                    self.seek_sound(at as f32);
                }
                None => {
                    self.small.playing = None;
                    self.press(crate::shell::Transport::Play);
                }
            },
            None => self.small.playing = None,
        }
    }
}

pub const ROW: f32 = 20.0;

/// The box of a list with `n` rows hanging from `from`, or standing on it when there is more room
/// over it. A list that fits neither way is as high as the room there is, and scrolls.
pub fn list_box(from: Rect, n: usize, h: f32) -> Rect {
    let high = n as f32 * ROW + 4.0;
    let (over, under) = (from.min.y, h - from.max.y);
    let up = high > under && over > under;
    let room = if up { over } else { under }.max(3.0 * ROW + 4.0);
    let high = high.min(((room - 4.0) / ROW).floor() * ROW + 4.0);
    let top = if up {
        (from.min.y - high).max(0.0)
    } else {
        from.max.y
    };
    r(
        from.min.x,
        top,
        from.max.x.max(from.min.x + 120.0),
        top + high,
    )
}

/// The open list, over everything else.
pub(crate) fn draw_list(p: &crate::shell::P, h: f32, view: &View) {
    let Some((_, from, rows)) = &view.small.list else {
        return;
    };
    let b = list_box(*from, rows.len(), h);
    p.rect(b, SURFACE_2);
    p.outline(b, BORDER_STRONG);
    let shown = ((b.height() - 4.0) / ROW).round() as usize;
    let first = view.small.list_first(*from, rows.len(), h);
    for (i, (label, act)) in rows.iter().skip(first).take(shown).enumerate() {
        let y = b.min.y + 2.0 + i as f32 * ROW;
        let line = r(b.min.x + 1.0, y, b.max.x - 1.0, y + ROW);
        if view.small.over.is_some_and(|o| line.contains(o)) && !act.is_empty() {
            p.rect(line, ACCENT_DIM);
        }
        let ink = if act.is_empty() { TEXT_FAINT } else { TEXT };
        p.text(b.min.x + 6.0, y + 0.5 * ROW, label, FONT_SIZE_SMALL, ink);
    }
    if shown < rows.len() {
        let share = |n: usize| n as f32 / rows.len() as f32 * (b.height() - 2.0);
        let top = b.min.y + 1.0 + share(first);
        p.rect(
            r(b.max.x - 5.0, top, b.max.x - 1.0, top + share(shown)),
            BORDER_STRONG,
        );
    }
}

pub(crate) fn draw(p: &crate::shell::P, w: f32, h: f32, view: &View) {
    #[cfg(all(feature = "media", not(test)))]
    crate::phase_wheel::draw(p, w, h, view);
    #[cfg(all(feature = "media", not(test)))]
    crate::space_panel::draw(p, w, h, view);
    for id in BUILT {
        let rect = view.dock.rect(w, h, id);
        if rect != crate::dock::HIDDEN {
            let form = view.small_form(id, rect);
            form.draw(p, rect);
            view.draw_bars(p, &view.panel_bars(id, &form, rect));
            if id == crate::chain_panel::ID {
                let within = p.p.with_clip_rect(p.p.clip_rect().intersect(rect));
                view.chain_over(&crate::shell::P { p: &within }, rect);
            }
        }
    }
}
