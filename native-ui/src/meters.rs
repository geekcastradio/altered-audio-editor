// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The level meters of tracks, buses, the master and the Voice Chains, with the web interface's
//! rise, fall and held peak (`src/stores/transport.ts`), and the waveform of a take as it records.

use crate::shell::{r, P};
use crate::theme::*;
use crate::waveform::WaveData;
use egui::{Color32, Rect};
use std::collections::BTreeMap;

const GREEN: Color32 = Color32::from_rgb(0x3d, 0x8f, 0x6a);
const YELLOW: Color32 = Color32::from_rgb(0xc9, 0xb3, 0x3f);
const RED: Color32 = Color32::from_rgb(0xe5, 0x53, 0x4b);

/// How the meters move and where their colours change, from Settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    /// What is left of a level after a thirtieth of a second, the share of a rise taken in that
    /// time, and how long a peak is held, in seconds.
    pub fall: f32,
    pub rise: f32,
    pub hold: f32,
    pub yellow_db: f32,
    pub red_db: f32,
    /// How far down the meters of the Levels and Voice Chain panels reach, in dB.
    pub range: f32,
}

impl Default for Manner {
    fn default() -> Self {
        Self::of("fast", -12.0, -3.0)
    }
}

impl Manner {
    pub fn of(speed: &str, yellow_db: f32, red_db: f32) -> Self {
        let (fall, rise, hold) = match speed {
            "medium" => (0.93, 0.6, 1.5),
            "slow" => (0.965, 0.3, 2.0),
            _ => (0.86, 1.0, 1.0),
        };
        Self {
            fall,
            rise,
            hold,
            yellow_db,
            red_db,
            range: 60.0,
        }
    }
}

/// One bar: the level, its held peak, and whether it went over full scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    pub level: f32,
    pub peak: f32,
    pub over: bool,
    held: f32,
}

impl Level {
    /// Folds in the highest sample heard in the last `seconds`.
    pub fn fold(&mut self, reading: f32, seconds: f32, m: Manner) {
        let ticks = seconds * 30.0;
        let fall = m.fall.powf(ticks);
        let risen = match reading > self.level {
            true => self.level + (reading - self.level) * (1.0 - (1.0 - m.rise).powf(ticks)),
            false => reading,
        };
        self.level = risen.max(self.level * fall);
        if reading >= self.peak {
            self.peak = reading;
            self.held = m.hold;
        } else if self.held > 0.0 {
            self.held -= seconds;
        } else {
            self.peak = self.level.max(self.peak * fall);
        }
        self.over |= reading > 1.0;
        if self.level < 0.0005 {
            self.level = 0.0;
        }
        if self.peak < 0.0005 {
            self.peak = 0.0;
        }
    }
}

/// The highest samples heard since the last reading, in the session's order.
#[derive(Clone, Debug, Default)]
pub struct Readings {
    pub master: [f32; 2],
    pub tracks: Vec<[f32; 2]>,
    pub buses: Vec<[f32; 2]>,
    /// Voice Chains: left in, right in, left out, right out.
    pub track_chains: Vec<Option<[f32; 4]>>,
    pub bus_chains: Vec<Option<[f32; 4]>>,
    pub master_chain: Option<[f32; 4]>,
    /// The open file's, in the Waveform editor.
    pub wave_chain: Option<[f32; 4]>,
    /// A 3D Space session's speaker channels, in file order.
    pub bed: Vec<f32>,
}

/// Every meter in the window.
#[derive(Clone, Debug, Default)]
pub struct Board {
    pub manner: Manner,
    pub master: [Level; 2],
    pub tracks: Vec<[Level; 2]>,
    pub buses: Vec<[Level; 2]>,
    pub track_chains: Vec<[Level; 4]>,
    pub bus_chains: Vec<[Level; 4]>,
    pub master_chain: [Level; 4],
    pub wave_chain: [Level; 4],
    /// The speaker channels of a 3D Space session with more than two, and their names.
    pub bed: Vec<Level>,
    pub speakers: Vec<&'static str>,
    /// How full each armed track's memory of the time before Record is, 0 to 1.
    pub kept: std::collections::BTreeMap<usize, f32>,
    running: bool,
}

fn fold_all<const N: usize>(
    kept: &mut Vec<[Level; N]>,
    count: usize,
    reading: impl Fn(usize) -> Option<[f32; N]>,
    seconds: f32,
    m: Manner,
) {
    kept.resize(count, [Level::default(); N]);
    for (i, bars) in kept.iter_mut().enumerate() {
        let now = reading(i).unwrap_or([0.0; N]);
        for (bar, v) in bars.iter_mut().zip(now) {
            bar.fold(v, seconds, m);
        }
    }
}

