// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! More than one session open at once: opening another sets the one in front aside with its edits,
//! its undo history and where it was looked at, and its row in the Files panel brings it back.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{pos2, Rect};

use crate::audio::MediaSrc;
use crate::histories::Undo;
use crate::multitrack::{DemoTrack, Master};
use crate::shell::{r, Scene, View, P};
use crate::theme::*;
use crate::waveform::WaveData;

/// The first row under the Files panel's headings, and how high a row is.
const TOP: f32 = 72.0;
const ROW: f32 = 20.0;

type Marked = (Option<usize>, Option<(usize, usize)>, Option<(f32, f32)>);

/// An open session behind the one in front.
pub struct Aside {
    pub id: u64,
    pub name: String,
    pub source: Option<(PathBuf, String)>,
    save_to: Option<PathBuf>,
    unsaved_new: bool,
    rate: u32,
    tracks: Vec<DemoTrack>,
    master: Master,
    pub(crate) media: Vec<Option<Arc<WaveData>>>,
    pub(crate) media_src: Vec<(usize, MediaSrc)>,
    history: Undo,
    seconds: f32,
    playhead: f32,
    marked: Marked,
    view: crate::timeline::Timeline,
    #[cfg(all(feature = "media", not(test)))]
    files: crate::session_mix::PlayFiles,
}

impl std::fmt::Debug for Aside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Aside({}, {})", self.id, self.name)
    }
}

impl Aside {
    pub fn dirty(&self) -> bool {
        self.history.snapshot().dirty
    }

    fn plays(&self, wave: &Arc<WaveData>) -> bool {
        let same = |m: &Option<Arc<WaveData>>| m.as_ref().is_some_and(|m| Arc::ptr_eq(m, wave));
        self.media.iter().any(same)
    }
}

/// What a session's row shows.
pub(crate) struct Row {
    /// None is the session in front.
    pub id: Option<u64>,
    pub name: String,
    pub dirty: bool,
    pub seconds: f32,
    pub rate: u32,
}

/// How wide a session's tab is at most, with the button that closes it.
const TAB: f32 = 190.0;
const SHUT: f32 = 20.0;

impl View {
    /// The tabs of the open sessions, in the Editor's title row after its own: only with two or
    /// more, when Settings > Multitrack asks for them, and as many as fit. Each has its place in the list and its box.
    pub fn session_tabs(&self, editor: Rect) -> Vec<(usize, Rect)> {
        let rows = self.session_list();
        if !self.prefs.session_tabs
            || rows.len() < 2
            || !matches!(self.scene, Scene::Multitrack | Scene::Mixer)
        {
            return Vec::new();
        }
        let row = r(
            editor.min.x,
            editor.min.y,
            editor.max.x,
            editor.min.y + 24.0,
        );
        let tabs = self.tabs.borrow();
        let own = tabs.iter().filter(|t| row.contains(t.1.center()));
        let from = own.map(|t| t.1.max.x).fold(row.min.x, f32::max) + 16.0;
        // The front one keeps its place when another comes to the front: they go by when they
        // were opened.
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by_key(|i| rows[*i].id.unwrap_or(self.front_id));
        let wide = ((row.max.x - 34.0 - from) / rows.len() as f32).min(TAB);
        let most = match wide >= 70.0 {
            true => rows.len(),
            false => ((row.max.x - 34.0 - from) / 70.0).max(0.0) as usize,
        };
        let wide = wide.max(70.0);
        let one = |(n, i): (usize, usize)| {
            let x = from + n as f32 * wide;
            (i, r(x, row.min.y + 2.0, x + wide - 3.0, row.max.y))
        };
        order.into_iter().take(most).enumerate().map(one).collect()
    }

    /// A press on one of those tabs: it comes to the front, or its button closes it.
    pub(crate) fn session_tab_pressed(&mut self, editor: Rect, at: egui::Pos2) -> bool {
        let tabs = self.session_tabs(editor);
        let Some((i, b)) = tabs.into_iter().find(|t| t.1.contains(at)) else {
            return false;
        };
        match (at.x > b.max.x - SHUT, self.session_list()[i].id) {
            (true, _) => self.close_session_row(i),
            (_, Some(id)) => self.bring_session(id),
            _ => {}
        }
        true
    }

    pub(crate) fn session_tab_hint(&self, editor: Rect, at: egui::Pos2) -> Option<String> {
        let tabs = self.session_tabs(editor);
        let (i, b) = tabs.into_iter().find(|t| t.1.contains(at))?;
        let name = self.session_list().swap_remove(i).name;
        Some(match at.x > b.max.x - SHUT {
            true => format!("Close {name} (asks to save first)"),
            false => name,
        })
    }

