// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A track's sound with its Voice Chain on, made as it plays. A helper thread (the render thread)
//! mixes the track's clips and runs the chain over them a few seconds ahead of the playhead and keeps
//! the result in a window the sound thread reads from, as it reads a long file. A change to the
//! chain (a setting moved, a slot turned off) reaches what is heard about half a second later: the
//! part already made ahead of that is thrown away and made again with the new chain, after a short
//! warm-up so a filter or reverb is not cold at the join. Effects may allocate and keep state;
//! none of it runs on the sound thread.

use crate::audio::{Audio, LiveSource};
use crate::chain::Run;
use crate::multitrack::{Levels, Slot};
use crate::sound::{end_frame, mix_into, Source};
use std::sync::atomic::{fence, AtomicU32};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Frames made per step.
const STEP: u64 = 4096;
/// How far ahead of the playhead the window is filled, and how much is kept behind it, in seconds.
const AHEAD: u64 = 8;
const BEHIND: u64 = 2;

/// The chain running over the mix of the clips, from a place on.
struct Stream {
    runs: Vec<Run>,
    /// The next input frame to feed.
    next_in: u64,
    /// The frame the next frame taken out is.
    out_pos: u64,
    /// What came out and has not been taken.
    fifo: Vec<f32>,
    /// The input as fed (after the input gain), for the dry part of the mix.
    dry: Vec<f32>,
    levels: Levels,
    version: u64,
}

impl Stream {
    /// A chain started at `pos`, warmed up on the half second before it.
    fn new(
        sources: &[Source],
        slots: &[Slot],
        levels: Levels,
        version: u64,
        rate: u32,
        pos: u64,
    ) -> Self {
        let runs = slots
            .iter()
            .filter(|s| s.enabled)
            .filter_map(|s| Run::of(s, rate).ok())
            .collect();
        let warm = if slots.iter().any(|s| s.enabled) {
            u64::from(rate) / 2
        } else {
            0
        };
        let start = pos.saturating_sub(warm);
        let mut s = Self {
            runs,
            next_in: start,
            out_pos: start,
            fifo: Vec::new(),
            dry: Vec::new(),
            levels,
            version,
        };
        // Run the warm-up through and drop what it makes.
        let mut left = pos - start;
        let mut scratch = Vec::new();
        while left > 0 {
            let n = left.min(STEP);
            let _ = s.pull(sources, n as usize, &mut scratch);
            left -= n;
        }
        s
    }

    /// The next `n` frames out of the chain.
    fn pull(&mut self, sources: &[Source], n: usize, scratch: &mut Vec<f32>) -> Vec<f32> {
        while self.fifo.len() < n * 2 {
            let mut buf = vec![0.0f32; STEP as usize * 2];
            mix_into(sources, self.next_in, &mut buf, scratch, false);
            self.next_in += STEP;
            let gain_in = 10f32.powf(self.levels.input_db / 20.0);
            let mut out = buf;
            if gain_in != 1.0 {
                out.iter_mut().for_each(|x| *x *= gain_in);
            }
            if self.levels.mix < 1.0 {
                self.dry.extend_from_slice(&out);
            }
            for r in &mut self.runs {
                out = r.feed(&out, false);
            }
            self.fifo.extend(out);
        }
        self.out_pos += n as u64;
        let mut out: Vec<f32> = self.fifo.drain(..n * 2).collect();
        let wet = self.levels.mix.clamp(0.0, 1.0);
        if wet < 1.0 {
            let dry: Vec<f32> = self.dry.drain(..(n * 2).min(self.dry.len())).collect();
            for (o, d) in out.iter_mut().zip(dry) {
                *o = *o * wet + d * (1.0 - wet);
            }
        }
        let gain_out = 10f32.powf(self.levels.output_db / 20.0);
        if gain_out != 1.0 {
            out.iter_mut().for_each(|x| *x *= gain_out);
        }
        out
    }
}

/// The audio made so far, in a ring of fixed size. The helper thread is the only writer: it adds
/// to the end and moves the start up. The sound thread reads without taking a lock: it copies,
/// then checks that the writer did not move the start past what it copied, or start again
/// somewhere else, while it was copying (a read that fails that check counts as a dropout).
struct Window {
    /// Room for this many frames.
    cap: u64,
    /// Interleaved stereo samples as bits, so a copy racing a write is never undefined.
    data: Vec<AtomicU32>,
    /// The frame of the oldest audio kept.
    start: AtomicU64,
    /// The frame after the newest audio kept.
    end: AtomicU64,
    /// Counts the times the writer started again or cut back (those rewrite audio that was there).
    generation: AtomicU64,
}

impl Window {
    fn new(cap: u64) -> Self {
        Window {
            cap,
            data: (0..cap as usize * 2).map(|_| AtomicU32::new(0)).collect(),
            start: AtomicU64::new(0),
            end: AtomicU64::new(0),
            generation: AtomicU64::new(0),
        }
    }

    fn start(&self) -> u64 {
        self.start.load(Ordering::Acquire)
    }

