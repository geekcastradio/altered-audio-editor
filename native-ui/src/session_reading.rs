// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A session shows at once, and its audio files are read behind it. Until a file is read its clips
//! hold a flat stand-in as long as the session says the file is; the waveform takes its place when
//! it is there. The session plays from the files themselves, so it can be heard before that. What
//! the Waveform editor needs of a file comes last, one file at a time.

use egui::{Pos2, Rect};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};

use crate::shell::View;
use crate::waveform::WaveData;

/// How many waveforms are read at once. More than this only makes a hard disk jump about.
const AT_ONCE: usize = 3;

/// The flat line for a file of which only the length is known.
pub fn stand_in(path: &Path, size: (u32, u16, u64)) -> WaveData {
    let name = path.file_name();
    let name = name.map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    WaveData::stand_in(name, size)
}

/// What the question about missing files is called.
pub(crate) const MISSING: &str = "ask:missing:";

struct Card {
    title: String,
    name: String,
    share: f32,
    note: &'static str,
}

/// A file being opened that belongs to no open session yet.
#[derive(Clone)]
struct Opening {
    id: u64,
    name: String,
    share: f32,
    since: std::time::Instant,
}

static OPENING: Mutex<Vec<Opening>> = Mutex::new(Vec::new());

/// Shows one file on the card until this is dropped.
pub struct Shown(u64);

impl Shown {
    pub fn new(name: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut all) = OPENING.lock() {
            all.push(Opening {
                id,
                name: name.into(),
                share: 0.0,
                since: std::time::Instant::now(),
            });
        }
        Self(id)
    }

    /// How much of it is read, from 0 to 1.
    pub fn share(&self, share: f32) {
        if let Ok(mut all) = OPENING.lock() {
            if let Some(o) = all.iter_mut().find(|o| o.id == self.0) {
                o.share = share;
            }
        }
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        if let Ok(mut all) = OPENING.lock() {
            all.retain(|o| o.id != self.0);
        }
    }
}

/// A file being read: the stand-in, or the waveform once that is there and its sound is not.
#[derive(Debug, Clone)]
pub struct Waits {
    pub wave: Weak<WaveData>,
    pub path: PathBuf,
    /// How much of the waveform is read.
    pub share: f32,
}

struct Task {
    path: PathBuf,
    stream: Option<u32>,
    /// What stands for the file now. Gone when the session was closed: then nothing is read.
    of: Weak<WaveData>,
}

enum Part {
    Wave(Weak<WaveData>, PathBuf, Result<Arc<WaveData>, String>),
    /// How much of a waveform is read, from 0 to 1.
    Share(Weak<WaveData>, f32),
    Sound(Weak<WaveData>, Option<crate::audio::Audio>),
}

/// The files of the open sessions that are being read.
pub struct Reading {
    waves: Arc<Mutex<VecDeque<Task>>>,
    sounds: Arc<Mutex<VecDeque<Task>>>,
    rx: Receiver<Part>,
}

impl Reading {
    /// Starts on `files`: each with its stream and its stand-in. `rate` is the sound output's.
    pub fn start(
        files: Vec<(PathBuf, Option<u32>, Weak<WaveData>)>,
        rate: Option<u32>,
        wake: impl Fn() + Send + Sync + Clone + 'static,
    ) -> Self {
        let threads = files.len().min(AT_ONCE);
        let tasks = files
            .into_iter()
            .map(|(path, stream, of)| Task { path, stream, of });
        let waves = Arc::new(Mutex::new(tasks.collect::<VecDeque<_>>()));
        let sounds = Arc::new(Mutex::new(VecDeque::new()));
        let (tx, rx) = channel();
        // The last thread to finish with the waveforms reads the sound.
        let left = Arc::new(std::sync::atomic::AtomicUsize::new(threads));
        for _ in 0..threads {
            let (waves, sounds, tx) = (waves.clone(), sounds.clone(), tx.clone());
            let (left, wake) = (left.clone(), wake.clone());
            std::thread::spawn(move || {
                read_waves(&waves, &sounds, &tx, &wake);
                if left.fetch_sub(1, std::sync::atomic::Ordering::AcqRel) == 1 {
                    read_sounds(&sounds, &tx, rate, &wake);
                }
            });
        }
        Self { waves, sounds, rx }
    }

