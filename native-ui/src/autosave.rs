// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Crash recovery for the native window: a copy of the unsaved session in the app's own autosave
//! folder, so the app offers it at its next start, the same as one of its own.

use crate::audio::MediaSrc;
use crate::session::model::{Id, MediaRef, Session};
use crate::shell::View;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Autosave {
    /// The session the media below belongs to.
    original: Option<PathBuf>,
    /// Audio already written for added clips, so each is written once.
    made: HashMap<usize, MediaRef>,
    /// The copies on disk now, by the session's own file.
    written: HashMap<PathBuf, Id>,
    /// The session as it was last read from its file, for when its drive is gone.
    base: Option<(PathBuf, Session)>,
    /// The session file `remember_session` has tried.
    #[cfg_attr(not(feature = "window"), allow(dead_code))]
    tried: Option<PathBuf>,
}

/// The copy gets an id of its own, so it never overwrites the app's autosave of the same session
/// when both are open.
fn own_id(id: Id) -> Id {
    let mut bytes = *id.as_bytes();
    bytes[15] ^= 0xA5;
    Id::from_bytes(bytes)
}

/// A file that cannot be reached now, by what was read of it before. The copy points at it, so it
/// plays again when its drive is back.
fn as_it_was(view: &View, key: usize, src: &MediaSrc) -> Option<MediaRef> {
    let (path, stream) = match src {
        MediaSrc::File(p) => (p, None),
        MediaSrc::Stream(p, id) => (p, Some(*id)),
        MediaSrc::Audio(..) => return None,
    };
    let wave = view.media.get(key)?.as_ref()?;
    Some(MediaRef {
        id: crate::session::model::new_id(),
        path: path.clone(),
        relative_path: None,
        sample_rate: wave.rate,
        channels: wave.channels as u16,
        length: wave.length,
        stream,
    })
}

impl Autosave {
    /// Keeps the session at `original` at hand as its file has it. When the file cannot be read,
    /// what was read before stands.
    pub fn read(&mut self, original: &Path) -> Result<&Session, String> {
        match crate::session::file::open(original) {
            Ok(got) => self.base = Some((original.to_path_buf(), got.session)),
            Err(e) if self.base.as_ref().is_none_or(|b| b.0 != original) => {
                return Err(e.to_string())
            }
            Err(_) => {}
        }
        self.base.as_ref().map(|b| &b.1).ok_or_else(String::new)
    }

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
        let base = self.read(original)?.clone();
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
                match crate::session_save::media_ref(src, rate, &media_dir) {
                    Ok(m) => {
                        made.insert(key, m.clone());
                        Ok(m)
                    }
                    // Not remembered: it may be back the next time.
                    Err(e) => as_it_was(view, key, src).ok_or(e),
                }
            },
        )?;
        session.id = id;
        // A recovered copy is saved where the session is. One that was never saved has no place
        // to go back to.
        let place = view.session_file();
        crate::session::file::autosave(dir, &session, place.as_deref(), &[])
            .map_err(|e| e.to_string())?;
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
    /// Reads the session in front once while its file is there, for `keep_copy` after its drive
    /// went away.
    #[cfg_attr(not(feature = "window"), allow(dead_code))]
    pub(crate) fn remember_session(&mut self) {
        let original = self.session_source.as_ref().map(|s| &s.0);
        if self.autosave.tried.as_ref() == original {
            return;
        }
        let original = original.cloned();
        if let Some(o) = &original {
            let _ = self.autosave.read(o);
        }
        self.autosave.tried = original;
    }

    /// Writes the recovery copy of the session in front, when it has unsaved changes. False when
    /// that did not work.
    pub(crate) fn keep_copy(&mut self) -> bool {
        let Some(dir) = self.settings_dir.as_ref().map(|d| d.join("autosave")) else {
            return true;
        };
        if !self.session_dirty() {
            self.drop_copy();
            return true;
        }
        let mut all = std::mem::take(&mut self.autosave);
        let wrote = all.write(self, &dir);
        self.autosave = all;
        let Err(e) = wrote else {
            return true;
        };
        self.chosen = Some(format!("Autosave did not work: {e}"));
        false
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
