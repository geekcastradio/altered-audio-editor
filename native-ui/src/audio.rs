// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The decoded audio under the clips: stereo, interleaved 32-bit float at the sound output's rate.
//! It lives in memory while the computer has plenty to spare (`ram.rs` says how much). What does not
//! fit is decoded once into a temporary file and read back in pieces, so a small computer still
//! opens a long episode, and a big one does not write gigabytes to its drive for nothing. A long WAV
//! at the output's rate is not decoded at all: it is read from the file itself, piece by piece.
//! A long compressed file is decoded a second at a time as it is asked for (`pieces.rs`), when the
//! file is one that gives the same sound that way.
//!
//! Two ways to read: `read` is for work off the sound thread (peaks, effects, export) and reads the
//! file directly. `read_rt` is for the sound thread: it never waits and never reads the disk. It
//! copies from a window of a few seconds around the playhead that a helper thread keeps filled, and
//! gives silence (and counts a dropout) if the window is not ready.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// Files shorter than this many seconds always stay in memory. Longer ones are kept in pieces of
/// this length: in memory while there is room, the rest in a temporary file.
pub const MEMORY_SECONDS: u64 = 120;
/// How much the sound thread's window holds, in seconds, and how far behind the playhead it starts.
const WINDOW_SECONDS: u64 = 10;
const BEHIND_SECONDS: u64 = 2;

/// Where the audio of a clip made in the window comes from, for saving the session.
#[derive(Clone, Debug)]
pub enum MediaSrc {
    /// A file on disk (a dropped or inserted file).
    File(PathBuf),
    /// One audio stream of a file that has several.
    Stream(PathBuf, u32),
    /// Audio in memory or in a temporary file (a recording, an effect's result), with its name.
    Audio(Audio, String),
}

/// Audio that is made as it is played (a track run through its Voice Chain): it reads like a file
/// but is produced by a helper thread a few seconds ahead of the playhead.
pub trait LiveSource: Send + Sync + std::fmt::Debug {
    fn frames(&self) -> u64;
    /// For work off the sound thread: in order, one stretch after another.
    fn read(&self, frame: u64, out: &mut [f32]);
    /// For the sound thread: no waiting; silence when not ready.
    fn read_rt(&self, frame: u64, out: &mut [f32]) -> bool;
    fn dropouts(&self) -> u64;
    /// Makes what is at `frame` before it is asked for. Not for the sound thread.
    fn ready(&self, _frame: u64) {}
    /// The highest samples between two frames that were just heard: left and right going into its
    /// chain, then coming out. None when it has no meter, or no longer keeps them.
    fn peaks(&self, _from: u64, _to: u64) -> Option<[f32; 4]> {
        None
    }
    /// Gives it the chain to run (settings can change while it plays).
    fn set_chain(&self, _slots: &[crate::multitrack::Slot], _levels: crate::multitrack::Levels) {}
}

#[derive(Clone, Debug)]
pub enum Audio {
    Mem(Arc<Vec<f32>>),
    /// In memory once, for both sides: most speech is the same left and right.
    Mono(Arc<Vec<f32>>),
    File(Arc<FileAudio>),
    Live(Arc<dyn LiveSource>),
    Joined(Arc<Joined>),
}

/// Audio one after another, read as one: a long file with what edits put in at its end, so an edit
/// writes only what it changed.
#[derive(Debug)]
pub struct Joined {
    /// Where each starts, and it.
    parts: Vec<(u64, Audio)>,
    frames: u64,
}

impl Joined {
    /// Calls `f` with each part under `frame..`, the frame in it, and the place in `out`.
    fn each(&self, frame: u64, out: &mut [f32], mut f: impl FnMut(&Audio, u64, &mut [f32])) {
        let end = frame + (out.len() / 2) as u64;
        let first = self.parts.partition_point(|p| p.0 <= frame).max(1) - 1;
        let mut done = 0;
        for (start, part) in &self.parts[first..] {
            let (lo, hi) = (frame.max(*start), end.min(start + part.frames()));
            if *start >= end {
                break;
            }
            if hi > lo {
                let (from, to) = ((lo - frame) as usize * 2, (hi - frame) as usize * 2);
                f(part, lo - start, &mut out[from..to]);
                done = to;
            }
        }
        out[done..].fill(0.0);
    }
}

