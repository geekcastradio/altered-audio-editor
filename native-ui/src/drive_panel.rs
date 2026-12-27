// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Drive Manager panel (`src/panels/drive-manager`): browse drives and folders, preview audio,
//! and bring files into the Files panel. Folders are listed by the app's own `browse` code, off the
//! window's thread.

use crate::form::{Face, Form};
use crate::shell::{r, View};
use crate::theme::*;
use egui::{Pos2, Rect};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The preferences the web interface keeps the panel's choices under.
pub const FOLDER_KEY: &str = "drive-manager.folder";
pub const AUDIO_ONLY_KEY: &str = "drive-manager.audio-only";
pub const AUTOPLAY_KEY: &str = "drive-manager.autoplay";
pub const ID: &str = "drive-manager";
/// How high a line of the list is.
const ROW: f32 = 20.0;

/// One line of a folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub audio: bool,
    /// When it was last changed, in milliseconds since 1970.
    pub modified: Option<u64>,
}

/// A drive or a common folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub label: String,
    pub path: PathBuf,
}

/// What the picked file is, under the list.
#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub path: PathBuf,
    /// "WAV, PCM 24-bit, 48,000 Hz, Stereo, 1:02.500", or why it cannot be read.
    pub text: Result<String, String>,
    pub seconds: f64,
}

#[derive(Clone, Debug)]
pub struct Drive {
    pub places: Vec<Place>,
    pub folder: PathBuf,
    pub items: Vec<Item>,
    pub selected: BTreeSet<PathBuf>,
    anchor: Option<PathBuf>,
    pub about: Option<About>,
    pub query: String,
    pub error: Option<String>,
    pub audio_only: bool,
    pub autoplay: bool,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    /// A folder to list; the window does it off its own thread.
    pub want: Option<PathBuf>,
    /// Files and folders to bring into the Files panel.
    pub import: Vec<PathBuf>,
    /// A file to start hearing, or an ask to stop.
    pub want_preview: Option<Option<(PathBuf, f64)>>,
    pub playing: Option<PathBuf>,
    /// Seconds into the file that is playing.
    pub position: f64,
    /// Rows held by the pointer, and where it went down.
    pub drag: Option<(Vec<PathBuf>, Pos2)>,
    /// The list has the keyboard.
    pub focus: bool,
    /// The panel's choices changed and are to be saved.
    pub changed: bool,
}

impl Default for Drive {
    fn default() -> Self {
        Self {
            places: Vec::new(),
            folder: PathBuf::new(),
            items: Vec::new(),
            selected: BTreeSet::new(),
            anchor: None,
            about: None,
            query: String::new(),
            error: None,
            audio_only: true,
            autoplay: false,
            back: Vec::new(),
            forward: Vec::new(),
            want: None,
            import: Vec::new(),
            want_preview: None,
            playing: None,
            position: 0.0,
            drag: None,
            focus: false,
            changed: false,
        }
    }
}

impl Drive {
    /// The rows the filter leaves: every word of it is in the name.
    pub fn visible(&self) -> Vec<&Item> {
        let query = self.query.to_lowercase();
        self.items
            .iter()
            .filter(|i| {
                let name = i.name.to_lowercase();
                query.split_whitespace().all(|w| name.contains(w))
            })
            .collect()
    }

    /// Goes to a folder, keeping where it was for Back.
    pub fn open(&mut self, to: PathBuf) {
        if !self.folder.as_os_str().is_empty() && self.folder != to {
            self.back.push(self.folder.clone());
            self.forward.clear();
        }
        self.want = Some(to);
    }

    /// Takes in what a listing found. A folder that cannot be read leaves the one shown.
    pub fn listed(&mut self, folder: PathBuf, found: Result<Vec<Item>, String>) {
        match found {
            Ok(items) => {
                if folder != self.folder {
                    self.selected.clear();
                    self.anchor = None;
                    self.changed = true;
                }
                self.folder = folder;
                self.items = items;
                let there: BTreeSet<&PathBuf> = self.items.iter().map(|i| &i.path).collect();
                self.selected.retain(|p| there.contains(p));
                self.error = None;
            }
            Err(e) => {
                self.error = Some(e);
                if self.folder.as_os_str().is_empty() {
                    self.folder = folder;
                    self.items.clear();
                }
            }
        }
    }

