// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Drawing for the Waveform, Spectrum, Multitrack and video, in plain Rust.
//!
//! No Tauri types and no window: the same code draws on screen later and
//! in tests now. This first part turns the peak cache into one low and one
//! high value per pixel column, and draws those columns as bars.
//!
//! The column math follows the interface's own (`src/panels/editor/timeline.ts`)
//! step for step, and `tests/fixtures/columns.json` holds answers that both
//! versions must give, so the two cannot drift apart while both exist.

/// One level of the peak cache: a low and a high value per channel per block.
#[derive(Clone, Copy, Debug)]
pub struct PeakLevel<'a> {
    /// Source frames per block.
    pub block: usize,
    /// Low, high per channel per block, in that order.
    pub data: &'a [i16],
}

/// Index of the coarsest level whose blocks are no wider than one pixel's
/// worth of frames, or of the finest level when none is.
pub fn pick_level(levels: &[PeakLevel], frames_per_px: f64) -> Option<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    order.sort_by_key(|&i| levels[i].block);
    let mut best = *order.first()?;
    for &i in &order {
        if (levels[i].block as f64) <= frames_per_px {
            best = i;
        }
    }
    Some(best)
}

/// Lowest and highest value in `from..to` (source frames) for one channel, as -1 to 1.
pub fn peak_range(level: PeakLevel, channels: usize, ch: usize, from: f64, to: f64) -> (f32, f32) {
    let stride = channels * 2;
    if stride == 0 || level.block == 0 {
        return (0.0, 0.0);
    }
    let blocks = level.data.len() / stride;
    let block = level.block as f64;
    let mut b0 = (from / block).floor().max(0.0);
    let b1 = ((to / block).ceil().max(b0 + 1.0)).min(blocks as f64);
    if b0 >= blocks as f64 {
        return (0.0, 0.0);
    }
    let mut lo = 32767_i32;
    let mut hi = -32768_i32;
    while b0 < b1 {
        let i = b0 as usize * stride + ch * 2;
        let mn = level.data[i] as i32;
        let mx = level.data[i + 1] as i32;
        lo = lo.min(mn);
        hi = hi.max(mx);
        b0 += 1.0;
    }
    if lo > hi {
        return (0.0, 0.0);
    }
    (lo as f32 / 32767.0, hi as f32 / 32767.0)
}

/// Like [`peak_range`], but for a column narrower than one block: blends the
/// two blocks around the column's centre so the outline does not step.
pub fn smooth_peak_range(
    level: PeakLevel,
    channels: usize,
    ch: usize,
    from: f64,
    to: f64,
) -> (f32, f32) {
    let width = (to - from).max(1.0);
    if (level.block as f64) <= width {
        return peak_range(level, channels, ch, from, to);
    }
    let stride = channels * 2;
    if stride == 0 {
        return (0.0, 0.0);
    }
    let blocks = level.data.len() / stride;
    let block = level.block as f64;
    if blocks == 0 || (from / block).floor() >= blocks as f64 {
        return (0.0, 0.0);
    }
    let pos = (from + width / 2.0) / block - 0.5;
    let b0 = pos.floor();
    let t = pos - b0;
    let pick = |b: f64| -> (f64, f64) {
        let b = b.clamp(0.0, (blocks - 1) as f64) as usize;
        let i = b * stride + ch * 2;
        (level.data[i] as f64, level.data[i + 1] as f64)
    };
    let (a_min, a_max) = pick(b0);
    let (b_min, b_max) = pick(b0 + 1.0);
    let lo = a_min * (1.0 - t) + b_min * t;
    let hi = a_max * (1.0 - t) + b_max * t;
    if lo > hi {
        return (0.0, 0.0);
    }
    ((lo / 32767.0) as f32, (hi / 32767.0) as f32)
}

/// One low and one high value per pixel column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Columns {
    pub lo: Vec<f32>,
    pub hi: Vec<f32>,
}

/// The columns for `count` pixels, the first one starting at source frame
/// `first_frame`, each covering `frames_per_px` frames.
pub fn wave_columns(
    level: PeakLevel,
    channels: usize,
    ch: usize,
    first_frame: f64,
    frames_per_px: f64,
    count: usize,
) -> Columns {
    let mut out = Columns {
        lo: Vec::with_capacity(count),
        hi: Vec::with_capacity(count),
    };
    for px in 0..count {
        let s0 = first_frame + px as f64 * frames_per_px;
        let s1 = s0 + frames_per_px;
        let (lo, hi) = smooth_peak_range(level, channels, ch, s0, (s0 + 1.0).max(s1));
        out.lo.push(lo);
        out.hi.push(hi);
    }
    out
}

