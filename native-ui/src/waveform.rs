// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Waveform editor with one stereo file open, drawn at the size of the Editor panel: the
//! tab strip, the file line, the time ruler, one lane per channel with its level lines, the
//! channel badges and level labels on the right, the scroll bar and the time readout. The
//! geometry and colours are measured from the web interface's picture of the same state (see
//! `reference/`), and the waveform is drawn from peak levels the way the page draws it.

use crate::shell::{r, tab_strip, P};
use crate::theme::*;
use egui::{pos2, Color32, Rect, Stroke};

/// The ruler's marks across `width` pixels, the app's own: how far each is from the left edge, and
/// its label when it has one. Labels are at least 90 pixels apart and get finer than a second as
/// the view zooms in.
pub(crate) fn ruler_ticks(
    scroll: f64,
    spp: f64,
    width: f64,
    rate: f64,
) -> Vec<(f64, Option<String>)> {
    let v = crate::app_timeline::Viewport { spp, scroll };
    crate::choices::bar_marks(v, width, rate)
        .unwrap_or_else(|| crate::app_timeline::ruler_ticks(v, width, rate, 90.0))
        .into_iter()
        .map(|t| (t.x, t.label))
        .collect()
}

/// A file's peaks, as the core keeps them: per level, little blocks of min and max for each
/// channel (`i16`, interleaved by block then channel).
#[derive(Debug, Clone)]
pub struct WaveData {
    pub name: String,
    pub rate: u32,
    pub channels: usize,
    pub length: u64,
    /// (frames per block, min and max values).
    pub levels: Vec<(u32, Vec<i16>)>,
}

const DEMO_RATE: u32 = 48_000;
const DEMO_SECONDS: u64 = 12;

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// The synthetic stereo file the reference pictures use: bursts of voice with quiet gaps. It is
/// the same formula as `reference/mock-core.js`.
pub fn demo() -> WaveData {
    let length = u64::from(DEMO_RATE) * DEMO_SECONDS;
    let amp = |frame: f64, ch: f64| {
        let t = frame / length as f64;
        let burst = ((t * 17.0 + ch * 0.4).sin() * 0.5 + 0.5).powf(1.5);
        let detail = ((frame * 0.0031 + ch * 2.0).sin() * 0.5 + 0.5) * 0.35 + 0.65;
        (burst * detail * 0.85).min(1.0)
    };
    let levels = [256u32, 1024, 4096, 16384]
        .iter()
        .map(|&block| {
            let count = length.div_ceil(u64::from(block)) as usize;
            let mut data = vec![0i16; count * 4];
            for b in 0..count {
                for c in 0..2usize {
                    let a = amp(
                        b as f64 * f64::from(block) + f64::from(block) / 2.0,
                        c as f64,
                    );
                    let jitter = 0.9 + 0.1 * (b as f64 * 1.7 + c as f64).sin();
                    data[(b * 2 + c) * 2] = js_round(-a * 0.9 * jitter * 32767.0) as i16;
                    data[(b * 2 + c) * 2 + 1] = js_round(a * jitter * 32767.0) as i16;
                }
            }
            (block, data)
        })
        .collect();
    WaveData {
        name: "synthetic.wav".into(),
        rate: DEMO_RATE,
        channels: 2,
        length,
        levels,
    }
}

/// Frames in a block of a stand-in's one level.
pub(crate) const FLAT_BLOCK: u32 = 1 << 16;

impl WaveData {
    /// A flat line for a file of which only the length is known, until it is read.
    pub fn stand_in(name: String, (rate, channels, length): (u32, u16, u64)) -> Self {
        let channels = usize::from(channels.max(1));
        let blocks = length.div_ceil(u64::from(FLAT_BLOCK)).max(1) as usize;
        Self {
            name,
            rate: rate.max(1),
            channels,
            length,
            levels: vec![(FLAT_BLOCK, vec![0; blocks * channels * 2])],
        }
    }

    /// Whether it is one: a file that was read has finer levels too.
    pub fn is_stand_in(&self) -> bool {
        matches!(self.levels[..], [(FLAT_BLOCK, _)])
    }
}