impl From<Arc<Vec<f32>>> for Audio {
    fn from(v: Arc<Vec<f32>>) -> Self {
        Audio::Mem(v)
    }
}

impl From<Vec<f32>> for Audio {
    fn from(v: Vec<f32>) -> Self {
        Audio::Mem(Arc::new(v))
    }
}

impl Audio {
    /// Which audio this is: the same number while it is the same buffer, file or live source.
    pub fn ident(&self) -> usize {
        match self {
            Audio::Mem(a) | Audio::Mono(a) => Arc::as_ptr(a) as usize,
            Audio::File(a) => Arc::as_ptr(a) as usize,
            Audio::Live(a) => Arc::as_ptr(a).cast::<()>() as usize,
            Audio::Joined(a) => Arc::as_ptr(a) as usize,
        }
    }

    /// The pieces it is made of, with where each starts.
    pub fn parts(&self) -> Vec<(u64, Audio)> {
        match self {
            Audio::Joined(j) => j.parts.clone(),
            one => vec![(0, one.clone())],
        }
    }

    /// This with `next` after it. Nothing is copied.
    pub fn join(&self, next: &Audio) -> Audio {
        let mut parts = self.parts();
        let start = self.frames();
        parts.extend(next.parts().into_iter().map(|(at, a)| (start + at, a)));
        Audio::Joined(Arc::new(Joined {
            parts,
            frames: start + next.frames(),
        }))
    }

    /// Whether the sound thread can read it anywhere without waiting for the disk.
    pub fn at_hand(&self) -> bool {
        match self {
            Audio::Mem(_) | Audio::Mono(_) => true,
            Audio::File(_) | Audio::Live(_) => false,
            Audio::Joined(j) => j.parts.iter().all(|p| p.1.at_hand()),
        }
    }

    /// Gets what is at `frame` ready for the sound thread, so the first sound is not missed. Waits
    /// for the disk: not for the sound thread.
    pub fn ready(&self, frame: u64, rate: u32) {
        match self {
            Audio::Mem(_) | Audio::Mono(_) => {}
            Audio::File(f) => {
                f.hint.store(frame, Ordering::Relaxed);
                f.refill(u64::from(rate.max(1)));
            }
            Audio::Live(l) => l.ready(frame),
            Audio::Joined(j) => {
                let n = j.parts.partition_point(|p| p.0 <= frame).max(1) - 1;
                if let Some((start, part)) = j.parts.get(n) {
                    part.ready(frame - start, rate);
                }
            }
        }
    }

    /// How many bytes it takes of memory and of the drive. A WAV read where it is takes neither.
    pub fn weight(&self) -> (usize, usize) {
        match self {
            Audio::Mem(v) | Audio::Mono(v) => (v.len() * 4, 0),
            Audio::File(f) if f.own.load(Ordering::Relaxed) => {
                (0, f.frames as usize * f.layout.frame())
            }
            Audio::File(_) | Audio::Live(_) => (0, 0),
            Audio::Joined(j) => j.parts.iter().fold((0, 0), |all, p| {
                let one = p.1.weight();
                (all.0 + one.0, all.1 + one.1)
            }),
        }
    }

    /// Length in frames.
    pub fn frames(&self) -> u64 {
        match self {
            Audio::Mem(v) => (v.len() / 2) as u64,
            Audio::Mono(v) => v.len() as u64,
            Audio::File(f) => f.frames,
            Audio::Live(l) => l.frames(),
            Audio::Joined(j) => j.frames,
        }
    }