    fn end(&self) -> u64 {
        self.end.load(Ordering::Acquire)
    }

    /// Starts again at `at` with nothing kept (writer only).
    fn reset(&self, at: u64) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        self.end.store(at, Ordering::Release);
        self.start.store(at, Ordering::Release);
        fence(Ordering::Release);
    }

    /// Keeps nothing from `frame` on (writer only).
    fn cut(&self, frame: u64) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let frame = frame.max(self.start());
        if frame < self.end() {
            self.end.store(frame, Ordering::Release);
        }
        fence(Ordering::Release);
    }

    /// Forgets what is before `frame` (writer only).
    fn forget_before(&self, frame: u64) {
        if frame > self.start() {
            if frame > self.end() {
                self.end.store(frame, Ordering::Release);
            }
            self.start.store(frame, Ordering::Release);
        }
    }

    /// Adds audio (interleaved stereo) at the end, dropping the oldest when it does not fit
    /// (writer only).
    fn push(&self, piece: &[f32]) {
        let n = ((piece.len() / 2) as u64).min(self.cap);
        let piece = &piece[piece.len() - n as usize * 2..];
        let end = self.end();
        if end + n - self.start() > self.cap {
            self.forget_before(end + n - self.cap);
        }
        // The start moves before the slots it frees are written.
        fence(Ordering::Release);
        let at = (end % self.cap) as usize * 2;
        let first = piece.len().min(self.data.len() - at);
        for (slot, v) in self.data[at..at + first].iter().zip(&piece[..first]) {
            slot.store(v.to_bits(), Ordering::Relaxed);
        }
        for (slot, v) in self.data.iter().zip(&piece[first..]) {
            slot.store(v.to_bits(), Ordering::Relaxed);
        }
        self.end.store(end + n, Ordering::Release);
    }

    /// Copies up to `out.len() / 2` frames from `frame` on into `out` without waiting for the
    /// writer. Some(frames copied), or None when the writer moved under the copy.
    fn copy_out(&self, frame: u64, out: &mut [f32]) -> Option<u64> {
        let generation = self.generation.load(Ordering::Acquire);
        let (start, end) = (self.start(), self.end());
        if frame < start || frame >= end {
            return Some(0);
        }
        let n = (end - frame).min((out.len() / 2) as u64) as usize;
        let at = (frame % self.cap) as usize * 2;
        let first = (n * 2).min(self.data.len() - at);
        for (o, slot) in out[..first].iter_mut().zip(&self.data[at..at + first]) {
            *o = f32::from_bits(slot.load(Ordering::Relaxed));
        }
        for (o, slot) in out[first..n * 2].iter_mut().zip(&self.data) {
            *o = f32::from_bits(slot.load(Ordering::Relaxed));
        }
        fence(Ordering::Acquire);
        if self.generation.load(Ordering::Relaxed) != generation
            || self.start.load(Ordering::Relaxed) > frame
        {
            return None;
        }
        Some(n as u64)
    }
}

/// The state the helper thread works with.
struct Maker {
    stream: Option<Stream>,
    scratch: Vec<f32>,
}

/// One track's clips and chain, played through the chain as it goes.
pub struct LiveTrack {
    sources: Vec<Source>,
    total: u64,
    rate: u32,
    chain: Mutex<(u64, Vec<Slot>, Levels)>,
    window: Window,
    maker: Mutex<Maker>,
    hint: AtomicU64,
    dropouts: AtomicU64,
    /// For reads off the sound thread: one stretch after another.
    offline: Mutex<Option<(u64, Stream)>>,
}

impl std::fmt::Debug for LiveTrack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LiveTrack({} frames)", self.total)
    }
}

