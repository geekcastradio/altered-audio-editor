// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Show in File Manager and File > Collect Session Media. The copying is the app's own
//! (`session/collect.rs`), on its own thread so a long file never holds up the window.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use serde_json::json;

use crate::session::collect::{copy_in, CopyResult};
use crate::shell::{Scene, View};

/// A copy of the session's audio at work.
#[derive(Debug)]
pub struct Collecting {
    /// The session file the copies belong to.
    session: PathBuf,
    /// A save that waits for the copies.
    save: bool,
    /// The files were not copied but made smaller, in the cache.
    shrunk: bool,
    done: Receiver<(Vec<PathBuf>, CopyResult)>,
}

/// What Next Session or File steps through: the rows of the Files panel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Session(usize),
    File(usize),
}

impl View {
    /// Reads the markers kept inside a file into its document, once, before any edit of it.
    pub fn load_cues(&mut self, path: &std::path::Path) {
        let Some(i) = self
            .files
            .iter()
            .position(|f| f.path.as_deref() == Some(path))
        else {
            return;
        };
        let front = std::sync::Arc::ptr_eq(&self.wave, &self.files[i].wave);
        let Some(doc) = self.files[i].doc.as_mut() else {
            return;
        };
        if doc.edited || !doc.cues().is_empty() {
            return;
        }
        let found = crate::codecs::cue::read_cues(path);
        if found.is_empty() {
            return;
        }
        // Cue points count in the file's own rate; the document may run at the device's.
        let rate = crate::codecs::probe(path).map_or(doc.rate, |p| p.sample_rate);
        let scale =
            |v: u64| (u128::from(v) * u128::from(doc.rate) / u128::from(rate.max(1))) as u64;
        let marks: Vec<_> = found
            .into_iter()
            .map(|c| (scale(c.position), scale(c.length), c.label))
            .collect();
        doc.set_cues(&marks);
        if front {
            if let Some(shown) = self.wave_doc.as_mut() {
                if !shown.edited {
                    shown.set_cues(&marks);
                }
            }
        }
    }

    /// The file the open session is saved in.
    pub(crate) fn session_file(&self) -> Option<PathBuf> {
        self.save_to.clone().or_else(|| {
            (!self.unsaved_new)
                .then(|| self.session_source.as_ref().map(|s| s.0.clone()))
                .flatten()
        })
    }

    /// Whether this File menu row can be used. None when it is not one of them.
    pub(crate) fn file_row(&self, label: &str) -> Option<bool> {
        Some(match label {
            "Show in File Manager" => self.selected_path().is_some(),
            "Collect Session Media" => {
                self.scene == Scene::Multitrack
                    && self.collecting.is_none()
                    && self.session_file().is_some()
                    && self.tracks.iter().any(|t| !t.clips.is_empty())
            }
            "Restore From Backup..." => self.can_restore(),
            "Close Unused Media" => true,
            "Next Session or File" | "Previous Session or File" => self.open_ring().len() > 1,
            // The snapshot of the menus was taken with no file open, so the Waveform editor
            // has to turn this on itself.
            "Check Loudness..." if self.scene == Scene::Waveform => self.wave_doc.is_some(),
            _ => return None,
        })
    }

