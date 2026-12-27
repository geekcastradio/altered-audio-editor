// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Restore From Backup: the copies kept beside the session, newest first. The list and
//! the restore are the app's own (`session_backups.rs`).

use std::path::PathBuf;

use egui::Rect;

use crate::form::{Face, Form};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::session_backups::{list, BackupEntry};
use crate::shell::{Scene, View};
use crate::theme::*;

/// How many copies the dialog shows.
const SHOWN: usize = 12;

#[derive(Clone, Debug)]
pub struct Restore {
    target: PathBuf,
    copies: Vec<BackupEntry>,
    chosen: usize,
    unsaved: bool,
}

fn label(e: &BackupEntry) -> String {
    match (e.kind.as_str(), e.version) {
        ("upgrade", Some(v)) => format!("{}  Original before upgrade (version {v})", e.when),
        ("restore", _) => format!("{}  Replaced by a restore", e.when),
        _ => format!("{}  Saved copy", e.when),
    }
}

impl Restore {
    pub(crate) fn body(&self, f: &mut Form) {
        let name = self
            .target
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        f.para(&format!("Pick the copy of \"{name}\" to go back to."), TEXT);
        for (i, e) in self.copies.iter().enumerate() {
            let b: Rect = f.at(0.0, f.width(), 22.0);
            if i == self.chosen {
                f.fill(b, TEXT.gamma_multiply(0.16));
            }
            f.text(b, &label(e), FONT_SIZE, TEXT, Face::Plain);
            f.press(b, &format!("restore:pick:{i}"));
            f.y += 24.0;
        }
        f.y += 10.0;
        f.para(
            if self.unsaved {
                "Changes that are not saved will be lost. The file on disk is kept as a copy first."
            } else {
                "The file on disk is kept as a copy first."
            },
            TEXT_DIM,
        );
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        vec![
            foot("Cancel", "close"),
            foot("Restore", "restore:go").main(),
        ]
    }
}

impl View {
    /// The file a restore would put back: the one Save writes to, else the opened one.
    fn restore_target(&self) -> Option<PathBuf> {
        if let Some(p) = &self.save_to {
            return Some(p.clone());
        }
        let source = self.session_source.as_ref()?.0.clone();
        let stem = source.file_stem()?.to_string_lossy().into_owned();
        let edit = source.with_file_name(format!("{stem} (native edit).altaudio"));
        Some(if list(&edit).is_empty() { source } else { edit })
    }

    pub(crate) fn can_restore(&self) -> bool {
        self.scene == Scene::Multitrack && self.session_source.is_some() && !self.unsaved_new
    }

    pub(crate) fn open_restore(&mut self) {
        let Some(target) = self.restore_target() else {
            self.chosen = Some("Open a session first".into());
            return;
        };
        let mut copies = list(&target);
        if copies.is_empty() {
            self.chosen = Some(
                "There are no backups yet. Turn on Keep older copies when saving in Settings."
                    .into(),
            );
            return;
        }
        copies.truncate(SHOWN);
        let unsaved = self.session_dirty();
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Restore(Restore {
                target,
                copies,
                chosen: 0,
                unsaved,
            }),
            job: None,
        });
    }

    pub fn restore_act(&mut self, what: &str, rest: &str) {
        if what != "restore" {
            return;
        }
        let Some(Modal {
            kind: Kind::Restore(r),
            ..
        }) = &mut self.modal
        else {
            return;
        };
        if let Some(i) = rest.strip_prefix("pick:").and_then(|i| i.parse().ok()) {
            r.chosen = i;
            return;
        }
        if rest != "go" {
            return;
        }
        let Some(copy) = r.copies.get(r.chosen).map(|c| c.path.clone()) else {
            return;
        };
        let target = r.target.clone();
        self.close_modal();
        match crate::session_backups::restore(&target, &copy, chrono::Local::now()) {
            Ok(()) => {
                // The dialog already warned about unsaved changes.
                self.may_replace = true;
                self.want_session = Some((target, false));
            }
            Err(e) => self.went_wrong(&e),
        }
    }
}