impl Board {
    /// Puts out the lights that say something went over full scale.
    pub fn clear_over(&mut self) {
        let two = [&mut self.master]
            .into_iter()
            .chain(self.tracks.iter_mut())
            .chain(self.buses.iter_mut());
        two.flatten().for_each(|l| l.over = false);
        let four = [&mut self.master_chain, &mut self.wave_chain]
            .into_iter()
            .chain(self.track_chains.iter_mut())
            .chain(self.bus_chains.iter_mut());
        four.flatten().for_each(|l| l.over = false);
        self.bed.iter_mut().for_each(|l| l.over = false);
    }

    pub fn clear_track(&mut self, i: usize) {
        let all = self.tracks.get_mut(i).into_iter();
        all.flatten().for_each(|l| l.over = false);
    }

    pub fn clear_bus(&mut self, i: usize) {
        let all = self.buses.get_mut(i).into_iter();
        all.flatten().for_each(|l| l.over = false);
    }

    /// Takes what was heard (None when nothing plays) after `seconds`. A track in `inputs` shows
    /// its input instead.
    pub fn feed(
        &mut self,
        heard: Option<&Readings>,
        inputs: &BTreeMap<usize, f32>,
        (tracks, buses): (usize, usize),
        seconds: f32,
    ) {
        // The over lights go out when playback starts again.
        if heard.is_some() && !self.running {
            *self = Self {
                manner: self.manner,
                speakers: std::mem::take(&mut self.speakers),
                ..Self::default()
            };
        }
        // Levels drop at once when it stops; the over lights stay lit until clicked.
        if heard.is_none() && self.running {
            let rest = |bars: &mut [Level]| {
                for l in bars {
                    *l = Level {
                        over: l.over,
                        ..Level::default()
                    };
                }
            };
            rest(&mut self.master);
            rest(&mut self.master_chain);
            rest(&mut self.wave_chain);
            rest(&mut self.bed);
            self.tracks.iter_mut().for_each(|b| rest(b));
            self.buses.iter_mut().for_each(|b| rest(b));
            self.track_chains.iter_mut().for_each(|b| rest(b));
            self.bus_chains.iter_mut().for_each(|b| rest(b));
        }
        self.running = heard.is_some();
        let m = self.manner;
        let quiet = Readings::default();
        let now = heard.unwrap_or(&quiet);
        for (bar, v) in self.master.iter_mut().zip(now.master) {
            bar.fold(v, seconds, m);
        }
        self.bed.resize(self.speakers.len(), Level::default());
        for (k, bar) in self.bed.iter_mut().enumerate() {
            bar.fold(now.bed.get(k).copied().unwrap_or(0.0), seconds, m);
        }
        for (bar, v) in self
            .master_chain
            .iter_mut()
            .zip(now.master_chain.unwrap_or([0.0; 4]))
        {
            bar.fold(v, seconds, m);
        }
        for (bar, v) in self
            .wave_chain
            .iter_mut()
            .zip(now.wave_chain.unwrap_or([0.0; 4]))
        {
            bar.fold(v, seconds, m);
        }
        let track = |i: usize| match inputs.get(&i) {
            Some(v) => Some([*v, *v]),
            None => now.tracks.get(i).copied(),
        };
        fold_all(&mut self.tracks, tracks, track, seconds, m);
        let bus = |i: usize| now.buses.get(i).copied();
        fold_all(&mut self.buses, buses, bus, seconds, m);
        let chain = |i: usize| now.track_chains.get(i).copied().flatten();
        fold_all(&mut self.track_chains, tracks, chain, seconds, m);
        let chain = |i: usize| now.bus_chains.get(i).copied().flatten();
        fold_all(&mut self.bus_chains, buses, chain, seconds, m);
    }

    /// True while any bar is still up, so the window keeps drawing until they have fallen.
    pub fn moving(&self) -> bool {
        let up = |bars: &[Level]| bars.iter().any(|l| l.level > 0.0 || l.peak > 0.0);
        up(&self.master)
            || self.tracks.iter().any(|b| up(b))
            || self.buses.iter().any(|b| up(b))
            || self.track_chains.iter().any(|b| up(b))
            || self.bus_chains.iter().any(|b| up(b))
            || up(&self.master_chain)
            || up(&self.wave_chain)
            || up(&self.bed)
    }
}