/// Which level to read: the coarsest whose blocks are no wider than a pixel, else the finest.
fn pick_level(levels: &[(u32, Vec<i16>)], frames_per_px: f64) -> usize {
    let mut best: Option<usize> = None;
    for (i, (block, _)) in levels.iter().enumerate() {
        if f64::from(*block) <= frames_per_px && best.is_none_or(|b| *block > levels[b].0) {
            best = Some(i);
        }
    }
    best.unwrap_or_else(|| {
        levels
            .iter()
            .enumerate()
            .min_by_key(|(_, l)| l.0)
            .map_or(0, |(i, _)| i)
    })
}

/// Min and max (-1 to 1) of one channel for each pixel column of a view.
pub fn columns(
    d: &WaveData,
    ch: usize,
    scroll: f64,
    frames_per_px: f64,
    width: usize,
) -> Vec<(f32, f32)> {
    let li = pick_level(&d.levels, frames_per_px);
    let (block, data) = (&d.levels[li].0, &d.levels[li].1);
    let block = f64::from(*block);
    let blocks = data.len() / (d.channels * 2);
    let mut out = vec![(0.0, 0.0); width];
    for (x, slot) in out.iter_mut().enumerate() {
        let a = scroll + x as f64 * frames_per_px;
        let b = a + frames_per_px;
        if block > frames_per_px.max(1.0) {
            // Narrower than a block: between the two blocks around it, not in steps.
            if a < 0.0 || (a / block) as usize >= blocks {
                continue;
            }
            let pos = (a + frames_per_px.max(1.0) / 2.0) / block - 0.5;
            let t = (pos - pos.floor()) as f32;
            let pick = |b: f64, high: usize| {
                let b = (b.max(0.0) as usize).min(blocks - 1);
                f32::from(data[b * d.channels * 2 + ch * 2 + high])
            };
            let of = |high| {
                let v = pick(pos.floor(), high) * (1.0 - t) + pick(pos.floor() + 1.0, high) * t;
                (v / 32767.0).clamp(-1.0, 1.0)
            };
            if of(0) <= of(1) {
                *slot = (of(0), of(1));
            }
            continue;
        }
        let first = (a.max(0.0) / block).floor() as usize;
        let last = ((b / block).ceil() as usize).max(first + 1).min(blocks);
        if first >= blocks {
            continue;
        }
        let (mut lo, mut hi) = (i16::MAX, i16::MIN);
        for blk in first..last {
            let at = blk * d.channels * 2 + ch * 2;
            lo = lo.min(data[at]);
            hi = hi.max(data[at + 1]);
        }
        if lo <= hi {
            *slot = (
                (f32::from(lo) / 32767.0).clamp(-1.0, 1.0),
                (f32::from(hi) / 32767.0).clamp(-1.0, 1.0),
            );
        }
    }
    out
}

const WAVE: Color32 = Color32::from_rgb(0x3d, 0x8f, 0x6a);
const LINE: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2f);
const AMBER: Color32 = Color32::from_rgb(0xb8, 0xa2, 0x3f);
const PILL: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x34);

/// The whole Editor panel in the Waveform editor.
/// What the Waveform editor shows of a file: the zoom (the left edge and frames per pixel; none
/// shows the whole file), the selection and the playhead, all in frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaveView {
    /// The level box: hidden, or the decibels it is being dragged to.
    pub level: Option<f32>,
    pub zoom: Option<(f64, f64)>,
    pub selection: Option<(f64, f64)>,
    pub playhead: f64,
    /// The waveform's share of the height while the spectrum shows under it.
    pub share: Option<f32>,
    pub follow: bool,
    /// Which sides of a stereo file edits reach.
    pub sides: [bool; 2],
}

/// Where the lanes are in an Editor panel `rect`: the left edge and width of the waveform columns,
/// and the top and bottom of the lanes.
pub fn lane_box(rect: Rect) -> (f32, usize, f32, f32) {
    let wave_x0 = rect.min.x + 1.0;
    let wave_w = (rect.max.x - 46.0 - wave_x0) as usize;
    let lane_top = rect.min.y + 24.0 + 26.0 + 22.0;
    (
        wave_x0,
        wave_w,
        lane_top,
        rect.max.y - 14.0 - crate::transport_bar::high(rect.width()),
    )
}

