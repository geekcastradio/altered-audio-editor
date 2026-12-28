// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Libraries panel's libraries: which are open and known, their bins and items, and every change
//! to them. A library is kept as the JSON of its `library.json`, which the app's own `library`
//! module reads and writes, so both windows share it. A change is one step of the history. What the
//! panel looks like is in `libs_form.rs`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};

use crate::library_view::{self as rules, Section, ViewState};
use crate::shell::View;

pub const ID: &str = "libraries";
/// Prompts and questions that end here.
pub const PROMPT: &str = "prompt:library:";
pub const ASK: &str = "ask:library:";
/// Where the panel keeps what it remembers, the same places the web interface uses.
#[cfg(all(feature = "media", not(test)))]
const KEYS: [&str; 5] = [
    "libraries.open",
    "libraries.active",
    "libraries.known",
    "libraries.view",
    "libraries.details",
];
/// Larger pictures are not shown in the panel.
const MOST_ART: u64 = 8 * 1024 * 1024;
const READ_ONLY: &str =
    "The Network Library is read only here. Copy its items into a library of yours to change them.";

/// A library that is open.
#[derive(Clone, Debug)]
pub struct Open {
    pub dir: PathBuf,
    pub lib: Arc<Value>,
    /// The shared folder, which is shown and never changed from here.
    pub network: bool,
}

/// A library on the list, open or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub dir: String,
    pub name: String,
    pub color: Option<String>,
}

/// What only the window can do, because it owns the system's dialogs.
#[derive(Debug, Clone, PartialEq)]
pub enum Want {
    Open,
    Find,
    Locate(String),
    AddFiles,
    AddPictures,
    /// A picture for the library itself.
    Art,
    ExportList,
    ImportList,
    ExportNetwork,
    /// Files let go at a place in the window.
    Drop(Vec<PathBuf>, egui::Pos2),
}

/// Items picked up in the list.
#[derive(Clone, Debug)]
pub struct Drag {
    pub from: egui::Pos2,
    pub at: egui::Pos2,
    pub moved: bool,
    /// Let go in place, only this one stays picked.
    pub only: Option<String>,
}

pub struct Panel {
    pub open: Vec<Open>,
    pub active: Option<PathBuf>,
    pub known: Vec<Known>,
    pub view: ViewState,
    pub query: String,
    pub selected: Vec<String>,
    pub(crate) anchor: Option<String>,
    pub details: bool,
    pub focus: bool,
    pub(crate) drag: Option<Drag>,
    /// What the names, tags or bin asked for are about.
    pub(crate) about: Option<String>,
    pub want: Option<Want>,
    /// The connected Network Library, and whether nothing may be added to it.
    pub network: Option<PathBuf>,
    pub network_read_only: bool,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) exporting: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// The Network Library's bins, and what of each the library does not have yet.
    changed: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            open: Vec::new(),
            active: None,
            known: Vec::new(),
            view: ViewState::default(),
            query: String::new(),
            selected: Vec::new(),
            anchor: None,
            details: true,
            focus: false,
            drag: None,
            about: None,
            want: None,
            network: None,
            network_read_only: false,
            #[cfg(all(feature = "media", not(test)))]
            exporting: None,
            changed: false,
        }
    }
}

pub(crate) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

pub(crate) fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

/// The same folder written two ways (slashes, letter case, a slash at the end).
fn same_dir(a: &str, b: &str) -> bool {
    let clean = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_lowercase();
    clean(a) == clean(b)
}

fn last_segment(dir: &str) -> String {
    let mut parts = dir.split(['/', '\\']).filter(|p| !p.is_empty());
    parts.next_back().unwrap_or(dir).to_string()
}

/// Where an item's file is.
pub fn item_path(dir: &Path, item: &Value) -> PathBuf {
    let file = text(item, "file");
    let own = if cfg!(windows) {
        file.to_string()
    } else {
        file.replace('\\', "/")
    };
    // `join` keeps a path that is whole already.
    dir.join(own)
}

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// A folder name for a library called `name`.
fn folder_name(name: &str) -> String {
    let bad = |c: char| "<>:\"/\\|?*".contains(c);
    let words = name.replace(bad, " ");
    let one: Vec<&str> = words.split_whitespace().collect();
    let name = one.join(" ").trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() {
        "Library".into()
    } else {
        name
    }
}

/// Tags from a box where commas part them: trimmed, with none twice.
pub fn parse_tags(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in raw.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !out.iter().any(|o| o.to_lowercase() == t.to_lowercase()) {
            out.push(t.to_string());
        }
    }
    out
}

/// Entries of a list of libraries that can be used, each folder once.
fn sanitize_known(raw: &Value) -> Vec<Known> {
    let mut out: Vec<Known> = Vec::new();
    for e in raw.as_array().into_iter().flatten() {
        let dir = text(e, "dir");
        if dir.trim().is_empty() || out.iter().any(|k| same_dir(&k.dir, dir)) || out.len() >= 500 {
            continue;
        }
        let name = text(e, "name").trim();
        out.push(Known {
            dir: dir.into(),
            name: match name.is_empty() {
                true => last_segment(dir),
                false => name.chars().take(120).collect(),
            },
            color: e["color"]
                .as_str()
                .filter(|c| !c.is_empty())
                .map(Into::into),
        });
    }
    out
}

/// The list of libraries as a file, and one read from a file.
pub fn pack_list(known: &[Known]) -> String {
    let one = |k: &Known| json!({ "dir": k.dir, "name": k.name, "color": k.color });
    let all: Vec<Value> = known.iter().map(one).collect();
    let file = json!({ "format": "altaudio.libraries", "version": 1, "libraries": all });
    serde_json::to_string_pretty(&file).unwrap_or_default() + "\n"
}

pub fn read_list(text_: &str) -> Result<Vec<Known>, String> {
    let raw: Value =
        serde_json::from_str(text_).map_err(|_| "That file is not a library list.".to_string())?;
    if raw["format"] != "altaudio.libraries" {
        return Err("That file is not an Altered Audio library list.".into());
    }
    if raw["version"].as_f64().is_none_or(|v| v > 1.0) {
        return Err(
            "That list was made by a newer version of Altered Audio. Update the app to read it."
                .into(),
        );
    }
    Ok(sanitize_known(&raw["libraries"]))
}

