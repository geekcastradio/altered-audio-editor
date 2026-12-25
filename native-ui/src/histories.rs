// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! One undo history for the session and one for each file opened in the Waveform editor, so that
//! opening a file never drops the session's undo or its unsaved changes. `View::history` is
//! always the one in front; the others wait in `parked` and on the file's row.

use crate::shell::{Scene, View};

pub type Undo = crate::undo_history::History<crate::edits::Edit>;

fn dirty(h: &Undo) -> bool {
    h.snapshot().dirty
}

/// Something with changes that are not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsaved {
    Session,
    File(usize),
    /// An open session that is not in front.
    Aside(u64),
}

impl View {
    /// The row of the file open in the Waveform editor. The row picked in the Files panel can be
    /// another one: a single click there only picks.
    pub fn shown_file(&self) -> Option<usize> {
        let shown = |f: &crate::shell::FileRow| std::sync::Arc::ptr_eq(&f.wave, &self.wave);
        self.files.iter().position(|f| f.live).or_else(|| {
            let waveform = self.scene == Scene::Waveform;
            waveform.then(|| self.files.iter().position(shown))?
        })
    }

    /// Puts the history that goes with what is now in front into `history`.
    pub(crate) fn follow_history(&mut self) {
        let to = (self.scene == Scene::Waveform)
            .then(|| {
                self.files
                    .iter()
                    .position(|f| std::sync::Arc::ptr_eq(&f.wave, &self.wave))
            })
            .flatten();
        let live = self.files.iter().position(|f| f.live);
        if to == live && to.is_some() == self.parked.is_some() {
            return;
        }
        self.front_session_history();
        if let Some(i) = to {
            let file = self.files[i]
                .history
                .take()
                .unwrap_or_else(|| Undo::new(Some("Open"), None, None));
            self.parked = Some(std::mem::replace(&mut self.history, file));
            self.files[i].live = true;
        }
    }

    /// Brings the session's history to the front, putting a file's back on its row (or letting it
    /// go when the row is gone).
    pub(crate) fn front_session_history(&mut self) {
        let Some(session) = self.parked.take() else {
            return;
        };
        let file = std::mem::replace(&mut self.history, session);
        if let Some(f) = self.files.iter_mut().find(|f| f.live) {
            f.live = false;
            f.history = Some(file);
        }
    }

    pub(crate) fn session_history_mut(&mut self) -> &mut Undo {
        self.parked.as_mut().unwrap_or(&mut self.history)
    }

    /// The session has changes that are not saved, whatever is in front.
    pub fn session_dirty(&self) -> bool {
        dirty(self.parked.as_ref().unwrap_or(&self.history))
    }

    /// The history of the file in row `i`, when it has one.
    pub(crate) fn file_history_mut(&mut self, i: usize) -> Option<&mut Undo> {
        let f = self.files.get_mut(i)?;
        if f.live {
            Some(&mut self.history)
        } else {
            f.history.as_mut()
        }
    }

    pub fn file_dirty(&self, i: usize) -> bool {
        self.files.get(i).is_some_and(|f| {
            if f.live {
                dirty(&self.history)
            } else {
                f.history.as_ref().is_some_and(dirty)
            }
        })
    }
}
