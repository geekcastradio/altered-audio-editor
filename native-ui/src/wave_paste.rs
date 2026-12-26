// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Waveform editor's other ways to paste: Mix Paste, Paste with Crossfade and Paste to New
//! File. The edits are the app's own (`wave_edit`).

use crate::shell::{Scene, View};

const MIX: &str = "prompt:mix-paste";
const CROSS: &str = "prompt:paste-crossfade";

impl View {
    /// The copied audio, when it came from the open file.
    fn board(&mut self) -> Option<serde_json::Value> {
        let (board, from) = self.clipboard.clone()?;
        if !from.same(&self.wave_doc.as_ref()?.source) {
            self.chosen =
                Some("Paste only works inside the file it was copied from for now".into());
            return None;
        }
        Some(board)
    }

    /// Where a paste goes, in frames of the file: the selection's start, or the playhead.
    fn paste_point(&self) -> u64 {
        match (self.doc_range(), self.wave_doc.as_ref()) {
            (Some((a, _)), _) => a,
            (None, Some(d)) => (f64::from(self.playhead) * f64::from(d.rate)).round() as u64,
            _ => 0,
        }
    }

    /// Whether `label` of the Edit menu works here; None when it is not one of these.
    pub(crate) fn wave_paste_row(&self, label: &str) -> Option<bool> {
        // Copied clips make a file from either editor, unless audio was copied in this one.
        let clips = self.clip_board.is_some();
        if label == "Paste to New File" && clips && !self.copied_audio() {
            return Some(true);
        }
        if self.scene != Scene::Waveform {
            return None;
        }
        match label {
            "Mix Paste..." | "Paste with Crossfade..." | "Paste to New File" => {
                Some(self.wave_doc.is_some() && self.clipboard.is_some())
            }
            _ => None,
        }
    }

    /// Runs one of these. False when `path` is none of them.
    pub(crate) fn wave_paste_command(&mut self, path: &str) -> bool {
        if path == "Edit > Paste to New File" && self.clip_board.is_some() && !self.copied_audio() {
            if let Err(e) = self.start_clips_file() {
                self.chosen = Some(e);
            }
            return true;
        }
        if self.scene != Scene::Waveform {
            return false;
        }
        match path {
            "Edit > Mix Paste..." => {
                if self.board().is_some() {
                    self.ask(MIX, "Mix Paste", "Level of the pasted audio (dB)", "0.0");
                }
            }
            "Edit > Paste with Crossfade..." => {
                if self.board().is_some() {
                    self.ask(
                        CROSS,
                        "Paste with Crossfade",
                        "Crossfade length (ms, 1 to 500)",
                        "10",
                    );
                }
            }
            "Edit > Paste to New File" => self.paste_to_new_file(),
            _ => return false,
        }
        true
    }

    fn copied_audio(&self) -> bool {
        self.scene == Scene::Waveform && self.wave_doc.is_some() && self.clipboard.is_some()
    }

    /// Opens a box for one value, with `start` already in it.
    fn ask(&mut self, key: &str, title: &str, label: &str, start: &str) {
        crate::dialogs::prompt(key, title, label, "Paste");
        self.dialog = Some(key.to_string());
        self.dialog_fields.clear();
        self.select_open = None;
        self.dialog_texts.clear();
        self.text_focus = crate::dialogs::dialog_for(self.scene, key).and_then(|d| {
            d.ops
                .iter()
                .position(|o| matches!(o, crate::dialogs::Op::Text { input: true, .. }))
        });
        if let Some(i) = self.text_focus {
            self.dialog_texts.insert(i, start.to_string());
        }
    }

    /// The answer to one of these boxes. False when `key` is not one of them.
    pub fn wave_paste_answer(&mut self, key: &str, typed: &str) -> bool {
        let value = typed.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        match key {
            MIX => match value.filter(|v| v.abs() <= 48.0) {
                Some(db) => self.mix_paste(db),
                None => {
                    self.chosen = Some("Enter a number of decibels between -48 and 48.".into());
                }
            },
            CROSS => match value.filter(|v| (1.0..=500.0).contains(v)) {
                Some(ms) => self.paste_crossfade(ms),
                None => {
                    self.chosen = Some("Enter a length between 1 and 500 milliseconds.".into());
                }
            },
            _ => return false,
        }
        true
    }

    fn mix_paste(&mut self, db: f64) {
        let Some(board) = self.board() else { return };
        let at = self.paste_point();
        let long = |k: &str| board.get(k).and_then(serde_json::Value::as_f64);
        let rate = self.wave_doc.as_ref().map_or(1.0, |d| f64::from(d.rate));
        let long = long("length").unwrap_or(0.0) * rate / long("rate").unwrap_or(rate).max(1.0);
        let done = self.edit_doc("Mix Paste", |d| {
            d.edit(|doc, id| {
                crate::wave_edit::mix_paste_at(doc, &board, at as f64, db, id).map(|(op, _)| op)
            })
        });
        if done {
            self.pick_doc(at, at + long.round() as u64);
        }
    }

    /// Paste (over the selection when there is one) with both joins crossfaded, as one step.
    fn paste_crossfade(&mut self, ms: f64) {
        let Some(board) = self.board() else { return };
        let at = self.paste_point();
        let over = self.doc_range();
        let (mut joined, mut end) = (false, at);
        let done = self.edit_doc("Paste", |d| {
            let before = d.doc.clone();
            if let Some((a, b)) = over {
                d.delete(a, b)?;
            }
            let old = d.length();
            if d.paste(&board, at).is_none() {
                d.doc = before;
                return None;
            }
            end = at + d.length().saturating_sub(old);
            let length = (ms / 1000.0 * f64::from(d.rate)).round();
            joined = d
                .edit(|doc, _| {
                    crate::wave_edit::crossfade_seams(
                        doc,
                        &[at as f64, end as f64],
                        length,
                        "linear",
                    )
                    .map(|(op, _)| op)
                })
                .is_some();
            Some(before)
        });
        if done {
            self.pick_doc(at, end);
        }
        if !joined {
            self.chosen = Some(
                "Pasted. There was no audio left to run on at the joins, so no crossfade was made."
                    .into(),
            );
        }
    }

    /// The copied audio as a file of its own.
    fn paste_to_new_file(&mut self) {
        let Some(board) = self.board() else { return };
        let Some(mut doc) = self.wave_doc.clone() else {
            return;
        };
        let length = doc.length();
        if doc.delete(0, length).is_none() || doc.paste(&board, 0).is_none() {
            self.chosen = Some("The copied audio could not be made into a file.".into());
            return;
        }
        // Written out as audio of its own, a piece at a time, so a long copy is fine.
        let end = doc.length();
        if doc.bake(0, end, false, &mut |p, _| p.to_vec()).is_none() {
            self.chosen = Some("The copied audio could not be made into a file.".into());
            return;
        }
        doc.name = "Untitled".to_string();
        let (audio, rate) = (doc.source.clone(), doc.rate);
        self.add_file(doc.wave_data());
        let open = self.wave.clone();
        self.open_audio(&open, audio, rate);
        self.chosen = Some("Paste to New File".into());
    }
}