impl Panel {
    pub fn shown(&self) -> Option<&Open> {
        let dir = self.active.as_ref()?;
        self.open.iter().find(|o| o.dir == *dir)
    }

    /// The items the search finds, in the library's order.
    pub fn items(&self, query: &str) -> Vec<&Value> {
        let Some(o) = self.shown() else {
            return Vec::new();
        };
        let finds = |i: &&Value| {
            let mut fields = vec![text(i, "name"), text(i, "notes")];
            fields.extend(list(i, "tags").iter().filter_map(Value::as_str));
            crate::text_rules::matches_words(query, &fields)
        };
        list(&o.lib, "items").iter().filter(finds).collect()
    }

    /// The list as it shows: its sections, and which of them are folded.
    pub fn sections(&self, query: &str) -> (Vec<Section>, Vec<String>) {
        let Some(o) = self.shown() else {
            return Default::default();
        };
        let bin = |c: &Value| rules::Bin {
            id: text(c, "id").into(),
            name: text(c, "name").into(),
            items: list(c, "items")
                .iter()
                .filter_map(|i| i.as_str().map(Into::into))
                .collect(),
            color: c["color"].as_str().map(Into::into),
        };
        let item = |i: &&Value| rules::Item {
            id: text(i, "id").into(),
            name: text(i, "name").into(),
            kind: text(i, "kind").into(),
            added: text(i, "added").into(),
        };
        let bins: Vec<_> = list(&o.lib, "collections").iter().map(bin).collect();
        let items: Vec<_> = self.items(query).iter().map(item).collect();
        let all = rules::arrange(&bins, &items, &self.view);
        let folded = rules::folded_ids(&all, &self.view, !query.trim().is_empty());
        (all, folded)
    }

    pub fn item(&self, id: &str) -> Option<&Value> {
        let all = list(&self.shown()?.lib, "items");
        all.iter().find(|i| text(i, "id") == id)
    }

    /// The picked items, in the library's order.
    pub fn picked(&self) -> Vec<&Value> {
        let Some(o) = self.shown() else {
            return Vec::new();
        };
        let on = |i: &&Value| self.selected.iter().any(|s| s == text(i, "id"));
        list(&o.lib, "items").iter().filter(on).collect()
    }

    /// The picked item, when it is one picture and nothing else.
    pub fn one_picture(&self) -> Option<&Value> {
        let picked = self.picked();
        let one = picked.first().filter(|_| picked.len() == 1);
        one.copied().filter(|i| text(i, "kind") == "image")
    }

    /// Where the picked items' files are.
    /// Where picked items are being dragged, once they moved.
    pub fn dragged_to(&self) -> Option<egui::Pos2> {
        self.drag.as_ref().filter(|d| d.moved).map(|d| d.at)
    }

    pub fn picked_paths(&self) -> Vec<PathBuf> {
        let Some(o) = self.shown() else {
            return Vec::new();
        };
        let all = self.picked();
        all.iter().map(|i| item_path(&o.dir, i)).collect()
    }

    pub(crate) fn bin(&self, id: &str) -> Option<&Value> {
        let all = list(&self.shown()?.lib, "collections");
        all.iter().find(|c| text(c, "id") == id)
    }

    /// Libraries on the list that are not open.
    pub(crate) fn closed(&self) -> Vec<&Known> {
        let open = |k: &&Known| {
            let mut all = self.open.iter();
            all.any(|o| same_dir(&o.dir.to_string_lossy(), &k.dir))
        };
        self.known.iter().filter(|k| !open(k)).collect()
    }

    pub(crate) fn show(&mut self, dir: &Path) {
        self.active = Some(dir.to_path_buf());
        self.selected.clear();
        self.anchor = None;
        self.changed = true;
    }

    fn add_open(&mut self, dir: &Path, lib: Value, network: bool) {
        let name = dir.to_string_lossy().into_owned();
        self.open
            .retain(|o| !same_dir(&o.dir.to_string_lossy(), &name));
        let lib = Arc::new(lib);
        self.open.push(Open {
            dir: dir.to_path_buf(),
            lib: lib.clone(),
            network,
        });
        if !network {
            self.note(&name, &lib);
        }
        self.show(dir);
    }

    /// Keeps a library's folder, name and color on the list.
    fn note(&mut self, dir: &str, lib: &Value) {
        let entry = Known {
            dir: dir.into(),
            name: text(lib, "name").into(),
            color: lib["color"].as_str().map(Into::into),
        };
        match self.known.iter_mut().find(|k| same_dir(&k.dir, dir)) {
            Some(k) => *k = entry,
            None => self.known.push(entry),
        }
        self.changed = true;
    }

    /// Adds entries to the list. How many were new.
    pub fn add_known(&mut self, all: Vec<Known>) -> usize {
        let before = self.known.len();
        for k in all {
            if !self.known.iter().any(|o| same_dir(&o.dir, &k.dir)) {
                self.known.push(k);
            }
        }
        self.changed |= self.known.len() > before;
        self.known.len() - before
    }

    pub fn close(&mut self, dir: &Path) {
        self.open.retain(|o| o.dir != dir);
        if self.active.as_deref() == Some(dir) {
            self.active = self.open.first().map(|o| o.dir.clone());
            self.selected.clear();
        }
        self.changed = true;
    }

    /// Closes a library and takes it off the list. Its folder stays as it is.
    pub fn forget(&mut self, dir: &Path) {
        self.close(dir);
        let name = dir.to_string_lossy();
        self.known.retain(|k| !same_dir(&k.dir, &name));
    }

    /// A change to a library, done or taken back.
    pub(crate) fn put(&mut self, dir: &Path, lib: &Arc<Value>) {
        if let Some(o) = self.open.iter_mut().find(|o| o.dir == dir) {
            o.lib = lib.clone();
        }
        self.note(&dir.to_string_lossy(), lib);
        let there: Vec<&str> = list(lib, "items").iter().map(|i| text(i, "id")).collect();
        self.selected.retain(|s| there.contains(&s.as_str()));
    }

