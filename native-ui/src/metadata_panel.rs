// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Metadata panel: the title, artist and other tags of audio files, their cover art, and saved
//! sets of tags. The rules are the app's own (`metadata_rules`), and so is the writing.

use crate::form::{Face, Form};
use crate::metadata_rules::{
    add_paths, base_name, filter_entries, problems, remove_set, upsert_set, Entry, TagSet,
};
use crate::shell::View;
use crate::theme::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SETS_KEY: &str = "metadata.sets";
pub const SET_PROMPT: &str = "prompt:tag-set";
const FIELDS: [(&str, &str); 7] = [
    ("title", "Title"),
    ("artist", "Artist"),
    ("album", "Album"),
    ("year", "Year"),
    ("genre", "Genre"),
    ("track", "Track"),
    ("comment", "Comment"),
];

/// How wide and high the cover art is drawn.
const COVER: f32 = 84.0;

pub type Tags = BTreeMap<String, String>;

#[derive(Clone, Debug, Default)]
pub struct Meta {
    /// Each file with the tags it holds.
    pub files: Vec<(String, Tags)>,
    pub query: String,
    pub selected: Option<String>,
    /// The fields as typed, for the selected file.
    pub draft: Tags,
    /// The cover art in the selected file, as a picture file of its own.
    pub cover: Option<PathBuf>,
    pub sets: Vec<TagSet>,
    pub set: String,
    pub want_files: bool,
    pub want_cover: bool,
    pub sets_changed: bool,
}

fn ends(path: &str, kinds: &[&str]) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, e)| kinds.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

fn takes_tags(path: &str) -> bool {
    ends(
        path,
        &[
            "wav", "wave", "flac", "mp3", "m4a", "mp4", "m4b", "ogg", "opus",
        ],
    )
}

fn takes_cover(path: &str) -> bool {
    ends(path, &["mp3", "flac", "m4a", "mp4", "m4b", "ogg", "opus"])
}

impl Meta {
    pub fn sets_json(&self) -> serde_json::Value {
        self.sets
            .iter()
            .map(|s| serde_json::json!({ "name": s.name, "tags": s.tags }))
            .collect()
    }

    fn chosen_set(&self) -> Option<&TagSet> {
        self.sets.iter().find(|s| s.name == self.set)
    }

    fn shown(&self) -> Vec<String> {
        let one = |t: &Tags, k: &str| t.get(k).cloned();
        let entries: Vec<Entry> = self
            .files
            .iter()
            .map(|(p, t)| Entry {
                path: p.clone(),
                title: one(t, "title"),
                artist: one(t, "artist"),
                album: one(t, "album"),
                genre: one(t, "genre"),
            })
            .collect();
        filter_entries(&entries, &self.query)
            .iter()
            .map(|e| e.path.clone())
            .collect()
    }
}

