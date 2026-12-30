// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Edit File Tags, and Edit > Clear Cache. Reading and writing tags, and what the cache
//! may lose, are the app's own code.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::form::{Face, Form};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::View;
use crate::tags::{is_taggable, save_tags, TAG_FIELDS};
use crate::theme::*;

#[derive(Clone, Debug)]
pub struct FileTags {
    path: PathBuf,
    draft: HashMap<String, String>,
    /// The format can hold tags here (Ogg cannot).
    takes: bool,
}

impl FileTags {
    pub(crate) fn body(&self, f: &mut Form) {
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        let b = f.at(0.0, f.width(), 20.0);
        f.text(b, &name, FONT_SIZE, TEXT_DIM, Face::Plain);
        f.y += 26.0;
        if !self.takes {
            f.para("Tags can be read from this kind of file but not written to it here. WAV, FLAC, MP3 and M4A files take tags.", TEXT_DIM);
        }
        for key in TAG_FIELDS {
            let label = format!("{}{}", key[..1].to_uppercase(), &key[1..]);
            let b = f.row(&label, 90.0);
            let value = self.draft.get(key).map_or("", String::as_str);
            if self.takes {
                f.search(b, value, "", &format!("words:{key}"));
            } else {
                f.text(b, value, FONT_SIZE, TEXT, Face::Plain);
            }
        }
        f.para(
            "Fields you fill in are written; fields you empty are removed from the file.",
            TEXT_DIM,
        );
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let mut out = vec![foot("Cancel", "close")];
        if self.takes {
            out.push(foot("Save Tags", "tags-save").main());
        }
        out
    }

    pub(crate) fn typed(&mut self, key: &str, text: &str) {
        self.draft.insert(key.into(), text.into());
    }
}

impl View {
    /// Runs one of these. False when `path` is neither.
    pub(crate) fn file_command(&mut self, path: &str) -> bool {
        match path {
            "File > Edit File Tags..." => self.want_tags = true,
            "Edit > Clear Cache" => self.clear_cache(),
            _ => return false,
        }
        true
    }

    /// The tags of the file at `path`, to edit. Not of a file the editor has open: it would
    /// be written under its feet.
    pub fn open_tags(&mut self, path: &Path) {
        let open = |f: &crate::shell::FileRow| {
            f.path.as_deref() == Some(path)
                && (f.doc.is_some() || std::sync::Arc::ptr_eq(&f.wave, &self.wave))
        };
        if self.files.iter().any(open) {
            self.chosen = Some("That file is open in the Waveform editor. Save and close it first, then edit its tags.".into());
            return;
        }
        let have = serde_json::to_value(crate::export::tags::read_tags(path)).unwrap_or_default();
        let draft = TAG_FIELDS
            .iter()
            .filter_map(|k| Some(((*k).to_string(), have.get(k)?.as_str()?.to_string())))
            .collect();
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Tags(FileTags {
                path: path.into(),
                draft,
                takes: is_taggable(&path.to_string_lossy()),
            }),
            job: None,
        });
    }

    pub(crate) fn tags_act(&mut self, what: &str) {
        let Some(Kind::Tags(t)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        if what != "tags-save" || !t.takes {
            return;
        }
        let (path, draft) = (t.path.clone(), t.draft.clone());
        self.close_modal();
        let fields: serde_json::Map<String, serde_json::Value> = save_tags(&draft)
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.into()))
            .collect();
        let done = serde_json::from_value(fields.into())
            .map_err(|e| e.to_string())
            .and_then(|t| crate::export::tags::write_tags(&path, &t).map_err(|e| e.to_string()));
        match done {
            Ok(true) => self.chosen = Some("Tags saved.".into()),
            Ok(false) => self.chosen = Some("That format can't take tags here.".into()),
            Err(e) => self.went_wrong(&format!("Could not write the tags: {e}")),
        }
    }

    /// Every file something here plays: what the cache must keep.
    pub(crate) fn files_in_use(&self) -> HashSet<PathBuf> {
        // The sessions behind the one in front play theirs too.
        let behind = self.asides.iter().flat_map(|a| &a.media_src);
        let mut keep: HashSet<PathBuf> = self
            .media_src
            .iter()
            .chain(behind)
            .filter_map(|(_, s)| match s {
                crate::audio::MediaSrc::File(p) | crate::audio::MediaSrc::Stream(p, _) => {
                    Some(crate::cache_clean::key(p))
                }
                crate::audio::MediaSrc::Audio(..) => None,
            })
            .collect();
        let listed = self.files.iter().filter_map(|f| f.path.as_deref());
        keep.extend(listed.map(crate::cache_clean::key));
        let sources = self.asides.iter().filter_map(|a| a.source.as_ref());
        for (source, _) in sources.chain(&self.session_source) {
            crate::cache_clean::saved_session_files(source, &mut keep);
        }
        if let Ok(s) = self.session_now() {
            crate::cache_clean::add_session_files(&mut keep, &s, None);
        }
        keep
    }

    fn clear_cache(&mut self) {
        let Some(root) = crate::taking::cache_root(self.settings_dir.as_deref()) else {
            self.chosen = Some("The cache folder was not found.".into());
            return;
        };
        if self.clearing.is_some() {
            return;
        }
        let mut keep = self.files_in_use();
        let recent = self.recent.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::cache_clean::clear_results(
                &root, &mut keep, &recent, true,
            ));
        });
        self.clearing = Some(rx);
        self.chosen = Some("Clearing the cache\u{2026}".into());
    }

    /// Once a frame: says what Clear Cache freed. True while it is still at it.
    pub fn poll_clearing(&mut self) -> bool {
        let Some(rx) = &self.clearing else {
            return false;
        };
        let freed = match rx.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return true,
            other => other.unwrap_or(0),
        };
        self.clearing = None;
        self.chosen = Some(if freed > 0 {
            format!(
                "Cleared {:.2} GB of cache. Settings > Cache can clear more.",
                freed as f64 / 1e9
            )
        } else {
            "Nothing in the cache was free to clear. Settings > Cache can clear more.".into()
        });
        false
    }
}
