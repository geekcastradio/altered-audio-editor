// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the open file's Voice Chain makes of it, drawn over the waveform before it is applied. It is
//! worked out beside the window for the part in view and half a view on each side. A chain with a
//! plug-in in it is not drawn: a heavy one can take many seconds after every change.

use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use crate::audio::LiveSource;
use crate::shell::{Scene, View};

/// The longest stretch it is made for, in seconds.
const LONGEST: f64 = 300.0;
/// How long a change rests before the work begins.
const REST: Duration = Duration::from_millis(30);
/// Effects settle on the sound before the stretch.
const WARM: u64 = 48_000;

/// The lowest and highest sample of each pixel, left and right.
#[derive(Debug, Default)]
pub struct Columns {
    key: u64,
    from: f64,
    spp: f64,
    data: Vec<[(f32, f32); 2]>,
}

impl Columns {
    /// The column of a pixel that starts at `at`, when the zoom is the one it was made for.
    pub fn at(&self, at: f64, spp: f64, side: usize) -> Option<(f32, f32)> {
        if (self.spp - spp).abs() > spp * 1e-9 {
            return None;
        }
        let i = ((at - self.from) / self.spp).round();
        let all = (i >= 0.0).then(|| self.data.get(i as usize)).flatten()?;
        Some(all[side.min(1)])
    }

    fn holds(&self, key: u64, spp: f64, from: f64, to: f64) -> bool {
        let end = self.from + self.data.len() as f64 * self.spp;
        self.key == key && self.spp == spp && from >= self.from && to <= end
    }
}

#[derive(Debug)]
struct Making {
    key: u64,
    spp: f64,
    stop: Arc<AtomicBool>,
    done: mpsc::Receiver<Columns>,
}

#[derive(Debug, Default)]
pub struct ChainWave {
    made: Option<Columns>,
    making: Option<Making>,
    /// What is wanted, and since when.
    want: Option<(u64, f64, Instant)>,
}

impl ChainWave {
    pub fn columns(&self) -> Option<&Columns> {
        self.made.as_ref()
    }

    fn drop_work(&mut self) {
        if let Some(m) = self.making.take() {
            m.stop.store(true, Ordering::Relaxed);
        }
        self.want = None;
    }
}

impl View {
    /// Once a frame: takes in what was made and starts what is wanted now. How soon to look again.
    pub fn chain_wave_tick(&mut self) -> Option<Duration> {
        if let Some(m) = &self.chain_wave.making {
            match m.done.try_recv() {
                Ok(made) => {
                    self.chain_wave.made = Some(made);
                    self.chain_wave.making = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.chain_wave.making = None,
            }
        }
        let shown = self.scene == Scene::Waveform && !self.quick.no_chain && !self.recording;
        let (slots, levels) = self.wave_chain_now().clone();
        let on = || slots.iter().filter(|s| s.enabled);
        let drawn = levels.on && on().next().is_some() && on().all(|s| !s.is_plugin());
        let Some(rate) = self
            .wave_doc
            .as_ref()
            .map(|d| d.rate)
            .filter(|_| shown && drawn)
        else {
            self.chain_wave.drop_work();
            self.chain_wave.made = None;
            return None;
        };
        let (w, h) = self.size;
        let (_, width, _, _) = self.wave_box(w, h);
        let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
        let span = width as f64 * spp;
        if width == 0 || span > LONGEST * f64::from(self.wave.rate) {
            self.chain_wave.drop_work();
            self.chain_wave.made = None;
            return None;
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        Arc::as_ptr(&self.wave).hash(&mut hash);
        format!("{slots:?}{levels:?}").hash(&mut hash);
        let key = hash.finish();
        let made = self.chain_wave.made.as_ref();
        if made.is_some_and(|m| m.holds(key, spp, scroll.max(0.0), scroll + span)) {
            self.chain_wave.drop_work();
            return None;
        }
        let soon = Duration::from_millis(50);
        if let Some(m) = &self.chain_wave.making {
            if (m.key, m.spp) == (key, spp) {
                return Some(soon);
            }
            m.stop.store(true, Ordering::Relaxed);
            self.chain_wave.making = None;
        }
        match self.chain_wave.want {
            Some((k, s, since)) if (k, s) == (key, spp) => {
                if since.elapsed() < REST {
                    return Some(REST);
                }
            }
            _ => {
                self.chain_wave.want = Some((key, spp, Instant::now()));
                return Some(REST);
            }
        }
        let from = (((scroll - span / 2.0) / spp).floor() * spp).max(0.0);
        let count = ((span * 2.0) / spp).ceil().max(1.0) as usize;
        let scale = f64::from(rate) / f64::from(self.wave.rate.max(1));
        let sources = self.wave_sources();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, done) = mpsc::channel();
        let ended = stop.clone();
        std::thread::spawn(move || {
            let live: Arc<dyn LiveSource> =
                crate::live::LiveTrack::new(sources, slots, levels, rate);
            let place = |i: usize| ((from + i as f64 * spp) * scale) as u64;
            let mut at = place(0).saturating_sub(WARM);
            let mut warm = vec![0.0; ((place(0) - at) * 2) as usize];
            live.read(at, &mut warm);
            at = place(0);
            let mut data = Vec::with_capacity(count);
            let mut piece = Vec::new();
            for i in 0..count {
                if i % 64 == 0 && ended.load(Ordering::Relaxed) {
                    return;
                }
                let to = place(i + 1);
                let mut column = [(0.0f32, 0.0f32); 2];
                if to > at {
                    piece.clear();
                    piece.resize(((to - at) * 2) as usize, 0.0);
                    live.read(at, &mut piece);
                    at = to;
                    for frame in piece.as_chunks::<2>().0 {
                        for (c, v) in column.iter_mut().zip(frame) {
                            *c = (c.0.min(*v), c.1.max(*v));
                        }
                    }
                } else if let Some(last) = data.last() {
                    column = *last;
                }
                data.push(column);
            }
            let _ = tx.send(Columns {
                key,
                from,
                spp,
                data,
            });
        });
        self.chain_wave.making = Some(Making {
            key,
            spp,
            stop,
            done,
        });
        Some(soon)
    }
}