    /// Reads the sound of `wave` before that of the others.
    fn first(&self, wave: &Weak<WaveData>) {
        if let Ok(mut all) = self.sounds.lock() {
            if let Some(i) = all.iter().position(|t| t.of.ptr_eq(wave)) {
                if let Some(t) = all.remove(i) {
                    all.push_front(t);
                }
            }
        }
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        for all in [&self.waves, &self.sounds] {
            if let Ok(mut all) = all.lock() {
                all.clear();
            }
        }
    }
}

fn next(all: &Mutex<VecDeque<Task>>) -> Option<Task> {
    all.lock().ok()?.pop_front()
}

fn read_waves(
    waves: &Mutex<VecDeque<Task>>,
    sounds: &Mutex<VecDeque<Task>>,
    tx: &Sender<Part>,
    wake: &impl Fn(),
) {
    while let Some(t) = next(waves) {
        if t.of.strong_count() == 0 {
            continue;
        }
        let mut last = 0.0;
        let told = |share: f64| {
            if share - last >= 0.01 {
                last = share;
                let _ = tx.send(Part::Share(t.of.clone(), share as f32));
                wake();
            }
            // Nobody waits for it once the session is closed or the reading was cancelled.
            t.of.strong_count() > 0
        };
        let read = crate::media::wave_data_told(&t.path, t.stream, told).map(Arc::new);
        if let (Ok(w), Ok(mut all)) = (&read, sounds.lock()) {
            all.push_back(Task {
                path: t.path.clone(),
                stream: t.stream,
                of: Arc::downgrade(w),
            });
        }
        if tx.send(Part::Wave(t.of, t.path, read)).is_err() {
            return;
        }
        wake();
    }
}

fn read_sounds(
    sounds: &Mutex<VecDeque<Task>>,
    tx: &Sender<Part>,
    rate: Option<u32>,
    wake: &impl Fn(),
) {
    while let Some(t) = next(sounds) {
        if t.of.strong_count() == 0 {
            continue;
        }
        let sound = rate.and_then(|r| {
            let read = crate::sound::decode_stream(&t.path, r, t.stream);
            read.map_err(|e| eprintln!("Could not play {}: {e}", t.path.display()))
                .ok()
        });
        if tx.send(Part::Sound(t.of, sound)).is_err() {
            return;
        }
        wake();
    }
}

impl View {
    /// Starts reading the files whose clips hold a stand-in.
    pub fn read_session_files(&mut self, wake: impl Fn() + Send + Sync + Clone + 'static) {
        let Ok(s) = self.session_now() else { return };
        let mut files: Vec<(PathBuf, Option<u32>, Weak<WaveData>)> = Vec::new();
        for (n, id) in self.media_numbers(&s) {
            let m = s.media.iter().find(|m| m.id.to_string() == id);
            let wave = self.media.get(n).and_then(Option::as_ref);
            let (Some(m), Some(wave)) = (m, wave) else {
                continue;
            };
            let of = Arc::downgrade(wave);
            let known = files.iter().any(|f| f.2.ptr_eq(&of));
            if !known && self.stands_in(wave) {
                files.push((m.path.clone(), m.stream, of));
            }
        }
        if files.is_empty() {
            return;
        }
        let rate = self.output_rate();
        self.readings.push(Reading::start(files, rate, wake));
    }

    /// How many of the front session's files have their waveform, how many it plays, and how much of
    /// all of them is read. None once all of them are.
    pub(crate) fn waves_read(&self) -> Option<(usize, usize, f32)> {
        if self.waits.is_empty() {
            return None;
        }
        let all: Vec<_> = self.media.iter().flatten().collect();
        let left = all.iter().filter(|w| w.is_stand_in()).count();
        // By how long the files are, so a long one does not hold the bar still.
        let long: f64 = all.iter().map(|w| w.length as f64).sum();
        let read = |w: &&&Arc<WaveData>| {
            let share = if w.is_stand_in() {
                self.share_read(w)
            } else {
                1.0
            };
            w.length as f64 * f64::from(share)
        };
        let read: f64 = all.iter().map(|w| read(&w)).sum();
        (left > 0).then_some((all.len() - left, all.len(), (read / long.max(1.0)) as f32))
    }