    fn step(&mut self, back: bool) {
        let (from, to) = match back {
            true => (&mut self.back, &mut self.forward),
            false => (&mut self.forward, &mut self.back),
        };
        if let Some(next) = from.pop() {
            to.push(self.folder.clone());
            self.want = Some(next);
        }
    }

    /// The one picked row, when just one is.
    pub fn single(&self) -> Option<&Item> {
        let path = self.selected.first().filter(|_| self.selected.len() == 1)?;
        self.items.iter().find(|i| &i.path == path)
    }

    /// The picked rows in the order they are shown.
    pub fn picked(&self) -> Vec<PathBuf> {
        self.visible()
            .into_iter()
            .filter(|i| self.selected.contains(&i.path) && (i.is_dir || i.audio))
            .map(|i| i.path.clone())
            .collect()
    }

    /// A press on a row: alone, added or taken with Ctrl, or up to it with Shift. A press on a
    /// picked row leaves the others picked, so they can be dragged together.
    pub fn press_row(&mut self, n: usize, ctrl: bool, shift: bool) {
        let paths: Vec<PathBuf> = self.visible().iter().map(|i| i.path.clone()).collect();
        let Some(path) = paths.get(n).cloned() else {
            return;
        };
        let from = self
            .anchor
            .as_ref()
            .and_then(|a| paths.iter().position(|p| p == a));
        match (ctrl, shift, from) {
            (_, true, Some(from)) => {
                if !ctrl {
                    self.selected.clear();
                }
                let (a, b) = (from.min(n), from.max(n));
                self.selected.extend(paths[a..=b].iter().cloned());
                return;
            }
            (true, ..) => {
                if !self.selected.remove(&path) {
                    self.selected.insert(path.clone());
                }
            }
            _ if self.selected.contains(&path) => {}
            _ => {
                self.selected.clear();
                self.selected.insert(path.clone());
            }
        }
        self.anchor = Some(path);
    }

    /// The drive or place the folder is in: the longest that holds it.
    fn place(&self) -> Option<&Place> {
        self.places
            .iter()
            .filter(|p| self.folder.starts_with(&p.path))
            .max_by_key(|p| p.path.components().count())
    }
}

/// A file's size, as the web panel shows it.
fn size_text(bytes: u64) -> String {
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
    match v >= 100.0 {
        true => format!("{v:.0} {unit}"),
        false => format!("{v:.1} {unit}"),
    }
}

/// A day as the list shows it: "Oct 13, 2026", by this computer's clock.
fn date_text(ms: u64) -> String {
    let utc = chrono::DateTime::from_timestamp_millis(ms as i64).unwrap_or_default();
    let here = utc.with_timezone(&chrono::Local);
    here.format("%b %-d, %Y").to_string()
}

#[cfg(all(feature = "media", not(test)))]
/// Seconds as m:ss.mmm, or h:mm:ss.mmm past an hour.
fn length_text(seconds: f64) -> String {
    let ms = (seconds * 1000.0).round() as u64;
    let (s, m, h) = (ms / 1000 % 60, ms / 60_000 % 60, ms / 3_600_000);
    match h {
        0 => format!("{m}:{s:02}.{:03}", ms % 1000),
        _ => format!("{h}:{m:02}:{s:02}.{:03}", ms % 1000),
    }
}

/// Reads what a file is.
#[cfg(all(feature = "media", not(test)))]
pub fn about(path: &Path) -> About {
    match crate::codecs::probe(path) {
        Ok(i) => {
            let seconds = i.length as f64 / f64::from(i.sample_rate.max(1));
            let khz = i.sample_rate;
            let rate = match khz {
                0..=999 => khz.to_string(),
                _ => format!("{},{:03}", khz / 1000, khz % 1000),
            };
            let channels = match i.channels {
                1 => "Mono".to_string(),
                2 => "Stereo".to_string(),
                n => format!("{n} ch"),
            };
            About {
                path: path.to_path_buf(),
                text: Ok(format!(
                    "{}, {}, {rate} Hz, {channels}, {}",
                    i.format,
                    i.codec,
                    length_text(seconds)
                )),
                seconds,
            }
        }
        Err(e) => About {
            path: path.to_path_buf(),
            text: Err(e.to_string()),
            seconds: 0.0,
        },
    }
}

