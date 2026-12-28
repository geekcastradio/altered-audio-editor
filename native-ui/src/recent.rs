// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Open Recent, kept in the same saved list as the web view, so both show the same entries.

use crate::menus::{Kind, Menu};
use crate::shell::View;
use std::path::{Path, PathBuf};

const KEY: &str = "sessions.recent";
const PREFIX: &str = "File > Open Recent > ";
const CLEAR: &str = "Clear Recent Files";

/// Sessions and projects from other editors; this window opens only its own.
fn foreign_session(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            [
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
        let session = |p: &&String| p.ends_with(".altaudio") || foreign_session(p);
        let mut names: Vec<&String> = self.recent.iter().filter(session).collect();
        names.extend(self.recent.iter().filter(|p| !session(p)));
        let longest = names.iter().map(|n| n.chars().count()).max().unwrap_or(0);
        let wide = (longest as f32 * 7.0 + 40.0).clamp(260.0, 560.0);
        let mut rows = Vec::new();
        let mut y = template.y.min(5.0);
        for label in names
            .into_iter()
            .map(String::as_str)
            .chain(std::iter::once(CLEAR))
        {
            let mut row = template.clone();
            row.label = label.to_string();
            row.disabled = foreign_session(label);
            row.y = y;
            row.w = wide - 2.0;
            y += row.h;
            rows.push(row);
        }
        sub.h = y + 5.0;
        sub.w = wide;
        sub.rows = rows;
    }

    pub(crate) fn recent_command(&mut self, path: &str) -> bool {
        let Some(entry) = path.strip_prefix(PREFIX) else {
            return false;
        };
        if entry == CLEAR {
            self.write_recent(Vec::new());
            self.chosen = Some("Cleared the recent list. No files were touched.".into());
            return true;
        }
        let file = PathBuf::from(entry);
        if !file.is_file() {
            self.chosen = Some(format!("{entry} is not there any more."));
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
