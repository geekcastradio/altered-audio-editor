// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A session shows at once, and its audio files are read behind it. Until a file is read its clips
//! hold a flat stand-in as long as the session says the file is; the waveform takes its place when
//! it is there. The session plays from the files themselves, so it can be heard before that. What
//! the Waveform editor needs of a file comes last, one file at a time.

use egui::Pos2;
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

/// How large the box is.
const BOX: (f32, f32) = (420.0, 160.0);

/// What the status bar says of the reading.
struct Said {
    text: String,
    share: f32,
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

    /// Reads files that were just put in the list or on a track behind a stand-in.
    pub fn read_new_files(
        &mut self,
        paths: &[PathBuf],
        wake: impl Fn() + Send + Sync + Clone + 'static,
    ) {
        let mut files = Vec::new();
        for path in paths {
            let row = |f: &&crate::shell::FileRow| f.path.as_ref() == Some(path);
            let Some(f) = self.files.iter().find(row).filter(|f| f.wave.is_stand_in()) else {
                continue;
            };
            let wave = f.wave.clone();
            if self.stands_in(&wave) {
                continue;
            }
            let of = Arc::downgrade(&wave);
            self.waits.push(Waits {
                wave: of.clone(),
                path: path.clone(),
                share: 0.0,
            });
            self.guessed.push(of.clone());
            files.push((path.clone(), None, of));
        }
        if !files.is_empty() {
            let rate = self.output_rate();
            self.readings.push(Reading::start(files, rate, wake));
        }
    }

    /// The stream in row `i` is used for the first time: it is read now.
    pub(crate) fn want_stream(&mut self, i: usize) {
        let Some(f) = self.files.get(i).filter(|f| f.stream.is_some()) else {
            return;
        };
        let of = Arc::downgrade(&f.wave);
        let known = self.streams_wanted.iter().any(|w| w.ptr_eq(&of));
        if f.wave.is_stand_in() && !known && !self.stands_in(&f.wave) {
            self.streams_wanted.push(of);
        }
    }

    /// Reads the streams that were asked for since the last time.
    pub fn read_wanted_streams(&mut self, wake: impl Fn() + Send + Sync + Clone + 'static) {
        let mut files = Vec::new();
        for of in std::mem::take(&mut self.streams_wanted) {
            let row = |f: &&crate::shell::FileRow| Arc::downgrade(&f.wave).ptr_eq(&of);
            let stream = self.files.iter().find(row).and_then(|f| f.stream.clone());
            let Some(s) = stream else { continue };
            self.waits.push(Waits {
                wave: of.clone(),
                path: s.path.clone(),
                share: 0.0,
            });
            self.guessed.push(of.clone());
            files.push((s.path, Some(s.id), of));
        }
        if !files.is_empty() {
            let rate = self.output_rate();
            self.readings.push(Reading::start(files, rate, wake));
        }
    }