/// Lists a folder with the app's own code.
#[cfg(all(feature = "media", not(test)))]
pub fn list(folder: &Path, audio_only: bool) -> Result<Vec<Item>, String> {
    let found = crate::browse::list_dir(folder, audio_only).map_err(|e| e.to_string())?;
    Ok(found
        .into_iter()
        .map(|e| Item {
            name: e.name,
            path: e.path,
            is_dir: e.is_dir,
            size: e.size,
            audio: e.audio,
            modified: e.modified,
        })
        .collect())
}

/// The drives, then the user's common folders.
#[cfg(all(feature = "media", not(test)))]
pub fn places() -> Vec<Place> {
    let mut all: Vec<Place> = crate::browse::roots()
        .into_iter()
        .map(|l| Place {
            label: l.label,
            path: l.path,
        })
        .collect();
    // As the system names them: any of these can be moved to another drive or to OneDrive.
    let named = [
        ("Home", dirs::home_dir()),
        ("Desktop", dirs::desktop_dir()),
        ("Documents", dirs::document_dir()),
        ("Downloads", dirs::download_dir()),
        ("Music", dirs::audio_dir()),
        ("Videos", dirs::video_dir()),
    ];
    for (label, path) in named {
        if let Some(path) = path.filter(|p| p.is_dir()) {
            all.push(Place {
                label: label.into(),
                path,
            });
        }
    }
    all
}

/// What people call the system's file browser.
pub(crate) const BROWSER: &str = if cfg!(target_os = "windows") {
    "File Explorer"
} else if cfg!(target_os = "macos") {
    "Finder"
} else {
    "your file manager"
};

/// The row that shows a file in it.
pub(crate) const REVEAL: &str = if cfg!(target_os = "windows") {
    "Show in Explorer"
} else if cfg!(target_os = "macos") {
    "Reveal in Finder"
} else {
    "Show in File Manager"
};

