// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Open Recent, kept in the same saved list as the web view, so both show the same entries.

use crate::context::{Item, OpenContext};
use crate::menus::{Kind, Menu, Row};
use crate::shell::View;
use std::path::{Path, PathBuf};

const KEY: &str = "sessions.recent";
const PREFIX: &str = "File > Open Recent > ";
const FIND: &str = "Find Recent File...";
const CLEAR: &str = "Clear Recent Files...";
/// What the menu with the search box is called.
pub(crate) const SEARCH: &str = "recent";
/// The question Clear Recent Files asks.
pub(crate) const CLEAR_KEY: &str = "ask:recent";

/// The session and those of other editors, listed before the audio files.
fn is_session(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            [
                "altaudio",
                "ses",
                "sesx",
                "ptx",
                "rpp",
                "aup3",
                "aup4",
                "aup",
                "otio",
                "fcpxml",
                "dawproject",
                "aaf",
            ]
            .contains(&e.to_ascii_lowercase().as_str())
        })
}

/// The list with `path` first and no second copy of it, cut to `limit`.
pub fn with_first(list: Vec<String>, path: &str, limit: usize) -> Vec<String> {
    let key = |p: &str| p.replace('\\', "/").to_lowercase();
    let mut out = vec![path.to_string()];
    out.extend(list.into_iter().filter(|p| key(p) != key(path)));
    out.truncate(limit.max(1));
    out
}

impl View {
    /// Reads the saved list. Called at the start and after each change.
    pub fn read_recent(&mut self) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        self.recent = crate::session::preferences::load_preferences(&dir)
            .get(KEY)
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
    }

    fn write_recent(&mut self, list: Vec<String>) {
        self.recent = list;
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        let mut all = crate::session::preferences::load_preferences(&dir);
        all.insert(KEY.into(), serde_json::json!(self.recent));
        if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
            self.chosen = Some(format!("Could not save the recent list: {e}"));
        }
    }

    /// Puts a file that was just opened or saved at the top of the list.
    pub fn note_recent(&mut self, path: &Path) {
        // Read again first, so an entry made elsewhere is not lost.
        self.read_recent();
        let limit = self
            .settings_dir
            .as_ref()
            .and_then(|d| {
                crate::session::preferences::load_preferences(d)
                    .get("app.settings")?
                    .get("recentCount")?
                    .as_u64()
            })
            .map_or(10, |n| n.min(20) as usize);
        let list = with_first(
            std::mem::take(&mut self.recent),
            &path.to_string_lossy(),
            limit,
        );
        self.write_recent(list);
    }

    /// Fills the Open Recent submenu with the saved entries, sessions first.
    pub(crate) fn fill_recent(&self, menu: &mut Menu) {
        if menu.label != "File" || self.recent.is_empty() {
            return;
        }
        let keys: Vec<String> = menu.subs.keys().cloned().collect();
        let Some(key) = keys
            .into_iter()
            .find(|k| menu.sub_path(k).ends_with("Open Recent"))
        else {
            return;
        };
        let Some(sub) = menu.subs.get_mut(&key) else {
            return;
        };
        let Some(template) = sub.rows.iter().find(|r| r.kind == Kind::Item).cloned() else {
            return;
        };
        let (sessions, files) = self.recent_in_order();
        let line = Row {
            kind: Kind::Sep,
            h: 1.0,
            label: String::new(),
            shortcut: String::new(),
            ..template.clone()
        };
        let mut rows = Vec::new();
        let mut y = 5.0;
        let mut put = |label: Option<String>| {
            let row = match label {
                Some(label) => Row {
                    label,
                    kind: Kind::Item,
                    disabled: false,
                    y,
                    ..template.clone()
                },
                None => Row {
                    y: y + 4.0,
                    ..line.clone()
                },
            };
            y += if row.kind == Kind::Sep { 9.0 } else { row.h };
            rows.push(row);
        };
        put(Some(FIND.into()));
        put(Some(CLEAR.into()));
        // Numbered as in the normal view, so a number typed goes to its row.
        let mut n = 0;
        for list in [sessions, files] {
            if list.is_empty() {
                continue;
            }
            put(None);
            for path in list {
                n += 1;
                put(Some(format!("{n} {path}")));
            }
        }
        sub.h = y + 5.0;
        sub.rows = rows;
    }

    /// The saved entries: sessions, then audio files, each with the newest first.
    fn recent_in_order(&self) -> (Vec<&String>, Vec<&String>) {
        self.recent.iter().partition(|p| is_session(p))
    }

    /// What the search in Find Recent File finds; every entry when nothing is typed.
    pub(crate) fn recent_found(&self, query: &str) -> Vec<Item> {
        let low = query.to_lowercase();
        let (sessions, files) = self.recent_in_order();
        let fits = |p: &&&String| {
            let path = p.to_lowercase();
            low.split_whitespace().all(|w| path.contains(w))
        };
        let row = |p: &String| Item::new(p, &format!("menu:{PREFIX}{p}"));
        let all = sessions.iter().chain(&files).filter(fits);
        all.map(|p| row(p)).collect()
    }

    /// The file of an Open Recent row, by the row's path in the menus. None for the rows that are
    /// commands.
    pub(crate) fn recent_entry(&self, path: &str) -> Option<String> {
        let (n, file) = path.strip_prefix(PREFIX)?.split_once(' ')?;
        n.parse::<usize>().ok()?;
        self.recent.iter().find(|p| *p == file).cloned()
    }

    /// Takes one entry off the list. The file itself is not touched.
    pub(crate) fn forget_recent(&mut self, path: &str) {
        // Read again first, so an entry made elsewhere is not lost.
        if self.settings_dir.is_some() {
            self.read_recent();
        }
        let mut list = std::mem::take(&mut self.recent);
        list.retain(|p| p != path);
        self.write_recent(list);
    }

    /// Clear was pressed in the question.
    pub(crate) fn clear_recent(&mut self) {
        self.write_recent(Vec::new());
        self.chosen = Some("Cleared the recent list. No files were touched.".into());
    }

    pub(crate) fn recent_command(&mut self, path: &str) -> bool {
        let Some(entry) = path.strip_prefix(PREFIX) else {
            return false;
        };
        if entry == CLEAR {
            let what = match self.recent.len() {
                0 => return true,
                1 => "1 entry".to_string(),
                n => format!("{n} entries"),
            };
            let message =
                format!("This empties Open Recent ({what}). The files themselves are not touched.");
            crate::dialogs::ask(
                CLEAR_KEY,
                "Clear recent files?",
                &message,
                &["Cancel", "Clear"],
            );
            self.open_prompt(CLEAR_KEY);
            return true;
        }
        if entry == FIND {
            let mut rows = vec![Item::search("Search recent files")];
            rows.extend(self.recent_found(""));
            let at = self.last_at.unwrap_or(egui::pos2(60.0, 60.0));
            self.context = Some(OpenContext::new(SEARCH, at, rows));
            return true;
        }
        // Without its number, which a pick from the search does not have.
        let entry = match entry.split_once(' ') {
            Some((n, path)) if n.parse::<usize>().is_ok() => path,
            _ => entry,
        };
        let file = PathBuf::from(entry);
        if !file.is_file() {
            self.chosen = Some(format!(
                "{entry} is not there any more. A right-click on it in Open Recent takes it off the list."
            ));
        } else if file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("altaudio"))
        {
            // The one way every session is opened, so unsaved changes are asked about.
            self.want_session = Some((file, false));
        } else {
            self.want_recent = Some(file);
        }
        true
    }
}
