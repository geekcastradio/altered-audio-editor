// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The question about clips of an older session that play AAC audio a little late (see the app's
//! `session/late_starts.rs`). Asked when the session opens, until it is answered.

use crate::form::Form;
use crate::modal::{foot, Foot, Kind, Modal};
use crate::session::late_starts;
use crate::shell::View;
use crate::theme::TEXT;

#[derive(Clone, Debug)]
pub struct Late(String);

impl Late {
    pub(crate) fn body(&self, f: &mut Form) {
        f.para(&self.0, TEXT);
    }

    pub(crate) fn feet() -> Vec<Foot> {
        vec![
            foot("Leave Them", "leave"),
            foot("Move Clips", "move").main(),
        ]
    }
}

impl View {
    /// Asks, when the open session has such clips.
    pub fn ask_late_clips(&mut self) {
        let source = self.session_source.as_ref();
        let asks = source.is_some_and(|(_, text)| !text.contains("\"sound_starts\": {}"));
        self.late_waits = asks && self.modal.is_some();
        if !asks || self.late_waits {
            return;
        }
        let found = self.session_now().ok().and_then(|s| late_starts::late(&s));
        if let Some((clips, late)) = found {
            let text = late_starts::question(clips, late);
            self.modal = Some(Modal::of(Kind::Late(Late(text))));
        }
    }

    /// Asks once the dialog that was in the way has closed.
    pub fn late_tick(&mut self) {
        if self.late_waits && self.modal.is_none() {
            self.ask_late_clips();
        }
    }

    pub(crate) fn late_act(&mut self, what: &str) {
        let (label, moves) = match what {
            "move" => ("Move Clips to Exact Start", true),
            "leave" => ("Leave Clips in Place", false),
            _ => return,
        };
        self.close_modal();
        if let Err(e) = self.run_ops(label, |s, _| Ok(late_starts::answer_ops(s, moves))) {
            self.went_wrong(&e);
        }
    }
}