    /// The rows of the Files panel no clip uses that can be let go without losing anything:
    /// on disk, not changed here and not the file that is open.
    fn unused_rows(&self) -> Vec<usize> {
        let used: Vec<_> = self
            .tracks
            .iter()
            .flat_map(|t| &t.clips)
            .filter_map(|c| self.media.get(c.media?)?.as_ref())
            .collect();
        self.files
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                f.path.is_some()
                    && f.of_session.is_none()
                    && f.doc.as_ref().is_none_or(|d| !d.edited)
                    && !std::sync::Arc::ptr_eq(&f.wave, &self.wave)
                    && !used.iter().any(|w| std::sync::Arc::ptr_eq(w, &f.wave))
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn close_unused_media(&mut self) {
        let unused = self.unused_rows();
        for i in unused.iter().rev() {
            self.files.remove(*i);
        }
        self.let_closed_sound_go();
        self.selected_file = None;
        self.chosen = Some(match unused.len() {
            0 => "Every file is used by a clip.".into(),
            1 => "Removed 1 unused file.".into(),
            n => format!("Removed {n} unused files."),
        });
    }

    /// What Next and Previous step through: the session (None), then the Files panel's files.
    fn open_ring(&self) -> Vec<Open> {
        let sessions = (0..self.session_list().len()).map(Open::Session);
        let read = |i: &usize| self.files[*i].error.is_none();
        let files = (0..self.files.len()).filter(read).map(Open::File);
        sessions.chain(files).collect()
    }

    fn step_open(&mut self, forward: bool) {
        let ring = self.open_ring();
        if ring.is_empty() {
            return;
        }
        let open = match self.scene {
            Scene::Waveform => self
                .files
                .iter()
                .position(|f| std::sync::Arc::ptr_eq(&f.wave, &self.wave))
                .map(Open::File),
            _ => self.has_session().then_some(Open::Session(0)),
        };
        let n = ring.len();
        let next = match open.and_then(|o| ring.iter().position(|r| *r == o)) {
            Some(at) => (at + if forward { 1 } else { n - 1 }) % n,
            None if forward => 0,
            None => n - 1,
        };
        match ring[next] {
            Open::File(i) => {
                self.selected_file = Some(i);
                self.open_file(i);
            }
            Open::Session(i) => self.open_session_row(i),
        }
    }

    /// Moves both edges of the Waveform editor's selection to the nearest place within 20 ms
    /// where the sound crosses zero, so a cut there does not click.
    fn snap_to_zero(&mut self) {
        let (Some((a, b)), Some(doc)) = (self.doc_range(), self.wave_doc.as_ref()) else {
            self.chosen = Some("Select part of the file first.".into());
            return;
        };
        let rate = doc.rate;
        let reach = u64::from(rate / 50).max(1);
        let sources = doc.clip_sources();
        let mut scratch = Vec::new();
        let [x, y] = [a, b].map(|frame| {
            let from = frame.saturating_sub(reach);
            let mut block = vec![0.0f32; (frame + reach - from) as usize * 2];
            crate::sound::mix_into(&sources, from, &mut block, &mut scratch, false);
            let mono: Vec<f32> = block
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| (p[0] + p[1]) / 2.0)
                .collect();
            crate::export::analysis::nearest_zero_crossing(
                &mono,
                (frame - from) as usize,
                reach as usize,
            )
            .map_or(frame, |at| from + at as u64)
        });
        if y <= x {
            self.chosen = Some(
                "The two edges would land on the same spot, so the selection was left as it was."
                    .into(),
            );
        } else if (x, y) == (a, b) {
            self.chosen =
                Some("Both edges were already at zero crossings, or none is within 20 ms.".into());
        } else {
            let scale = f64::from(self.wave.rate.max(1)) / f64::from(rate);
            self.selection = Some((x as f64 * scale, y as f64 * scale));
            let ms = |n: u64, o: u64| n.abs_diff(o) as f64 * 1000.0 / f64::from(rate);
            self.chosen = Some(format!(
                "Selection edges moved {:.1} ms and {:.1} ms to the nearest zero crossings.",
                ms(x, a),
                ms(y, b)
            ));
        }
    }

    fn selected_path(&self) -> Option<PathBuf> {
        self.files.get(self.selected_file?)?.path.clone()
    }

    pub(crate) fn file_rows_command(&mut self, path: &str) -> bool {
        match path {
            "File > Restore From Backup..." => self.open_restore(),
            "File > Close Unused Media" => self.close_unused_media(),
            "File > Next Session or File" => self.step_open(true),
            "File > Previous Session or File" => self.step_open(false),
            "Edit > Zero Crossings > Snap Selection to Zero Crossings" => self.snap_to_zero(),
            "File > Show in File Manager" => match self.selected_path() {
                Some(p) => {
                    if let Err(e) = reveal(&p) {
                        self.went_wrong(&format!("Could not show the file: {e}"));
                    }
                }
                None => self.chosen = Some("Select one file in the Files panel.".into()),
            },
            "File > Collect Session Media" => {
                if let Err(e) = self.start_collect() {
                    self.chosen = Some(e);
                }
            }
            _ => return false,
        }
        true
    }

    fn start_collect(&mut self) -> Result<(), String> {
        if self.collecting.is_some() {
            return Err("The session's audio is already being copied.".into());
        }
        self.session_file()
            .ok_or("Save the session first: its audio is copied into the folder beside it.")?;
        let paths: Vec<PathBuf> = self
            .session_now()?
            .media
            .iter()
            .map(|m| PathBuf::from(&m.path))
            .filter(|p| p.is_file())
            .collect();
        if paths.is_empty() {
            return Err("No audio in the session.".into());
        }
        self.collect_files(paths, false)
    }

    /// Copies `paths` into the session's folder on another thread. `save`: the session is saved
    /// once they are there.
    pub(crate) fn collect_files(&mut self, paths: Vec<PathBuf>, save: bool) -> Result<(), String> {
        let (Some(session), Some(into)) = (self.session_file(), self.media_into()) else {
            return Err("Save the session first.".into());
        };
        let (tx, done) = channel();
        std::thread::spawn(move || {
            let result = copy_in(&paths, &into.dir, &into.keep);
            let _ = tx.send((paths, result));
        });
        self.collecting = Some(Collecting {
            session,
            save,
            shrunk: false,
            done,
        });
        self.chosen = Some("Copying the session's audio...".into());
        Ok(())
    }

