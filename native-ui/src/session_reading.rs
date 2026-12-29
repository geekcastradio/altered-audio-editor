// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A session shows at once, and its audio files are read behind it. Until a file is read its clips
//! hold a flat stand-in as long as the session says the file is; the waveform takes its place when
//! it is there. The session plays from the files themselves, so it can be heard before that. What
//! the Waveform editor needs of a file comes last, one file at a time.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};

use crate::shell::View;
use crate::waveform::WaveData;

/// Frames in a block of a stand-in's one level.
const BLOCK: u32 = 1 << 16;
/// How many waveforms are read at once. More than this only makes a hard disk jump about.
const AT_ONCE: usize = 3;

/// The flat line for a file of which only the length is known.
pub fn stand_in(path: &Path, (rate, channels, length): (u32, u16, u64)) -> WaveData {
    let channels = usize::from(channels.max(1));
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let blocks = length.div_ceil(u64::from(BLOCK)).max(1) as usize;
    WaveData {
        name,
        rate: rate.max(1),
        channels,
        length,
        levels: vec![(BLOCK, vec![0; blocks * channels * 2])],
    }
}

/// A file being read: the stand-in, or the waveform once that is there and its sound is not.
#[derive(Debug, Clone)]
pub struct Waits {
    pub wave: Weak<WaveData>,
    pub path: PathBuf,
}

struct Task {
    path: PathBuf,
    stream: Option<u32>,
    /// What stands for the file now. Gone when the session was closed: then nothing is read.
    of: Weak<WaveData>,
}

enum Part {
    Wave(Weak<WaveData>, PathBuf, Result<Arc<WaveData>, String>),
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
        let read = crate::media::wave_data_stream(&t.path, t.stream).map(Arc::new);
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
                Part::Wave(was, path, read) => {
                    self.waits.retain(|w| !w.wave.ptr_eq(&was));
                    let Some(was) = was.upgrade() else { continue };
                    match read {
                        Ok(now) => {
                            self.waits.push(Waits {
                                wave: Arc::downgrade(&now),
                                path,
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
            // Only a stand-in has the one coarse level and nothing finer.
            if matches!(wave.levels[..], [(BLOCK, _)]) {
                let why = "Reading it was cancelled. Try Reading Again reads it.".to_string();
                self.not_read(&wave, &w.path, Some(why));
            }
        }
        n
    }
}