    fn share_read(&self, wave: &Arc<WaveData>) -> f32 {
        let of = Arc::downgrade(wave);
        let one = self.waits.iter().find(|w| w.wave.ptr_eq(&of));
        one.map_or(0.0, |w| w.share)
    }

    /// What the card over the editor says: the file, how far it is, and what is left.
    fn opening(&self) -> Option<Card> {
        if let Some((done, all, share)) = self.waves_read() {
            let now = self.waits.iter().find(|w| w.share > 0.0 && w.share < 1.0);
            let name = now.or(self.waits.first()).and_then(|w| w.path.file_name());
            return Some(Card {
                title: format!("Reading audio files: {done} of {all}"),
                name: name.map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                share,
                note: "You can play and edit while they are read.",
            });
        }
        let one = OPENING.lock().ok()?.first().cloned()?;
        // What is quick is not worth a card.
        if one.since.elapsed().as_millis() < 400 {
            return None;
        }
        Some(Card {
            title: "Opening".into(),
            name: one.name,
            share: one.share,
            note: "",
        })
    }

    /// Where the card and its Cancel button are.
    fn card_box(&self, w: f32, h: f32) -> (Rect, Rect) {
        let e = crate::shell::layout(w, h).editor;
        let wide = 460f32.min(e.width() - 16.0);
        let top = e.min.y + 112.0;
        let x = (e.center().x - wide / 2.0).round();
        let b = crate::shell::r(x, top, x + wide, top + 104.0);
        let (right, low) = (b.max.x - 14.0, b.max.y - 10.0);
        (b, crate::shell::r(right - 72.0, low - 24.0, right, low))
    }