    pub(crate) fn set_view(&mut self, change: impl FnOnce(&mut ViewState)) {
        change(&mut self.view);
        self.changed = true;
    }

    pub(crate) fn toggle_details(&mut self) {
        self.details = !self.details;
        self.changed = true;
    }

    /// What is to be remembered, when it changed.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn take_kept(&mut self) -> Option<Vec<(&'static str, Value)>> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        let own = || self.open.iter().filter(|o| !o.network).map(|o| &o.dir);
        let v = &self.view;
        let known: Vec<Value> = self
            .known
            .iter()
            .map(|k| json!({ "dir": k.dir, "name": k.name, "color": k.color }))
            .collect();
        let active = self.active.as_ref().filter(|a| own().any(|o| o == *a));
        Some(vec![
            (KEYS[0], json!(own().collect::<Vec<_>>())),
            (KEYS[1], json!(active.or_else(|| own().next()))),
            (KEYS[2], json!(known)),
            (
                KEYS[3],
                json!({
                    "groupBy": v.group_by, "sortBy": v.sort_by, "filter": v.filter,
                    "view": v.view, "open": v.open,
                }),
            ),
            (KEYS[4], json!(self.details)),
        ])
    }
}

#[cfg(all(feature = "media", not(test)))]
mod disk {
    use super::*;
    use crate::library::{network, store, Library, LibraryItem};

    pub fn read(dir: &Path) -> Result<Value, String> {
        let lib = store::open(dir).map_err(|e| e.to_string())?;
        serde_json::to_value(lib).map_err(|e| e.to_string())
    }

    pub fn create(dir: &Path, name: &str) -> Result<Value, String> {
        let lib = store::create(dir, name).map_err(|e| e.to_string())?;
        serde_json::to_value(lib).map_err(|e| e.to_string())
    }

    fn library(lib: &Value) -> Result<Library, String> {
        serde_json::from_value(lib.clone()).map_err(|e| e.to_string())
    }

    pub fn save(dir: &Path, lib: &Value) -> Result<(), String> {
        store::save(dir, &library(lib)?).map_err(|e| e.to_string())
    }

    /// Copies files in. The new items, and why others were left out.
    pub fn import(dir: &Path, files: &[PathBuf]) -> Result<(Vec<Value>, Vec<String>), String> {
        let (items, skipped) = store::import(dir, files, true).map_err(|e| e.to_string())?;
        let items = items.iter().filter_map(|i| serde_json::to_value(i).ok());
        let why = |s: &store::Skipped| {
            let name = s.path.file_name().unwrap_or_default().to_string_lossy();
            format!("{name}: {}", s.reason)
        };
        Ok((items.collect(), skipped.iter().map(why).collect()))
    }

    /// How many files of a library no item uses; gone when `really`.
    pub fn clean(dir: &Path, lib: &Value, really: bool) -> Result<usize, String> {
        store::clean_up(dir, &library(lib)?, !really).map_err(|e| e.to_string())
    }

    pub fn scan(dir: &Path) -> Result<(Value, Vec<String>), String> {
        let s = network::scan(dir).map_err(|e| e.to_string())?;
        let lib = serde_json::to_value(s.library).map_err(|e| e.to_string())?;
        let said = |p: &network::Problem| {
            let v = serde_json::to_value(p).unwrap_or_default();
            text(&v, "message").to_string()
        };
        Ok((lib, s.problems.iter().map(said).collect()))
    }

    /// Adds items to the shared folder: how many, and how many it had already or could not read.
    pub fn share(dir: &Path, all: &[(PathBuf, Value)]) -> Result<(usize, usize), String> {
        let mut items: Vec<(PathBuf, LibraryItem)> = Vec::new();
        for (p, i) in all {
            let item = serde_json::from_value(i.clone()).map_err(|e| e.to_string())?;
            items.push((p.clone(), item));
        }
        let r = network::add_items(dir, &items).map_err(|e| e.to_string())?;
        Ok((r.items.len(), r.skipped.len()))
    }

    /// Brings the files still in the cloud onto this computer. What happened, in words.
    pub fn download(dir: &Path) -> Result<String, String> {
        network::download(dir, |_, _| {})
            .map(|(got, failed)| network::downloaded_words(got, &failed))
            .map_err(|e| e.to_string())
    }

    pub fn export(dir: &Path, to: &Path) -> Result<usize, String> {
        network::export(dir, to, |_, _| {})
            .map(|e| e.files)
            .map_err(|e| e.to_string())
    }
}

#[cfg(not(all(feature = "media", not(test))))]
mod disk {
    use super::*;

    const NONE: &str = "This build cannot read libraries.";