/// A picture of coverage: one byte per pixel, 0 for nothing and 255 for fully covered.
/// The colour is chosen when it is shown, so a theme change does not draw it again.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Coverage {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            data: vec![0; width * height],
        }
    }

    /// Adds a bar one pixel wide in column `x`, from `y0` down to `y1` (fractions
    /// of a pixel count by their share), at least one pixel tall. Bars on top of
    /// each other combine like paint laid over paint, as a canvas does.
    pub fn bar(&mut self, x: usize, y0: f32, y1: f32) {
        if x >= self.width {
            return;
        }
        let (y0, y1) = if y1 - y0 < 1.0 {
            (y0, y0 + 1.0)
        } else {
            (y0, y1)
        };
        let top = y0.max(0.0);
        let bottom = y1.min(self.height as f32);
        if bottom <= top {
            return;
        }
        let first = top.floor() as usize;
        let last = (bottom.ceil() as usize).min(self.height);
        for row in first..last {
            let cover = (bottom.min(row as f32 + 1.0) - top.max(row as f32)).clamp(0.0, 1.0);
            let at = row * self.width + x;
            let old = self.data[at] as f32 / 255.0;
            let new = old + cover * (1.0 - old);
            self.data[at] = (new * 255.0 + 0.5) as u8;
        }
    }
}

/// Draws `columns` as bars into `picture`, one channel's lane: the lane's middle
/// line is at `mid`, a full-scale value reaches `half` pixels from it, and
/// `gain` scales the values first. Column `i` goes to pixel `x0 + i`.
pub fn draw_columns(
    picture: &mut Coverage,
    columns: &Columns,
    x0: usize,
    mid: f32,
    half: f32,
    gain: f32,
) {
    for (i, (&lo, &hi)) in columns.lo.iter().zip(&columns.hi).enumerate() {
        let y0 = mid - (hi * gain).min(1.0) * half;
        let y1 = mid - (lo * gain).max(-1.0) * half;
        picture.bar(x0 + i, y0, y1);
    }
}

/// Where a picture of `pic_w` by `pic_h` sits in a box of `box_w` by `box_h`, as x, y, width and
/// height in the box's pixels: as large as fits, kept in proportion and centered, with bars on
/// the sides that are left over. A box or picture with no size gives an empty rectangle.
pub fn video_fit(box_w: f64, box_h: f64, pic_w: f64, pic_h: f64) -> [f64; 4] {
    if box_w <= 0.0 || box_h <= 0.0 || pic_w <= 0.0 || pic_h <= 0.0 {
        return [0.0; 4];
    }
    let scale = (box_w / pic_w).min(box_h / pic_h);
    let (w, h) = (pic_w * scale, pic_h * scale);
    [(box_w - w) / 2.0, (box_h - h) / 2.0, w, h]
}

/// What a presenter does with a line of decoded pictures at one moment of playback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Present {
    /// Show the picture at this index in the line and drop the ones before it.
    Show(usize),
    /// Keep the picture on screen: the next one is not due yet, or the line is empty.
    Keep,
}

