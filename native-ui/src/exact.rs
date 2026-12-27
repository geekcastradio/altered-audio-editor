// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Zoomed in close, a waveform is drawn from the file's own samples: a line through them, with a dot
//! on each once they are far enough apart. The kept peaks are too coarse there and would show as
//! steps.

use crate::audio::Audio;
use crate::shell::P;
use crate::sound::Source;
use crate::waveform::WaveData;
use egui::{pos2, Color32, Pos2, Stroke};

/// The Multitrack lanes draw samples when a pixel is this many frames or fewer.
pub(crate) const LANES: f64 = 8.0;
/// Frames are this many pixels apart when each gets a dot.
const DOTS: f64 = 6.0;
const LINE: f32 = 1.25;
const DOT: f32 = 2.25;

/// The Waveform editor draws samples when a pixel is this many frames or fewer: up to where the
/// finest peaks are as narrow as a pixel.
pub(crate) fn limit(d: &WaveData) -> f64 {
    let finest = d.levels.iter().map(|l| l.0).min().unwrap_or(8);
    f64::from(finest.clamp(8, 64))
}

/// A stretch of samples: left and right after each other.
#[derive(Debug, Default)]
pub struct Samples {
    /// What they were read from.
    of: usize,
    from: i64,
    data: Vec<f32>,
}

impl Samples {
    pub fn at(&self, frame: i64, side: usize) -> f32 {
        let i = (frame - self.from) * 2 + side.min(1) as i64;
        usize::try_from(i)
            .ok()
            .and_then(|i| self.data.get(i))
            .copied()
            .unwrap_or(0.0)
    }

    fn holds(&self, of: usize, from: i64, to: i64) -> bool {
        self.of == of && from >= self.from && to <= self.from + (self.data.len() / 2) as i64
    }

    /// Reads the open file as it sounds, with room on both sides so that playing along does not
    /// read again for every picture.
    pub(crate) fn settle(
        &mut self,
        of: usize,
        from: i64,
        to: i64,
        sources: impl Fn() -> Vec<Source>,
    ) {
        if self.holds(of, from, to) {
            return;
        }
        let span = (to - from).max(1);
        let start = (from - span / 2).max(0);
        let long = (to + span - start).max(1) as usize;
        self.data.clear();
        self.data.resize(long * 2, 0.0);
        let mut scratch = Vec::new();
        crate::sound::mix_into(
            &sources(),
            start as u64,
            &mut self.data,
            &mut scratch,
            false,
        );
        (self.of, self.from) = (of, start);
    }

    /// Reads a stretch of one file.
    pub(crate) fn read(audio: &Audio, from: i64, to: i64) -> Samples {
        let from = from.max(0);
        let long = (to.min(audio.frames() as i64) - from).max(0) as usize;
        let mut data = vec![0.0; long * 2];
        audio.read(from as u64, &mut data);
        Samples { of: 0, from, data }
    }
}

/// The line's points: every sample while they are few to a pixel, else the first, lowest, highest
/// and last of each pixel in the order they come, which draws the same.
pub(crate) fn points(
    frames: std::ops::Range<i64>,
    x: impl Fn(i64) -> f32,
    y: impl Fn(i64) -> f32,
    per_px: f64,
) -> Vec<Pos2> {
    let one = |f: i64| pos2(x(f), y(f));
    if per_px <= 4.0 {
        return frames.map(one).collect();
    }
    let mut out: Vec<Pos2> = Vec::new();
    let mut held: Vec<Pos2> = Vec::new();
    let mut put = |held: &mut Vec<Pos2>| {
        let by = |a: &(usize, &Pos2), b: &(usize, &Pos2)| a.1.y.total_cmp(&b.1.y);
        let low = held.iter().enumerate().min_by(by).map(|p| p.0);
        let high = held.iter().enumerate().max_by(by).map(|p| p.0);
        let mut keep = [Some(0), low, high, held.len().checked_sub(1)];
        keep.sort();
        let mut last = None;
        for i in keep.into_iter().flatten() {
            if last != Some(i) {
                out.extend(held.get(i));
            }
            last = Some(i);
        }
        held.clear();
    };
    for f in frames {
        let p = one(f);
        if held.first().is_some_and(|h| h.x.floor() != p.x.floor()) {
            put(&mut held);
        }
        held.push(p);
    }
    put(&mut held);
    out
}

/// Draws the line, and a dot on each sample once they are far enough apart.
pub(crate) fn draw(p: &P, line: Vec<Pos2>, per_px: f64, ink: Color32) {
    if 1.0 / per_px >= DOTS {
        for at in &line {
            p.p.circle_filled(*at, DOT, ink);
        }
    }
    p.p.line(line, Stroke::new(LINE, ink));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_samples_to_a_pixel_keep_their_highest_and_lowest() {
        let y = |f: i64| if f == 37 { 90.0 } else { (f % 5) as f32 };
        let few = points(0..640, |f| f as f32 / 32.0, y, 32.0);
        assert!(few.len() <= 80, "{}", few.len());
        assert!(few.iter().any(|p| p.y == 90.0));
        assert!(few.windows(2).all(|w| w[0].x <= w[1].x));
        assert_eq!(points(0..50, |f| f as f32, y, 1.0).len(), 50);
    }

    #[test]
    fn samples_are_read_with_room_and_only_when_needed() {
        let pcm: Vec<f32> = (0..2000).map(|i| (i / 2) as f32 / 1000.0).collect();
        let audio = Audio::from(pcm);
        let asked = std::cell::Cell::new(0);
        let of = || {
            asked.set(asked.get() + 1);
            vec![Source::plain(audio.clone(), 0, 0, 1000, 1.0)]
        };
        let mut s = Samples::default();
        s.settle(1, 100, 200, of);
        assert!((s.at(150, 0) - 0.15).abs() < 1e-6);
        s.settle(1, 120, 230, of);
        assert_eq!(asked.get(), 1);
        s.settle(1, 700, 800, of);
        assert_eq!(asked.get(), 2);
        assert_eq!(s.at(-5, 1), 0.0);
    }
}
