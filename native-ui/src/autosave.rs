// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Crash recovery for the native window: a copy of the unsaved session in the app's own autosave
//! folder, so the app offers it at its next start, the same as one of its own.

use crate::session::model::{Id, MediaRef};
use crate::shell::View;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// How often unsaved changes are copied, the app's own interval.

#[derive(Default)]
pub struct Autosave {
    /// The session the media below belongs to.
    original: Option<PathBuf>,
    /// Audio already written for added clips, so each is written once.
    made: HashMap<usize, MediaRef>,
    /// The copies on disk now, by the session's own file.
    written: HashMap<PathBuf, Id>,
}

/// The copy gets an id of its own, so it never overwrites the app's autosave of the same session
/// when both are open.
fn own_id(id: Id) -> Id {
    let mut bytes = *id.as_bytes();
    bytes[15] ^= 0xA5;
    Id::from_bytes(bytes)
}

impl Autosave {
    /// Writes the copy when there are unsaved changes to a session opened from a file. True when
    /// one was written.
    pub fn write(&mut self, view: &View, dir: &Path) -> Result<bool, String> {
        let Some((original, _)) = view.session_source.as_ref() else {
            return Ok(false);
        };
        if !view.session_dirty() {
            return Ok(false);
        }
        if self.original.as_ref() != Some(original) {
            // Another session: the last one's copy stays for recovery.
            self.original = Some(original.clone());
            self.made.clear();
        }
        let base = crate::session::file::open(original)
            .map_err(|e| e.to_string())?
            .session;
        // One left by a run that did not end well is somebody's work until they say otherwise.
        let id = match self.written.get(original) {
            Some(id) => *id,
            None => match own_id(base.id) {
                id if dir.join(format!("{id}.altaudio")).exists() => {
                    crate::session::model::new_id()
                }
                id => id,
            },
        };
        let rate = view.sink.as_ref().map_or(base.sample_rate, |s| s.rate());
        let used = crate::session_save::MediaUse {
            added: &view.media_src,
            rate,
        };
        let media_dir = dir.join(format!("{id} media"));
        let made = &mut self.made;
        let mut session = crate::session_save::build(
            &base,
            &view.tracks,
            &view.master,
            &used,
            &mut |key, src| {
                if let Some(m) = made.get(&key) {
                    return Ok(m.clone());
                }
                let m = crate::session_save::media_ref(src, rate, &media_dir)?;
                made.insert(key, m.clone());
                Ok(m)
            },
        )?;
        session.id = id;
        if !view.unsaved_new {
            session.name = format!("{} (native edit)", session.name);
        }
        let stem = original.file_stem().map_or_else(
            || "session".to_string(),
            |s| s.to_string_lossy().into_owned(),
        );
        // Saving a recovered copy writes beside the original, never over it.
        let target = original.with_file_name(format!("{stem} (native edit).altaudio"));
        // One that was never saved has no place to go back to.
        let target = (!view.unsaved_new).then_some(target.as_path());
        crate::session::file::autosave(dir, &session, target, &[]).map_err(|e| e.to_string())?;
        self.written.insert(original.clone(), id);
        Ok(true)
    }

    /// Whether there is a copy of the session kept at `original`.
    pub fn has(&self, original: &Path) -> bool {
        self.written.contains_key(original)
    }

    /// Removes the copy of the session kept at `original`, after a save or when nothing of it is
    /// unsaved.
    pub fn clear(&mut self, original: Option<&Path>, dir: &Path) {
        if let Some(id) = original.and_then(|o| self.written.remove(o)) {
            crate::session::file::clear_autosave(dir, id);
        }
    }

    /// Removes every copy.
    pub fn clear_all(&mut self, dir: &Path) {
        for (_, id) in self.written.drain() {
            crate::session::file::clear_autosave(dir, id);
        }
    }
}

impl View {
    /// Writes the recovery copy of the session in front, when it has unsaved changes.
    pub(crate) fn keep_copy(&mut self) {
        let Some(dir) = self.settings_dir.as_ref().map(|d| d.join("autosave")) else {
            return;
        };
        if !self.session_dirty() {
            return self.drop_copy();
        }
        let mut all = std::mem::take(&mut self.autosave);
        if let Err(e) = all.write(self, &dir) {
            self.chosen = Some(format!("Autosave did not work: {e}"));
        }
        self.autosave = all;
    }

    /// Removes the recovery copy of the session in front.
    pub(crate) fn drop_copy(&mut self) {
        let Some(dir) = self.settings_dir.as_ref().map(|d| d.join("autosave")) else {
            return;
        };
        let original = self.session_source.as_ref().map(|s| s.0.as_path());
        self.autosave.clear(original, &dir);
    }

    /// Removes the recovery copies of every session.
    pub(crate) fn forget_copies(&mut self) {
        if let Some(dir) = self.settings_dir.as_ref() {
            self.autosave.clear_all(&dir.join("autosave"));
        }
    }
}