impl View {
    pub(crate) fn metadata_form(&self, f: &mut Form) {
        let m = &self.meta;
        let w = f.width();
        let b = f.at(0.0, 70.0, 20.0);
        f.button(b, "Add Files...", true, "add:");
        let b = f.at(74.0, 40.0, 20.0);
        f.button(b, "Clear", !m.files.is_empty(), "clear:");
        let b = f.at(118.0, (w - 118.0).max(60.0), 20.0);
        f.field(b, &m.query, "number:query");
        if m.query.is_empty() && !f.is_typing("number:query") {
            let b = f.at(124.0, (w - 130.0).max(50.0), 20.0);
            f.text(
                b,
                "Search files and tags",
                FONT_SIZE_SMALL,
                TEXT_FAINT,
                Face::Plain,
            );
        }
        f.gap(28.0);
        if m.files.is_empty() {
            f.empty("Add audio files to see and edit their tags. WAV, FLAC, MP3, M4A, Ogg and Opus files take tags, and all but WAV can also hold cover art.");
            return;
        }
        let shown = m.shown();
        if shown.is_empty() {
            f.note("No file matches.");
        }
        for p in &shown {
            let row = f.at(0.0, w, 20.0);
            let on = m.selected.as_ref() == Some(p);
            if on {
                f.fill(row, ACCENT);
            }
            f.press(row, &format!("file:{p}"));
            let ink = if on { SURFACE_0 } else { TEXT };
            let b = f.at(6.0, w * 0.5 - 6.0, 20.0);
            f.text(b, base_name(p), FONT_SIZE_SMALL, ink, Face::Plain);
            let tags = m.files.iter().find(|x| x.0 == *p).map(|x| &x.1);
            let one = |k: &str| tags.and_then(|t| t.get(k)).cloned().unwrap_or_default();
            let (title, artist) = (one("title"), one("artist"));
            let dot = if title.is_empty() || artist.is_empty() {
                ""
            } else {
                " · "
            };
            let b = f.at(w * 0.5 + 4.0, w * 0.5 - 8.0, 20.0);
            f.text(
                b,
                &format!("{title}{dot}{artist}"),
                FONT_SIZE_SMALL,
                if on { ink } else { TEXT_FAINT },
                Face::Plain,
            );
            f.gap(20.0);
        }
        f.gap(8.0);
        let Some(path) = &m.selected else {
            self.sets_rows(f, false);
            return;
        };
        let can = takes_tags(path);
        if !can {
            f.note("This kind of file can't take tags here.");
        }
        for (key, label) in FIELDS {
            let b = f.at(0.0, 58.0, 20.0);
            f.text(b, label, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let b = f.at(64.0, w - 64.0, 20.0);
            let now = m.draft.get(key).map_or("", String::as_str);
            if can && key == "comment" {
                let b = f.at(64.0, w - 64.0, 40.0);
                f.area(b, now, "area:comment");
                f.gap(20.0);
            } else if can {
                f.field(b, now, &format!("number:{key}"));
            } else {
                f.text(b, now, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
            }
            f.gap(24.0);
        }
        let wrong = self.tag_problems();
        for p in &wrong {
            let b = f.at(0.0, w, 17.0);
            f.text(b, p, FONT_SIZE_SMALL, DANGER, Face::Plain);
            f.gap(18.0);
        }
        f.note("Filled-in fields are written; fields you empty are removed from the file.");
        f.gap(6.0);
        if takes_cover(path) {
            let b = f.at(0.0, COVER, COVER);
            match &m.cover {
                Some(c) => f.picture(b, c.clone()),
                None => {
                    f.fill(b, SURFACE_0);
                    let b = f.at(16.0, COVER - 16.0, COVER);
                    f.text(b, "No cover", FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
                }
            }
            f.edge(b, BORDER_STRONG);
            f.press(b, "cover:");
            let b = f.at(COVER + 8.0, 96.0, 20.0);
            f.button(b, "Choose Cover...", true, "cover:");
            f.gap(24.0);
            let b = f.at(COVER + 8.0, 56.0, 20.0);
            f.button(b, "Remove", m.cover.is_some(), "uncover:");
            f.gap(COVER - 24.0 + 8.0);
        }
        let b = f.at(0.0, 72.0, 20.0);
        f.button(b, "Save Tags", can && wrong.is_empty(), "save:");
        f.gap(30.0);
        self.sets_rows(f, can);
    }

    fn sets_rows(&self, f: &mut Form, can: bool) {
        let m = &self.meta;
        let w = f.width();
        let set = m.chosen_set().is_some();
        let b = f.at(0.0, 52.0, 20.0);
        f.text(b, "Tag sets", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        let b = f.at(56.0, w - 56.0, 20.0);
        f.pick(b, if set { &m.set } else { "(none)" }, true, "list:sets");
        f.gap(24.0);
        let mut x = 0.0;
        for (label, long, on, act) in [
            ("Fill Fields", 66.0, set && can, "fill:"),
            ("Apply to All", 74.0, set, "all:"),
            ("Save as Set...", 84.0, m.selected.is_some(), "saveset:"),
            ("Delete Set", 66.0, set, "delset:"),
        ] {
            if x + long > w {
                x = 0.0;
                f.gap(24.0);
            }
            let b = f.at(x, long, 20.0);
            f.button(b, label, on, act);
            x += long + 4.0;
        }
        f.gap(24.0);
    }

    fn tag_problems(&self) -> Vec<&'static str> {
        let one = |k: &str| self.meta.draft.get(k).map_or("", String::as_str);
        problems(one("year"), one("track"))
    }

    pub(crate) fn set_rows(&self) -> Vec<(String, String)> {
        std::iter::once(("(none)".to_string(), "set:".to_string()))
            .chain(
                self.meta
                    .sets
                    .iter()
                    .map(|s| (s.name.clone(), format!("set:{}", s.name))),
            )
            .collect()
    }

    pub(crate) fn tag_typed(&mut self, field: &str, text: &str) {
        let field = field.trim_start_matches("area:");
        if field == "query" {
            self.meta.query = text.to_string();
        } else {
            self.meta.draft.insert(field.to_string(), text.to_string());
        }
    }

    pub(crate) fn metadata_act(&mut self, what: &str, rest: &str) {
        match what {
            "add" => self.meta.want_files = true,
            "clear" => {
                self.meta.files.clear();
                self.meta.selected = None;
                self.meta.draft.clear();
                self.meta.cover = None;
            }
            "file" => self.select_tag_file(rest),
            "cover" => self.meta.want_cover = !self.tag_file_open(),
            "uncover" => self.remove_cover(),
            "save" => self.save_tags(),
            "set" => self.meta.set = rest.to_string(),
            "fill" => {
                if let Some(s) = self.meta.chosen_set().cloned() {
                    self.meta.draft.extend(s.tags);
                }
            }
            "all" => self.apply_set(),
            "saveset" => {
                let now = self.meta.set.clone();
                self.ask_text(SET_PROMPT, "Save Tag Set", "Name for this set", "Save", now);
            }
            "delset" => {
                self.meta.sets = remove_set(&self.meta.sets, &self.meta.set);
                self.meta.sets_changed = true;
            }
            _ => {}
        }
    }

    pub fn add_tag_files(&mut self, files: &[PathBuf]) {
        let have: Vec<String> = self.meta.files.iter().map(|f| f.0.clone()).collect();
        let more: Vec<String> = files
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let fresh = add_paths(&have, &more).split_off(have.len());
        let first = fresh.first().cloned();
        for p in fresh {
            let tags = read(Path::new(&p));
            self.meta.files.push((p, tags));
        }
        if let (None, Some(p)) = (&self.meta.selected, first) {
            self.select_tag_file(&p);
        }
    }

    fn select_tag_file(&mut self, path: &str) {
        self.meta.selected = Some(path.to_string());
        self.meta.draft = self
            .meta
            .files
            .iter()
            .find(|f| f.0 == path)
            .map(|f| f.1.clone())
            .unwrap_or_default();
        self.meta.cover = Some(path)
            .filter(|p| takes_cover(p))
            .and_then(|p| cover_of(Path::new(p)));
    }

    /// Writing into a file that is open in the Waveform editor would change it under the editor.
    fn tag_file_open(&mut self) -> bool {
        let path = self.meta.selected.clone().unwrap_or_default();
        self.said_open(&path)
    }

    fn said_open(&mut self, path: &str) -> bool {
        let key = |p: &str| p.replace('\\', "/").to_lowercase();
        let open = self
            .open_file_path()
            .is_some_and(|p| key(&p.to_string_lossy()) == key(path));
        if open {
            self.chosen = Some("That file is open in the Waveform editor. Save and close it first, then edit its tags.".into());
        }
        open
    }

    fn reload_tags(&mut self, path: &str) {
        if let Some(f) = self.meta.files.iter_mut().find(|f| f.0 == path) {
            f.1 = read(Path::new(path));
        }
    }

    fn save_tags(&mut self) {
        let Some(path) = self.meta.selected.clone() else {
            return;
        };
        if !self.tag_problems().is_empty() || self.said_open(&path) {
            return;
        }
        // Every field is written: an empty one takes its tag out of the file.
        let all: Tags = FIELDS
            .iter()
            .map(|(k, _)| {
                let v = self.meta.draft.get(*k).map_or("", |v| v.trim());
                (k.to_string(), v.to_string())
            })
            .collect();
        self.chosen = Some(match write(Path::new(&path), &all) {
            Ok(true) => format!("Tags saved to {}.", base_name(&path)),
            Ok(false) => "Nothing was written: this format can't take tags here.".into(),
            Err(e) => format!("Could not write the tags: {e}"),
        });
        self.reload_tags(&path);
    }

    fn apply_set(&mut self) {
        let Some(set) = self.meta.chosen_set().cloned() else {
            return;
        };
        let (mut done, mut skipped) = (0, 0);
        for path in self
            .meta
            .files
            .iter()
            .map(|f| f.0.clone())
            .collect::<Vec<_>>()
        {
            let ok = takes_tags(&path)
                && !self.said_open(&path)
                && write(Path::new(&path), &set.tags) == Ok(true);
            if ok {
                done += 1;
                self.reload_tags(&path);
            } else {
                skipped += 1;
            }
        }
        if let Some(p) = self.meta.selected.clone() {
            self.select_tag_file(&p);
        }
        self.chosen = Some(format!(
            "Set \"{}\" written to {done} {}{}.",
            set.name,
            if done == 1 { "file" } else { "files" },
            if skipped > 0 {
                format!("; skipped {skipped}")
            } else {
                String::new()
            }
        ));
    }

    pub(crate) fn save_set(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let values = self
            .meta
            .draft
            .iter()
            .map(|(k, v)| (k.clone(), Some(v.clone())))
            .collect();
        let next = upsert_set(&self.meta.sets, name, &values);
        if next == self.meta.sets {
            self.chosen = Some("Fill in at least one field to save a set.".into());
            return;
        }
        self.meta.sets = next;
        self.meta.sets_changed = true;
        self.meta.set = name.to_string();
        self.chosen = Some(format!("Saved the set \"{name}\"."));
    }

    /// Files let go over the cover art: a picture becomes the file's cover. False when they landed
    /// elsewhere.
    pub fn cover_dropped(&mut self, w: f32, h: f32, at: egui::Pos2, files: &[PathBuf]) -> bool {
        let rect = self.dock.rect(w, h, "metadata");
        if !rect.contains(at) {
            return false;
        }
        let form = self.small_form("metadata", rect);
        if !form.hits_of("cover:").is_some_and(|b| b.contains(at)) {
            return false;
        }
        if !self.tag_file_open() {
            let picture = |p: &&PathBuf| ends(&p.to_string_lossy(), &["jpg", "jpeg", "png"]);
            match files.iter().find(picture).cloned() {
                Some(p) => self.set_cover(&p),
                None => {
                    self.chosen = Some("Drop a JPEG or PNG picture to use it as cover art.".into());
                }
            }
        }
        true
    }

    pub fn set_cover(&mut self, picture: &Path) {
        let Some(path) = self.meta.selected.clone() else {
            return;
        };
        self.chosen = Some(match cover(Path::new(&path), Some(picture)) {
            Ok(true) => "Cover art set.".into(),
            Ok(false) => "This format can't hold cover art here.".into(),
            Err(e) => e,
        });
        self.meta.cover = cover_of(Path::new(&path));
    }

    fn remove_cover(&mut self) {
        let Some(path) = self.meta.selected.clone() else {
            return;
        };
        if self.said_open(&path) {
            return;
        }
        self.chosen = Some(match cover(Path::new(&path), None) {
            Ok(_) => "Cover art removed.".into(),
            Err(e) => e,
        });
        self.meta.cover = cover_of(Path::new(&path));
    }
}

#[cfg(all(feature = "media", not(test)))]
mod files {
    use super::Tags;
    use std::path::{Path, PathBuf};

    pub fn read(path: &Path) -> Tags {
        let t = crate::export::tags::read_tags(path);
        let v = serde_json::to_value(t).unwrap_or_default();
        serde_json::from_value(v).unwrap_or_default()
    }

    pub fn write(path: &Path, tags: &Tags) -> Result<bool, String> {
        let v = serde_json::to_value(tags).map_err(|e| e.to_string())?;
        let t: crate::export::tags::Tags = serde_json::from_value(v).map_err(|e| e.to_string())?;
        crate::export::tags::write_tags(path, &t).map_err(|e| e.to_string())
    }

    /// The cover art in `path`, put in a temporary file that the panel can draw. Each picture has
    /// a file of its own, named by what is in it.
    pub fn cover_of(path: &Path) -> Option<PathBuf> {
        use std::hash::{Hash, Hasher};
        let (kind, bytes) = crate::export::cover::read_cover(path)?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut h);
        let dir = std::env::temp_dir().join(format!("aae-covers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok()?;
        let end = if kind.contains("png") { "png" } else { "jpg" };
        let to = dir.join(format!("{:016x}.{end}", h.finish()));
        if !to.exists() {
            std::fs::write(&to, bytes).ok()?;
        }
        Some(to)
    }

    pub fn cover(path: &Path, picture: Option<&Path>) -> Result<bool, String> {
        let image = match picture {
            None => None,
            Some(p) => {
                let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                if size as usize > crate::export::cover::COVER_MAX {
                    return Err("The picture is larger than 8 MB.".into());
                }
                Some(std::fs::read(p).map_err(|e| format!("Could not read the picture: {e}"))?)
            }
        };
        crate::export::cover::write_cover(path, image.as_deref())
            .map_err(|e| format!("Could not write the cover art: {e}"))
    }
}

#[cfg(not(all(feature = "media", not(test))))]
mod files {
    use super::Tags;
    use std::path::{Path, PathBuf};

    pub fn read(_: &Path) -> Tags {
        Tags::new()
    }
    pub fn write(_: &Path, _: &Tags) -> Result<bool, String> {
        Ok(false)
    }
    pub fn cover_of(_: &Path) -> Option<PathBuf> {
        None
    }
    pub fn cover(_: &Path, _: Option<&Path>) -> Result<bool, String> {
        Ok(false)
    }
}
use files::{cover, cover_of, read, write};