    /// A press on the card's Cancel button.
    pub(crate) fn card_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.dialog.is_some() || self.modal.is_some() || self.opening().is_none() {
            return false;
        }
        let (all, cancel) = self.card_box(w, h);
        if cancel.contains(at) {
            self.stop_reading = true;
        }
        all.contains(at)
    }

    /// Says over the editor what is being read, how far it is and how long it still takes.
    pub(crate) fn draw_reading(&self, p: &crate::shell::P, w: f32, h: f32) {
        use crate::shell::r;
        use crate::theme::*;
        let Some(c) = self.opening() else {
            return;
        };
        let (b, cancel) = self.card_box(w, h);
        p.p.rect_filled(b.expand(4.0), 8.0, egui::Color32::from_black_alpha(90));
        p.p.rect_filled(b, 5.0, SURFACE_2);
        p.outline_round(b, BORDER_STRONG, 5.0);
        let (x0, x1) = (b.min.x + 16.0, b.max.x - 16.0);
        p.strong(x0, b.min.y + 17.0, &c.title, FONT_SIZE, TEXT);
        let room = x1 - x0 - crate::form::measure(&c.title, FONT_SIZE, true) - 20.0;
        let name = crate::menus::shorten(&c.name, FONT_SIZE_SMALL, room);
        let wide = crate::form::measure(&name, FONT_SIZE_SMALL, false);
        p.own_text(x1 - wide, b.min.y + 17.0, &name, FONT_SIZE_SMALL, TEXT_DIM);
        let bar = r(x0, b.min.y + 33.0, x1 - 44.0, b.min.y + 43.0);
        p.p.rect_filled(bar, 5.0, SURFACE_0);
        let filled = bar.width() * c.share.clamp(0.0, 1.0);
        if filled >= 1.0 {
            let done = r(
                bar.min.x,
                bar.min.y,
                bar.min.x + filled.max(10.0),
                bar.max.y,
            );
            p.p.rect_filled(done, 5.0, ACCENT);
        }
        let share = format!("{}%", (c.share * 100.0) as u32);
        p.text_right(x1, bar.center().y, &share, FONT_SIZE, TEXT);
        let left = crate::modal::time_left(c.share).unwrap_or_default();
        p.text(x0, b.min.y + 58.0, &left, FONT_SIZE_SMALL, TEXT);
        p.text(x0, b.min.y + 82.0, c.note, FONT_SIZE_SMALL, TEXT_DIM);
        p.p.rect_filled(cancel, 3.0, SURFACE_3);
        p.outline_round(cancel, BORDER_STRONG, 3.0);
        p.text_center(
            cancel.center().x,
            cancel.center().y,
            "Cancel",
            FONT_SIZE,
            TEXT,
        );
    }

    /// Says which files of the session just opened were not found, and offers to point at them.
    pub fn ask_missing(&mut self) {
        let bad = self
            .files
            .iter()
            .filter(|f| f.error.is_some() && f.of_session.is_some());
        let names: Vec<String> = bad.map(|f| f.name.clone()).collect();
        if names.is_empty() {
            return;
        }
        let all = self.files.iter().filter(|f| f.of_session.is_some()).count();
        let few: Vec<&str> = names.iter().take(4).map(String::as_str).collect();
        let more = match names.len() - few.len() {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        let text = format!(
            "{} of the {all} files in this session were not found: {}{more}. Their clips stay where they are and say Media offline. Link Media points to where a file is now, and finds the others in the same folder.",
            names.len(),
            few.join(", ")
        );
        let key = format!("{MISSING}{}:{}", self.name, names.len());
        crate::dialogs::ask(&key, "Files Not Found", &text, &["OK", "Link Media..."]);
        self.open_prompt(&key);
    }

    /// Link Media was pressed there: asks for the first of them.
    pub(crate) fn link_missing(&mut self) {
        let bad = |f: &crate::shell::FileRow| f.error.is_some() && f.of_session.is_some();
        self.want_link = self.files.iter().position(bad);
    }

    /// After one missing file was found: the others that are in the same folder, each with its place.
    pub(crate) fn missing_beside(&self, found: &Path) -> Vec<(PathBuf, PathBuf)> {
        let Some(dir) = found.parent() else {
            return Vec::new();
        };
        let bad = self
            .files
            .iter()
            .filter(|f| f.error.is_some() && f.of_session.is_some());
        bad.filter_map(|f| {
            let old = f.path.clone()?;
            let new = dir.join(old.file_name()?);
            (new.is_file() && new != old).then_some((old, new))
        })
        .collect()
    }

    fn stands_in(&self, wave: &Arc<WaveData>) -> bool {
        let of = Arc::downgrade(wave);
        self.waits.iter().any(|w| w.wave.ptr_eq(&of))
    }

    /// Takes up what was read since the last time.
    pub fn session_files_read(&mut self) {
        if self.readings.is_empty() {
            return;
        }
        let mut parts = Vec::new();
        self.readings.retain(|r| loop {
            match r.rx.try_recv() {
                Ok(p) => parts.push(p),
                Err(std::sync::mpsc::TryRecvError::Empty) => break true,
                Err(_) => break false,
            }
        });
        for part in parts {
            match part {
                Part::Share(of, share) => {
                    if let Some(w) = self.waits.iter_mut().find(|w| w.wave.ptr_eq(&of)) {
                        w.share = share;
                    }
                }
                Part::Wave(was, path, read) => {
                    self.waits.retain(|w| !w.wave.ptr_eq(&was));
                    let Some(was) = was.upgrade() else { continue };
                    match read {
                        Ok(now) => {
                            self.waits.push(Waits {
                                wave: Arc::downgrade(&now),
                                path,
                                share: 1.0,
                            });
                            self.put_wave(&was, Some(&now));
                        }
                        Err(e) => {
                            eprintln!("Could not read {}: {e}", path.display());
                            self.not_read(&was, &path, None);
                        }
                    }
                }
                Part::Sound(of, sound) => {
                    self.waits.retain(|w| !w.wave.ptr_eq(&of));
                    let Some(wave) = of.upgrade() else { continue };
                    let rate = self.output_rate().unwrap_or(48_000);
                    if let Some(pcm) = sound {
                        self.set_pcm(&wave, pcm.clone());
                        for f in self.files.iter_mut().filter(|f| f.doc.is_none()) {
                            if Arc::ptr_eq(&f.wave, &wave) {
                                let doc = crate::waveedit::WaveDoc::drawn(&wave, pcm.clone(), rate);
                                f.doc = Some(doc);
                            }
                        }
                    }
                    if self.open_once_read.as_ref().is_some_and(|w| w.ptr_eq(&of)) {
                        self.open_once_read = None;
                        let row = |f: &crate::shell::FileRow| Arc::ptr_eq(&f.wave, &wave);
                        if let Some(i) = self.files.iter().position(row) {
                            self.open_file(i);
                        }
                    }
                }
            }
        }
        if self.readings.is_empty() {
            self.waits.clear();
        }
        self.waits.retain(|w| w.wave.strong_count() > 0);
    }

    /// `now` takes the place of `was` wherever that is shown or played. None: it cannot be read.
    fn put_wave(&mut self, was: &Arc<WaveData>, now: Option<&Arc<WaveData>>) {
        let swap = |m: &mut Option<Arc<WaveData>>| {
            if m.as_ref().is_some_and(|m| Arc::ptr_eq(m, was)) {
                *m = now.cloned();
            }
        };
        self.media.iter_mut().for_each(swap);
        self.asides
            .iter_mut()
            .flat_map(|a| a.media.iter_mut())
            .for_each(swap);
        let copied = self.boards.iter_mut().filter_map(|b| b.1.as_mut());
        for board in self.clip_board.iter_mut().chain(copied) {
            board.items.iter_mut().for_each(|i| swap(&mut i.2));
        }
        let Some(now) = now else { return };
        for f in &mut self.files {
            swap(&mut f.of_session);
            if Arc::ptr_eq(&f.wave, was) {
                f.wave = now.clone();
            }
        }
        let old = Arc::downgrade(was);
        if self.open_once_read.as_ref().is_some_and(|w| w.ptr_eq(&old)) {
            self.open_once_read = Some(Arc::downgrade(now));
            self.sound_first();
        }
    }

    fn not_read(&mut self, was: &Arc<WaveData>, path: &Path, why: Option<String>) {
        self.put_wave(was, None);
        self.files.retain(|f| !Arc::ptr_eq(&f.wave, was));
        self.list_unread(path, why, true);
    }

    fn sound_first(&self) {
        if let Some(w) = &self.open_once_read {
            self.readings.iter().for_each(|r| r.first(w));
        }
    }

    /// Whether row `i` of the Files panel is still being read.
    pub(crate) fn being_read(&self, i: usize) -> bool {
        let row = self.files.get(i).filter(|f| f.doc.is_none());
        row.is_some_and(|f| self.stands_in(&f.wave))
    }

    /// Row `i` was opened before it was read: it opens once it is, and is read before the others.
    /// False when it can be opened now.
    pub(crate) fn opens_later(&mut self, i: usize) -> bool {
        if !self.being_read(i) {
            return false;
        }
        let f = &self.files[i];
        self.open_once_read = Some(Arc::downgrade(&f.wave));
        self.chosen = Some(format!(
            "{} is still being read. It opens when that is done.",
            f.name
        ));
        self.sound_first();
        true
    }

    /// No more files are read. Gives how many were waiting; those with no waveform yet are listed
    /// as not read.
    pub fn stop_session_files(&mut self) -> usize {
        self.session_files_read();
        self.readings.clear();
        self.open_once_read = None;
        let waiting = std::mem::take(&mut self.waits);
        let n = waiting.len();
        for w in waiting {
            let Some(wave) = w.wave.upgrade() else {
                continue;
            };
            if wave.is_stand_in() {
                let why = "Reading it was cancelled. Try Reading Again reads it.".to_string();
                self.not_read(&wave, &w.path, Some(why));
            }
        }
        n
    }
}