impl LiveTrack {
    /// The track's clips (as sources at the output's rate) with a chain; starts its helper thread.
    pub fn new(sources: Vec<Source>, slots: Vec<Slot>, levels: Levels, rate: u32) -> Arc<Self> {
        let t = Arc::new(Self {
            total: end_frame(&sources),
            sources,
            rate,
            chain: Mutex::new((0, slots, levels)),
            window: Window::new((AHEAD + BEHIND + 2) * u64::from(rate.max(1))),
            maker: Mutex::new(Maker {
                stream: None,
                scratch: Vec::new(),
            }),
            hint: AtomicU64::new(0),
            dropouts: AtomicU64::new(0),
            offline: Mutex::new(None),
        });
        // The first half second is made before the track is handed out, so playing from the start
        // does not wait for the helper thread to be scheduled.
        t.fill_to(u64::from(t.rate.max(1)) / 2);
        let weak = Arc::downgrade(&t);
        std::thread::spawn(move || {
            while let Some(t) = weak.upgrade() {
                t.fill();
                drop(t);
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        });
        t
    }

    /// Makes the window cover the playhead and what comes after it.
    fn fill(&self) {
        self.fill_to(AHEAD * u64::from(self.rate.max(1)));
    }

    /// The same, but only `ahead` frames past the playhead.
    fn fill_to(&self, ahead: u64) {
        let rate = u64::from(self.rate.max(1));
        let at = self.hint.load(Ordering::Relaxed).min(self.total);
        let (version, slots, levels) = match self.chain.lock() {
            Ok(c) => c.clone(),
            Err(_) => return,
        };
        let Ok(mut m) = self.maker.lock() else { return };
        let (wstart, wend) = (self.window.start(), self.window.end());
        let continuing = m.stream.as_ref().is_some_and(|s| s.out_pos == wend) && wend > wstart;
        let near = at >= wstart && at <= wend + rate;
        if !continuing || !near {
            // The playhead jumped (or this is the start): begin again at it.
            self.window.reset(at);
            m.stream = Some(Stream::new(
                &self.sources,
                &slots,
                levels,
                version,
                self.rate,
                at,
            ));
        } else if m.stream.as_ref().is_some_and(|s| s.version != version) {
            // The chain changed: keep what is about to be heard, make the rest again.
            let cut = (at + rate / 2).clamp(wstart, wend);
            self.window.cut(cut);
            m.stream = Some(Stream::new(
                &self.sources,
                &slots,
                levels,
                version,
                self.rate,
                cut,
            ));
        }
        let Maker { stream, scratch } = &mut *m;
        let Some(stream) = stream.as_mut() else {
            return;
        };
        loop {
            let end = self.window.end();
            if end >= (at + ahead).min(self.total) {
                break;
            }
            let n = STEP.min(self.total - end) as usize;
            let piece = stream.pull(&self.sources, n, scratch);
            self.window.push(&piece);
            // Keep a little behind the playhead, not everything.
            self.window.forget_before(at.saturating_sub(BEHIND * rate));
        }
    }
}

impl LiveSource for LiveTrack {
    fn frames(&self) -> u64 {
        self.total
    }

    fn read(&self, frame: u64, out: &mut [f32]) {
        out.fill(0.0);
        let n = out.len() / 2;
        let (version, slots, levels) = match self.chain.lock() {
            Ok(c) => c.clone(),
            Err(_) => return,
        };
        let Ok(mut off) = self.offline.lock() else {
            return;
        };
        let fresh =
            !matches!(off.as_ref(), Some((pos, s)) if *pos == frame && s.version == version);
        if fresh {
            *off = Some((
                frame,
                // Plug-ins run in copies of their own, so the ones playing are left alone.
                crate::plugins::instance::fresh(|| {
                    Stream::new(&self.sources, &slots, levels, version, self.rate, frame)
                }),
            ));
        }
        if let Some((pos, stream)) = off.as_mut() {
            let have = self.total.saturating_sub(frame).min(n as u64) as usize;
            let mut scratch = Vec::new();
            let piece = stream.pull(&self.sources, have, &mut scratch);
            out[..piece.len()].copy_from_slice(&piece);
            *pos = frame + have as u64;
        }
    }

    fn read_rt(&self, frame: u64, out: &mut [f32]) -> bool {
        self.hint.store(frame, Ordering::Relaxed);
        let frames = (out.len() / 2) as u64;
        if frame >= self.total {
            out.fill(0.0);
            return true;
        }
        let Some(got) = self.window.copy_out(frame, out) else {
            out.fill(0.0);
            self.dropouts.fetch_add(1, Ordering::Relaxed);
            return false;
        };
        if got == frames {
            return true;
        }
        // The last piece of the track may be shorter than the read.
        if got > 0 && self.window.end() >= self.total {
            out[got as usize * 2..].fill(0.0);
            return true;
        }
        out.fill(0.0);
        self.dropouts.fetch_add(1, Ordering::Relaxed);
        false
    }

    fn peaks(&self, from: u64, to: u64) -> Option<[f32; 4]> {
        let n = to.min(self.total).checked_sub(from).filter(|n| *n > 0)? as usize;
        let mut out = vec![0.0f32; n * 2];
        if self.window.copy_out(from, &mut out) != Some(n as u64) {
            return None;
        }
        let mut dry = vec![0.0f32; n * 2];
        mix_into(&self.sources, from, &mut dry, &mut Vec::new(), false);
        let high = |b: &[f32], side: usize| {
            let one = b.iter().skip(side).step_by(2);
            one.fold(0.0f32, |m, v| m.max(v.abs()))
        };
        Some([high(&dry, 0), high(&dry, 1), high(&out, 0), high(&out, 1)])
    }

    fn dropouts(&self) -> u64 {
        self.dropouts.load(Ordering::Relaxed)
    }

    fn ready(&self, frame: u64) {
        self.hint.store(frame, Ordering::Relaxed);
        self.fill_to(u64::from(self.rate.max(1)) / 4);
    }

    fn set_chain(&self, slots: &[Slot], levels: Levels) {
        if let Ok(mut c) = self.chain.lock() {
            if c.1 != slots || c.2 != levels {
                c.0 += 1;
                c.1 = slots.to_vec();
                c.2 = levels;
            }
        }
    }
}

/// The audio of a track run through its chain, ready to be a source.
pub fn audio(track: Arc<LiveTrack>) -> Audio {
    Audio::Live(track)
}