/// Where `v` is on a scale from `low` dB to 0, 0 to 1.
pub fn share(v: f32, low: f32) -> f32 {
    ((20.0 * v.max(1e-6).log10() - low) / -low).clamp(0.0, 1.0)
}

/// Fills `b` up to a level: green, then yellow, then red, each from its place on the scale, and a
/// line at the held peak. `place` says where a linear level is on the scale, 0 to 1.
pub(crate) fn bar(p: &P, b: Rect, l: Level, m: Manner, upright: bool, place: impl Fn(f32) -> f32) {
    let to = place(l.level);
    let at = |db: f32| place(10f32.powf(db / 20.0));
    let part = |from: f32, to: f32| match upright {
        true => r(
            b.min.x,
            b.max.y - b.height() * to,
            b.max.x,
            b.max.y - b.height() * from,
        ),
        false => r(
            b.min.x + b.width() * from,
            b.min.y,
            b.min.x + b.width() * to,
            b.max.y,
        ),
    };
    let (yellow, red) = (at(m.yellow_db), at(m.red_db));
    for (from, until, colour) in [(0.0, yellow, GREEN), (yellow, red, YELLOW), (red, 1.0, RED)] {
        if l.level > 0.0 && to > from {
            p.rect(part(from, to.min(until)), colour);
        }
    }
    if l.peak > 0.001 {
        let k = place(l.peak);
        let line = part(k, k);
        let line = match upright {
            true => r(
                b.min.x,
                line.min.y - 1.0,
                b.max.x,
                (line.min.y + 1.0).min(b.max.y),
            ),
            false => r(
                (line.min.x - 1.0).max(b.min.x),
                b.min.y,
                line.min.x + 1.0,
                b.max.y,
            ),
        };
        p.rect(line, TEXT);
    }
}

/// Frames in the finest picture of a take that records.
const FINE: usize = 128;
const COARSER: [usize; 3] = [FINE, FINE * 16, FINE * 256];

/// The waveform of a take while it records, kept like an opened file's so the same code draws it.
#[derive(Clone, Debug, Default)]
pub struct LiveWave {
    channels: usize,
    /// For each picture: the block being filled and how many frames are in it.
    open: Vec<(Vec<i16>, usize)>,
    pub wave: Option<WaveData>,
}

impl LiveWave {
    /// Takes in blocks of `frames` frames each: for each channel its lowest then its highest.
    pub fn push(&mut self, channels: usize, rate: u32, frames: usize, blocks: &[i16]) {
        let ch = channels.clamp(1, 2);
        let wave = self.wave.get_or_insert_with(|| WaveData {
            name: String::new(),
            rate: rate.max(1),
            channels: ch,
            length: 0,
            levels: COARSER.iter().map(|b| (*b as u32, Vec::new())).collect(),
        });
        self.channels = ch;
        self.open.resize(COARSER.len(), (Vec::new(), 0));
        for block in blocks.chunks_exact(ch * 2) {
            wave.length += frames as u64;
            for (n, size) in COARSER.iter().enumerate() {
                let (now, have) = &mut self.open[n];
                if now.is_empty() {
                    now.extend_from_slice(block);
                } else {
                    for c in 0..ch {
                        now[c * 2] = now[c * 2].min(block[c * 2]);
                        now[c * 2 + 1] = now[c * 2 + 1].max(block[c * 2 + 1]);
                    }
                }
                *have += frames;
                if *have >= *size {
                    wave.levels[n].1.append(now);
                    *have = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_falls_and_its_peak_is_held() {
        let mut l = Level::default();
        let m = Manner::default();
        l.fold(0.5, 0.033, m);
        assert_eq!((l.level, l.peak, l.over), (0.5, 0.5, false));
        l.fold(0.0, 0.5, m);
        assert!(l.level < 0.1 && l.peak == 0.5);
        l.fold(1.2, 0.033, m);
        assert!(l.over);
        for _ in 0..200 {
            l.fold(0.0, 0.033, m);
        }
        assert_eq!((l.level, l.peak), (0.0, 0.0));
        assert!(l.over, "the light stays on");
    }

    #[test]
    fn a_live_take_grows_like_a_files_picture() {
        let mut live = LiveWave::default();
        // Eight blocks of 32 frames are two of the finest picture's.
        let blocks: Vec<i16> = (1..=8).flat_map(|v| [-v, v * 10]).collect();
        live.push(1, 48_000, 32, &blocks);
        let w = live.wave.unwrap();
        assert_eq!(w.length, 256);
        assert_eq!(w.levels[0].1, vec![-4, 40, -8, 80]);
        assert!(w.levels[1].1.is_empty());
    }
}