/// Picks the picture to show at playhead time `now` from the pictures' times, oldest first. The
/// latest picture that is due (its time is no later than `now` plus half a frame) is shown, so a
/// late presenter skips ahead instead of falling behind, and a playhead that steps back a little
/// never takes a picture away: the one on screen (`shown`, a time) stays until a newer one is due.
pub fn pick_picture(times: &[f64], shown: Option<f64>, now: f64, frame_len: f64) -> Present {
    let due = now + frame_len / 2.0;
    let Some(i) = times.iter().rposition(|&t| t <= due) else {
        return Present::Keep;
    };
    match shown {
        Some(s) if times[i] <= s => Present::Keep,
        _ => Present::Show(i),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(block: usize, data: &[i16]) -> PeakLevel<'_> {
        PeakLevel { block, data }
    }

    #[test]
    fn picks_the_coarsest_level_that_fits_a_pixel() {
        let a = [0i16; 2];
        let levels = [level(256, &a), level(16, &a), level(4096, &a)];
        assert_eq!(pick_level(&levels, 300.0), Some(0));
        assert_eq!(pick_level(&levels, 10.0), Some(1));
        assert_eq!(pick_level(&levels, 1.0e6), Some(2));
        assert_eq!(pick_level(&[], 10.0), None);
    }

    #[test]
    fn a_range_reads_every_block_it_touches() {
        // Mono, blocks of 10 frames: (min, max) pairs.
        let d = [-100, 200, -300, 50, -10, 900];
        let l = level(10, &d);
        let (lo, hi) = peak_range(l, 1, 0, 0.0, 10.0);
        assert!((lo + 100.0 / 32767.0).abs() < 1e-9 && (hi - 200.0 / 32767.0).abs() < 1e-9);
        let (lo, hi) = peak_range(l, 1, 0, 5.0, 25.0);
        assert!((lo + 300.0 / 32767.0).abs() < 1e-9 && (hi - 900.0 / 32767.0).abs() < 1e-9);
        assert_eq!(peak_range(l, 1, 0, 1000.0, 1010.0), (0.0, 0.0));
    }

    #[test]
    fn a_narrow_column_blends_its_neighbours() {
        let d = [0, 1000, 0, 3000];
        let l = level(100, &d);
        // Column of 10 frames centred on the middle between the two blocks' centres.
        let (_, hi) = smooth_peak_range(l, 1, 0, 95.0, 105.0);
        assert!((hi - 2000.0 / 32767.0).abs() < 1e-6, "{hi}");
    }

    #[test]
    fn a_bar_covers_whole_and_part_pixels() {
        let mut c = Coverage::new(2, 6);
        c.bar(0, 1.0, 3.0);
        assert_eq!(&c.data[0..12], &[0, 0, 255, 0, 255, 0, 0, 0, 0, 0, 0, 0]);
        c.bar(1, 1.5, 3.5);
        let col: Vec<u8> = (0..6).map(|r| c.data[r * 2 + 1]).collect();
        assert_eq!(col, vec![0, 128, 255, 128, 0, 0]);
    }

    #[test]
    fn a_flat_signal_still_draws_one_pixel() {
        let mut c = Coverage::new(1, 4);
        c.bar(0, 2.0, 2.0);
        assert_eq!(c.data, vec![0, 0, 255, 0]);
    }

    #[test]
    fn overlapping_bars_combine_like_paint() {
        let mut c = Coverage::new(1, 2);
        c.bar(0, 0.5, 1.5);
        c.bar(0, 0.5, 1.5);
        assert_eq!(c.data, vec![192, 192]);
    }

    #[test]
    fn the_same_columns_come_out_wherever_the_picture_starts() {
        let d: Vec<i16> = (0..200).map(|i| ((i * 37) % 2000) as i16 - 1000).collect();
        let l = level(8, &d);
        let a = wave_columns(l, 1, 0, 0.0, 20.0, 40);
        let b = wave_columns(l, 1, 0, 400.0, 20.0, 20);
        assert_eq!(&a.lo[20..40], &b.lo[..]);
        assert_eq!(&a.hi[20..40], &b.hi[..]);
    }

    #[test]
    fn video_fits_in_proportion_and_centered() {
        assert_eq!(
            video_fit(200.0, 100.0, 100.0, 100.0),
            [50.0, 0.0, 100.0, 100.0]
        );
        assert_eq!(
            video_fit(100.0, 200.0, 160.0, 90.0),
            [0.0, 71.875, 100.0, 56.25]
        );
        assert_eq!(video_fit(0.0, 100.0, 160.0, 90.0), [0.0; 4]);
        assert_eq!(video_fit(100.0, 100.0, 0.0, 90.0), [0.0; 4]);
    }

    #[test]
    fn the_latest_due_picture_is_shown_so_a_late_presenter_skips_ahead() {
        let times = [1.00, 1.04, 1.08, 1.12];
        assert_eq!(
            pick_picture(&times, Some(0.96), 1.09, 0.04),
            Present::Show(2)
        );
        assert_eq!(pick_picture(&times, Some(1.04), 1.04, 0.04), Present::Keep);
    }

    #[test]
    fn nothing_due_or_nothing_new_keeps_the_picture_on_screen() {
        assert_eq!(pick_picture(&[], None, 1.0, 0.04), Present::Keep);
        assert_eq!(
            pick_picture(&[2.0, 2.04], Some(1.0), 1.0, 0.04),
            Present::Keep
        );
        assert_eq!(pick_picture(&[1.0], None, 1.0, 0.04), Present::Show(0));
    }

    #[test]
    fn a_small_step_back_of_the_playhead_never_shows_an_older_picture() {
        let times = [1.00, 1.04, 1.08];
        assert_eq!(pick_picture(&times, Some(1.08), 1.01, 0.04), Present::Keep);
    }
}