    /// Settings > Cache: before a save, recordings and untitled files that are still in the cache
    /// are written as FLAC, each checked against its WAV. True when the save waits for that.
    pub(crate) fn shrink_before_save(&mut self) -> bool {
        if self.collecting.is_some() || self.saved_value("app.settings")["compressCache"] != true {
            return false;
        }
        let root = crate::taking::cache_root(self.settings_dir.as_deref());
        let (Some(session), Some(root), Ok(s)) = (self.session_file(), root, self.session_now())
        else {
            return false;
        };
        let homes = [root.join("untitled"), root.join("recordings")];
        let mut paths: Vec<PathBuf> = s.media.iter().map(|m| m.path.clone()).collect();
        paths.retain(|p| {
            let wav = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav"));
            wav && homes.iter().any(|h| p.starts_with(h))
        });
        paths.sort();
        paths.dedup();
        if paths.is_empty() {
            return false;
        }
        // What a session behind plays, or a file with edits of its own, stays as it is.
        let key = crate::cache_clean::key;
        let behind = self.asides.iter().flat_map(|a| &a.media_src);
        let mut busy: std::collections::HashSet<PathBuf> = behind
            .filter_map(|(_, s)| match s {
                crate::audio::MediaSrc::File(p) | crate::audio::MediaSrc::Stream(p, _) => {
                    Some(key(p))
                }
                crate::audio::MediaSrc::Audio(..) => None,
            })
            .collect();
        let edited = (0..self.files.len()).filter(|i| self.file_dirty(*i));
        busy.extend(edited.filter_map(|i| self.files[i].path.as_deref().map(key)));
        let (tx, done) = channel();
        std::thread::spawn(move || {
            let small = crate::export::cache_flac::compress_files(&root, &paths, &busy);
            let now = |p: &PathBuf| {
                let c = small.iter().find(|c| c.from == *p);
                c.map_or_else(|| p.clone(), |c| c.to.clone())
            };
            let result = CopyResult {
                paths: paths.iter().map(now).collect(),
                ..CopyResult::default()
            };
            let _ = tx.send((paths, result));
        });
        self.collecting = Some(Collecting {
            session,
            save: true,
            shrunk: true,
            done,
        });
        self.chosen = Some("Saving recordings as FLAC...".into());
        true
    }

    /// Takes up a finished copy. True while one is still at work.
    pub fn poll_collect(&mut self) -> bool {
        let Some(job) = self.collecting.as_ref() else {
            return false;
        };
        let (paths, result) = match job.done.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {
                self.collecting = None;
                return false;
            }
        };
        let (session, save, shrunk) = (job.session.clone(), job.save, job.shrunk);
        self.collecting = None;
        // Another session opened meanwhile: the copies stay on disk, nothing is changed.
        if self.session_file() != Some(session) {
            return false;
        }
        let label = match shrunk {
            true => "Compress Recordings",
            false => "Collect Session Media",
        };
        self.use_copies(label, &paths, &result);
        if save {
            if shrunk {
                let n = paths
                    .iter()
                    .zip(&result.paths)
                    .filter(|(a, b)| a != b)
                    .count();
                let s = if n == 1 { "" } else { "s" };
                self.chosen =
                    (n > 0).then(|| format!("Saved {n} recording{s} as FLAC to save disk space."));
                if self.collect_before_save() {
                    return true;
                }
            }
            // What could not be copied is still saved, where it is.
            let said = self.chosen.take();
            if self.write_session() {
                self.chosen = said;
            }
        }
        false
    }

    fn use_copies(&mut self, label: &'static str, paths: &[PathBuf], result: &CopyResult) {
        let moved: Vec<(&PathBuf, &PathBuf)> = paths
            .iter()
            .zip(&result.paths)
            .filter(|(from, to)| from != to)
            .collect();
        let mut count = 0;
        let ran = self.run_ops(label, |s, doc| {
            let mut ops = Vec::new();
            for (i, m) in s.media.iter().enumerate() {
                let Some((_, to)) = moved.iter().find(|(from, _)| Path::new(&m.path) == **from)
                else {
                    continue;
                };
                let mut media = doc["media"][i].clone();
                media["path"] = json!(to);
                if let Some(o) = media.as_object_mut() {
                    o.remove("relative_path");
                }
                ops.push(json!({ "op": "set_media", "media": media }));
            }
            count = ops.len();
            Ok(ops)
        });
        if let Err(e) = ran {
            return self.went_wrong(&e);
        }
        for f in &mut self.files {
            let to = f
                .path
                .as_ref()
                .and_then(|p| moved.iter().find(|(from, _)| *from == p));
            if let Some((_, to)) = to {
                f.path = Some((*to).clone());
            }
        }
        self.chosen = Some(if !result.failed.is_empty() {
            format!(
                "{} could not be copied into the session folder. The session still uses them where \
                 they are.",
                result.failed.len()
            )
        } else if count == 0 {
            "Every file is already in the session folder.".into()
        } else {
            let s = if count == 1 { "" } else { "s" };
            format!(
                "Copied {count} file{s} into the session folder. The session now uses the copies."
            )
        });
    }
}

/// Opens the system's file browser with this file picked (its folder on Linux).
pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(path.parent().unwrap_or(Path::new(".")))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}