impl View {
    /// The panel as the web interface lays it out: three bars, the list, and what the picked
    /// file is under it. Only the list scrolls.
    pub(crate) fn drive_form(&self, f: &mut Form) {
        let d = &self.drive;
        f.y = f.body.min.y + 3.0;
        let w = f.width();
        for (i, (label, on, act)) in [
            ("dm-back", !d.back.is_empty(), "drive:back"),
            ("dm-forward", !d.forward.is_empty(), "drive:forward"),
            ("dm-up", d.folder.parent().is_some(), "drive:up"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = f.at(i as f32 * 25.0, 22.0, 20.0);
            let ink = if on { TEXT_DIM } else { BORDER_STRONG };
            f.icon(b, label, ink, if on { act } else { "" });
        }
        let b = f.at(78.0, w - 78.0, 20.0);
        let place = d.place().map_or("Choose", |p| p.label.as_str());
        f.pick(b, place, !d.places.is_empty(), "list:places");
        f.gap(26.0);
        let b = f.at(0.0, w, 20.0);
        f.field(b, &d.folder.to_string_lossy(), "number:path");
        f.gap(26.0);
        let b = f.at(0.0, 22.0, 20.0);
        let can = d.single().is_some_and(|i| i.audio);
        match (&d.playing, can) {
            (Some(_), _) => f.icon(b, "files5", ACCENT, "drive:stop"),
            (None, true) => f.icon(b, "files6", TEXT_DIM, "drive:play"),
            _ => f.icon(b, "files6", BORDER_STRONG, ""),
        }
        let b = f.at(27.0, 74.0, 20.0);
        f.tick(b, d.autoplay, "Auto-play", "drive:autoplay");
        let b = f.at(103.0, 80.0, 20.0);
        f.tick(b, d.audio_only, "Audio only", "drive:audio");
        let b = f.at(186.0, (w - 186.0).max(40.0), 20.0);
        f.search(b, &d.query, "Filter", "number:query");
        f.gap(26.0);

        let foot = f.body.max.y - 34.0;
        let list = Rect::from_min_max(
            egui::pos2(f.body.min.x, f.y),
            egui::pos2(f.body.max.x, foot.max(f.y + 20.0)),
        );
        let scroll = self.small.scroll.get(ID).copied().unwrap_or(0.0);
        let rows = d.visible();
        f.pane(ID, list, 0.0, scroll, |f| {
            if let Some(e) = &d.error {
                f.note(e);
                f.gap(8.0);
            } else if rows.is_empty() {
                f.empty(match (&d.want, d.query.is_empty(), d.audio_only) {
                    (Some(_), ..) => "Reading...",
                    (None, false, _) => "Nothing matches.",
                    (None, true, true) => "No audio or folders here.",
                    (None, true, false) => "This folder is empty.",
                });
            }
            // A folder can hold thousands of files: only the rows in view are described.
            let first = ((scroll / ROW) as usize).saturating_sub(2);
            let shown = (list.height() / ROW) as usize + 5;
            let top = f.y;
            for (n, item) in rows.iter().enumerate().skip(first).take(shown) {
                f.y = top + n as f32 * ROW;
                self.drive_line(f, n, item);
            }
            f.y = top + rows.len() as f32 * ROW;
        });

        f.y = foot + 3.0;
        let b = f.at(0.0, w, 16.0);
        let single = d.single().filter(|i| i.audio);
        let about = d
            .about
            .as_ref()
            .filter(|a| single.is_some_and(|i| i.path == a.path));
        let (text, colour) = match (single, about) {
            (Some(_), Some(a)) => match &a.text {
                Ok(t) => (t.clone(), TEXT_DIM),
                Err(e) => (e.clone(), DANGER),
            },
            (Some(_), None) => ("Reading...".to_string(), TEXT_DIM),
            _ if d.selected.len() > 1 => (format!("{} selected", d.selected.len()), TEXT_DIM),
            _ => (format!("{} items", rows.len()), TEXT_DIM),
        };
        f.text(b, &text, FONT_SIZE_SMALL, colour, Face::Plain);
        f.gap(19.0);
        if let Some(a) = about.filter(|a| a.seconds > 0.0) {
            let share = match d.playing.as_ref() == Some(&a.path) {
                true => (d.position / a.seconds) as f32,
                false => 0.0,
            };
            let b = f.at(0.0, w, 6.0);
            f.bar(b, share);
            f.press(b.expand2(egui::vec2(0.0, 4.0)), "drive:seek");
        }
    }

    /// One line of the folder.
    fn drive_line(&self, f: &mut Form, n: usize, item: &Item) {
        let d = &self.drive;
        let w = f.width();
        let b = f.at(0.0, w, ROW);
        if d.selected.contains(&item.path) {
            f.fill(b, ACCENT.gamma_multiply(0.45));
        }
        f.fill(r(b.min.x, b.max.y - 1.0, b.max.x, b.max.y), SURFACE_0);
        f.press(b, &format!("drive:row:{n}"));
        let colour = match (item.is_dir || item.audio, d.playing.as_ref()) {
            (_, Some(p)) if p == &item.path => PLAYHEAD,
            (true, _) => TEXT,
            (false, _) => TEXT_FAINT,
        };
        let picked = d.selected.contains(&item.path);
        let quiet = match picked {
            true => egui::Color32::from_rgb(0xe6, 0xf2, 0xfc),
            false => TEXT_DIM,
        };
        let icon = match (item.is_dir, item.audio) {
            (true, _) => "dm-folder",
            (_, true) => "dm-audio",
            _ => "dm-file",
        };
        let at = f.at(4.0, 14.0, ROW);
        f.icon(at, icon, quiet, "");
        // The date goes first, then the size, when the panel is too narrow for a name beside both.
        let (sized, dated) = (w > 230.0, w > 330.0);
        let end = if dated { w - 78.0 } else { w - 4.0 };
        let name = if sized { end - 62.0 } else { end };
        let b = f.at(24.0, (name - 24.0).max(40.0), ROW);
        f.text(b, &item.name, FONT_SIZE, colour, Face::Plain);
        if !item.is_dir && sized {
            let b = f.at(end - 62.0, 58.0, ROW);
            let size = size_text(item.size);
            f.text_right(b, &size, FONT_SIZE_SMALL, quiet, Face::Plain);
        }
        if let Some(ms) = item.modified.filter(|_| dated) {
            let b = f.at(end, 74.0, ROW);
            f.text_right(b, &date_text(ms), FONT_SIZE_SMALL, quiet, Face::Plain);
        }
    }

    fn drive_row(&self, n: usize) -> Option<Item> {
        self.drive.visible().get(n).map(|i| (*i).clone())
    }

    pub(crate) fn drive_act(&mut self, what: &str, rest: &str) {
        let d = &mut self.drive;
        match (what, rest.split_once(':').map_or(rest, |x| x.0)) {
            ("drive", "back") => d.step(true),
            ("drive", "forward") => d.step(false),
            ("drive", "up") => {
                if let Some(up) = d.folder.parent().map(Path::to_path_buf) {
                    d.open(up);
                }
            }
            ("drive", "place") => {
                let place = rest
                    .rsplit(':')
                    .next()
                    .and_then(|n| n.parse::<usize>().ok());
                if let Some(p) = place.and_then(|n| d.places.get(n)) {
                    let to = p.path.clone();
                    d.open(to);
                }
            }
            ("drive", "audio") => {
                d.audio_only = !d.audio_only;
                d.changed = true;
                d.want = Some(d.folder.clone());
            }
            ("drive", "autoplay") => {
                d.autoplay = !d.autoplay;
                d.changed = true;
                if !d.autoplay {
                    d.want_preview = Some(None);
                }
            }
            ("drive", "play") => {
                if let Some(path) = d.single().filter(|i| i.audio).map(|i| i.path.clone()) {
                    d.want_preview = Some(Some((path, 0.0)));
                }
            }
            ("drive", "stop") => d.want_preview = Some(None),
            ("drive", "import") => d.import.extend(d.picked()),
            ("drive", "open") => {
                if let Some(to) = d.single().filter(|i| i.is_dir).map(|i| i.path.clone()) {
                    d.open(to);
                }
            }
            ("drive", "refresh") => d.want = Some(d.folder.clone()),
            #[cfg(all(feature = "media", not(test)))]
            ("drive", "reveal") => {
                if let Some(path) = d.selected.first() {
                    if let Err(e) = crate::file_rows::reveal(path) {
                        self.chosen = Some(e);
                    }
                }
            }
            ("drive", "row") => {
                let n = rest.rsplit(':').next().and_then(|n| n.parse().ok());
                d.focus = true;
                if let Some(n) = n {
                    d.press_row(n, self.ctrl, self.shift);
                }
                if let Some(item) = d.single().filter(|i| d.autoplay && i.audio) {
                    d.want_preview = Some(Some((item.path.clone(), 0.0)));
                }
            }
            _ => {}
        }
    }

    /// A double press on a row: a folder opens, an audio file is brought in.
    pub(crate) fn drive_double(&mut self, w: f32, h: f32, at: egui::Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) {
            return false;
        }
        let act = self.small_form(ID, rect).hit(at);
        let row = act
            .as_deref()
            .and_then(|a| a.strip_prefix("drive:row:"))
            .and_then(|n| n.parse().ok())
            .and_then(|n| self.drive_row(n));
        match row {
            Some(item) if item.is_dir => self.drive.open(item.path),
            Some(item) if item.audio => self.drive.import.push(item.path),
            _ => {}
        }
        true
    }

