// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Drive Manager panel (`src/panels/drive-manager`): browse drives and folders, preview audio,
//! and bring files into the Files panel. Folders are listed by the app's own `browse` code, off the
//! window's thread.

use crate::form::{Face, Form};
use crate::shell::View;
use crate::theme::*;
use std::path::{Path, PathBuf};

/// The preferences the web interface keeps the panel's choices under.
pub const FOLDER_KEY: &str = "drive-manager.folder";
pub const AUDIO_ONLY_KEY: &str = "drive-manager.audio-only";
pub const AUTOPLAY_KEY: &str = "drive-manager.autoplay";
pub const ID: &str = "drive-manager";

/// One line of a folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub audio: bool,
}

/// A drive or a common folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub label: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Drive {
    pub places: Vec<Place>,
    pub folder: PathBuf,
    pub items: Vec<Item>,
    pub selected: Option<PathBuf>,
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
    pub want_preview: Option<Option<PathBuf>>,
    pub playing: Option<PathBuf>,
    /// The panel's choices changed and are to be saved.
    pub changed: bool,
}

impl Default for Drive {
    fn default() -> Self {
        Self {
            places: Vec::new(),
            folder: PathBuf::new(),
            items: Vec::new(),
            selected: None,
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
                    self.selected = None;
                    self.changed = true;
                }
                self.folder = folder;
                self.items = items;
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

    fn selected_item(&self) -> Option<&Item> {
        let path = self.selected.as_ref()?;
        self.items.iter().find(|i| &i.path == path)
    }
}

/// A file's size the short way.
fn size_text(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.0} KB", bytes as f64 / 1024.0),
        1_048_576..=1_073_741_823 => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
        _ => format!("{:.2} GB", bytes as f64 / 1_073_741_824.0),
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
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    if let Some(home) = home.map(PathBuf::from) {
        all.push(Place {
            label: "Home".into(),
            path: home.clone(),
        });
        for name in ["Desktop", "Documents", "Downloads", "Music", "Videos"] {
            let path = home.join(name);
            if path.is_dir() {
                all.push(Place {
                    label: name.into(),
                    path,
                });
            }
        }
    }
    all
}

impl View {
    pub(crate) fn drive_form(&self, f: &mut Form) {
        let d = &self.drive;
        let w = f.width();
        let tool = (w - 18.0) / 4.0;
        for (i, (label, on, act)) in [
            ("Back", !d.back.is_empty(), "drive:back"),
            ("Forward", !d.forward.is_empty(), "drive:forward"),
            ("Up", d.folder.parent().is_some(), "drive:up"),
            ("Places", !d.places.is_empty(), "list:places"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = f.at(i as f32 * (tool + 6.0), tool, 24.0);
            f.button(b, label, on, act);
        }
        f.gap(28.0);
        let b = f.at(0.0, w, 24.0);
        f.field(b, &d.folder.to_string_lossy(), "number:path");
        f.gap(28.0);
        let b = f.at(0.0, 110.0, 24.0);
        match d.playing {
            Some(_) => f.button(b, "Stop", true, "drive:stop"),
            None => f.button(
                b,
                "Preview",
                d.selected_item().is_some_and(|i| i.audio),
                "drive:play",
            ),
        }
        let b = f.at(118.0, w - 118.0, 24.0);
        f.button(b, "Import to Files", d.selected.is_some(), "drive:import");
        f.gap(28.0);
        let b = f.at(0.0, w / 2.0, 20.0);
        f.tick(b, d.autoplay, "Auto-play", "drive:autoplay");
        let b = f.at(w / 2.0, w / 2.0, 20.0);
        f.tick(b, d.audio_only, "Audio only", "drive:audio");
        f.gap(24.0);
        let b = f.at(0.0, w, 24.0);
        f.search(b, &d.query, "Filter", "number:query");
        f.gap(30.0);
        if let Some(e) = &d.error {
            f.note(e);
        }
        let rows = d.visible();
        if rows.is_empty() && d.error.is_none() {
            f.empty(match (&d.want, d.query.is_empty(), d.audio_only) {
                (Some(_), _, _) => "Reading...",
                (None, false, _) => "Nothing matches.",
                (None, true, true) => "No audio or folders here.",
                (None, true, false) => "This folder is empty.",
            });
        }
        for (n, item) in rows.iter().enumerate() {
            let b = f.at(0.0, w, 20.0);
            if d.selected.as_ref() == Some(&item.path) {
                f.fill(b, ACCENT.gamma_multiply(0.35));
            }
            f.press(b, &format!("drive:row:{n}"));
            let colour = match (item.is_dir || item.audio, d.playing.as_ref()) {
                (_, Some(p)) if p == &item.path => PLAYHEAD,
                (true, _) => TEXT,
                (false, _) => TEXT_DIM,
            };
            let name = match item.is_dir {
                true => format!("▸ {}", item.name),
                false => item.name.clone(),
            };
            let at = f.at(4.0, (w - 84.0).max(40.0), 20.0);
            f.text(at, &name, FONT_SIZE, colour, Face::Plain);
            if !item.is_dir {
                let at = f.at(0.0, w - 4.0, 20.0);
                f.text_right(
                    at,
                    &size_text(item.size),
                    FONT_SIZE_SMALL,
                    TEXT_DIM,
                    Face::Number,
                );
            }
            f.gap(20.0);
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
                if let Some(path) = d
                    .selected_item()
                    .filter(|i| i.audio)
                    .map(|i| i.path.clone())
                {
                    d.want_preview = Some(Some(path));
                }
            }
            ("drive", "stop") => d.want_preview = Some(None),
            ("drive", "import") => d.import.extend(d.selected.clone()),
            ("drive", "row") => {
                let n = rest.rsplit(':').next().and_then(|n| n.parse().ok());
                let Some(item) = n.and_then(|n| self.drive_row(n)) else {
                    return;
                };
                let d = &mut self.drive;
                d.selected = Some(item.path.clone());
                if d.autoplay && item.audio {
                    d.want_preview = Some(Some(item.path));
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
