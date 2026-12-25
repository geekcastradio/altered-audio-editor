// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Settings > Session Media: whether audio brought into a saved session is copied into the folder
//! beside it, when it comes in and once more when the session is saved.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::session::collect::{copy_in, media_dir};
use crate::shell::View;

pub(crate) const PROMPT: &str = "ask:copy-media";

/// Whether to copy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Copy {
    #[default]
    Never,
    Ask,
    Always,
}

/// What the page says.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub copy: Copy,
    pub on_save: bool,
    /// Files of the open libraries stay where they are.
    pub leave_libraries: bool,
    pub folder: String,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            copy: Copy::Never,
            on_save: true,
            leave_libraries: true,
            folder: "Audio".into(),
        }
    }
}

impl Rules {
    pub fn read(app: &Value) -> Self {
        let folder = app["mediaFolder"].as_str().map(str::trim);
        Self {
            copy: match app["copyMedia"].as_str() {
                Some("ask") => Copy::Ask,
                Some("always") => Copy::Always,
                _ => Copy::Never,
            },
            on_save: app["collectOnSave"] != false,
            leave_libraries: app["leaveLibraryFiles"] != false,
            folder: folder.filter(|f| !f.is_empty()).unwrap_or("Audio").into(),
        }
    }
}

/// Where a file that comes in is copied: the folder, and the session's, whose files stay.
#[derive(Clone, Debug)]
pub struct Into {
    pub dir: PathBuf,
    pub keep: PathBuf,
}

impl Into {
    /// Copies one file. Where it is now, and why it could not be copied.
    pub fn take(&self, path: &Path) -> (PathBuf, Option<String>) {
        let r = copy_in(&[path.to_path_buf()], &self.dir, &self.keep);
        let to = r.paths.into_iter().next();
        (
            to.unwrap_or_else(|| path.to_path_buf()),
            r.failed.into_iter().next(),
        )
    }
}

impl View {
    /// Where the copies of the open session go. None until it is saved.
    pub fn media_into(&self) -> Option<Into> {
        let session = self.session_file()?;
        Some(Into {
            dir: media_dir(&session, &self.media_rules.folder),
            keep: session.parent().unwrap_or(Path::new(".")).to_path_buf(),
        })
    }

    /// The ones of `paths` that would be copied: outside the session's folder, and outside the
    /// open libraries when their files stay.
    pub fn media_outside(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        let Some(session) = self.session_file() else {
            return Vec::new();
        };
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let all: Vec<String> = paths.iter().map(|p| text(p)).collect();
        let leave: Vec<String> = match self.media_rules.leave_libraries {
            true => self.libs.open.iter().map(|o| text(&o.dir)).collect(),
            false => Vec::new(),
        };
        let blind = !cfg!(target_os = "linux");
        let out = crate::session_rules::to_copy(&all, &text(&session), &leave, blind);
        out.into_iter().map(PathBuf::from).collect()
    }

    /// Asks whether `n` files are copied.
    pub fn ask_media_copy(&mut self, n: usize) {
        let files = if n == 1 { "file" } else { "files" };
        let message = format!(
            "Copy {n} {files} into the \"{}\" folder beside this session? The session then uses the copies, and the originals stay where they are.",
            self.media_rules.folder
        );
        let key = format!("{PROMPT}:{n}:{}", self.media_rules.folder);
        let buttons = ["Leave Where They Are", "Copy"];
        crate::dialogs::ask(&key, "Copy into the session folder?", &message, &buttons);
        self.dialog = Some(key);
        self.copy_said = None;
    }

    /// Before a save: files from outside are copied in first when Settings say so. True when the
    /// save waits for that.
    pub(crate) fn collect_before_save(&mut self) -> bool {
        let r = &self.media_rules;
        if r.copy == Copy::Never || !r.on_save || self.collecting.is_some() {
            return false;
        }
        let Ok(s) = self.session_now() else {
            return false;
        };
        let there = s.media.iter().map(|m| m.path.clone());
        let list = self.media_outside(&there.filter(|p| p.is_file()).collect::<Vec<_>>());
        !list.is_empty() && self.collect_files(list, true).is_ok()
    }
}