    pub fn read(_: &Path) -> Result<Value, String> {
        Err(NONE.into())
    }
    pub fn create(_: &Path, _: &str) -> Result<Value, String> {
        Err(NONE.into())
    }
    pub fn save(_: &Path, _: &Value) -> Result<(), String> {
        Err(NONE.into())
    }
    pub fn import(_: &Path, _: &[PathBuf]) -> Result<(Vec<Value>, Vec<String>), String> {
        Err(NONE.into())
    }
    pub fn clean(_: &Path, _: &Value, _: bool) -> Result<usize, String> {
        Err(NONE.into())
    }
    pub fn scan(_: &Path) -> Result<(Value, Vec<String>), String> {
        Err(NONE.into())
    }
    pub fn share(_: &Path, _: &[(PathBuf, Value)]) -> Result<(usize, usize), String> {
        Err(NONE.into())
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

impl View {
    /// Makes a library called `name` in `root` (or in the usual folder), with the starter bins.
    pub fn new_library(&mut self, name: &str, root: Option<&Path>) {
        let usual = || {
            let cache = crate::taking::cache_root(None)?;
            Some(cache.parent()?.join("Libraries"))
        };
        let Some(root) = root.map(Path::to_path_buf).or_else(usual) else {
            self.chosen = Some("The Documents folder could not be found.".into());
            return;
        };
        let name = Some(name.trim()).filter(|n| !n.is_empty());
        let name = name.unwrap_or("Library");
        let dir = root.join(folder_name(name));
        let made = disk::create(&dir, name).and_then(|mut lib| {
            let bins = crate::pads_bins::missing_starter_bins(&[]);
            lib["collections"] = bins.iter().map(|(n, c)| new_bin(n, *c, &[])).collect();
            disk::save(&dir, &lib)?;
            Ok(lib)
        });
        match made {
            Ok(lib) => self.libs.add_open(&dir, lib, false),
            Err(e) => self.chosen = Some(e),
        }
    }

    /// Opens the library in a folder, or the ones in the folders inside it.
    pub fn open_library(&mut self, dir: &Path) {
        match disk::read(dir) {
            Ok(lib) => self.libs.add_open(dir, lib, false),
            Err(e) => {
                let found = libraries_in(dir);
                match found.len() {
                    0 => self.chosen = Some(e),
                    1 => self.open_library(Path::new(&found[0].dir)),
                    n => {
                        self.libs.add_known(found);
                        self.chosen = Some(format!("Found {n} libraries in that folder and added them to your list. Choose one from the library list."));
                    }
                }
            }
        }
    }

    pub fn find_libraries(&mut self, root: &Path) {
        let found = libraries_in(root);
        let none = found.is_empty();
        let added = self.libs.add_known(found);
        self.chosen = Some(if none {
            "No libraries found in that folder or the folders directly inside it.".into()
        } else if added == 0 {
            "Those libraries are already on your list.".into()
        } else {
            let n = count(added, "library", "libraries");
            format!("Added {n} to your list.")
        });
    }

    /// A library on the list that moved: `dir` is where it is now.
    pub fn locate_library(&mut self, was: &str, dir: &Path) {
        match disk::read(dir) {
            Ok(lib) => {
                self.libs.known.retain(|k| !same_dir(&k.dir, was));
                self.libs.add_open(dir, lib, false);
            }
            Err(e) => self.chosen = Some(e),
        }
    }

    pub fn import_library_list(&mut self, file: &str) {
        self.chosen = Some(match read_list(file) {
            Err(e) => e,
            Ok(all) => {
                let there = |k: &&Known| Path::new(&k.dir).join("library.json").is_file();
                let away = all.iter().filter(|k| !there(k)).count();
                match (self.libs.add_known(all), away) {
                    (0, _) => "Those libraries are already on your list.".into(),
                    (n, 0) => format!("Added {} to your list.", count(n, "library", "libraries")),
                    (n, away) => format!(
                        "Added {} to your list. {} not on this computer yet. Copy the folders over, then choose each from the library list and point to it.",
                        count(n, "library", "libraries"),
                        count(away, "folder is", "folders are"),
                    ),
                }
            }
        });
    }

    /// Changes the library that shows, as one step of the history.
    pub(crate) fn change_library(
        &mut self,
        label: impl Into<String>,
        change: impl FnOnce(&mut Value),
    ) -> bool {
        let Some(o) = self.libs.shown() else {
            self.chosen = Some("Create or open a library first.".into());
            return false;
        };
        if o.network {
            self.chosen = Some(READ_ONLY.into());
            return false;
        }
        let (dir, before) = (o.dir.clone(), o.lib.clone());
        let mut after = (*before).clone();
        change(&mut after);
        if after == *before {
            return false;
        }
        let after = Arc::new(after);
        if let Err(e) = disk::save(&dir, &after) {
            self.chosen = Some(e);
            return false;
        }
        self.libs.put(&dir, &after);
        self.record(crate::edits::Edit::Library {
            dir,
            before,
            after,
            label: crate::fx_line::kept(label.into()),
        });
        true
    }

    /// Writes libraries an undo or a redo put back.
    pub(crate) fn libraries_back(&mut self) {
        for (dir, lib) in std::mem::take(&mut self.master.libraries) {
            match disk::save(&dir, &lib) {
                Ok(()) => self.libs.put(&dir, &lib),
                Err(e) => self.chosen = Some(e),
            }
        }
    }

    /// Copies files into the library that shows, and into a bin of it.
    pub fn add_to_library(&mut self, files: &[PathBuf], bin: Option<&str>) {
        let Some(o) = self.libs.shown() else {
            self.chosen = Some("Create or open a library first.".into());
            return;
        };
        if o.network {
            self.chosen = Some(READ_ONLY.into());
            return;
        }
        let (items, skipped) = match disk::import(&o.dir.clone(), files) {
            Ok(r) => r,
            Err(e) => {
                self.chosen = Some(e);
                return;
            }
        };
        let said = match &skipped[..] {
            [] => None,
            [one] => Some(format!("Skipped {one}")),
            all => Some(format!(
                "Skipped {} files that could not be read.",
                all.len()
            )),
        };
        self.add_items(items, bin, |n| match n {
            1 => "Add to Library".into(),
            n => format!("Add {n} to Library"),
        });
        self.chosen = said.or(self.chosen.take());
    }

    /// Makes a picture file the library's own picture, copied in first when it is not in it. One
    /// step of the history.
    pub fn set_library_art(&mut self, files: &[PathBuf]) {
        const KINDS: &str = "The library's picture can be a PNG or JPEG file.";
        let Some(o) = self.libs.shown() else {
            self.chosen = Some("Create or open a library first.".into());
            return;
        };
        if o.network {
            self.chosen = Some(READ_ONLY.into());
            return;
        }
        let picture = |p: &&PathBuf| {
            let kind = p.extension().and_then(|e| e.to_str()).unwrap_or_default();
            ["png", "jpg", "jpeg"].contains(&kind.to_ascii_lowercase().as_str())
        };
        let Some(file) = files.iter().find(picture) else {
            self.chosen = Some(KINDS.into());
            return;
        };
        if std::fs::metadata(file).is_ok_and(|m| m.len() > MOST_ART) {
            self.chosen = Some("That picture is over 8 MB. Choose a smaller one.".into());
            return;
        }
        let dir = o.dir.clone();
        let here = list(&o.lib, "items").iter();
        let here = here.filter(|i| text(i, "kind") == "image");
        let here = here.filter(|i| item_path(&dir, i) == *file);
        let here = here.map(|i| i["id"].clone()).next();
        let (id, item) = match here {
            Some(id) => (id, None),
            None => match disk::import(&dir, std::slice::from_ref(file)) {
                Ok((mut items, _)) if !items.is_empty() => {
                    let item = items.remove(0);
                    (item["id"].clone(), Some(item))
                }
                Ok((_, skipped)) => {
                    let why = skipped.first().cloned();
                    self.chosen = Some(why.map_or(KINDS.into(), |w| format!("Skipped {w}")));
                    return;
                }
                Err(e) => {
                    self.chosen = Some(e);
                    return;
                }
            },
        };
        self.change_library("Set Library Cover", |lib| {
            push(&mut lib["items"], item);
            lib["cover"] = id;
        });
    }

    fn add_items(&mut self, items: Vec<Value>, bin: Option<&str>, label: impl Fn(usize) -> String) {
        if items.is_empty() {
            return;
        }
        let ids: Vec<String> = items.iter().map(|i| text(i, "id").to_string()).collect();
        let into = ids.clone();
        let done = self.change_library(label(ids.len()), |lib| {
            push(&mut lib["items"], items);
            if let Some(c) = bin.and_then(|b| with_id(&mut lib["collections"], b)) {
                push(&mut c["items"], into.into_iter().map(Value::from));
            }
        });
        if done {
            self.libs.selected = ids;
        }
    }

    /// Files let go on a bin's name.
    pub(crate) fn file_in_bin(&mut self, bin: &str) {
        let ids = self.libs.selected.clone();
        let name = self.libs.bin(bin).map(|b| text(b, "name").to_string());
        let n = ids.len();
        if self.change_library("Add to Bin", |lib| {
            if let Some(c) = with_id(&mut lib["collections"], bin) {
                let have: Vec<Value> = list(c, "items").to_vec();
                let new = ids.into_iter().map(Value::from);
                push(&mut c["items"], new.filter(|i| !have.contains(i)));
            }
        }) {
            let what = count(n, "item", "items");
            self.chosen = Some(format!("Added {what} to {}.", name.unwrap_or_default()));
        }
    }

    pub(crate) fn remove_library_items(&mut self) {
        let ids = self.libs.selected.clone();
        if ids.is_empty() {
            return;
        }
        let label = match ids.len() {
            1 => "Remove from Library".to_string(),
            n => format!("Remove {n} from Library"),
        };
        let gone = |v: &Value| v.as_str().is_some_and(|v| ids.iter().any(|i| i == v));
        self.change_library(label, |lib| {
            retain(&mut lib["items"], |i| !gone(&i["id"]));
            for c in lib["collections"].as_array_mut().into_iter().flatten() {
                retain(&mut c["items"], |i| !gone(i));
            }
            if gone(&lib["cover"]) {
                lib["cover"] = Value::Null;
            }
        });
    }

    /// Changes one item's name, tags, notes or color.
    pub(crate) fn change_item(&mut self, id: &str, key: &'static str, to: Value) {
        let what = match key {
            "name" => "Rename Library Item",
            "tags" => "Edit Tags Library Item",
            "notes" => "Edit Notes Library Item",
            _ => "Set Color Library Item",
        };
        self.change_library(what, |lib| {
            if let Some(i) = with_id(&mut lib["items"], id) {
                i[key] = to;
            }
        });
    }

    /// Adds tags to every picked item, or takes them off.
    pub(crate) fn retag(&mut self, raw: &str, add: bool) {
        let tags = parse_tags(raw);
        let ids = self.libs.selected.clone();
        if tags.is_empty() || ids.is_empty() {
            return;
        }
        let n = tags.len();
        let same = |v: &Value, t: &str| {
            v.as_str()
                .is_some_and(|v| v.to_lowercase() == t.to_lowercase())
        };
        if self.change_library(format!("Edit Tags for {} Items", ids.len()), |lib| {
            for id in &ids {
                let Some(i) = with_id(&mut lib["items"], id) else {
                    continue;
                };
                for t in &tags {
                    let has = list(i, "tags").iter().any(|v| same(v, t));
                    if add && !has {
                        push(&mut i["tags"], [Value::from(t.as_str())]);
                    } else if !add {
                        retain(&mut i["tags"], |v| !same(v, t));
                    }
                }
            }
        }) {
            let what = if add { "Added" } else { "Removed" };
            let (tags, all) = (count(n, "tag", "tags"), ids.len());
            self.chosen = Some(format!("{what} {tags} on {all} items."));
        }
    }

    pub(crate) fn add_bin(&mut self, name: &str, with: &[String]) {
        let name = Some(name.trim()).filter(|n| !n.is_empty());
        let bin = new_bin(name.unwrap_or("Bin"), None, with);
        self.change_library("New Bin", |lib| push(&mut lib["collections"], [bin]));
    }

    /// The starter bins the library does not have yet.
    pub(crate) fn starter_bins(&self) -> Vec<(&'static str, Option<&'static str>)> {
        let Some(o) = self.libs.shown() else {
            return Vec::new();
        };
        let have: Vec<String> = list(&o.lib, "collections")
            .iter()
            .map(|c| text(c, "name").to_string())
            .collect();
        crate::pads_bins::missing_starter_bins(&have)
    }

    pub(crate) fn add_starter_bins(&mut self) {
        let bins = self.starter_bins();
        let label = match bins.len() {
            1 => "New Bin".to_string(),
            n => format!("Add {n} Bins"),
        };
        self.change_library(label, |lib| {
            push(
                &mut lib["collections"],
                bins.iter().map(|(n, c)| new_bin(n, *c, &[])),
            );
        });
    }

    /// Renames, moves, colors or deletes a bin.
    pub(crate) fn change_bin(
        &mut self,
        id: &str,
        label: &str,
        change: impl FnOnce(&mut Vec<Value>, usize),
    ) {
        self.change_library(label, |lib| {
            let Some(all) = lib["collections"].as_array_mut() else {
                return;
            };
            if let Some(n) = all.iter().position(|c| text(c, "id") == id) {
                change(all, n);
            }
        });
    }

    /// The color picked for a bin ("bin:ID"), an item ("item:ID") or the library ("show").
    pub(crate) fn color_library(&mut self, of: &str, color: &str) {
        let to = match color {
            "" => Value::Null,
            c => c.into(),
        };
        match of.split_once(':') {
            Some(("bin", id)) => self.change_bin(id, "Bin Color", |all, n| all[n]["color"] = to),
            Some(("item", id)) => self.change_item(id, "color", to),
            _ => {
                self.change_library("Show Color", |lib| lib["color"] = to);
            }
        }
    }

    pub(crate) fn clean_library(&mut self, really: bool) {
        let Some(o) = self.libs.shown() else {
            return;
        };
        match disk::clean(&o.dir, &o.lib, really) {
            Err(e) => self.chosen = Some(e),
            Ok(0) => self.chosen = Some("Nothing to clean up.".into()),
            Ok(n) if really => {
                let what = count(n, "unused file", "unused files");
                self.chosen = Some(format!("Deleted {what} from the library folder."));
            }
            Ok(n) => {
                let what = count(
                    n,
                    "file in the library folder is",
                    "files in the library folder are",
                );
                let text = format!("{what} not used by any item. Deleting cannot be undone.");
                self.ask_library("clean", "Clean Up Library Folder", &text, "Delete");
            }
        }
    }

    /// Asks before something that cannot be taken back.
    pub(crate) fn ask_library(&mut self, what: &str, title: &str, message: &str, yes: &str) {
        let key = format!("{ASK}{what}:{message}");
        crate::dialogs::ask(&key, title, message, &["Cancel", yes]);
        self.dialog = Some(key);
        self.dialog_fields.clear();
    }

    /// The answer to one of those questions.
    pub(crate) fn library_answer(&mut self, key: &str, yes: bool) {
        self.dialog = None;
        if !yes {
            return;
        }
        let what = key.trim_start_matches(ASK).split(':').next();
        match what {
            Some("clean") => self.clean_library(true),
            Some("forget") => {
                if let Some(o) = self.libs.shown() {
                    let dir = o.dir.clone();
                    self.libs.forget(&dir);
                }
            }
            Some("locate") => {
                self.libs.want = self.libs.about.take().map(Want::Locate);
            }
            _ => {}
        }
    }

    /// A name typed in one of the panel's prompts.
    pub(crate) fn library_typed(&mut self, key: &str, name: &str) {
        let about = self.libs.about.take();
        match key.trim_start_matches(PROMPT) {
            "new" => self.new_library(name, None),
            "rename" if !name.trim().is_empty() => {
                let name = name.trim().to_string();
                self.change_library("Rename Library", |lib| lib["name"] = name.into());
            }
            "bin" => self.add_bin(name, &[]),
            "bin-with" => {
                let ids = self.libs.selected.clone();
                self.add_bin(name, &ids);
            }
            "bin-name" => {
                if let Some(id) = about.filter(|_| !name.trim().is_empty()) {
                    let name = name.trim().to_string();
                    self.change_bin(&id, "Rename Bin", |all, n| all[n]["name"] = name.into());
                }
            }
            _ => {}
        }
    }

    pub(crate) fn open_known(&mut self, dir: &str) {
        match disk::read(Path::new(dir)) {
            Ok(lib) => self.libs.add_open(Path::new(dir), lib, false),
            Err(_) => {
                self.libs.about = Some(dir.to_string());
                let text = format!("The library in {dir} is not there. It may have moved, or its drive is not connected.");
                self.ask_library("locate", "Library Not Found", &text, "Locate...");
            }
        }
    }

    /// Shows the shared folder's library, read only.
    pub(crate) fn open_network(&mut self) {
        let Some(dir) = self.libs.network.clone() else {
            self.chosen = Some(crate::libs_form::NO_NETWORK.into());
            return;
        };
        match disk::scan(&dir) {
            Err(e) => self.chosen = Some(e),
            Ok((lib, problems)) => {
                self.libs.add_open(&dir, lib, true);
                if let Some(first) = problems.first() {
                    let n = count(problems.len(), "file was", "files were");
                    self.chosen = Some(format!("Opened the Network Library. {n} skipped: {first}"));
                }
            }
        }
    }

    /// Copies the picked items into the shared folder. It only ever adds, so it is no undo step.
    pub(crate) fn share_items(&mut self) {
        let (Some(o), Some(to)) = (self.libs.shown(), self.libs.network.clone()) else {
            return;
        };
        let picked = self.libs.picked().into_iter();
        let all: Vec<(PathBuf, Value)> =
            picked.map(|i| (item_path(&o.dir, i), i.clone())).collect();
        match disk::share(&to, &all) {
            Err(e) => self.chosen = Some(e),
            Ok((n, skipped)) => {
                if self.libs.open.iter().any(|o| o.network) {
                    if let Ok((lib, _)) = disk::scan(&to) {
                        let lib = Arc::new(lib);
                        for o in self.libs.open.iter_mut().filter(|o| o.network) {
                            o.lib = lib.clone();
                        }
                    }
                }
                let mut said = match n {
                    0 => "Nothing new was added to the Network Library.".to_string(),
                    n => format!(
                        "Added {} to the Network Library.",
                        count(n, "item", "items")
                    ),
                };
                if skipped > 0 {
                    said += &format!(" {skipped} skipped.");
                }
                self.chosen =
                    Some(said + " Items added to the shared folder cannot be undone here.");
            }
        }
    }

    /// Copies the picked Network Library items into a library of one's own, which remembers where
    /// they came from.
    pub(crate) fn copy_from_network(&mut self, to: &Path) {
        let from: Vec<Value> = self.libs.picked().into_iter().cloned().collect();
        self.copy_shared(from, to);
    }

    /// Asks which of the Network Library's bins to copy into the library that shows.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn pull_from_network(&mut self) {
        use crate::shared_box::{Goes, Line, Shared};
        let (Some(dir), Some(o)) = (self.libs.network.clone(), self.libs.shown()) else {
            return;
        };
        let net = match disk::scan(&dir) {
            Ok((net, _)) => net,
            Err(e) => {
                self.chosen = Some(e);
                return;
            }
        };
        let came = |i: &&Value| i["origin"]["library"] == net["id"];
        let mine = list(&o.lib, "items").iter().filter(came);
        let have: Vec<&Value> = mine.map(|i| &i["origin"]["item"]).collect();
        let there = |id: &&Value| list(&net, "items").iter().any(|i| i["id"] == **id);
        let fresh = |id: &Value| {
            let i = list(&net, "items").iter().find(|i| i["id"] == *id)?;
            let own = match i["origin"]["item"].is_string() {
                true => &i["origin"]["item"],
                false => &i["id"],
            };
            (!have.contains(&own)).then(|| i.clone())
        };
        let bin = |c: &Value| {
            let new: Vec<Value> = list(c, "items").iter().filter_map(fresh).collect();
            let all = list(c, "items").iter().filter(there).count();
            Line {
                name: text(c, "name").to_string(),
                note: match new.len() {
                    0 => "nothing new".into(),
                    n => format!("{n} new of {all}"),
                },
                on: false,
                goes: Goes::Items(new),
            }
        };
        let lines = list(&net, "collections").iter().map(bin).collect();
        let into = Some((o.dir.clone(), text(&o.lib, "name").to_string()));
        self.open_shared(Shared { into, lines });
    }

    pub(crate) fn copy_shared(&mut self, from: Vec<Value>, to: &Path) {
        let Some(dir) = self.libs.network.clone() else {
            return;
        };
        let paths: Vec<PathBuf> = from.iter().map(|i| item_path(&dir, i)).collect();
        match disk::import(to, &paths) {
            Err(e) => self.chosen = Some(e),
            Ok((mut items, _)) => {
                pair(&mut items, &from, &paths);
                self.libs.show(to);
                let n = items.len();
                self.add_items(items, None, |n| match n {
                    1 => "Copy from Network Library".into(),
                    n => format!("Copy {n} from Network Library"),
                });
                self.chosen = Some(format!(
                    "Copied {}. Your copy is yours: removing it never touches the Network Library.",
                    count(n, "item", "items")
                ));
            }
        }
    }

    #[cfg(all(feature = "media", not(test)))]
    /// Reads what the panel remembers when the window starts, and opens the libraries again.
    pub(crate) fn load_libraries(&mut self, all: &std::collections::BTreeMap<String, Value>) {
        if let Some(app) = all.get("app.settings") {
            let dir = app["networkLibraryPath"].as_str().filter(|d| !d.is_empty());
            self.libs.network = dir.map(PathBuf::from);
            self.libs.network_read_only = app["networkLibraryReadOnly"] != false;
        }
        if !self.libs.open.is_empty() {
            return;
        }
        let of = |n: usize| all.get(KEYS[n]).cloned().unwrap_or_default();
        self.libs.view = rules::sanitize_view(&of(3));
        self.libs.details = of(4) != false;
        self.libs.known = sanitize_known(&of(2));
        for dir in of(0)
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            match disk::read(Path::new(dir)) {
                Ok(lib) => self.libs.add_open(Path::new(dir), lib, false),
                // One that is not there now stays on the list.
                Err(_) => {
                    self.libs.add_known(vec![Known {
                        dir: dir.into(),
                        name: last_segment(dir),
                        color: None,
                    }]);
                }
            }
        }
        let first = self.libs.open.first().map(|o| o.dir.clone());
        let was = of(1);
        let was = was.as_str().map(PathBuf::from);
        let was = was.filter(|w| self.libs.open.iter().any(|o| o.dir == *w));
        self.libs.active = was.or(first);
        self.libs.changed = false;
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    /// Keeps what the panel remembers, and says when an export is done.
    pub fn libraries_tick(&mut self) {
        if let Some(keep) = self.libs.take_kept() {
            if let Some(dir) = self.settings_dir.clone() {
                let mut all = crate::session::preferences::load_preferences(&dir);
                all.extend(keep.into_iter().map(|(k, v)| (k.to_string(), v)));
                if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                    self.chosen = Some(format!("The library list was not saved: {e}"));
                }
            }
        }
        let done = self.libs.exporting.as_ref().map(|r| r.try_recv());
        match done {
            Some(Ok(r)) => {
                self.libs.exporting = None;
                self.chosen = Some(r.unwrap_or_else(|e| e));
            }
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => self.libs.exporting = None,
            _ => {}
        }
    }