/// The bottom of the lanes when they have only a share of the height.
pub(crate) fn shared_bottom(top: f32, bottom: f32, share: Option<f32>) -> f32 {
    share.map_or(bottom, |s| (top + (bottom - top - 5.0) * s).round())
}

impl WaveView {
    /// The left edge (frames) and frames per pixel for a file shown `width` pixels wide.
    pub fn resolved(&self, length: u64, width: usize) -> (f64, f64) {
        self.zoom
            .unwrap_or((0.0, length as f64 / width.max(1) as f64))
    }

    /// Zooms by `factor` (above 1 shows more) keeping the frame under pixel `x` where it is.
    pub fn zoomed(&self, d: &WaveData, width: usize, factor: f64, x: f64) -> WaveView {
        let (scroll, spp) = self.resolved(d.length, width);
        let fit = d.length as f64 / width.max(1) as f64;
        let new_spp = (spp * factor).clamp(1.0 / 16.0, fit.max(1.0 / 16.0));
        let under = scroll + x * spp;
        let new_scroll =
            (under - x * new_spp).clamp(0.0, (d.length as f64 - width as f64 * new_spp).max(0.0));
        let whole = (new_spp - fit).abs() < 1e-9;
        WaveView {
            zoom: if whole {
                None
            } else {
                Some((new_scroll, new_spp))
            },
            ..*self
        }
    }

    /// Moves the view by `pixels` (positive goes later in the file).
    pub fn scrolled(&self, d: &WaveData, width: usize, pixels: f64) -> WaveView {
        let (scroll, spp) = self.resolved(d.length, width);
        let max = (d.length as f64 - width as f64 * spp).max(0.0);
        let new_scroll = (scroll + pixels * spp).clamp(0.0, max);
        WaveView {
            zoom: if self.zoom.is_none() {
                None
            } else {
                Some((new_scroll, spp))
            },
            ..*self
        }
    }
}

/// The lowest and highest sample of a pixel that starts at a frame, is so many frames long and is of
/// one side.
pub(crate) type Column<'a> = dyn Fn(f64, f64, usize) -> Option<(f32, f32)> + 'a;

/// What the line over the ruler says of the open file, and the take that is being recorded into it.
#[derive(Default)]
pub(crate) struct About<'a> {
    /// "16-bit", when it is known.
    pub depth: String,
    pub unsaved: bool,
    pub smooth: bool,
    /// The average levels, when they show.
    pub averages: Option<&'a [[f32; 2]]>,
    /// The file's own samples, when it is zoomed in past the peaks.
    pub samples: Option<&'a crate::exact::Samples>,
    /// What the Voice Chain makes of a pixel: where it starts, its length and the side.
    pub chained: Option<&'a Column<'a>>,
    /// Where in the file the take starts, in frames, and its waveform so far.
    pub live: Option<(f64, &'a WaveData)>,
}

/// The take that grows, over what is there until it stops.
#[allow(clippy::too_many_arguments)]
fn growing(
    p: &P,
    (at, take): (f64, &WaveData),
    d: &WaveData,
    ch: usize,
    (scroll, spp): (f64, f64),
    lane: Rect,
    (mid_y, half, amp): (f32, f32, f32),
    grid: &[f32],
) {
    let step = f64::from(take.rate) / f64::from(d.rate.max(1));
    let end = at + take.length as f64 / step;
    let x = |frame: f64| (f64::from(lane.min.x) + (frame - scroll) / spp) as f32;
    let (a, b) = (
        x(at).clamp(lane.min.x, lane.max.x).floor(),
        x(end).clamp(lane.min.x, lane.max.x).ceil(),
    );
    if b <= a {
        return;
    }
    p.rect(r(a, lane.min.y, b, lane.max.y), SURFACE_0);
    for gx in grid.iter().filter(|g| (a..b).contains(g)) {
        p.vline(*gx, lane.min.y, lane.max.y, LINE);
    }
    p.hline(mid_y.round(), a, b, LINE);
    let from = scroll + f64::from(a - lane.min.x) * spp - at;
    let cols = columns(
        take,
        ch.min(take.channels.saturating_sub(1)),
        from * step,
        spp * step,
        (b - a) as usize,
    );
    for (i, (lo, hi)) in cols.iter().enumerate() {
        let y_hi = (mid_y - (hi * amp).min(1.0) * half).floor();
        let y_lo = (mid_y - (lo * amp).max(-1.0) * half).ceil().max(y_hi + 1.0);
        p.rect(r(a + i as f32, y_hi, a + i as f32 + 1.0, y_lo), WAVE);
    }
}

