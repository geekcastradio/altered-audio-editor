// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Files that could not be read: they stay in the Files panel with their reason, can be read again
//! or let go, and Link Media points the session at where the file is now.

use std::path::Path;
use std::sync::Arc;

use crate::shell::{FileRow, StreamOf, View};

/// What a stream's row is found by, and its clips are called.
fn stream_name(of: &StreamOf) -> String {
    let file = of.path.file_name();
    let file = file.map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    format!("{file} - {}", of.label)
}

impl View {
    /// Lists a file in the Files panel; what is open stays open. A file that is there is only
    /// selected.
    pub fn list_read(
        &mut self,
        path: Option<&Path>,
        wave: crate::waveform::WaveData,
        pcm: Option<crate::audio::Audio>,
        rate: u32,
    ) {
        let there = |f: &FileRow| path.is_some() && f.path.as_deref() == path && f.error.is_none();
        if let Some(i) = self.files.iter().position(there) {
            self.selected_file = Some(i);
            self.chosen = Some("That file is already in the Files panel.".into());
            return;
        }
        self.files
            .retain(|f| path.is_none() || f.path.as_deref() != path);
        let wave = Arc::new(wave);
        if let Some(pcm) = &pcm {
            self.set_pcm(&wave, pcm.clone());
        }
        let doc = pcm.map(|pcm| crate::waveedit::WaveDoc::drawn(&wave, pcm, rate));
        self.files.push(FileRow {
            stream: None,
            history: None,
            live: false,
            own: false,
            error: None,
            name: wave.name.clone(),
            path: path.map(Path::to_path_buf),
            chain: Default::default(),
            of_session: path.map(|_| wave.clone()),
            wave: wave.clone(),
            doc,
        });
        self.selected_file = Some(self.files.len() - 1);
        if let Some(path) = path {
            self.imported.push((path.to_path_buf(), wave));
        }
    }

    /// A file is in the Files panel.
    pub fn has_file(&self, path: &Path) -> bool {
        self.files.iter().any(|f| f.path.as_deref() == Some(path))
    }

    /// The other audio streams of the file at `path`, each with its id, its name and its size:
    /// listed under it, with what is open and picked left as it is. They are read when they are
    /// first used. Nothing is listed for a file that was closed since.
    pub fn list_streams(&mut self, path: &Path, others: &[(u32, String, (u32, u16, u64))]) {
        if !self.has_file(path) {
            return;
        }
        for (id, label, size) in others {
            let of = StreamOf {
                path: path.to_path_buf(),
                id: *id,
                label: label.clone(),
            };
            let same = |s: &StreamOf| s.path == of.path && s.id == of.id;
            if let Some(f) = self
                .files
                .iter_mut()
                .find(|f| f.stream.as_ref().is_some_and(same))
            {
                f.name = stream_name(&of);
                f.stream = Some(of);
                continue;
            }
            let wave = crate::waveform::WaveData::stand_in(stream_name(&of), *size);
            self.push_stream(of, Arc::new(wave), false);
        }
    }

    pub(crate) fn push_stream(
        &mut self,
        of: StreamOf,
        wave: Arc<crate::waveform::WaveData>,
        of_session: bool,
    ) {
        self.files.push(FileRow {
            history: None,
            live: false,
            own: false,
            error: None,
            name: stream_name(&of),
            path: None,
            stream: Some(of),
            chain: Default::default(),
            of_session: of_session.then(|| wave.clone()),
            wave,
            doc: None,
        });
    }

    /// The streams of a file that was closed go with it, unless something plays or changed them.
    pub fn drop_lost_streams(&mut self) {
        let lost = |i: &usize| {
            let f = &self.files[*i];
            let of = f.stream.as_ref().filter(|s| !self.has_file(&s.path));
            of.is_some()
                && f.of_session.is_none()
                && f.doc.as_ref().is_none_or(|d| !d.edited)
                && !Arc::ptr_eq(&f.wave, &self.wave)
                && !self.file_used(*i)
        };
        let lost: Vec<usize> = (0..self.files.len()).filter(lost).collect();
        if lost.is_empty() {
            return;
        }
        for i in lost.into_iter().rev() {
            self.files.remove(i);
        }
        self.pick_files(&[]);
    }