    /// What to say at the start when copied items have newer versions, found out on another thread.
    pub(crate) fn shared_check(&self) -> Option<Box<dyn FnOnce() -> Option<String> + Send>> {
        use crate::network_updates::{network_update_counts, network_update_notice};
        let dir = self.libs.network.clone()?;
        let own = self.libs.open.iter().filter(|o| !o.network);
        let own: Vec<_> = own.map(|o| library_view(&o.lib)).collect();
        (!own.is_empty()).then(|| {
            Box::new(move || {
                let (net, _) = disk::scan(&dir).ok()?;
                network_update_notice(&network_update_counts(&own, &library_view(&net)))
            }) as Box<dyn FnOnce() -> Option<String> + Send>
        })
    }

    /// Brings the shared files still in the cloud onto this computer, off the window's thread.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn download_network(&mut self) {
        let Some(dir) = self.libs.network.clone() else {
            return;
        };
        if self.libs.exporting.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.libs.exporting = Some(rx);
        self.chosen = Some("Downloading Network Library files...".into());
        std::thread::spawn(move || tx.send(disk::download(&dir)));
    }

    /// Writes the whole shared folder to one file in `to`, off the window's thread.
    pub fn export_network(&mut self, to: &Path) {
        let Some(dir) = self.libs.network.clone() else {
            return;
        };
        let to = to.join("Network Library.aaelib");
        let (tx, rx) = std::sync::mpsc::channel();
        self.libs.exporting = Some(rx);
        self.chosen = Some("Exporting the Network Library...".into());
        std::thread::spawn(move || {
            let done = disk::export(&dir, &to).map(|n| {
                format!("Exported the Network Library: {n} files to Network Library.aaelib. Every version of every item is in it.")
            });
            let _ = tx.send(done);
        });
    }

    /// Items copied from the shared folder that have a newer version there. With none
    /// named it asks which; the ones named are replaced.
    pub(crate) fn update_from_network(&mut self, chosen: &[String]) {
        use crate::network_updates::network_updates;
        let (Some(dir), Some(o)) = (self.libs.network.clone(), self.libs.shown()) else {
            return;
        };
        let (net, _) = match disk::scan(&dir) {
            Ok(n) => n,
            Err(e) => {
                self.chosen = Some(e);
                return;
            }
        };
        let mut all = network_updates(&library_view(&o.lib), &library_view(&net));
        let latest = |id: &str| list(&net, "items").iter().find(|i| text(i, "id") == id);
        if chosen.is_empty() {
            use crate::shared_box::{Goes, Line, Shared};
            let version =
                |i: Option<&Value>| i.map_or(0, |i| i["origin"]["version"].as_u64().unwrap_or(0));
            let own = |id: &str| list(&o.lib, "items").iter().find(|i| text(i, "id") == id);
            let lines = all.iter().map(|u| Line {
                name: own(&u.item).map_or("", |i| text(i, "name")).to_string(),
                note: format!(
                    "version {} to {}",
                    version(own(&u.item)),
                    version(latest(&u.latest))
                ),
                on: false,
                goes: Goes::Newer(u.item.clone()),
            });
            let lines = lines.collect();
            self.open_shared(Shared { into: None, lines });
            return;
        }
        all.retain(|u| chosen.contains(&u.item));
        let from: Vec<Value> = all
            .iter()
            .filter_map(|u| latest(&u.latest))
            .cloned()
            .collect();
        let paths: Vec<PathBuf> = from.iter().map(|i| item_path(&dir, i)).collect();
        let own = o.dir.clone();
        let mut made = match disk::import(&own, &paths) {
            Ok((made, _)) => made,
            Err(e) => {
                self.chosen = Some(e);
                return;
            }
        };
        pair(&mut made, &from, &paths);
        let label = match made.len() {
            1 => "Update from Network Library".to_string(),
            n => format!("Update {n} from Network Library"),
        };
        let n = made.len();
        self.change_library(label, |lib| {
            for u in &all {
                let Some(new) = latest(&u.latest) else {
                    continue;
                };
                let same = |m: &&Value| m["origin"]["item"] == new["origin"]["item"];
                let (Some(m), Some(i)) =
                    (made.iter().find(same), with_id(&mut lib["items"], &u.item))
                else {
                    continue;
                };
                for k in [
                    "file",
                    "copied",
                    "original_path",
                    "sample_rate",
                    "channels",
                    "length",
                    "origin",
                ] {
                    i[k] = m[k].clone();
                }
            }
        });
        self.chosen = Some(format!(
            "Updated {} from the Network Library. Undo puts the old versions back.",
            count(n, "item", "items")
        ));
    }
}

