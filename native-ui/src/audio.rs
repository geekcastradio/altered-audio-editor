// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The decoded audio under the clips: stereo, interleaved 32-bit float at the sound output's rate.
//! It lives in memory while the computer has plenty to spare (`ram.rs` says how much). What does not
//! fit is decoded once into a temporary file and read back in pieces, so a small computer still
//! opens a long episode, and a big one does not write gigabytes to its drive for nothing.
//!
//! Two ways to read: `read` is for work off the sound thread (peaks, effects, export) and reads the
//! file directly. `read_rt` is for the sound thread: it never waits and never reads the disk. It
//! copies from a window of a few seconds around the playhead that a helper thread keeps filled, and
//! gives silence (and counts a dropout) if the window is not ready.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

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
            Audio::Mem(a) => Arc::as_ptr(a) as usize,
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
            Audio::Mem(_) => true,
            Audio::File(_) | Audio::Live(_) => false,
            Audio::Joined(j) => j.parts.iter().all(|p| p.1.at_hand()),
        }
    }

    /// Gets what is at `frame` ready for the sound thread, so the first sound is not missed. Waits
    /// for the disk: not for the sound thread.
    pub fn ready(&self, frame: u64, rate: u32) {
        match self {
            Audio::Mem(_) => {}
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

    /// Length in frames.
    pub fn frames(&self) -> u64 {
        match self {
            Audio::Mem(v) => (v.len() / 2) as u64,
            Audio::File(f) => f.frames,
            Audio::Live(l) => l.frames(),
            Audio::Joined(j) => j.frames,
        }
    }

    /// Whether two handles are the same audio.
    pub fn same(&self, other: &Audio) -> bool {
        match (self, other) {
            (Audio::Mem(a), Audio::Mem(b)) => Arc::ptr_eq(a, b),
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
            Audio::File(f) => f.read_sync(frame, out),
            Audio::Live(l) => l.read(frame, out),
            Audio::Joined(j) => j.each(frame, out, |a, at, out| a.read(at, out)),
        }
    }

    /// Reads for the sound thread: no waiting, no disk. False when the window was not ready (the
    /// part that could not be read is silence).
    pub fn read_rt(&self, frame: u64, out: &mut [f32]) -> bool {
        match self {
            Audio::Mem(_) => {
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
            Audio::Mem(_) => 0,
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

/// Audio in a temporary file, with the window the sound thread reads from.
#[derive(Debug)]
pub struct FileAudio {
    path: PathBuf,
    pub frames: u64,
    file: Mutex<std::fs::File>,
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
        let _ = std::fs::remove_file(&self.path);
    }
}

impl FileAudio {
    fn read_sync(&self, frame: u64, out: &mut [f32]) {
        let bytes = out.len() * 4;
        let want_end = frame + (out.len() / 2) as u64;
        let have = self
            .frames
            .min(want_end)
            .saturating_sub(frame.min(self.frames));
        let n = have as usize * 2;
        if n > 0 {
            if let Ok(mut f) = self.file.lock() {
                let mut buf = vec![0u8; n * 4];
                if f.seek(SeekFrom::Start(frame * 8)).is_ok() && f.read_exact(&mut buf).is_ok() {
                    for (o, c) in out[..n].iter_mut().zip(buf.as_chunks::<4>().0) {
                        *o = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                    }
                } else {
                    out[..n].fill(0.0);
                }
            }
        }
        let _ = bytes;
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
            (
                at.saturating_sub(BEHIND_SECONDS * rate),
                WINDOW_SECONDS * rate,
            )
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

/// Starts a helper thread that keeps `audio`'s window filled; it ends when the audio is dropped.
fn keep_filled(audio: &Arc<FileAudio>, rate: u32) {
    let weak = Arc::downgrade(audio);
    std::thread::spawn(move || {
        while let Some(a) = weak.upgrade() {
            a.refill(u64::from(rate.max(1)));
            drop(a);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    });
}

/// Takes audio in as it arrives, then becomes `Audio`: memory while there is room for it, a
/// temporary file for what comes after that.
pub struct Sink {
    rate: u32,
    /// The pieces kept in memory so far.
    parts: Vec<Audio>,
    mem: Vec<f32>,
    file: Option<(PathBuf, std::io::BufWriter<std::fs::File>)>,
    frames: u64,
}

fn temp_path() -> std::io::Result<PathBuf> {
    use std::sync::atomic::AtomicUsize;
    static N: AtomicUsize = AtomicUsize::new(0);
    let name = format!("audio-{}.f32", N.fetch_add(1, Ordering::Relaxed));
    Ok(crate::ram::temp_folder()?.join(name))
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
        if let Some((_, w)) = self.file.as_mut() {
            return Self::write(w, samples);
        }
        self.mem.extend_from_slice(samples);
        if (self.mem.len() / 2) as u64 > MEMORY_SECONDS * u64::from(self.rate) {
            let mut piece = std::mem::take(&mut self.mem);
            piece.shrink_to_fit();
            let piece = Arc::new(piece);
            if crate::ram::keep(&piece) {
                self.parts.push(Audio::Mem(piece));
            } else {
                let path = temp_path()?;
                let mut w = std::io::BufWriter::new(std::fs::File::create(&path)?);
                Self::write(&mut w, &piece)?;
                self.file = Some((path, w));
            }
        }
        Ok(())
    }

    fn write(w: &mut impl Write, samples: &[f32]) -> std::io::Result<()> {
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        w.write_all(&bytes)
    }

    /// Frames written so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn finish(self) -> std::io::Result<Audio> {
        let kept: u64 = self.parts.iter().map(Audio::frames).sum();
        let last = match self.file {
            None => Audio::Mem(Arc::new(self.mem)),
            Some((path, mut w)) => {
                w.flush()?;
                drop(w);
                let file = std::fs::File::open(&path)?;
                let audio = Arc::new(FileAudio {
                    path,
                    frames: self.frames - kept,
                    file: Mutex::new(file),
                    window: Mutex::new(Window {
                        start: 0,
                        data: Vec::new(),
                    }),
                    hint: AtomicU64::new(0),
                    dropouts: AtomicU64::new(0),
                });
                keep_filled(&audio, self.rate);
                Audio::File(audio)
            }
        };
        if self.parts.is_empty() {
            return Ok(last);
        }
        let mut parts = Vec::with_capacity(self.parts.len() + 1);
        let mut start = 0;
        for a in self.parts.into_iter().chain([last]) {
            let n = a.frames();
            if n > 0 {
                parts.push((start, a));
            }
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