    /// The length of a new file was taken from its header. Clips that play it to its end follow
    /// when it turns out a little different.
    fn true_length(&mut self, was: &Arc<WaveData>, now: &Arc<WaveData>) {
        let of = Arc::downgrade(was);
        let n = self.guessed.len();
        self.guessed
            .retain(|g| !g.ptr_eq(&of) && g.strong_count() > 0);
        let long = |w: &WaveData| w.length as f32 / w.rate.max(1) as f32;
        let (old, new) = (long(was), long(now));
        if self.guessed.len() == n || (old - new).abs() < 0.0005 {
            return;
        }
        let media = &self.media;
        let its = |m: Option<usize>| {
            let w = m.and_then(|m| media.get(m)).and_then(Option::as_ref);
            w.is_some_and(|w| Arc::ptr_eq(w, now))
        };
        for c in self.tracks.iter_mut().flat_map(|t| &mut t.clips) {
            let plain = c.stretch.is_none() && c.looped.is_none();
            if plain && its(c.media) && (c.offset + c.length - old).abs() < 0.001 {
                c.length = (new - c.offset).max(0.01);
                self.end = self.end.max(c.start + c.length);
            }
        }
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

    /// What is being read, and how far that is.
    fn opening(&self) -> Option<Said> {
        if let Some((done, all, share)) = self.waves_read() {
            let text = crate::lang::tr(&format!("Reading audio files: {done} of {all}")).into();
            return Some(Said { text, share });
        }
        let one = OPENING.lock().ok()?.first().cloned()?;
        // What is quick is not worth saying.
        if one.since.elapsed().as_millis() < 400 {
            return None;
        }
        let text = crate::lang::tr(&format!("Opening {}...", one.name)).into();
        Some(Said {
            text,
            share: one.share,
        })
    }

    /// What the editor's tab adds to the session's name while its files are read.
    pub(crate) fn read_percent(&self) -> Option<String> {
        let (.., share) = self.waves_read()?;
        Some(format!(" ({}%)", (share * 100.0) as u32))
    }

    /// Whether the message in the status bar would say the same as the reading beside it.
    pub(crate) fn says_opening(&self) -> bool {
        let said = self.chosen.as_deref();
        said.is_some_and(|c| c.starts_with("Opening ")) && self.opening().is_some()
    }

    /// The box that says how far files are read, for those who like one (Settings > Appearance).
    /// It has the frame of every other box, and nothing behind it is held up.
    fn reading_box(&self) -> Option<(egui::Rect, Said)> {
        let said = self.opening().filter(|_| self.prefs.loading_box);
        let Some(said) = said else {
            self.box_since.set(None);
            self.box_closed.set(false);
            return None;
        };
        let since = self.box_since.get().unwrap_or_else(std::time::Instant::now);
        self.box_since.set(Some(since));
        // One that is gone at once would only blink.
        let quick = since.elapsed().as_millis() < 400;
        if quick || self.box_closed.get() || self.modal.is_some() || self.dialog.is_some() {
            return None;
        }
        let (w, h) = self.size;
        let mid = egui::pos2((w / 2.0).round(), (h / 2.0).round());
        let at = egui::Rect::from_center_size(mid, egui::vec2(BOX.0, BOX.1));
        Some((at, said))
    }

    /// Where the box is now, and to have it again after it was closed (tests).
    pub fn loading_box(&self) -> Option<egui::Rect> {
        self.reading_box().map(|b| b.0)
    }

    pub fn box_again(&self) {
        self.box_closed.set(false);
    }

    /// Where the box's cross and its Cancel are.
    fn box_parts(o: egui::Rect) -> (egui::Rect, egui::Rect) {
        use crate::shell::r;
        (
            r(
                o.max.x - 37.0,
                o.min.y + 9.0,
                o.max.x - 13.0,
                o.min.y + 33.0,
            ),
            r(
                o.max.x - 95.0,
                o.max.y - 39.0,
                o.max.x - 15.0,
                o.max.y - 13.0,
            ),
        )
    }

    pub(crate) fn draw_reading_box(&self, p: &crate::shell::P) {
        use crate::shell::r;
        use crate::theme::*;
        let Some((o, said)) = self.reading_box() else {
            return;
        };
        let (close, cancel) = Self::box_parts(o);
        let ink = egui::Color32::from_rgb(26, 26, 30);
        crate::modal::frame(p, o, "Loading", close, ink);
        let (x0, x1) = (o.min.x + 15.0, o.max.x - 15.0);
        let text = crate::menus::shorten(&said.text, FONT_SIZE, x1 - x0);
        p.own_text(x0, o.min.y + 62.0, &text, FONT_SIZE, TEXT);
        let bar = r(x0, o.min.y + 80.0, x1, o.min.y + 86.0);
        p.p.rect_filled(bar, 3.0, SURFACE_0);
        let filled = bar.width() * said.share.clamp(0.0, 1.0);
        if filled >= 1.0 {
            let done = r(bar.min.x, bar.min.y, bar.min.x + filled, bar.max.y);
            p.p.rect_filled(done, 3.0, ACCENT);
        }
        let percent = format!("{}%", (said.share * 100.0) as u32);
        let left = crate::modal::time_left(said.share).unwrap_or_default();
        let y = o.min.y + 102.0;
        let next = p.own_text(x0, y, &percent, FONT_SIZE_SMALL, TEXT) + 10.0;
        p.text(x0 + next, y, &left, FONT_SIZE_SMALL, TEXT_DIM);
        p.p.rect_filled(cancel, 3.0, SURFACE_3);
        p.outline_round(cancel, BORDER_STRONG, 3.0);
        let mid = cancel.center();
        p.text_center(mid.x, mid.y, "Cancel", FONT_SIZE, TEXT);
    }

    /// A press on Cancel in the status bar, or in the box.
    pub(crate) fn reading_pressed(&mut self, at: Pos2) -> bool {
        if let Some((o, _)) = self.reading_box().filter(|b| b.0.contains(at)) {
            let (close, cancel) = Self::box_parts(o);
            self.stop_reading |= cancel.contains(at);
            // Closed, the reading goes on and the status bar says how far it is.
            self.box_closed.set(close.contains(at));
            return true;
        }
        let on = self.opening().is_some() && self.cancel_at.get().is_some_and(|b| b.contains(at));
        self.stop_reading |= on;
        on
    }

    /// Says in the status bar, from `x` on, what is being read, how far it is and how long it
    /// still takes, with a Cancel button. Gives where it ends.
    pub(crate) fn draw_reading(&self, p: &crate::shell::P, x: f32, y: f32, end: f32) -> f32 {
        use crate::form::measure;
        use crate::shell::r;
        use crate::theme::*;
        self.cancel_at.set(None);
        let boxed = self.reading_box().is_some();
        let Some(c) = self.opening().filter(|_| !boxed) else {
            return x;
        };
        let size = FONT_SIZE_SMALL;
        let percent = format!("{}%", (c.share * 100.0) as u32);
        let left = crate::modal::time_left(c.share).unwrap_or_default();
        let left: String = crate::lang::tr(&left).into();
        let cancel: String = crate::lang::tr("Cancel").into();
        let button = measure(&cancel, size, false) + 14.0;
        let rest = 90.0 + 8.0 + 34.0 + 10.0 + button;
        let from = x + 14.0;
        let text = crate::menus::shorten(&c.text, size, (end - from - rest - 10.0).max(0.0));
        let mut at = from + p.own_text(from, y, &text, size, TEXT) + 10.0;
        if at + rest > end {
            return at;
        }
        let bar = r(at, y - 3.0, at + 90.0, y + 3.0);
        p.p.rect_filled(bar, 3.0, SURFACE_0);
        let filled = bar.width() * c.share.clamp(0.0, 1.0);
        if filled >= 1.0 {
            let done = r(bar.min.x, bar.min.y, bar.min.x + filled, bar.max.y);
            p.p.rect_filled(done, 3.0, ACCENT);
        }
        at = bar.max.x + 8.0;
        p.own_text(at, y, &percent, size, TEXT);
        at += 34.0;
        let wide = measure(&left, size, false) + 10.0;
        if !left.is_empty() && at + wide + 10.0 + button <= end {
            p.own_text(at, y, &left, size, TEXT_DIM);
            at += wide;
        }
        let b = r(at, y - 8.0, at + button, y + 9.0);
        p.p.rect_filled(b, 3.0, SURFACE_3);
        p.own_text(b.min.x + 7.0, y, &cancel, size, TEXT);
        self.cancel_at.set(Some(b));
        b.max.x
    }

    /// After one missing file was found: the others that are in the same folder, each with its place.
    pub fn missing_beside(&self, found: &Path) -> Vec<(PathBuf, PathBuf)> {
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
                            self.true_length(&was, &now);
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
        let share = |w: &Waits| (w.wave.clone(), w.share);
        self.auto.read = self.waits.iter().map(share).collect();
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
        if let Some(now) = now {
            for (_, w) in self.imported.iter_mut().filter(|i| Arc::ptr_eq(&i.1, was)) {
                *w = now.clone();
            }
        }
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
        let of = |f: &crate::shell::FileRow| f.stream.is_some() && f.wave.is_stand_in();
        if self.files.get(i).is_some_and(of) {
            self.want_stream(i);
        } else if !self.being_read(i) {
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