/// A library as the rules for updates read it.
#[cfg(all(feature = "media", not(test)))]
fn library_view(lib: &Value) -> crate::network_updates::LibraryView {
    use crate::network_updates::{ItemView, LibraryView, Origin};
    LibraryView {
        id: text(lib, "id").into(),
        name: text(lib, "name").into(),
        items: list(lib, "items")
            .iter()
            .map(|i| ItemView {
                id: text(i, "id").into(),
                origin: i["origin"].is_object().then(|| Origin {
                    library: text(&i["origin"], "library").into(),
                    item: text(&i["origin"], "item").into(),
                    version: i["origin"]["version"].as_u64().unwrap_or(0),
                    hash: text(&i["origin"], "hash").into(),
                }),
            })
            .collect(),
    }
}

/// Gives imported items the origin of the ones they were copied from, by the path they came from.
fn pair(made: &mut [Value], from: &[Value], paths: &[PathBuf]) {
    for m in made {
        let was = PathBuf::from(text(m, "original_path"));
        if let Some(n) = paths.iter().position(|p| *p == was) {
            if from[n]["origin"].is_object() {
                m["origin"] = from[n]["origin"].clone();
            }
        }
    }
}

fn new_bin(name: &str, color: Option<&str>, items: &[String]) -> Value {
    json!({ "id": id(), "name": name, "items": items, "color": color })
}

fn with_id<'a>(all: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    all.as_array_mut()?.iter_mut().find(|v| text(v, "id") == id)
}

fn push(to: &mut Value, new: impl IntoIterator<Item = Value>) {
    if let Some(a) = to.as_array_mut() {
        a.extend(new);
    }
}

fn retain(of: &mut Value, keep: impl Fn(&Value) -> bool) {
    if let Some(a) = of.as_array_mut() {
        a.retain(keep);
    }
}

/// The libraries in a folder: the folder itself and the ones directly inside it.
fn libraries_in(root: &Path) -> Vec<Known> {
    let mut dirs = vec![root.to_path_buf()];
    let inside = std::fs::read_dir(root).into_iter().flatten().flatten();
    dirs.extend(inside.map(|e| e.path()).filter(|p| p.is_dir()));
    dirs.sort();
    let known = |d: &PathBuf| {
        if !d.join("library.json").is_file() {
            return None;
        }
        // One that is damaged is left out; opening it by hand says why.
        let lib = disk::read(d).ok()?;
        Some(Known {
            dir: d.to_string_lossy().into_owned(),
            name: text(&lib, "name").into(),
            color: lib["color"].as_str().map(Into::into),
        })
    };
    dirs.iter().filter_map(known).collect()
}