    /// Once all the files of an import are read: they join the session, as one undo step, so they
    /// are saved with it.
    #[cfg(all(feature = "media", not(test)))]
    pub fn join_imported(&mut self) {
        if self.imported.is_empty() {
            return;
        }
        let new = std::mem::take(&mut self.imported);
        let Ok(mut s) = self.session_now() else {
            return;
        };
        let mut ids = self.media_numbers(&s);
        let mut n = 0;
        for (path, wave) in new {
            if s.media.iter().any(|m| m.path == path) {
                continue;
            }
            let src = crate::audio::MediaSrc::File(path);
            let Ok(m) = crate::session_save::media_ref(&src, 0, Path::new("")) else {
                continue;
            };
            self.media.push(Some(wave));
            ids.push((self.media.len() - 1, m.id.to_string()));
            s.media.push(m);
            n += 1;
        }
        if n == 0 {
            return;
        }
        let label = match n {
            1 => "Import File",
            _ => crate::fx_line::kept(format!("Import {n} Files")),
        };
        if let Err(e) = self.take_session(label, s, ids) {
            return self.went_wrong(&e);
        }
        self.chosen = Some(match n {
            1 => "Imported 1 file.".into(),
            n => format!("Imported {n} files."),
        });
    }

    /// After Undo or Redo took files out of the session or put them back: the Files panel follows.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn files_follow_session(&mut self) {
        let Ok(s) = self.session_now() else { return };
        let has = |p: &Path| s.media.iter().any(|m| m.path == p);
        // Rows an open session behind this one plays stay.
        let played = self.files.iter().filter(|f| self.aside_plays(&f.wave));
        let asides: Vec<_> = played.map(|f| f.wave.clone()).collect();
        self.files.retain(|f| {
            let own = f.of_session.is_some() && f.error.is_none() && f.history.is_none();
            !own || f.live
                || asides.iter().any(|w| Arc::ptr_eq(w, &f.wave))
                || f.path.as_deref().is_none_or(has)
        });
        let rate = self.output_rate().unwrap_or(48_000);
        for (n, id) in self.media_numbers(&s) {
            let m = s.media.iter().find(|m| m.id.to_string() == id);
            let Some((m, Some(wave))) = m.zip(self.media.get(n).cloned()) else {
                continue;
            };
            if let Some(id) = m.stream {
                let same = |s: &StreamOf| s.path == m.path && s.id == id;
                if !self
                    .files
                    .iter()
                    .any(|f| f.stream.as_ref().is_some_and(same))
                {
                    let (path, label) = (m.path.clone(), format!("Audio {id}"));
                    self.push_stream(StreamOf { path, id, label }, wave, true);
                }
                continue;
            }
            let there = |f: &FileRow| f.path.as_deref() == Some(m.path.as_path());
            if self.files.iter().any(there) {
                continue;
            }
            let doc = self
                .pcm_of(&wave)
                .map(|pcm| crate::waveedit::WaveDoc::drawn(&wave, pcm, rate));
            self.files.push(FileRow {
                stream: None,
                history: None,
                live: false,
                own: false,
                error: None,
                name: wave.name.clone(),
                path: Some(m.path.clone()),
                chain: Default::default(),
                of_session: Some(wave.clone()),
                wave,
                doc,
            });
        }
        self.selected_file = self.selected_file.filter(|i| *i < self.files.len());
    }

    /// Lists a file that could not be read. `of_session` marks one the open session uses.
    pub fn list_unread(&mut self, path: &Path, why: Option<String>, of_session: bool) {
        if self
            .files
            .iter()
            .any(|f| f.path.as_deref() == Some(path) && f.error.is_none())
        {
            return;
        }
        let why = why.unwrap_or_else(|| {
            if path.exists() {
                "Could not read this file.".into()
            } else {
                "This file was not found. Link Media points to where it is now.".into()
            }
        });
        self.files
            .retain(|f| f.path.as_deref() != Some(path) || f.error.is_none());
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let wave = Arc::new(crate::media_less_wave(&name, 48_000, 0));
        self.files.push(FileRow {
            stream: None,
            history: None,
            live: false,
            own: false,
            error: Some(why),
            name,
            path: Some(path.to_path_buf()),
            chain: Default::default(),
            of_session: of_session.then(|| wave.clone()),
            wave,
            doc: None,
        });
    }

    /// The rows that could not be read: of those picked, or all.
    pub(crate) fn unread(&self, picked: bool) -> impl Iterator<Item = usize> + '_ {
        let only = picked.then(|| self.picked_files());
        (0..self.files.len()).filter(move |i| {
            self.files[*i].error.is_some() && only.as_ref().is_none_or(|p| p.contains(i))
        })
    }

    /// Link Media takes the one file picked, when it is on disk or was.
    pub(crate) fn can_link(&self) -> bool {
        let picked = self.picked_files();
        let one = matches!(picked[..], [i] if self.files[i].path.is_some());
        one && !self.recording
    }

    pub(crate) fn unread_act(&mut self, what: &str) {
        match what {
            "link" => self.want_link = self.picked_files().first().copied(),
            "retry" => {
                let all: Vec<_> = self.unread(true).collect();
                let paths = all.iter().filter_map(|i| self.files[*i].path.clone());
                self.want_retry = paths.collect();
            }
            "dismiss" | "dismiss-picked" => {
                let mut gone: Vec<_> = self.unread(what == "dismiss-picked").collect();
                gone.sort_unstable();
                for i in gone.into_iter().rev() {
                    self.files.remove(i);
                }
                self.pick_files(&[]);
            }
            "cancel" => self.stop_reading = true,
            _ => {}
        }
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    /// The file at `new`, read, takes the place of the one at `old`: in the list, and in every
    /// clip of the session as one undo step.
    pub fn link_file(
        &mut self,
        old: &Path,
        new: &Path,
        wave: crate::waveform::WaveData,
        pcm: Option<crate::audio::Audio>,
    ) {
        let at = |v: &View, p: &Path| v.files.iter().position(|f| f.path.as_deref() == Some(p));
        if old != new && at(self, new).is_some() {
            self.chosen = Some("That file is already in the Files panel.".into());
            return;
        }
        let wave = Arc::new(wave);
        if let Some(pcm) = &pcm {
            self.set_pcm(&wave, pcm.clone());
        }
        if let Err(e) = self.link_session(old, new, &wave) {
            return self.went_wrong(&e);
        }
        let rate = self.output_rate().unwrap_or(48_000);
        let doc = pcm.map(|pcm| crate::waveedit::WaveDoc::drawn(&wave, pcm, rate));
        if let Some(i) = at(self, old) {
            let f = &mut self.files[i];
            f.name = wave.name.clone();
            f.path = Some(new.to_path_buf());
            f.of_session = f.of_session.is_some().then(|| wave.clone());
            (f.error, f.doc, f.history) = (None, doc, None);
            f.wave = wave.clone();
        }
        self.chosen = Some(match old == new {
            true => format!("Read {}.", wave.name),
            false => format!("Linked to {}.", new.display()),
        });
    }

    fn link_session(
        &mut self,
        old: &Path,
        new: &Path,
        wave: &Arc<crate::waveform::WaveData>,
    ) -> Result<(), String> {
        let mut s = self.session_now()?;
        let mut ids = self.media_numbers(&s);
        let mut any = false;
        for m in s.media.iter_mut().filter(|m| m.path == old) {
            m.path = new.to_path_buf();
            m.relative_path = None;
            // The clips' sound gets a number of its own, so undo finds the one before. It goes
            // first: the clips take the first number that has their id.
            self.media.push(Some(wave.clone()));
            ids.insert(0, (self.media.len() - 1, m.id.to_string()));
            any = true;
        }
        if !any {
            return Ok(());
        }
        if old == new {
            // Reading it again changes nothing in the session.
            return self.keep_ids(s, ids);
        }
        self.take_session("Link Media", s, ids)
    }
}