    /// A press in the panel, before its form has it: the bar plays from where it is pressed, and
    /// a row is held, to be dropped on the session or on Files.
    pub(crate) fn drive_pressed(&mut self, act: &str, under: Option<Rect>, at: Pos2) -> bool {
        if act != "drive:seek" {
            return false;
        }
        let about = self.drive.about.as_ref();
        if let Some((a, b)) = about.zip(under) {
            let share = f64::from(((at.x - b.min.x) / b.width()).clamp(0.0, 1.0));
            self.drive.want_preview = Some(Some((a.path.clone(), share * a.seconds)));
        }
        true
    }

    /// The pointer let go: rows held since a press go to where it is. None when none were dragged.
    pub fn drive_dropped(&mut self, w: f32, h: f32, at: Pos2) -> Option<Vec<PathBuf>> {
        let (rows, from) = self.drive.drag.take()?;
        let away = from.distance(at) > 6.0;
        (away && !self.dock.rect(w, h, ID).contains(at)).then_some(rows)
    }

    /// A right press in the panel: its menu.
    pub(crate) fn drive_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) {
            return false;
        }
        let act = self.small_form(ID, rect).hit(at).unwrap_or_default();
        if let Some(n) = act.strip_prefix("drive:row:").and_then(|n| n.parse().ok()) {
            self.drive.press_row(n, false, false);
        }
        self.drive.focus = true;
        self.open_context("drive", at);
        true
    }

    pub(crate) fn drive_rows(&self) -> Vec<crate::context::Item> {
        use crate::context::Item as Row;
        let d = &self.drive;
        let one = d.single();
        let (label, act) = match d.playing {
            Some(_) => ("Stop Preview", "drive:stop"),
            None => ("Preview", "drive:play"),
        };
        let can = d.playing.is_some() || one.is_some_and(|i| i.audio);
        vec![
            Row::new("Import to Files", "drive:import").on(!d.picked().is_empty()),
            Row {
                shortcut: "Space".into(),
                ..Row::new(label, act).on(can)
            },
            Row::sep(),
            Row::new("Open Folder", "drive:open").on(one.is_some_and(|i| i.is_dir)),
            Row::new(REVEAL, "drive:reveal").on(one.is_some()),
            Row::sep(),
            Row::new("Refresh", "drive:refresh"),
        ]
    }

    /// The list has the keyboard: the arrows step, Enter opens or brings in, Space plays and
    /// Backspace goes up a folder.
    pub(crate) fn drive_key(&mut self, press: &crate::keys::Press) -> bool {
        if !self.drive.focus || press.ctrl || press.alt || press.shift {
            return false;
        }
        match press.key.as_str() {
            "ArrowDown" | "ArrowUp" => self.drive_step(press.key == "ArrowDown"),
            "Enter" => match self.drive.single().cloned() {
                Some(i) if i.is_dir => self.drive.open(i.path),
                Some(i) if i.audio => self.drive.import.push(i.path),
                _ => {}
            },
            "Space" => match self.drive.playing {
                Some(_) => self.drive_act("drive", "stop"),
                None => self.drive_act("drive", "play"),
            },
            "Backspace" => self.drive_act("drive", "up"),
            _ => return false,
        }
        true
    }

    fn drive_step(&mut self, down: bool) {
        let paths: Vec<PathBuf> = self
            .drive
            .visible()
            .iter()
            .map(|i| i.path.clone())
            .collect();
        let Some(last) = paths.len().checked_sub(1) else {
            return;
        };
        let anchor = self.drive.anchor.as_ref();
        let now = anchor.and_then(|a| paths.iter().position(|p| p == a));
        let n = match (now, down) {
            (Some(n), true) => (n + 1).min(last),
            (Some(n), false) => n.saturating_sub(1),
            (None, true) => 0,
            (None, false) => last,
        };
        self.drive.selected.clear();
        self.drive_act("drive", &format!("row:{n}"));
        // The list scrolls so the row shows.
        let (w, h) = self.size;
        let form = self.small_form(ID, self.dock.rect(w, h, ID));
        if let Some(list) = form.panes.iter().find(|p| p.id == ID).map(|p| p.rect) {
            let (top, high) = (n as f32 * ROW, list.height());
            let s = self.small.scroll.entry(ID.to_string()).or_default();
            *s = s.min(top).max(top + ROW - high);
        }
    }

    /// The lines of the Places list.
    pub(crate) fn drive_places(&self) -> Vec<(String, String)> {
        self.drive
            .places
            .iter()
            .enumerate()
            .map(|(n, p)| (p.label.clone(), format!("drive:place:{n}")))
            .collect()
    }

    /// Enter in the path box.
    pub(crate) fn drive_typed(&mut self, what: &str, text: &str) {
        let text = text.trim();
        if what == "path" && !text.is_empty() {
            self.drive.open(PathBuf::from(text));
        }
    }
}