    pub(crate) fn draw_session_tabs(&self, p: &P, editor: Rect) {
        let rows = self.session_list();
        for (i, b) in self.session_tabs(editor) {
            let row = &rows[i];
            let front = row.id.is_none();
            p.rect(b, if front { SURFACE_0 } else { SURFACE_2 });
            p.outline(b, if front { BORDER_STRONG } else { BORDER });
            if front {
                p.rect(r(b.min.x, b.min.y, b.max.x, b.min.y + 2.0), ACCENT);
            }
            let name = r(b.min.x + 9.0, b.min.y, b.max.x - SHUT, b.max.y);
            let cut = p.p.with_clip_rect(p.p.clip_rect().intersect(name));
            let star = if row.dirty { " *" } else { "" };
            let ink = if front { TEXT } else { TEXT_DIM };
            let said = format!("{}{star}", row.name);
            P { p: &cut }.text(name.min.x, b.center().y, &said, FONT_SIZE_SMALL, ink);
            p.text_center(b.max.x - 11.0, b.center().y, "\u{d7}", 13.0, TEXT_DIM);
        }
    }

    /// A session is open, whichever editor shows.
    pub(crate) fn has_session(&self) -> bool {
        matches!(self.scene, Scene::Multitrack | Scene::Mixer)
            || self.session_source.is_some()
            || self.tracks.iter().any(|t| !t.clips.is_empty())
    }

    /// The sessions in the Files panel: the one in front, then the others.
    pub(crate) fn session_list(&self) -> Vec<Row> {
        let front = (self.has_session() && !self.untouched()).then(|| Row {
            id: None,
            name: match self.name.is_empty() {
                true => "Untitled Session".into(),
                false => self.name.clone(),
            },
            dirty: self.session_dirty(),
            seconds: self
                .tracks
                .iter()
                .flat_map(|t| &t.clips)
                .map(|c| c.start + c.length)
                .fold(0.0, f32::max),
            rate: self.session_rate,
        });
        let others = self.asides.iter().map(|a| Row {
            id: Some(a.id),
            name: a.name.clone(),
            dirty: a.dirty(),
            seconds: a.seconds,
            rate: a.rate,
        });
        front.into_iter().chain(others).collect()
    }

    /// How far the Files list is scrolled: no further than there is.
    pub(crate) fn files_down(&self) -> f32 {
        if self.quick.down <= 0.0 {
            return 0.0;
        }
        let (w, h) = self.size;
        self.quick
            .down
            .min(self.files_most(crate::shell::layout(w, h).files))
    }

    /// How far under the Files panel's top its first file is.
    pub(crate) fn first_file(&self) -> f32 {
        TOP + ROW * self.rows_before() as f32 - self.files_down()
    }

    /// How many rows are over the first file: the sessions, or the file open without a list.
    pub(crate) fn rows_before(&self) -> usize {
        let listed = self.files.iter().any(|f| Arc::ptr_eq(&f.wave, &self.wave));
        let bare = self.scene == Scene::Waveform && !listed;
        self.session_list().len().max(usize::from(bare))
    }

    /// The session's row at a height in the Files panel.
    pub(crate) fn session_at(&self, y: f32) -> Option<usize> {
        if y < TOP {
            return None;
        }
        let i = ((y - TOP + self.files_down()) / ROW).floor();
        (i >= 0.0 && (i as usize) < self.session_list().len()).then_some(i as usize)
    }

    /// Whether an open session that is not in front plays this audio.
    pub(crate) fn aside_plays(&self, wave: &Arc<WaveData>) -> bool {
        self.asides.iter().any(|a| a.plays(wave))
    }

    /// Makes room for another session. A new one nobody has touched is dropped.
    pub fn set_aside(&mut self) {
        self.press(crate::shell::Transport::Stop);
        self.front_session_history();
        let blank = self.tracks.iter().all(|t| t.clips.is_empty()) && !self.session_dirty();
        if self.session_source.is_none() || (self.unsaved_new && blank) {
            return self.clear_session();
        }
        // What is not saved gets a recovery copy.
        #[cfg(all(feature = "media", not(test)))]
        self.keep_copy();
        let name = self.name.clone();
        let seconds = self.session_list().first().map_or(0.0, |r| r.seconds);
        self.aside_ids += 1;
        let aside = Aside {
            id: std::mem::replace(&mut self.front_id, self.aside_ids),
            name,
            source: self.session_source.take(),
            save_to: self.save_to.take(),
            unsaved_new: std::mem::take(&mut self.unsaved_new),
            rate: self.session_rate,
            tracks: std::mem::take(&mut self.tracks),
            master: std::mem::take(&mut self.master),
            media: std::mem::take(&mut self.media),
            media_src: std::mem::take(&mut self.media_src),
            history: std::mem::replace(&mut self.history, Undo::new(None, None, None)),
            seconds,
            playhead: self.playhead,
            marked: (self.selected_track, self.selected_clip, self.mt_selection),
            view: self.mt_view,
            #[cfg(all(feature = "media", not(test)))]
            files: match self.play_files.lock() {
                Ok(mut f) => std::mem::take(&mut *f),
                Err(_) => Default::default(),
            },
        };
        self.asides.push(aside);
        self.clear_session();
    }