/// The scroll bar's thumb in a bar that starts at 0, 0: never too short to take hold of.
pub(crate) fn thumb(length: u64, (scroll, spp): (f64, f64), width: usize) -> Rect {
    let (wide, whole) = (width as f64, length.max(1) as f64);
    let long = (wide * wide * spp / whole.max(wide * spp))
        .min(wide)
        .max(48.0);
    let x = (scroll / whole * wide).min(wide - long).max(0.0);
    r(x as f32, 1.0, (x + long) as f32, 13.0)
}

pub(crate) fn editor(
    p: &P,
    rect: Rect,
    d: &WaveData,
    vw: &WaveView,
    marks: &[crate::waveedit::Mark],
    amp: f32,
    about: &About,
) {
    let (x0, x1) = (rect.min.x, rect.max.x);
    let y0 = rect.min.y;
    p.rect(rect, SURFACE_1);
    tab_strip(p, rect, &[&format!("Editor - {}", d.name), "Mixer"], true);

    // The file line.
    let ly = y0 + 24.0;
    p.rect(r(x0, ly, x1, ly + 25.0), SURFACE_1);
    let mid = ly + 12.5;
    let mut x = x0 + 8.0;
    x += p.text_family(x, mid, &d.name, FONT_SIZE, TEXT, true) + 8.0;
    let khz = if d.rate.is_multiple_of(1000) {
        format!("{} kHz", d.rate / 1000)
    } else {
        format!("{:.1} kHz", f64::from(d.rate) / 1000.0)
    };
    let layout_name = match d.channels {
        1 => "Mono".to_string(),
        2 => "Stereo".to_string(),
        n => format!("{n} channels"),
    };
    for part in [&khz, &layout_name, &about.depth] {
        x += p.text(x, mid, part, FONT_SIZE_SMALL, TEXT_FAINT) + 5.0;
    }
    if about.unsaved {
        p.text(x + 3.0, mid, "Not saved yet", FONT_SIZE_SMALL, AMBER);
    }
    // Follow (on), Spectrum, Save, Close.
    let smooth = vw.follow && about.smooth;
    let wide = if smooth { 90.0 } else { 51.0 };
    let follow = r(x1 - 187.0 - wide, ly + 3.0, x1 - 187.0, ly + 23.0);
    p.rect(follow, SURFACE_0);
    let edge = if vw.follow { ACCENT } else { SURFACE_0 };
    p.outline_round(follow, edge, 3.0);
    p.text_center(
        follow.center().x,
        follow.center().y,
        if smooth { "Follow Smooth" } else { "Follow" },
        FONT_SIZE_SMALL,
        if vw.follow { TEXT } else { TEXT_DIM },
    );
    if vw.share.is_some() {
        let on = r(x1 - 176.0, ly + 3.0, x1 - 114.0, ly + 23.0);
        p.rect(on, SURFACE_0);
        p.outline_round(on, ACCENT, 3.0);
    }
    p.text_center(x1 - 145.0, mid, "Spectrum", FONT_SIZE_SMALL, TEXT_DIM);
    p.text_center(x1 - 82.0, mid, "Save", FONT_SIZE_SMALL, TEXT_DIM);
    p.text_center(x1 - 34.0, mid, "Close", FONT_SIZE_SMALL, TEXT_DIM);
    p.hline(ly + 25.0, x0, x1, BORDER);

    // The ruler.
    let ry = ly + 26.0;
    p.rect(r(x0, ry, x1, ry + 21.0), SURFACE_2);
    p.hline(ry + 21.0, x0, x1, BORDER);
    let wave_x0 = x0 + 1.0;
    let wave_w = (x1 - 46.0 - wave_x0) as usize; // up to the border before the level strip
    let (scroll, spp) = vw.resolved(d.length, wave_w);
    let ticks = ruler_ticks(scroll, spp, wave_w as f64, f64::from(d.rate));

    // The lanes: two of the same size with a divider.
    let lane_top = ry + 22.0;
    // Above the scroll bar row, and above the spectrum when that shows.
    let lane_bottom = shared_bottom(
        lane_top,
        rect.max.y - 14.0 - crate::transport_bar::high(rect.width()),
        vw.share,
    );
    p.rect(r(x0, lane_top, x1, lane_bottom), SURFACE_0);
    p.rect(r(x1 - 46.0, lane_top, x1, lane_bottom), SURFACE_2);
    // The first lane is one pixel taller than the second, with the divider between them.
    let lanes = d.channels.max(1);
    let total = lane_bottom - lane_top;
    let lane2_h = ((total - (lanes as f32 - 1.0)) / lanes as f32).floor();
    let lane1_h = total - (lanes as f32 - 1.0) - lane2_h * (lanes as f32 - 1.0);
    let half = (lane2_h / 2.0).floor() - 2.0;
    let strip_x = x1 - 46.0;
    for ch in 0..lanes {
        let (top, lane_h) = if ch == 0 {
            (lane_top, lane1_h)
        } else {
            (
                lane_top + lane1_h + 1.0 + (ch as f32 - 1.0) * (lane2_h + 1.0),
                lane2_h,
            )
        };
        let mid_y = top + (lane_h / 2.0).floor() + 0.5 * if ch == 0 { 1.0 } else { 0.0 };
        // Level lines, then the centre line.
        for db in [0.0f32, -3.0, -6.0, -9.0, -12.0, -18.0] {
            let f = 10f32.powf(db / 20.0) * amp;
            if f > 1.0001 {
                continue;
            }
            for sign in [-1.0f32, 1.0] {
                let y = (mid_y + sign * f * half).round();
                p.hline(y, wave_x0, strip_x - 1.0, LINE);
            }
        }
        p.hline(mid_y.round(), wave_x0, strip_x - 1.0, LINE);
        // Time grid lines at every labelled mark of the ruler.
        for (x, _) in ticks.iter().filter(|t| t.1.is_some() && t.0 >= 0.0) {
            if *x < wave_w as f64 {
                p.vline((wave_x0 as f64 + x).floor() as f32, top, top + lane_h, LINE);
            }
        }
        // The waveform: grey on a side that edits do not reach.
        let on = lanes != 2 || vw.sides.get(ch).copied().unwrap_or(true);
        let wave = if on { WAVE } else { TEXT_FAINT };
        // Nothing is drawn past the end of the file.
        let filled = ((d.length as f64 - scroll) / spp).ceil().max(0.0) as usize;
        let filled = filled.min(wave_w);
        if let Some(samples) = about.samples {
            let from = scroll.floor() as i64 - 1;
            let to = (scroll + filled as f64 * spp).ceil() as i64 + 1;
            let line = crate::exact::points(
                from.max(0)..to.min(d.length as i64),
                |f| ((f as f64 - scroll) / spp) as f32 + wave_x0,
                |f| mid_y - (samples.at(f, ch) * amp).clamp(-1.0, 1.0) * half,
                spp,
            );
            let lane = r(wave_x0, top, wave_x0 + wave_w as f32, top + lane_h);
            let cut = p.p.with_clip_rect(p.p.clip_rect().intersect(lane));
            crate::exact::draw(&P { p: &cut }, line, spp, wave);
        }
        let peaks = if about.samples.is_some() { 0 } else { filled };
        let cols = columns(d, ch.min(d.channels.saturating_sub(1)), scroll, spp, peaks);
        for (i, (lo, hi)) in cols.iter().enumerate() {
            let xx = wave_x0 + i as f32;
            let y_hi = (mid_y - (hi * amp).min(1.0) * half).floor();
            let y_lo = (mid_y - (lo * amp).max(-1.0) * half).ceil().max(y_hi + 1.0);
            p.rect(r(xx, y_hi, xx + 1.0, y_lo), wave);
            if let Some(blocks) = about.averages {
                // The average level, a darker bar inside the peaks.
                let from = scroll + i as f64 * spp;
                let v = crate::quick_controls::average(blocks, from, from + spp, ch) * amp;
                let high = (v.min(1.0) * half).floor();
                if high >= 1.0 {
                    let bar = r(xx, mid_y - high, xx + 1.0, mid_y + high);
                    p.rect(bar, Color32::from_black_alpha(90));
                }
            }
        }
        // What the Voice Chain makes of it, over the original: where it changes nothing they match.
        if let Some(chained) = about.chained {
            for i in 0..filled {
                let Some((lo, hi)) = chained(scroll + i as f64 * spp, spp, ch) else {
                    continue;
                };
                let y_hi = mid_y - (hi * amp).min(1.0) * half;
                let y_lo = mid_y - (lo * amp).max(-1.0) * half;
                if y_lo - y_hi > 0.2 {
                    let xx = wave_x0 + i as f32;
                    let bar = r(xx, y_hi, xx + 1.0, y_lo.max(y_hi + 1.0));
                    p.rect(bar, ACCENT.gamma_multiply(0.85));
                }
            }
        }
        if let Some(live) = about.live {
            let lane = r(wave_x0, top, wave_x0 + wave_w as f32, top + lane_h);
            let grid: Vec<f32> = ticks
                .iter()
                .filter(|t| t.1.is_some() && t.0 >= 0.0)
                .map(|t| (wave_x0 as f64 + t.0).floor() as f32)
                .collect();
            let to = (mid_y, half, amp);
            growing(p, live, d, ch, (scroll, spp), lane, to, &grid);
        }
        if ch + 1 < lanes {
            p.hline(top + lane_h, x0, x1, BORDER_STRONG);
        }
        // The level strip: the channel badge and the labels.
        let badge = r(strip_x + 14.0, top + 4.0, strip_x + 30.0, top + 20.0);
        if lanes > 1 {
            let edge = if on { ACCENT } else { BORDER_STRONG };
            p.outline_round(badge, edge, 2.0);
            p.text_center(
                badge.center().x,
                badge.center().y,
                if ch == 0 { "L" } else { "R" },
                10.5,
                if on { ACCENT } else { TEXT_FAINT },
            );
        }
        let mut last = f32::MAX;
        for (db, label) in [
            (-3.0f32, "-3"),
            (-6.0, "-6"),
            (-9.0, "-9"),
            (-12.0, "-12"),
            (-18.0, "-18"),
        ] {
            let f = 10f32.powf(db / 20.0) * amp;
            if f > 1.0001 {
                continue;
            }
            // In a short lane the marks that would run into each other are left out.
            if last - half * f < 11.0 || half * f < 11.0 {
                continue;
            }
            last = half * f;
            for sign in [-1.0f32, 1.0] {
                let under_badge = sign < 0.0 && lanes > 1 && mid_y - half * f < top + 24.0;
                if under_badge && half < 100.0 {
                    continue;
                }
                p.mono_center(
                    strip_x + 23.0,
                    mid_y + sign * f * half,
                    label,
                    10.0,
                    TEXT_DIM,
                );
            }
        }
        p.mono_center(strip_x + 23.0, mid_y, "-\u{221e}", 10.0, TEXT_DIM);
    }
    // The level strip's own background and border.
    p.vline(strip_x - 1.0, lane_top, lane_bottom, BORDER);

    // The ruler's ticks over the time axis: a long one with a label at each step, short ones between.
    for (x, label) in ticks.iter().filter(|t| t.0 >= 0.0) {
        let tx = (wave_x0 as f64 + x).floor() as f32;
        let from = if label.is_some() { 5.0 } else { 15.0 };
        p.vline(tx, ry + from, ry + 21.0, BORDER_STRONG);
        if let Some(label) = label {
            p.text(tx + 3.0, ry + 7.0, label, 10.0, TEXT_DIM);
        }
    }
    p.text(strip_x + 8.0, ry + 11.0, "dB", 10.0, TEXT_FAINT);
    // Where the file ends, when that is in view.
    let end = (d.length as f64 - scroll) / spp;
    if about.live.is_none() && end >= 0.0 && end < wave_w as f64 {
        let x = (wave_x0 as f64 + end).floor() as f32;
        p.vline(x, lane_top, lane_bottom, Color32::from_white_alpha(41));
    }
    // The selection: a light wash over the ruler and the lanes.
    if let Some((a, b)) = vw.selection {
        let xa = (wave_x0 as f64 + (a - scroll) / spp)
            .clamp(wave_x0 as f64, (wave_x0 as f64) + wave_w as f64) as f32;
        let xb = (wave_x0 as f64 + (b - scroll) / spp)
            .clamp(wave_x0 as f64, (wave_x0 as f64) + wave_w as f64) as f32;
        if xb > xa {
            p.rect(r(xa, ry, xb, ry + 21.0), Color32::from_white_alpha(41));
            p.rect(
                r(xa, lane_top, xb, lane_bottom),
                Color32::from_white_alpha(35),
            );
        }
    }
    // The file's markers: a flag on the ruler and a line down the lanes; a range has both ends.
    for (at, length, name) in marks {
        let x_of = |f: u64| wave_x0 as f64 + (f as f64 - scroll) / spp;
        let ends = [Some(*at), (*length > 0).then(|| *at + *length)];
        for (i, f) in ends.into_iter().flatten().enumerate() {
            let x = x_of(f);
            if x < wave_x0 as f64 || x >= (wave_x0 + wave_w as f32) as f64 {
                continue;
            }
            let x = x.floor() as f32;
            p.vline(x, ry + 2.0, lane_bottom, AMBER);
            if i == 0 {
                p.p.add(egui::Shape::convex_polygon(
                    vec![
                        pos2(x, ry + 1.0),
                        pos2(x + 8.0, ry + 4.5),
                        pos2(x, ry + 8.0),
                    ],
                    AMBER,
                    Stroke::NONE,
                ));
                p.text(x + 10.0, lane_top + 2.0, name, 10.0, AMBER);
            }
        }
    }
    // The playhead.
    let px = wave_x0 as f64 - 1.0 + (vw.playhead - scroll) / spp;
    if px >= wave_x0 as f64 - 1.0 && px < (wave_x0 + wave_w as f32) as f64 {
        p.vline(px.floor() as f32, ry + 14.0, lane_bottom, PLAYHEAD);
        let tx = px.floor() as f32 + 0.5;
        p.p.add(egui::Shape::convex_polygon(
            vec![
                pos2(tx - 4.5, ry + 9.0),
                pos2(tx + 4.5, ry + 9.0),
                pos2(tx, ry + 17.0),
            ],
            PLAYHEAD,
            Stroke::NONE,
        ));
    }

    // The scroll bar, over the transport.
    let sy = rect.max.y - 14.0 - crate::transport_bar::high(rect.width());
    p.rect(r(x0, sy, x1, sy + 14.0), SURFACE_1);
    let thumb = thumb(d.length, (scroll, spp), wave_w).translate(egui::vec2(wave_x0, sy));
    p.p.rect_filled(thumb, 4.0, BORDER_STRONG);
    p.hline(sy + 14.0, x0, x1, BORDER);

    // The level box floating over the first lane: dragged, it turns the selection up or down.
    let Some(db) = vw.level else { return };
    let pill = crate::quick_controls::level_box(rect);
    p.p.rect_filled(pill, 3.0, PILL);
    let edge = if db == 0.0 { BORDER_STRONG } else { ACCENT };
    p.p.rect_stroke(pill, 3.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let dial = pos2(pill.min.x + 14.0, pill.center().y);
    p.p.circle_stroke(dial, 6.0, Stroke::new(1.5, TEXT));
    let turn = db / 30.0 * 2.4;
    let hand = egui::vec2(turn.sin(), -turn.cos()) * 4.0;
    p.p.line_segment([dial, dial + hand], Stroke::new(1.3, TEXT));
    let shown = if db > 0.0 {
        format!("+{db:.1} dB")
    } else {
        format!("{db:.1} dB")
    };
    p.mono(
        pill.min.x + 30.0,
        pill.center().y,
        &shown,
        FONT_SIZE_SMALL,
        VALUE,
    );
}