    /// Whether two handles are the same audio.
    pub fn same(&self, other: &Audio) -> bool {
        match (self, other) {
            (Audio::Mem(a), Audio::Mem(b)) | (Audio::Mono(a), Audio::Mono(b)) => Arc::ptr_eq(a, b),
            (Audio::File(a), Audio::File(b)) => Arc::ptr_eq(a, b),
            (Audio::Live(a), Audio::Live(b)) => std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)),
            (Audio::Joined(a), Audio::Joined(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Reads `out.len() / 2` frames starting at `frame` (silence past the end). For work off the
    /// sound thread.
    pub fn read(&self, frame: u64, out: &mut [f32]) {
        match self {
            Audio::Mem(v) => {
                let from = (frame as usize * 2).min(v.len());
                let n = out.len().min(v.len() - from);
                out[..n].copy_from_slice(&v[from..from + n]);
                out[n..].fill(0.0);
            }
            Audio::Mono(v) => {
                let from = (frame as usize).min(v.len());
                let n = (out.len() / 2).min(v.len() - from);
                for (o, x) in out
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(&v[from..from + n])
                {
                    *o = [*x, *x];
                }
                out[n * 2..].fill(0.0);
            }
            Audio::File(f) => f.read_sync(frame, out),
            Audio::Live(l) => l.read(frame, out),
            Audio::Joined(j) => j.each(frame, out, |a, at, out| a.read(at, out)),
        }
    }

    /// Reads for the sound thread: no waiting, no disk. False when the window was not ready (the
    /// part that could not be read is silence).
    pub fn read_rt(&self, frame: u64, out: &mut [f32]) -> bool {
        match self {
            Audio::Mem(_) | Audio::Mono(_) => {
                self.read(frame, out);
                true
            }
            Audio::File(f) => f.read_window(frame, out),
            Audio::Live(l) => l.read_rt(frame, out),
            Audio::Joined(j) => {
                let mut all = true;
                j.each(frame, out, |a, at, out| all &= a.read_rt(at, out));
                all
            }
        }
    }

    /// Everything, in memory. For tests and small files.
    pub fn to_vec(&self) -> Vec<f32> {
        let mut out = vec![0.0; self.frames() as usize * 2];
        self.read(0, &mut out);
        out
    }

    /// Dropouts the sound thread has had on this audio (windows that were not ready).
    pub fn dropouts(&self) -> u64 {
        match self {
            Audio::Mem(_) | Audio::Mono(_) => 0,
            Audio::File(f) => f.dropouts.load(Ordering::Relaxed),
            Audio::Live(l) => l.dropouts(),
            Audio::Joined(j) => j.parts.iter().map(|p| p.1.dropouts()).sum(),
        }
    }
}

struct Window {
    start: u64,
    data: Vec<f32>,
}

/// How the samples lie in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Where the first frame is.
    pub start: u64,
    pub channels: u16,
    pub kind: Sample,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    I16,
    I24,
    I32,
    F32,
}

impl Sample {
    fn bytes(self) -> usize {
        match self {
            Sample::I16 => 2,
            Sample::I24 => 3,
            Sample::I32 | Sample::F32 => 4,
        }
    }
}

impl Layout {
    /// This program's own temporary files.
    const OWN: Self = Self {
        start: 0,
        channels: 2,
        kind: Sample::F32,
    };

    fn frame(&self) -> usize {
        usize::from(self.channels) * self.kind.bytes()
    }

    /// Frames from `bytes` into stereo: one channel feeds both sides, and past two the rest are
    /// left out, as the decoder has it.
    fn stereo(&self, bytes: &[u8], out: &mut [f32]) {
        let wide = self.kind.bytes();
        let right = if self.channels > 1 { wide } else { 0 };
        let one = |b: &[u8]| match self.kind {
            Sample::I16 => f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0,
            Sample::I24 => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
            Sample::I32 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
            Sample::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        };
        let frames = bytes.chunks_exact(self.frame());
        for (o, f) in out.as_chunks_mut::<2>().0.iter_mut().zip(frames) {
            *o = [one(f), one(&f[right..])];
        }
    }
}

/// Audio in a file (a temporary one, or a WAV of the person's), with the window the sound thread
/// reads from.
#[derive(Debug)]
pub struct FileAudio {
    path: PathBuf,
    layout: Layout,
    /// A temporary file, which goes with the audio.
    own: AtomicBool,
    pub frames: u64,
    file: Mutex<std::fs::File>,
    /// A compressed file, decoded as it is read. `file` and `layout` are not used then. There are
    /// a few decoders, so a picture being made never keeps the sound waiting.
    #[cfg(all(feature = "media", not(test)))]
    coded: Vec<Mutex<crate::pieces::Pieces>>,
    /// Where the audio is after `let_go`.
    copy: Mutex<Option<Copied>>,
    window: Mutex<Window>,
    /// Where the sound thread last read, so the helper thread knows where to keep the window.
    hint: AtomicU64,
    dropouts: AtomicU64,
}

impl std::fmt::Debug for Window {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Window({}, {} floats)", self.start, self.data.len())
    }
}