    /// Forgets the decoded sound no open session and no row of the Files panel plays.
    pub(crate) fn drop_unused_sound(&mut self) {
        let mut pcm = std::mem::take(&mut self.pcm);
        pcm.retain(|(w, _)| {
            let same = |x: &Arc<WaveData>| Arc::ptr_eq(x, w);
            same(&self.wave)
                || self.media.iter().flatten().any(same)
                || self
                    .files
                    .iter()
                    .chain(&self.taken_files)
                    .any(|f| same(&f.wave) || f.of_session.as_ref().is_some_and(same))
                || self.clip_board.iter().any(|c| c.plays(w))
                || self
                    .boards
                    .iter()
                    .any(|b| b.1.as_ref().is_some_and(|c| c.plays(w)))
                || self.aside_plays(w)
        });
        self.pcm = pcm;
    }

    /// After files were closed: their sound goes, and so does the picture of the one that was open.
    pub(crate) fn let_closed_sound_go(&mut self) {
        let same = |w: &Arc<WaveData>| Arc::ptr_eq(w, &self.wave);
        let shown =
            self.files.iter().any(|f| same(&f.wave)) || self.media.iter().flatten().any(same);
        if self.wave_doc.is_none() && !shown && !self.demo {
            self.wave = Arc::new(crate::waveedit::wave_data("", &[], 48_000, 2));
        }
        if self.wave_doc.is_none() {
            #[cfg(all(feature = "media", not(test)))]
            self.spectrum.let_go();
            self.quick.let_go();
            self.live
                .borrow_mut()
                .remove(&Self::live_key(crate::multitrack::WAVE, None));
        }
        self.drop_unused_sound();
    }

    /// Closes the session in front for good, its recovery copy included.
    pub(crate) fn close_front(&mut self) {
        #[cfg(all(feature = "media", not(test)))]
        self.drop_copy();
        self.clear_session();
    }

    /// Another session has to wait for a recording, whose takes belong to the one in front.
    pub(crate) fn taking_blocks(&mut self) -> bool {
        let busy = self.recording || self.taking.is_some();
        if busy {
            self.chosen = Some("Stop recording before you change to another session.".into());
        }
        busy
    }

    /// Brings the open session `id` to the front, setting aside the one that is there.
    pub fn bring_session(&mut self, id: u64) {
        let Some(i) = self.asides.iter().position(|a| a.id == id) else {
            return;
        };
        let a = self.asides.remove(i);
        self.set_aside();
        self.take_front(a);
    }

    fn take_front(&mut self, a: Aside) {
        self.front_id = a.id;
        self.name = a.name;
        self.session_source = a.source;
        self.save_to = a.save_to;
        self.unsaved_new = a.unsaved_new;
        self.session_rate = a.rate;
        self.tracks = a.tracks;
        self.master = a.master;
        self.media = a.media;
        self.media_src = a.media_src;
        self.front_session_history();
        self.history = a.history;
        (self.selected_track, self.selected_clip, self.mt_selection) = a.marked;
        self.mt_view = a.view;
        #[cfg(all(feature = "media", not(test)))]
        if let Ok(mut f) = self.play_files.lock() {
            *f = a.files;
        }
        self.set_scene(Scene::Multitrack);
        self.playhead = a.playhead;
        self.end = a.seconds;
        self.chosen = Some(format!("{} is in front.", self.name));
    }

    /// After the session in front closed: the last one set aside comes back. False without one.
    pub(crate) fn next_session(&mut self) -> bool {
        match self.asides.pop() {
            Some(a) => {
                self.take_front(a);
                true
            }
            None => false,
        }
    }

    /// The open session kept in the file at `path`, when there is one behind the one in front.
    pub(crate) fn aside_of(&self, path: &Path) -> Option<u64> {
        let same = |a: &&Aside| {
            let from = a
                .save_to
                .as_deref()
                .or(a.source.as_ref().map(|s| s.0.as_path()));
            from.is_some_and(|p| same_place(p, path))
        };
        self.asides.iter().find(same).map(|a| a.id)
    }

