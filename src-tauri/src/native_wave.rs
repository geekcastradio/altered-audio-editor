// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native Waveform surface: what it draws, worked out from the peaks.
//!
//! This part has no window code, so it runs and is tested everywhere. The
//! Windows surface (`native_wave_surface.rs`) takes the columns built here
//! and puts them on the graphics card.

use crate::peaks::LevelInfo;

/// What the surface is told to draw. Positions are source frames of one file.
#[derive(Debug, Clone, PartialEq)]
pub struct WaveView {
    /// Frames of the file under one pixel column.
    pub frames_per_px: f64,
    /// The file frame at the left edge.
    pub scroll: f64,
    /// Columns across the lane area.
    pub width: usize,
    pub channels: usize,
    /// Level zoom, 1 for full scale.
    pub amp: f32,
}

/// Which level to read: the coarsest whose blocks are no wider than a pixel.
pub fn pick_level(levels: &[LevelInfo], frames_per_px: f64) -> usize {
    let mut best = 0usize;
    let mut best_block = u32::MAX;
    for (i, l) in levels.iter().enumerate() {
        if f64::from(l.block) <= frames_per_px && (best_block == u32::MAX || l.block > best_block) {
            best = i;
            best_block = l.block;
        }
    }
    if best_block == u32::MAX {
        // Every level is coarser than a pixel: the finest one.
        levels
            .iter()
            .enumerate()
            .min_by_key(|(_, l)| l.block)
            .map_or(0, |(i, _)| i)
    } else {
        best
    }
}

/// Min and max for every column and channel, as -1..1 times the level zoom
/// (and clip gain), cut at full scale like the page drawing.
/// Layout: column-major, per column per channel `[min, max]`. A column with no
/// audio (before the start or past the end) is `[0, 0]`.
pub fn columns(levels: &[LevelInfo], data: &[Vec<i16>], view: &WaveView) -> Vec<[f32; 2]> {
    let ch = view.channels.max(1);
    let mut out = vec![[0.0f32; 2]; view.width * ch];
    if levels.is_empty() || data.len() != levels.len() || view.frames_per_px <= 0.0 {
        return out;
    }
    let li = pick_level(levels, view.frames_per_px);
    let block = f64::from(levels[li].block.max(1));
    let blocks = levels[li].count as usize;
    let stride = ch * 2;
    let d = &data[li];
    let scale = view.amp / 32767.0;
    for x in 0..view.width {
        let a = view.scroll + x as f64 * view.frames_per_px;
        let b = a + view.frames_per_px;
        if b <= 0.0 {
            continue;
        }
        let first = (a.max(0.0) / block).floor() as usize;
        // Always at least one block, so a narrow column still shows something.
        let last = ((b / block).ceil() as usize).max(first + 1).min(blocks);
        if first >= blocks {
            continue;
        }
        for c in 0..ch {
            let mut lo = i16::MAX;
            let mut hi = i16::MIN;
            for blk in first..last {
                let at = blk * stride + c * 2;
                if at + 1 >= d.len() {
                    break;
                }
                lo = lo.min(d[at]);
                hi = hi.max(d[at + 1]);
            }
            if lo <= hi {
                out[x * ch + c] = [
                    (f32::from(lo) * scale).clamp(-1.0, 1.0),
                    (f32::from(hi) * scale).clamp(-1.0, 1.0),
                ];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lv(block: u32, count: u64) -> LevelInfo {
        LevelInfo { block, count }
    }

    #[test]
    fn gain_scales_the_columns_and_stops_at_full_scale() {
        let l = [lv(4, 2)];
        let d = vec![vec![-8000i16, 16000, -2000, 4000]];
        let mut v = WaveView {
            frames_per_px: 8.0,
            scroll: 0.0,
            width: 1,
            channels: 1,
            amp: 1.0,
        };
        let plain = columns(&l, &d, &v)[0];
        v.amp = 2.0;
        let up = columns(&l, &d, &v)[0];
        assert!((up[1] - plain[1] * 2.0).abs() < 1e-5);
        v.amp = 10.0;
        assert_eq!(columns(&l, &d, &v)[0], [-1.0, 1.0]);
    }

    #[test]
    fn picks_the_coarsest_level_that_is_not_wider_than_a_pixel() {
        let l = [lv(32, 100), lv(256, 12), lv(4096, 1)];
        assert_eq!(pick_level(&l, 10.0), 0);
        assert_eq!(pick_level(&l, 300.0), 1);
        assert_eq!(pick_level(&l, 100_000.0), 2);
    }

    #[test]
    fn a_pixel_finer_than_every_level_uses_the_finest() {
        let l = [lv(256, 12), lv(4096, 1)];
        assert_eq!(pick_level(&l, 2.0), 0);
    }

    #[test]
    fn columns_take_min_and_max_over_their_blocks() {
        // Mono, blocks of 100 frames: (min, max) = (-10,10), (-20,30), (-5,5), (0,50).
        let l = [lv(100, 4)];
        let d = vec![vec![-10, 10, -20, 30, -5, 5, 0, 50]];
        let v = WaveView {
            frames_per_px: 200.0,
            scroll: 0.0,
            width: 2,
            channels: 1,
            amp: 1.0,
        };
        let c = columns(&l, &d, &v);
        let s = 1.0 / 32767.0;
        assert_eq!(c[0], [-20.0 * s, 30.0 * s]);
        assert_eq!(c[1], [-5.0 * s, 50.0 * s]);
    }

    #[test]
    fn columns_outside_the_file_are_silent() {
        let l = [lv(100, 1)];
        let d = vec![vec![-10, 10]];
        let v = WaveView {
            frames_per_px: 100.0,
            scroll: -100.0,
            width: 3,
            channels: 1,
            amp: 1.0,
        };
        let c = columns(&l, &d, &v);
        assert_eq!(c[0], [0.0, 0.0]);
        assert_ne!(c[1], [0.0, 0.0]);
        assert_eq!(c[2], [0.0, 0.0]);
    }

    #[test]
    fn stereo_keeps_channels_apart_and_amp_scales() {
        let l = [lv(100, 1)];
        let d = vec![vec![-100, 100, -200, 200]];
        let v = WaveView {
            frames_per_px: 100.0,
            scroll: 0.0,
            width: 1,
            channels: 2,
            amp: 2.0,
        };
        let c = columns(&l, &d, &v);
        let s = 2.0 / 32767.0;
        assert_eq!(c[0], [-100.0 * s, 100.0 * s]);
        assert_eq!(c[1], [-200.0 * s, 200.0 * s]);
    }
}