impl Drop for FileAudio {
    fn drop(&mut self) {
        if self.own.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// The WAV files played from where they are.
static DIRECT: Mutex<Vec<Weak<FileAudio>>> = Mutex::new(Vec::new());

/// Something else is about to take the place of the file at `path`, and the system would not let
/// it while the file is open: whoever plays it gets a copy to go on with, so nothing on screen or
/// in the undo history changes. True when there was one.
pub fn let_go(path: &std::path::Path) -> std::io::Result<bool> {
    let all: Vec<_> = match DIRECT.lock() {
        Ok(d) => d.iter().filter_map(Weak::upgrade).collect(),
        Err(_) => return Ok(false),
    };
    let same = |a: &Arc<FileAudio>| {
        !a.own.load(Ordering::Relaxed)
            && (a.path == path
                || a.path
                    .canonicalize()
                    .ok()
                    .is_some_and(|p| Some(p) == path.canonicalize().ok()))
    };
    let mut any = false;
    for a in all.iter().filter(|a| same(a)) {
        let mut to = temp_path()?;
        // The decoder goes by the name's ending too.
        if let Some(end) = a.path.extension() {
            to.set_extension(end);
        }
        std::fs::copy(&a.path, &to)?;
        // The copy is looked after like any temporary file, but the name it goes by is the old one.
        let copy = std::fs::File::open(&to)?;
        if let (Ok(mut f), Ok(mut c)) = (a.file.lock(), a.copy.lock()) {
            *f = copy;
            #[cfg(all(feature = "media", not(test)))]
            for p in &a.coded {
                if let Ok(mut p) = p.lock() {
                    p.move_to(to.clone());
                }
            }
            *c = Some(Copied(to));
            any = true;
        }
    }
    Ok(any)
}

/// A temporary copy, which goes when the audio does.
#[derive(Debug)]
struct Copied(PathBuf);

impl Drop for Copied {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A file on another computer, where a slow moment would be heard.
#[cfg(all(feature = "media", not(test)))]
fn far(path: &std::path::Path) -> bool {
    use std::path::{Component, Prefix};
    match path.components().next() {
        Some(Component::Prefix(p)) => {
            matches!(p.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..))
        }
        _ => false,
    }
}

/// How many places of one compressed file can be decoded at once.
#[cfg(all(feature = "media", not(test)))]
const DECODERS: usize = 3;

/// The audio of a long compressed file at `rate`, decoded as it is asked for. None for a short one,
/// and for one that has to be decoded from its start.
#[cfg(all(feature = "media", not(test)))]
pub fn coded(path: &std::path::Path, stream: Option<u32>, rate: u32) -> Option<Audio> {
    if far(path) {
        return None;
    }
    let (pieces, frames) = crate::pieces::Pieces::open(path, stream, rate)?;
    if frames <= MEMORY_SECONDS * u64::from(rate) {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let mut audio = FileAudio::new(path.to_path_buf(), file, Layout::OWN, frames, false);
    let more: Vec<_> = (1..DECODERS).map(|_| pieces.another()).collect();
    audio.coded = more.into_iter().chain([pieces]).map(Mutex::new).collect();
    Some(played(Arc::new(audio), rate))
}

/// Notes a file that is played from where it is, for `let_go`.
#[cfg(all(feature = "media", not(test)))]
fn played(audio: Arc<FileAudio>, rate: u32) -> Audio {
    if let Ok(mut all) = DIRECT.lock() {
        all.retain(|a| a.strong_count() > 0);
        all.push(Arc::downgrade(&audio));
    }
    keep_filled(&audio, rate);
    Audio::File(audio)
}

/// The audio of a long WAV (or RF64, BW64 or Wave64) at `rate`, read from the file itself. None for
/// anything that has to be decoded, or is short enough to be in memory. Not for a file on another
/// computer, where a slow moment would be heard.
#[cfg(all(feature = "media", not(test)))]
pub fn direct(path: &std::path::Path, rate: u32) -> Option<Audio> {
    if far(path) {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let long = file.metadata().ok()?.len();
    let mut head = vec![0u8; long.min(256 * 1024) as usize];
    file.read_exact(&mut head).ok()?;
    let info = crate::codecs::wavlong::parse(&head, long).ok()?;
    let kind = match (info.layout.bits, info.layout.float) {
        (16, false) => Sample::I16,
        (24, false) => Sample::I24,
        (32, false) => Sample::I32,
        (32, true) => Sample::F32,
        _ => return None,
    };
    let frames = info.frames();
    if info.layout.rate != rate || frames <= MEMORY_SECONDS * u64::from(rate) {
        return None;
    }
    let layout = Layout {
        start: info.data_offset,
        channels: info.layout.channels,
        kind,
    };
    let audio = FileAudio::over(path.to_path_buf(), file, layout, frames, false);
    Some(played(audio, rate))
}

impl FileAudio {
    fn over(
        path: PathBuf,
        file: std::fs::File,
        layout: Layout,
        frames: u64,
        own: bool,
    ) -> Arc<Self> {
        Arc::new(Self::new(path, file, layout, frames, own))
    }

    fn new(path: PathBuf, file: std::fs::File, layout: Layout, frames: u64, own: bool) -> Self {
        Self {
            path,
            layout,
            own: AtomicBool::new(own),
            frames,
            file: Mutex::new(file),
            copy: Mutex::new(None),
            window: Mutex::new(Window {
                start: 0,
                data: Vec::new(),
            }),
            hint: AtomicU64::new(0),
            dropouts: AtomicU64::new(0),
            #[cfg(all(feature = "media", not(test)))]
            coded: Vec::new(),
        }
    }

    fn read_sync(&self, frame: u64, out: &mut [f32]) {
        let want_end = frame + (out.len() / 2) as u64;
        let have = self
            .frames
            .min(want_end)
            .saturating_sub(frame.min(self.frames));
        let n = have as usize * 2;
        #[cfg(all(feature = "media", not(test)))]
        if let Some(last) = self.coded.last() {
            // The first that is free, else the turn at the last.
            let free = self.coded.iter().find_map(|p| p.try_lock().ok());
            match free.or_else(|| last.lock().ok()) {
                Some(mut p) if n > 0 => p.read(frame, &mut out[..n]),
                _ => out[..n].fill(0.0),
            }
            out[n..].fill(0.0);
            return;
        }
        if n > 0 {
            if let Ok(mut f) = self.file.lock() {
                let wide = self.layout.frame();
                let mut buf = vec![0u8; have as usize * wide];
                let at = self.layout.start + frame * wide as u64;
                if f.seek(SeekFrom::Start(at)).is_ok() && f.read_exact(&mut buf).is_ok() {
                    self.layout.stereo(&buf, &mut out[..n]);
                } else {
                    out[..n].fill(0.0);
                }
            }
        }
        out[n..].fill(0.0);
    }

    fn read_window(&self, frame: u64, out: &mut [f32]) -> bool {
        self.hint.store(frame, Ordering::Relaxed);
        let frames = (out.len() / 2) as u64;
        let Ok(w) = self.window.try_lock() else {
            out.fill(0.0);
            self.dropouts.fetch_add(1, Ordering::Relaxed);
            return false;
        };
        let end = w.start + (w.data.len() / 2) as u64;
        if frame >= w.start && frame + frames <= end.min(self.frames.max(end)) {
            let a = (frame - w.start) as usize * 2;
            out.copy_from_slice(&w.data[a..a + out.len()]);
            return true;
        }
        // Past the end of the file is silence, not a dropout.
        if frame >= self.frames {
            out.fill(0.0);
            return true;
        }
        out.fill(0.0);
        self.dropouts.fetch_add(1, Ordering::Relaxed);
        false
    }

    /// Fills the window around where the sound thread is, if it has moved out of it.
    fn refill(&self, rate: u64) {
        let at = self.hint.load(Ordering::Relaxed);
        let (start, len) = {
            let Ok(w) = self.window.lock() else { return };
            let end = w.start + (w.data.len() / 2) as u64;
            // Keep a second of room ahead; refill as the playhead nears the end of the window.
            if !w.data.is_empty() && at >= w.start && at + rate <= end {
                return;
            }
            // What is decoded on the way is read in smaller steps, so the first sound comes sooner.
            #[cfg(all(feature = "media", not(test)))]
            let short = !self.coded.is_empty();
            #[cfg(not(all(feature = "media", not(test))))]
            let short = false;
            let (behind, whole) = match short {
                true => (0, 4),
                false => (BEHIND_SECONDS, WINDOW_SECONDS),
            };
            (at.saturating_sub(behind * rate), whole * rate)
        };
        let len = len.min(self.frames.saturating_sub(start));
        let mut data = vec![0.0f32; len as usize * 2];
        self.read_sync(start, &mut data);
        // The old window is let go after the lock is, so the sound thread never waits for a free.
        let old = self
            .window
            .lock()
            .ok()
            .map(|mut w| std::mem::replace(&mut *w, Window { start, data }));
        drop(old);
    }
}

/// How long the place in the audio has to stay the same before the helper thread slows down, and
/// before it lets the window go. `Audio::ready` fills it again before anything plays.
const CALM: std::time::Duration = std::time::Duration::from_secs(2);
const ASLEEP: std::time::Duration = std::time::Duration::from_secs(60);

/// Starts a helper thread that keeps `audio`'s window filled; it ends when the audio is dropped.
fn keep_filled(audio: &Arc<FileAudio>, rate: u32) {
    let weak = Arc::downgrade(audio);
    std::thread::spawn(move || {
        let (mut at, mut since) = (u64::MAX, std::time::Instant::now());
        while let Some(a) = weak.upgrade() {
            let now = a.hint.load(Ordering::Relaxed);
            if now != at {
                (at, since) = (now, std::time::Instant::now());
            }
            let still = since.elapsed();
            let wait = if still > ASLEEP {
                let old = a.window.lock().map(|mut w| std::mem::take(&mut w.data));
                drop(old);
                #[cfg(all(feature = "media", not(test)))]
                for p in &a.coded {
                    // One at work is not at rest.
                    if let Ok(mut p) = p.try_lock() {
                        p.rest();
                    }
                }
                1000
            } else {
                a.refill(u64::from(rate.max(1)));
                if still > CALM {
                    250
                } else {
                    40
                }
            };
            drop(a);
            std::thread::sleep(std::time::Duration::from_millis(wait));
        }
    });
}

/// Takes audio in as it arrives, then becomes `Audio`: memory while there is room for it, a
/// temporary file for what comes after that. A stretch that is the same left and right is kept once.
pub struct Sink {
    rate: u32,
    /// The pieces done with so far.
    parts: Vec<Audio>,
    mem: Vec<f32>,
    file: Option<Writing>,
    frames: u64,
}

/// A temporary file being written.
struct Writing {
    path: PathBuf,
    to: std::io::BufWriter<std::fs::File>,
    layout: Layout,
    frames: u64,
}

impl Writing {
    fn new(layout: Layout) -> std::io::Result<Self> {
        let path = temp_path()?;
        let to = std::io::BufWriter::new(std::fs::File::create(&path)?);
        Ok(Self {
            path,
            to,
            layout,
            frames: 0,
        })
    }

    fn add(&mut self, samples: &[f32]) -> std::io::Result<()> {
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        self.frames += (samples.len() / usize::from(self.layout.channels)) as u64;
        self.to.write_all(&bytes)
    }

    fn done(mut self, rate: u32) -> std::io::Result<Audio> {
        self.to.flush()?;
        drop(self.to);
        let file = std::fs::File::open(&self.path)?;
        let audio = FileAudio::over(self.path, file, self.layout, self.frames, true);
        keep_filled(&audio, rate);
        Ok(Audio::File(audio))
    }
}

fn temp_path() -> std::io::Result<PathBuf> {
    use std::sync::atomic::AtomicUsize;
    static N: AtomicUsize = AtomicUsize::new(0);
    let name = format!("audio-{}.f32", N.fetch_add(1, Ordering::Relaxed));
    Ok(crate::ram::temp_folder()?.join(name))
}

/// The left side of stereo that is the same on both, else None.
fn one_side(stereo: &[f32]) -> Option<Vec<f32>> {
    let frames = stereo.as_chunks::<2>().0;
    let same = |f: &[f32; 2]| f[0].to_bits() == f[1].to_bits();
    if !frames.iter().all(same) {
        return None;
    }
    let mut out = Vec::with_capacity(frames.len());
    out.extend(frames.iter().map(|f| f[0]));
    Some(out)
}

impl Sink {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            parts: Vec::new(),
            mem: Vec::new(),
            file: None,
            frames: 0,
        }
    }

    /// Adds interleaved stereo samples.
    pub fn push(&mut self, samples: &[f32]) -> std::io::Result<()> {
        self.frames += (samples.len() / 2) as u64;
        self.mem.extend_from_slice(samples);
        if (self.mem.len() / 2) as u64 > MEMORY_SECONDS * u64::from(self.rate) {
            let piece = std::mem::take(&mut self.mem);
            self.put(piece)?;
        }
        Ok(())
    }

    /// A piece of long audio: to memory when there is room and nothing went to a file before it.
    fn put(&mut self, mut piece: Vec<f32>) -> std::io::Result<()> {
        let one = one_side(&piece);
        let channels = if one.is_some() { 1 } else { 2 };
        if let Some(one) = one {
            piece = one;
        }
        if self.file.is_none() {
            piece.shrink_to_fit();
            let kept = Arc::new(piece);
            if crate::ram::keep(&kept) {
                self.parts.push(match channels {
                    1 => Audio::Mono(kept),
                    _ => Audio::Mem(kept),
                });
                return Ok(());
            }
            piece = Arc::unwrap_or_clone(kept);
        }
        // A file holds one kind; the other kind starts one of its own.
        if self
            .file
            .as_ref()
            .is_none_or(|f| f.layout.channels != channels)
        {
            if let Some(f) = self.file.take() {
                self.parts.push(f.done(self.rate)?);
            }
            self.file = Some(Writing::new(Layout {
                channels,
                ..Layout::OWN
            })?);
        }
        match self.file.as_mut() {
            Some(f) => f.add(&piece),
            None => Ok(()),
        }
    }

    /// Frames written so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn finish(mut self) -> std::io::Result<Audio> {
        // Short, or the end of what is in memory.
        if self.file.is_none() {
            let rest = std::mem::take(&mut self.mem);
            if !rest.is_empty() || self.parts.is_empty() {
                let long = !self.parts.is_empty();
                let one = if long { one_side(&rest) } else { None };
                self.parts.push(match one {
                    Some(one) => Audio::Mono(Arc::new(one)),
                    None => Audio::Mem(Arc::new(rest)),
                });
            }
        } else if !self.mem.is_empty() {
            let rest = std::mem::take(&mut self.mem);
            self.put(rest)?;
        }
        if let Some(f) = self.file.take() {
            self.parts.push(f.done(self.rate)?);
        }
        if self.parts.len() == 1 {
            return Ok(self.parts.remove(0));
        }
        let mut parts = Vec::with_capacity(self.parts.len());
        let mut start = 0;
        for a in self.parts {
            let n = a.frames();
            parts.push((start, a));
            start += n;
        }
        Ok(Audio::Joined(Arc::new(Joined {
            parts,
            frames: self.frames,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(rate: u32, seconds: u64) -> Audio {
        let mut s = Sink::new(rate);
        // A ramp over the whole length, written in pieces.
        let total = seconds * u64::from(rate);
        let mut at = 0u64;
        while at < total {
            let n = 10_000u64.min(total - at);
            let block: Vec<f32> = (at..at + n)
                .flat_map(|i| [i as f32 / total as f32, -(i as f32) / total as f32])
                .collect();
            s.push(&block).unwrap();
            at += n;
        }
        s.finish().unwrap()
    }

    #[test]
    fn short_audio_stays_in_memory_and_long_audio_goes_to_a_file() {
        let rate = 1000;
        assert!(matches!(long(rate, 10), Audio::Mem(_)));
        let big = long(rate, MEMORY_SECONDS + 30);
        assert!(matches!(big, Audio::File(_)));
        assert_eq!(big.frames(), (MEMORY_SECONDS + 30) * 1000);
    }

    #[test]
    fn long_audio_stays_in_memory_while_there_is_room_and_the_rest_goes_to_a_file() {
        let rate = 1000;
        let piece = (MEMORY_SECONDS + 10) * 8 * 1000;
        // Room for everything, for two pieces, and for none.
        for (room, at_hand, pieces) in [(piece * 20, true, 5), (piece * 2, false, 3), (0, false, 1)]
        {
            crate::ram::set_room(Some(room));
            let a = long(rate, MEMORY_SECONDS * 4 + 77);
            crate::ram::set_room(None);
            assert_eq!(a.at_hand(), at_hand, "room {room}");
            assert_eq!(a.parts().len(), pieces, "room {room}");
            let total = a.frames();
            assert_eq!(total, (MEMORY_SECONDS * 4 + 77) * 1000);
            let all = a.to_vec();
            for i in (0..total).step_by(997) {
                assert_eq!(all[i as usize * 2], i as f32 / total as f32);
            }
            // Over the seam between two pieces.
            let seam = a.parts().get(1).map_or(5000, |p| p.0);
            let mut out = vec![0.0; 40];
            a.read(seam - 10, &mut out);
            assert_eq!(out[..], all[(seam as usize - 10) * 2..][..40]);
        }
    }

    #[test]
    fn what_is_the_same_on_both_sides_is_kept_once() {
        let rate = 1000u32;
        let n = MEMORY_SECONDS * 1000;
        // Speech, then five minutes of music, then speech again.
        let at = |i: u64| {
            let v = (i % 977) as f32 / 977.0;
            [
                v,
                if (n * 2..n * 4 + n / 2).contains(&i) {
                    -v
                } else {
                    v
                },
            ]
        };
        let total = n * 7;
        for room in [u64::MAX, 0, n * 4 * 3] {
            crate::ram::set_room(Some(room));
            let mut s = Sink::new(rate);
            for from in (0..total).step_by(7_000) {
                let block: Vec<f32> = (from..total.min(from + 7_000)).flat_map(at).collect();
                s.push(&block).unwrap();
            }
            let a = s.finish().unwrap();
            crate::ram::set_room(None);
            assert_eq!(a.frames(), total);
            let (memory, drive) = a.weight();
            let whole = total as usize * 8;
            assert!(
                memory + drive < whole * 17 / 20,
                "{memory} {drive} of {whole}"
            );
            assert_eq!(a.at_hand(), room == u64::MAX);
            let all = a.to_vec();
            for i in (0..total).step_by(331) {
                assert_eq!(all[i as usize * 2..][..2], at(i), "{room} {i}");
            }
        }
    }

    #[test]
    fn a_file_reads_back_exactly_and_past_the_end_is_silence() {
        let rate = 1000;
        let a = long(rate, MEMORY_SECONDS + 5);
        let total = a.frames();
        let mut out = vec![9.0f32; 8];
        a.read(1234, &mut out);
        assert!((out[0] - 1234.0 / total as f32).abs() < 1e-6);
        assert!((out[1] + 1234.0 / total as f32).abs() < 1e-6);
        let mut tail = vec![9.0f32; 6];
        a.read(total - 1, &mut tail);
        assert!(tail[0] != 0.0 && tail[2..].iter().all(|x| *x == 0.0));
    }

    #[test]
    fn the_sound_thread_reads_from_a_window_the_helper_keeps_filled() {
        let rate = 1000;
        let a = long(rate, MEMORY_SECONDS + 5);
        let total = a.frames();
        let mut out = vec![0.0f32; 200];
        // Tell the helper where we are, give it a moment, and the window follows.
        for _ in 0..50 {
            if a.read_rt(60_000, &mut out) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(
            (out[0] - 60_000.0 / total as f32).abs() < 1e-6,
            "{}",
            out[0]
        );
        // Playing on within the window never misses.
        let before = a.dropouts();
        for k in 1..20u64 {
            assert!(a.read_rt(60_000 + k * 100, &mut out));
        }
        assert_eq!(a.dropouts(), before);
    }

    #[test]
    fn the_temporary_file_goes_when_the_audio_does() {
        let a = long(1000, MEMORY_SECONDS + 1);
        let Audio::File(f) = &a else { panic!() };
        let path = f.path.clone();
        assert!(path.exists());
        drop(a);
        // The helper thread may hold the last handle for a moment.
        for _ in 0..50 {
            if !path.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!path.exists());
    }
}