    /// The session in front is the one kept in the file at `path`.
    pub(crate) fn in_front(&self, path: &Path) -> bool {
        let from = self
            .save_to
            .as_deref()
            .or(self.session_source.as_ref().map(|s| s.0.as_path()));
        from.is_some_and(|p| same_place(p, path))
    }

    /// A press on a session's row, its close button included.
    pub(crate) fn session_pressed(&mut self, rect: Rect, at: egui::Pos2) -> bool {
        let Some(i) = self.session_at(at.y - rect.min.y) else {
            return false;
        };
        self.list.focus = true;
        // The close button shows on the row that is picked.
        let was = self.picked_session == Some(i) && self.selected_file.is_none();
        self.pick_files(&[]);
        self.picked_session = Some(i);
        if was && at.x > rect.max.x - 22.0 {
            self.close_session_row(i);
        }
        true
    }

    /// Shows the session of a row in the Multitrack editor.
    pub(crate) fn open_session_row(&mut self, i: usize) {
        if self.taking_blocks() {
            return;
        }
        match self.session_list().get(i).map(|r| r.id) {
            Some(Some(id)) => self.leave(crate::window_commands::After::Bring(id)),
            Some(None) => self.set_scene(Scene::Multitrack),
            None => {}
        }
    }

    pub(crate) fn close_session_row(&mut self, i: usize) {
        if self.taking_blocks() {
            return;
        }
        if let Some(Some(id)) = self.session_list().get(i).map(|r| r.id) {
            self.bring_session(id);
        }
        self.picked_session = None;
        self.leave(crate::window_commands::After::CloseSession);
    }

    pub(crate) fn draw_sessions(&self, p: &P, rect: Rect) {
        let inside = P {
            p: &p
                .p
                .with_clip_rect(p.p.clip_rect().intersect(Self::files_box(rect))),
        };
        let p = &inside;
        let x = self.file_columns(rect);
        for (i, s) in self.session_list().iter().enumerate() {
            let y = rect.min.y + TOP + i as f32 * ROW - self.files_down();
            let mid = y + ROW / 2.0;
            let front = s.id.is_none();
            let on = self.picked_session == Some(i) && self.selected_file.is_none();
            let ground = if on { SURFACE_3 } else { SURFACE_1 };
            p.rect(r(rect.min.x, y, rect.max.x, y + ROW), ground);
            p.hline(y + ROW - 1.0, rect.min.x, rect.max.x, SURFACE_0);
            let (l, t) = (rect.min.x, y);
            // A page of lines, the sign of a session.
            p.outline(r(l + 7.0, t + 5.0, l + 17.0, t + 15.0), TEXT_DIM);
            for k in 1..4 {
                let at = t + 5.0 + 2.5 * k as f32;
                p.hline(at.round(), l + 7.0, l + 17.0, TEXT_DIM);
            }
            let ink = match (front, self.scene) {
                (true, Scene::Multitrack | Scene::Mixer) => ACCENT,
                (true, _) => TEXT,
                _ => TEXT_DIM,
            };
            let star = if s.dirty { " *" } else { "" };
            let name = P {
                p: &p
                    .p
                    .with_clip_rect(p.p.clip_rect().intersect(r(l, y, x[1], y + ROW))),
            };
            let said = format!("{}{star}", s.name);
            match front {
                true => name.strong(l + 23.0, mid, &said, FONT_SIZE, ink),
                false => {
                    name.text(l + 23.0, mid, &said, FONT_SIZE, ink);
                }
            }
            let green = egui::Color32::from_rgb(0x3d, 0x8f, 0x6a);
            p.p.circle_filled(pos2(x[1] + 11.0, mid), 3.0, green);
            let state = if front { "Session" } else { "Open" };
            p.text(x[1] + 20.0, mid, state, FONT_SIZE_SMALL, TEXT);
            let long = crate::files_list::clock(s.seconds);
            p.text_right(x[3] - 6.0, mid, &long, FONT_SIZE_SMALL, TEXT_DIM);
            let hz = format!("{} Hz", s.rate);
            p.text_right(x[4] - 6.0, mid, &hz, FONT_SIZE_SMALL, TEXT_DIM);
            if on {
                let c = pos2(rect.max.x - 11.0, mid);
                p.rect(r(c.x - 10.0, y, rect.max.x, y + ROW), ground);
                let line = egui::Stroke::new(1.2, TEXT_DIM);
                for d in [-1.0, 1.0] {
                    let ends = [
                        pos2(c.x - 3.5, mid - 3.5 * d),
                        pos2(c.x + 3.5, mid + 3.5 * d),
                    ];
                    p.p.line_segment(ends, line);
                }
            }
        }
    }
}

/// Two ways to write the same file's place.
fn same_place(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    plain(a) == plain(b)
}
