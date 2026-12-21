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
            .filter_map(|s| Run::new(&s.effect, &s.params, rate).ok())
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

struct Window {
    start: u64,
    data: Vec<f32>,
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
    window: Mutex<Window>,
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
            window: Mutex::new(Window {
                start: 0,
                data: Vec::new(),
            }),
            maker: Mutex::new(Maker {
                stream: None,
                scratch: Vec::new(),
            }),
            hint: AtomicU64::new(0),
            dropouts: AtomicU64::new(0),
            offline: Mutex::new(None),
        });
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
        let rate = u64::from(self.rate.max(1));
        let at = self.hint.load(Ordering::Relaxed).min(self.total);
        let (version, slots, levels) = match self.chain.lock() {
            Ok(c) => c.clone(),
            Err(_) => return,
        };
        let Ok(mut m) = self.maker.lock() else { return };
        let (wstart, wend) = match self.window.lock() {
            Ok(w) => (w.start, w.start + (w.data.len() / 2) as u64),
            Err(_) => return,
        };
        let continuing = m.stream.as_ref().is_some_and(|s| s.out_pos == wend) && wend > wstart;
        let near = at >= wstart && at <= wend + rate;
        if !continuing || !near {
            // The playhead jumped (or this is the start): begin again at it.
            if let Ok(mut w) = self.window.lock() {
                *w = Window {
                    start: at,
                    data: Vec::new(),
                };
            }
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
            if let Ok(mut w) = self.window.lock() {
                let keep = ((cut - wstart) * 2) as usize;
                w.data.truncate(keep);
            }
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
            let end = match self.window.lock() {
                Ok(w) => w.start + (w.data.len() / 2) as u64,
                Err(_) => return,
            };
            if end >= (at + AHEAD * rate).min(self.total) {
                break;
            }
            let n = STEP.min(self.total - end) as usize;
            let piece = stream.pull(&self.sources, n, scratch);
            if let Ok(mut w) = self.window.lock() {
                w.data.extend_from_slice(&piece);
                // Keep a little behind the playhead, not everything.
                let behind = at.saturating_sub(BEHIND * rate);
                if behind > w.start {
                    let drop = ((behind - w.start) * 2) as usize;
                    let drop = drop.min(w.data.len());
                    w.data.drain(..drop);
                    w.start += (drop / 2) as u64;
                }
            }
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
                Stream::new(&self.sources, &slots, levels, version, self.rate, frame),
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
        let Ok(w) = self.window.try_lock() else {
            out.fill(0.0);
            self.dropouts.fetch_add(1, Ordering::Relaxed);
            return false;
        };
        let end = w.start + (w.data.len() / 2) as u64;
        if frame >= w.start && frame + frames <= end {
            let a = (frame - w.start) as usize * 2;
            out.copy_from_slice(&w.data[a..a + out.len()]);
            return true;
        }
        // The last piece of the track may be shorter than the read.
        if frame >= w.start && end >= self.total && frame < end {
            let a = (frame - w.start) as usize * 2;
            let n = w.data.len() - a;
            out[..n].copy_from_slice(&w.data[a..]);
            out[n..].fill(0.0);
            return true;
        }
        out.fill(0.0);
        self.dropouts.fetch_add(1, Ordering::Relaxed);
        false
    }

    fn dropouts(&self) -> u64 {
        self.dropouts.load(Ordering::Relaxed)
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
