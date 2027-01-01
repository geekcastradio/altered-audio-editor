// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The spectrum under the waveform in the Waveform editor: time across, frequency up, loudness as
//! colour, with an optional pitch line. Areas are selected here by box, lasso or brush, turned
//! down, removed, filled in or run through the Voice Chain, or a painted spot is repaired at once.
//! It is the web view's `SpectrumView.svelte`; the axis, the shapes and the box are the app's own
//! `spectrum_view` and `spectrum_box`, and the sound work is in `spectral_work`.

use crate::shell::{r, Scene, View, P};
use crate::spectral_work::{self as work, Done, Job};
use crate::spectrum_box::{self as boxes, BoxHit, BoxShape, PixelBox};
use crate::spectrum_view::{self as axis, FreqView, SpectralShape, FULL_VIEW};
use crate::theme::*;
use egui::{pos2, Color32, Pos2, Rect};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

/// The Spectrum Controls panel, and what its presses and the right-click list are sent under.
pub const ID: &str = "spectrum-controls";
/// A number typed for the selected box, or for the panel's range.
pub const PROMPT: &str = "prompt:spectrum";
/// The frame lengths offered; 0 follows the zoom.
const FFT_SIZES: [usize; 6] = [512, 1024, 2048, 4096, 8192, 16_384];
const NEEDS_AREA: &str = "Show the spectrum and drag a rectangle on it first.";
/// The spectral tools in the strip: box, lasso, brush and spot repair.
pub const BOX: usize = 6;
pub const LASSO: usize = 7;
pub const BRUSH: usize = 8;
pub const SPOT: usize = 9;

/// The palettes: name, the scheme it is saved as, and its own quiet and loud colours.
const PALETTES: [(&str, &str, &str, &str); 9] = [
    ("Classic", "classic", "", ""),
    ("Fire", "fire", "", ""),
    ("AAE", "aae", "", ""),
    ("Roseus (default)", "", "", ""),
    ("Ember", "", "#6b1020", "#ffd23f"),
    ("Ocean", "", "#0a3a6b", "#7fffd4"),
    ("Violet", "", "#3a1a6b", "#ff7ad9"),
    ("Forest", "", "#0f4a2a", "#e8ff7a"),
    ("Gray", "", "#303036", "#ffffff"),
];

/// How the first four are shown in Spectrum Controls: a few colours that run into each other.
const SWATCHES: [&[u32]; 4] = [
    &[0x08080d, 0x4a1470, 0xc0204a, 0xf07a20, 0xffd23f],
    &[0x060304, 0x600808, 0xd63408, 0xffaa14, 0xfffad6],
    &[0x08080d, 0x2a1a5e, 0x26808c, 0xdeb246, 0xfffae4],
    &[0x010101, 0x0a2a52, 0x7a1ea0, 0xe8507a, 0xff8a3c, 0xf5e9c8],
];

/// The colour `share` of the way along `stops`.
fn blend(stops: &[u32], share: f32) -> Color32 {
    let at = share.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let n = (at as usize).min(stops.len() - 2);
    let mix = |shift: u32| {
        let part = |c: u32| ((c >> shift) & 0xff) as f32;
        let (a, b) = (part(stops[n]), part(stops[n + 1]));
        (a + (b - a) * (at - n as f32)).round() as u8
    };
    Color32::from_rgb(mix(16), mix(8), mix(0))
}

/// The colours of a spectrum: 256 steps from quiet to loud. A pair of colours wins over a scheme.
fn palette(scheme: &str, low: &str, high: &str) -> Vec<Color32> {
    use crate::colors::{spectrum_lut, SPECTRUM_HIGH, SPECTRUM_LOW};
    let or = |own: &str, d: &str| if own.is_empty() { d } else { own }.to_string();
    let lut = if !low.is_empty() || !high.is_empty() {
        spectrum_lut(&or(low, SPECTRUM_LOW), &or(high, SPECTRUM_HIGH))
    } else {
        match scheme {
            "aae" => axis::spectrum_lut(),
            "fire" => axis::fire_lut(),
            "classic" => spectrum_lut(SPECTRUM_LOW, SPECTRUM_HIGH),
            _ => crate::roseus_lut::ROSEUS_LUT.to_vec(),
        }
    };
    let (steps, _) = lut.as_chunks::<3>();
    steps
        .iter()
        .map(|c| Color32::from_rgb(c[0], c[1], c[2]))
        .collect()
}

/// What a picture is of. A picture is still good while the file, the zoom and the axis are.
#[derive(Clone, Debug)]
struct Of {
    doc: Arc<Value>,
    audio: crate::audio::Audio,
    spp: f64,
    rows: usize,
    fft: usize,
    view: FreqView,
    side: Option<usize>,
}

impl Of {
    fn same(&self, o: &Of) -> bool {
        Arc::ptr_eq(&self.doc, &o.doc)
            && self.audio.same(&o.audio)
            && self.spp == o.spp
            && self.rows == o.rows
            && self.fft == o.fft
            && self.view == o.view
            && self.side == o.side
    }
}

/// A stretch of the spectrum, whole or still coming.
struct Picture {
    of: Of,
    start: u64,
    end: u64,
    columns: usize,
    data: Vec<u8>,
    coming: Option<Receiver<work::Part>>,
    stop: Arc<AtomicBool>,
    tex: Option<egui::TextureHandle>,
    /// Changed since it was last coloured.
    fresh: bool,
}

impl Drop for Picture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Picture {
    /// Takes the parts that are done. `wait` waits for all of them.
    fn take(&mut self, wait: bool) {
        let Some(rx) = self.coming.as_ref() else {
            return;
        };
        let rows = self.of.rows;
        loop {
            let got = if wait {
                rx.recv().ok()
            } else {
                match rx.try_recv() {
                    Ok(p) => Some(p),
                    Err(std::sync::mpsc::TryRecvError::Empty) => return,
                    Err(_) => None,
                }
            };
            let Some((c0, cols, part)) = got else {
                self.coming = None;
                return;
            };
            for row in 0..rows {
                let to = row * self.columns + c0;
                self.data[to..to + cols].copy_from_slice(&part[row * cols..(row + 1) * cols]);
            }
            self.fresh = true;
        }
    }

    fn covers(&self, from: f64, to: f64, length: u64) -> bool {
        (self.start as f64 <= from || self.start == 0)
            && (self.end as f64 >= to || self.end >= length)
    }
}

/// One view of the spectrum: the picture shown, and the next one while it is made.
#[derive(Default)]
struct Pane {
    shown: Option<Picture>,
    next: Option<Picture>,
}

#[derive(Default)]
struct Pitch {
    of: Option<(Arc<Value>, f64, f64)>,
    coming: Option<Receiver<Vec<f32>>>,
    asked: (u64, u64),
    line: Vec<f32>,
    span: (u64, u64),
}

/// What the pointer holds.
#[derive(Clone, Debug)]
enum Hold {
    /// The line between the waveform and the spectrum.
    Split,
    /// A new shape from a point (frame and axis position), over the view `pane`.
    Draw(Pos2, f64, f64, bool),
    /// A band pulled down the frequency scale.
    Band(Pos2, f64),
    /// The one box, by a side, a corner or its inside.
    Box(BoxShape, BoxHit, Pos2),
}

pub struct Spectrum {
    pub show: bool,
    pub pitch: bool,
    pub view: FreqView,
    /// Note names on the scale instead of hertz.
    pub notes: bool,
    /// The analysis frame length; 0 follows the zoom.
    pub fft: usize,
    /// Left over right, for a stereo file.
    pub stacked: bool,
    /// The waveform's share of the height.
    pub share: f32,
    pub brush: f32,
    /// How far Repair goes, in percent.
    pub strength: f32,
    /// The bar's button turns the area down by 24 dB, not 12.
    pub deep: bool,
    pub shapes: Vec<SpectralShape>,
    /// The side the shapes were drawn on, with the two views stacked.
    pub owner: Option<usize>,
    /// Which sides of the file are worked on.
    pub sides: [bool; 2],
    /// Set while an edit is made that says itself where each side comes from.
    pub(crate) taking: Option<crate::wave_sides::Take>,
    /// The side the copied audio was copied from, when it was one.
    pub(crate) board_side: Option<usize>,
    pub scheme: [String; 3],
    lut: Vec<Color32>,
    drawing: Option<SpectralShape>,
    hold: Option<(Hold, usize)>,
    pub hover: Option<Pos2>,
    panes: RefCell<[Pane; 2]>,
    line: RefCell<Pitch>,
    /// The edit or play being made, and what it was made from.
    job: Option<(Making, Receiver<Result<Done, String>>)>,
    /// The frame Play Selected Area started at, and the file it plays.
    heard: Option<(u64, std::path::PathBuf)>,
    /// The file the shapes were drawn on.
    file: Option<crate::audio::Audio>,
}

impl Spectrum {
    /// The file is closed: its pictures go.
    pub(crate) fn let_go(&mut self) {
        self.panes = Default::default();
        self.line = Default::default();
        self.file = None;
    }
}

struct Making {
    label: &'static str,
    doc: Arc<Value>,
    empties_chain: bool,
}

impl Default for Spectrum {
    fn default() -> Self {
        Self {
            show: false,
            pitch: false,
            view: FULL_VIEW,
            notes: false,
            fft: 0,
            stacked: false,
            share: 0.4,
            brush: 16.0,
            strength: 100.0,
            deep: false,
            shapes: Vec::new(),
            owner: None,
            sides: [true; 2],
            taking: None,
            board_side: None,
            scheme: Default::default(),
            lut: palette("", "", ""),
            drawing: None,
            hold: None,
            hover: None,
            panes: Default::default(),
            line: Default::default(),
            job: None,
            heard: None,
            file: None,
        }
    }
}

fn hertz(hz: f64) -> String {
    let short = |v: f64, digits: usize| {
        let s = format!("{v:.digits$}");
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    if hz >= 1000.0 {
        format!("{}k", short(hz / 1000.0, 2))
    } else {
        short(hz, usize::from(hz < 100.0))
    }
}

fn note_name(p: i32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NAMES[p.rem_euclid(12) as usize],
        p.div_euclid(12) - 1
    )
}

/// The time across a view: its left edge and frames a pixel.
#[derive(Clone, Copy)]
struct Across {
    x0: f32,
    scroll: f64,
    spp: f64,
}

impl Across {
    fn x(&self, frame: f64) -> f32 {
        (f64::from(self.x0) + (frame - self.scroll) / self.spp) as f32
    }

    fn frame(&self, x: f32) -> f64 {
        self.scroll + f64::from(x - self.x0) * self.spp
    }
}

/// The frequency up a view. Shapes keep the edits' own axis, so they stay on the same sounds
/// whatever range and scale is shown.
#[derive(Clone, Copy)]
struct Up {
    top: f32,
    high: f32,
    view: FreqView,
    nyquist: f64,
}

impl Up {
    fn y(&self, hz: f64) -> f32 {
        self.top + (1.0 - axis::view_frac(hz, &self.view, self.nyquist)) as f32 * self.high
    }

    fn y_frac(&self, f: f64) -> f32 {
        self.y(axis::freq_at(f, self.nyquist))
    }

    fn hz(&self, y: f32) -> f64 {
        let up = 1.0 - f64::from((y - self.top) / self.high.max(1.0));
        axis::view_freq(up, &self.view, self.nyquist)
    }

    fn frac(&self, y: f32) -> f64 {
        axis::frac_of(self.hz(y), self.nyquist)
    }
}

impl View {
    /// The waveform's share of the height, while the spectrum or the pitch line shows.
    pub(crate) fn spectrum_share(&self) -> Option<f32> {
        (self.spectrum.show || self.spectrum.pitch).then_some(self.spectrum.share)
    }

    /// Each view's box: the time area, without the scale at its right.
    fn spectrum_boxes(&self, w: f32, h: f32) -> Vec<Rect> {
        if self.scene != Scene::Waveform || self.spectrum_share().is_none() {
            return Vec::new();
        }
        let (x0, width, _, bottom) = self.wave_box(w, h);
        let e = crate::shell::layout(w, h).editor;
        let end = e.max.y - 14.0 - crate::transport_bar::high(e.width());
        let (top, x1) = (bottom + 8.0, x0 + width as f32);
        if self.spectrum.stacked && self.wave.channels >= 2 {
            let half = ((end - top - 3.0) / 2.0).floor();
            return vec![r(x0, top, x1, top + half), r(x0, top + half + 3.0, x1, end)];
        }
        vec![r(x0, top, x1, end)]
    }

    fn across(&self, b: Rect) -> Across {
        let (scroll, spp) = self
            .wave_view()
            .resolved(self.wave.length, b.width() as usize);
        Across {
            x0: b.min.x,
            scroll,
            spp,
        }
    }

    fn up(&self, b: Rect) -> Up {
        Up {
            top: b.min.y,
            high: b.height(),
            view: self.spectrum.view,
            nyquist: self.nyquist(),
        }
    }

    fn nyquist(&self) -> f64 {
        f64::from(self.wave.rate.max(2)) / 2.0
    }

    /// The side view `pane` shows: one of them stacked, else both together.
    fn pane_side(&self, pane: usize) -> Option<usize> {
        (self.spectrum.stacked && self.wave.channels >= 2).then_some(pane)
    }

    /// The one box, when the selection is just that: the one that can be moved and typed in.
    fn one_box(&self) -> Option<BoxShape> {
        match self.spectrum.shapes.as_slice() {
            [SpectralShape::Box {
                start,
                end,
                bottom,
                top,
            }] => Some(BoxShape {
                start: *start,
                end: *end,
                bottom: *bottom,
                top: *top,
            }),
            _ => None,
        }
    }

    /// Whether view `pane` shows the selection: one view shows any, stacked ones their own.
    fn pane_shows(&self, pane: usize) -> bool {
        let side = self.pane_side(pane);
        side.is_none() || self.spectrum.owner.is_none() || self.spectrum.owner == side
    }

    fn put(&mut self, shapes: Vec<SpectralShape>, pane: usize) {
        self.spectrum.owner = self.pane_side(pane);
        self.spectrum.shapes = shapes;
    }

    fn put_box(&mut self, b: BoxShape, pane: usize) {
        let b = SpectralShape::Box {
            start: b.start,
            end: b.end,
            bottom: b.bottom,
            top: b.top,
        };
        self.put(vec![b], pane);
    }

    /// The buttons over the selected area: each with its words and what it does.
    fn spectrum_bar(&self, b: Rect, pane: usize) -> Vec<(Rect, String, String)> {
        let s = &self.spectrum;
        let mine = self.pane_shows(pane);
        if s.shapes.is_empty() || !mine || self.tool == SPOT || (s.owner.is_none() && pane > 0) {
            return Vec::new();
        }
        let (across, up) = (self.across(b), self.up(b));
        let (mut left, mut top) = (f32::MAX, f32::MAX);
        for shape in &s.shapes {
            let Some(e) = axis::shapes_bounds(std::slice::from_ref(shape)) else {
                continue;
            };
            left = left.min(across.x(e.t0));
            top = top.min(up.y_frac(e.f1));
        }
        let parts = [
            ("Play", "do:Play Selected Area", 30.0),
            ("|", "none", 7.0),
            (["-12 dB", "-24 dB"][usize::from(s.deep)], "cut", 52.0),
            ("", "cuts", 18.0),
            ("Repair", "do:Auto Heal Selection", 58.0),
            ("Remove", "do:Remove Selected Area", 62.0),
            ("|", "none", 7.0),
            ("Details", "more", 26.0),
            ("Clear", "clear", 24.0),
        ];
        let wide = parts.iter().map(|p| p.2).sum::<f32>() + 6.0;
        let high = 28.0;
        let x = left.min(b.max.x - wide - 4.0).max(b.min.x + 4.0);
        let y = (top - high - 5.0).clamp(b.min.y + 4.0, (b.max.y - high).max(b.min.y + 4.0));
        let mut out = vec![(
            r(x, y, x + wide, y + high),
            String::new(),
            "bar".to_string(),
        )];
        let mut at = x + 3.0;
        for (name, act, wide) in parts {
            let of = r(at, y + 3.0, at + wide, y + high - 3.0);
            out.push((of, name.into(), act.into()));
            at += wide;
        }
        out
    }

    /// The box's own times and frequencies, beside its sides, where there is room for them.
    fn box_marks(&self, b: Rect, pane: usize) -> Vec<(Pos2, egui::Align2, String)> {
        let shown = self.tool != SPOT && self.pane_shows(pane);
        let Some(one) = self.one_box().filter(|_| shown) else {
            return Vec::new();
        };
        let (across, up) = (self.across(b), self.up(b));
        let v = boxes::box_values(&one, f64::from(self.wave.rate), self.nyquist());
        let (left, right) = (across.x(one.start), across.x(one.end));
        let (top, bottom) = (up.y_frac(one.top), up.y_frac(one.bottom));
        let mut out = Vec::new();
        let mut put = |x: f32, y: f32, to: egui::Align2, text: String| {
            let wide = crate::form::measure(&text, 11.0, false);
            let from = if to.x() == egui::Align::Max {
                x - wide
            } else {
                x
            };
            if from >= b.min.x + 2.0 && from + wide <= b.max.x - 2.0 && y > b.min.y && y < b.max.y {
                out.push((pos2(x, y), to, text));
            }
        };
        let under = bottom + 9.0;
        if under < b.max.y - 6.0 {
            put(
                left,
                under,
                egui::Align2::LEFT_CENTER,
                format!("{:.3} s", v.start),
            );
            // Both only where they do not run into each other.
            if right - left > 110.0 {
                put(
                    right,
                    under,
                    egui::Align2::RIGHT_CENTER,
                    format!("{:.3} s", v.end),
                );
            }
        }
        put(
            right + 5.0,
            top + 6.0,
            egui::Align2::LEFT_CENTER,
            format!("{} Hz", hz_text(v.high)),
        );
        if bottom - top > 24.0 {
            put(
                right + 5.0,
                bottom - 6.0,
                egui::Align2::LEFT_CENTER,
                format!("{} Hz", hz_text(v.low)),
            );
        }
        out
    }

    /// Turns the selected area down by 12 or 24 dB. The bar's button keeps that amount.
    pub(crate) fn cut_area(&mut self, deep: bool, w: f32, h: f32) {
        self.spectrum.deep = deep;
        let by = if deep { 24 } else { 12 };
        self.choose(
            &format!("Effects > Spectrum > Reduce Selected Area {by} dB"),
            w,
            h,
        );
    }

    /// What a button of the bar over the selected area is for.
    pub(crate) fn spectrum_hint(&self, w: f32, h: f32, at: Pos2) -> Option<&'static str> {
        let views = self.spectrum_boxes(w, h);
        let (pane, b) = views.iter().enumerate().find(|(_, b)| b.contains(at))?;
        let bar = self.spectrum_bar(*b, pane);
        let (.., act) = bar.iter().rev().find(|(of, ..)| of.contains(at))?;
        Some(match act.as_str() {
            "do:Play Selected Area" => "Play the selected area only",
            "cut" => "Turn the selected area down",
            "cuts" => "Pick how far to turn it down",
            "do:Auto Heal Selection" => "Fill the selected area in from the sound around it",
            "do:Remove Selected Area" => "Remove the selected area",
            "more" => "Show its times, frequencies and repair strength in Spectrum Controls",
            "clear" => "Clear the selection",
            _ => return None,
        })
    }

    /// The Waveform editor's file line: Follow, Spectrum, Save and Close.
    fn file_line_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let e = crate::shell::layout(w, h).editor;
        if at.y < e.min.y + 27.0 || at.y >= e.min.y + 47.0 {
            return false;
        }
        let back = e.max.x - at.x;
        let smooth = self.choices.follow && self.choices.smooth;
        if back >= 187.0 && back <= if smooth { 277.0 } else { 238.0 } {
            self.next_follow();
            return true;
        }
        let path = match back {
            112.0..=178.0 => "View > Show Spectrum",
            62.0..=102.0 => "File > Save Audio",
            12.0..=56.0 => "File > Close Audio File",
            _ => return false,
        };
        self.choose(path, w, h);
        true
    }

    /// A press in the Waveform editor. True when it was for the spectrum or the file line.
    pub(crate) fn spectrum_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.file_line_pressed(w, h, at) {
            return true;
        }
        let views = self.spectrum_boxes(w, h);
        let Some(first) = views.first() else {
            return false;
        };
        let right = first.max.x + 46.0;
        if at.x < first.min.x || at.x >= right {
            return false;
        }
        if at.y >= first.min.y - 8.0 && at.y < first.min.y {
            self.spectrum.hold = Some((Hold::Split, 0));
            return true;
        }
        let Some((pane, b)) = views
            .iter()
            .copied()
            .enumerate()
            .find(|(_, b)| at.y >= b.min.y && at.y < b.max.y)
        else {
            return false;
        };
        if self.wave_doc.is_none() {
            return true;
        }
        // The buttons stand over the picture.
        let bar = self.spectrum_bar(b, pane);
        if let Some((of, _, act)) = bar.iter().rev().find(|(of, ..)| of.contains(at)) {
            match act.split_once(':') {
                Some(("do", path)) => {
                    let path = format!("Effects > Spectrum > {path}");
                    self.choose(&path, w, h);
                }
                _ if act == "cut" => self.cut_area(self.spectrum.deep, w, h),
                #[cfg(all(feature = "media", not(test)))]
                _ if act == "cuts" => {
                    let deep = self.spectrum.deep;
                    let row = |name: &str, is: bool, act: &str| {
                        let mut i = crate::context::Item::new(name, act);
                        i.checked = is;
                        i
                    };
                    let rows = vec![
                        row("-12 dB", !deep, "cut:12"),
                        row("-24 dB", deep, "cut:24"),
                    ];
                    let under = pos2(of.min.x - 52.0, of.max.y + 4.0);
                    self.context = Some(crate::context::OpenContext::new("cut", under, rows));
                }
                _ if act == "more" => self.show_panel(ID),
                _ if act == "clear" => self.spectrum.shapes.clear(),
                _ => {}
            }
            return true;
        }
        let (across, up) = (self.across(b), self.up(b));
        let frame = across
            .frame(at.x)
            .round()
            .clamp(0.0, self.wave.length as f64);
        let frac = up.frac(at.y).clamp(0.0, 1.0);
        if at.x >= b.max.x {
            // Down the frequency scale: a band over the time selection, or the whole file.
            if (BOX..=BRUSH).contains(&self.tool) {
                self.spectrum.hold = Some((Hold::Band(at, frac), pane));
            }
            return true;
        }
        if let Some((one, hit)) = self.box_under(b, pane, at).filter(|_| !self.shift) {
            self.spectrum.hold = Some((Hold::Box(one, hit, at), pane));
            return true;
        }
        let half = f64::from(self.spectrum.brush) / 2.0;
        self.spectrum.drawing = match self.tool {
            BRUSH | SPOT => Some(SpectralShape::Brush {
                points: vec![(frame, frac)],
                rx: half * across.spp,
                ry: half / f64::from(b.height().max(1.0)),
            }),
            LASSO => Some(SpectralShape::Lasso {
                points: vec![(frame, frac)],
            }),
            _ => None,
        };
        let painted = matches!(self.tool, BRUSH | SPOT);
        self.spectrum.hold = Some((Hold::Draw(at, frame, frac, painted), pane));
        true
    }

    /// The adjustable box and what of it is under the pointer.
    fn box_under(&self, b: Rect, pane: usize, at: Pos2) -> Option<(BoxShape, BoxHit)> {
        if self.tool != BOX || !self.pane_shows(pane) {
            return None;
        }
        let one = self.one_box()?;
        let (across, up) = (self.across(b), self.up(b));
        let on = PixelBox {
            left: across.x(one.start).into(),
            right: across.x(one.end).into(),
            top: up.y_frac(one.top).into(),
            bottom: up.y_frac(one.bottom).into(),
        };
        boxes::hit_box(&on, at.x.into(), at.y.into(), boxes::GRAB).map(|hit| (one, hit))
    }

    pub(crate) fn spectrum_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some((hold, pane)) = self.spectrum.hold.clone() else {
            return false;
        };
        self.spectrum.hover = Some(at);
        if let Hold::Split = hold {
            let l = crate::shell::layout(w, h).editor;
            let (_, _, top, _) = crate::waveform::lane_box(l);
            let share = (at.y - top)
                / (l.max.y - 14.0 - crate::transport_bar::high(l.width()) - top).max(1.0);
            self.spectrum.share = share.clamp(0.12, 0.88);
            return true;
        }
        let Some(b) = self.spectrum_boxes(w, h).get(pane).copied() else {
            return true;
        };
        let total = self.wave.length as f64;
        let (across, up) = (self.across(b), self.up(b));
        let frame = across.frame(at.x).round().clamp(0.0, total);
        let frac = up.frac(at.y).clamp(0.0, 1.0);
        match hold {
            Hold::Box(base, hit, from) => {
                let by = across.frame(at.x) - across.frame(from.x);
                let up_by = up.frac(at.y) - up.frac(from.y);
                let next = if hit == BoxHit::Move {
                    // Moving keeps the size as it looks, whatever scale is shown.
                    let (v, ny) = (up.view, up.nyquist);
                    boxes::move_box(
                        &base,
                        by,
                        up_by,
                        f64::from((from.y - at.y) / up.high.max(1.0)),
                        total,
                        &|f| axis::view_frac(axis::freq_at(f, ny), &v, ny),
                        &|f| axis::frac_of(axis::view_freq(f, &v, ny), ny),
                    )
                } else {
                    boxes::adjust_box(&base, hit, by, up_by, total)
                };
                self.put_box(next, pane);
            }
            Hold::Band(from, f0) => {
                if (at.y - from.y).abs() >= 3.0 {
                    let one = boxes::band_box(f0, frac, self.selection, total);
                    self.spectrum.drawing = Some(SpectralShape::Box {
                        start: one.start,
                        end: one.end,
                        bottom: one.bottom,
                        top: one.top,
                    });
                }
            }
            Hold::Draw(from, s0, f0, moved) => {
                let moved = moved || (at.x - from.x).abs() >= 3.0 || (at.y - from.y).abs() >= 3.0;
                self.spectrum.hold = Some((Hold::Draw(from, s0, f0, moved), pane));
                if !moved {
                    return true;
                }
                match (self.tool, self.spectrum.drawing.as_mut()) {
                    (BOX, _) => {
                        self.spectrum.drawing = Some(SpectralShape::Box {
                            start: s0.min(frame),
                            end: s0.max(frame),
                            bottom: f0.min(frac),
                            top: f0.max(frac),
                        });
                    }
                    (
                        _,
                        Some(SpectralShape::Lasso { points } | SpectralShape::Brush { points, .. }),
                    ) => points.push((frame, frac)),
                    _ => self.selection = Some((s0.min(frame), s0.max(frame))),
                }
            }
            Hold::Split => {}
        }
        true
    }

    pub(crate) fn spectrum_released(&mut self) {
        let Some((hold, pane)) = self.spectrum.hold.take() else {
            return;
        };
        let shape = self.spectrum.drawing.take();
        if let Hold::Draw(_, frame, _, false) = hold {
            // A click: selections go and the playhead comes.
            if !self.shift {
                self.spectrum.shapes.clear();
            }
            if !(BOX..=SPOT).contains(&self.tool) {
                self.selection = None;
            }
            self.playhead = (frame / f64::from(self.wave.rate.max(1))) as f32;
            if self.playing {
                self.sync_sound();
            }
            return;
        }
        let Some(shape) = shape else { return };
        if matches!(&shape, SpectralShape::Lasso { points } if points.len() < 3) {
            return;
        }
        if self.tool == SPOT {
            // Repaired at once, and the stroke is not kept.
            self.put(vec![shape], pane);
            self.spectral_edit("Spot Repair");
            self.spectrum.shapes.clear();
            return;
        }
        let same = self.pane_shows(pane);
        let mut all = if self.shift && same {
            std::mem::take(&mut self.spectrum.shapes)
        } else {
            Vec::new()
        };
        all.push(shape);
        self.put(all, pane);
    }

    /// The wheel over the frequency scale zooms the frequencies around the pointer; over the
    /// picture it zooms time, as over the waveform. True when it was here.
    pub(crate) fn spectrum_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) -> bool {
        let Some(b) = self
            .spectrum_boxes(w, h)
            .into_iter()
            .find(|b| at.y >= b.min.y && at.y < b.max.y)
        else {
            return false;
        };
        if at.x < b.min.x || at.x >= b.max.x + 46.0 {
            return false;
        }
        let step = 1.0 + f64::from(self.zoom_step.clamp(1.0, 100.0)) / 100.0;
        if at.x >= b.max.x {
            let hz = self.up(b).hz(at.y);
            let by = if lines > 0.0 { 0.8 } else { 1.25 };
            self.spectrum.view = axis::zoom_freq(&self.spectrum.view, hz, by, self.nyquist());
        } else {
            let by = if lines > 0.0 { 1.0 / step } else { step };
            let width = b.width() as usize;
            let x = f64::from(at.x - b.min.x);
            self.zoom = self.wave_view().zoomed(&self.wave, width, by, x).zoom;
        }
        true
    }

    /// Whether the scale shows less than every frequency.
    fn freq_zoomed(&self) -> bool {
        let v = &self.spectrum.view;
        v.hi.is_some() || v.lo > floor_of(v.log) + 1.0
    }

    /// Right-click: what can be done with the area, and how the spectrum is shown.
    pub(crate) fn spectrum_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(b) = self
            .spectrum_boxes(w, h)
            .into_iter()
            .find(|b| at.y >= b.min.y && at.y < b.max.y)
        else {
            return false;
        };
        if at.x < b.min.x || at.x >= b.max.x + 46.0 {
            return false;
        }
        let hz = self.up(b).hz(at.y);
        let s = &self.spectrum;
        let tick = |on: bool, name: &str| format!("{}{name}", if on { "\u{2713} " } else { "" });
        let mut rows: Vec<(String, String)> = Vec::new();
        if !s.shapes.is_empty() {
            for name in [
                "Play Selected Area",
                "Preview Voice Chain on Selected Area",
                "Apply Voice Chain to Selected Area",
            ] {
                rows.push((name.into(), format!("do:{name}")));
            }
        }
        rows.push((
            tick(s.stacked, "Stack Left and Right Views"),
            "stacked:".into(),
        ));
        rows.push(("Zoom In (Frequency)".into(), format!("zoom:0.5,{hz}")));
        if self.freq_zoomed() {
            rows.push(("Zoom Out (Frequency)".into(), format!("zoom:2,{hz}")));
            rows.push(("Zoom Reset (Frequency)".into(), "all:".into()));
        }
        rows.push((tick(!s.notes, "Hertz"), "notes:no".into()));
        rows.push((tick(s.notes, "Notes"), "notes:yes".into()));
        for (name, k) in [
            ("Full Logarithmic", 1.0),
            ("Mostly Logarithmic", 0.75),
            ("Half Logarithmic", 0.5),
            ("Mostly Linear", 0.25),
            ("Full Linear", 0.0),
        ] {
            let on = (s.view.log - k).abs() < 0.01;
            rows.push((tick(on, name), format!("log:{k}")));
        }
        for n in std::iter::once(0).chain(FFT_SIZES) {
            rows.push((tick(s.fft == n, &fft_name(n)), format!("fft:{n}")));
        }
        rows.push(("Spectrogram Colors...".into(), "colours:".into()));
        let from = Rect::from_min_size(at, egui::vec2(250.0, 2.0));
        self.small.list = Some((ID, from, rows));
        true
    }

    /// What was picked in the right-click list or pressed in Spectrum Controls.
    pub fn spectral_act(&mut self, act: &str, w: f32, h: f32) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let ny = self.nyquist();
        let s = &mut self.spectrum;
        match what {
            "do" => {
                let path = format!("Effects > Spectrum > {rest}");
                self.choose(&path, w, h);
            }
            "stacked" => s.stacked = !s.stacked,
            "zoom" => {
                let mut n = rest.split(',').filter_map(|v| v.parse::<f64>().ok());
                if let (Some(by), Some(hz)) = (n.next(), n.next()) {
                    s.view = axis::zoom_freq(&s.view, hz, by, ny);
                }
            }
            "all" => {
                s.view.lo = floor_of(s.view.log);
                s.view.hi = None;
            }
            "notes" => s.notes = rest == "yes",
            "log" => {
                if let Ok(k) = rest.parse::<f64>() {
                    // A new scale keeps the range in view, fitted to that scale's floor.
                    if s.view.hi.is_none() && s.view.lo <= axis::MIN_HZ {
                        s.view.lo = floor_of(k);
                    }
                    s.view.log = k;
                }
            }
            "fft" => s.fft = rest.parse().unwrap_or(0),
            #[cfg(all(feature = "media", not(test)))]
            "colours" => self.open_spectrum_colours(0),
            "palette" => {
                if let Some(p) = rest.parse::<usize>().ok().and_then(|i| PALETTES.get(i)) {
                    self.pick_palette([p.1, p.2, p.3].map(String::from));
                }
            }
            "quiet" => self.open_spectrum_colours(0),
            "loud" => self.open_spectrum_colours(1),
            "lowest" | "highest" => self.ask_box(what),
            _ => {}
        }
    }

    /// Colours of one's own. With none it is the scheme the program starts with.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn spectrum_pair(&mut self, [low, high]: [String; 2]) {
        self.pick_palette([String::new(), low, high]);
    }

    fn pick_palette(&mut self, scheme: [String; 3]) {
        let s = &mut self.spectrum;
        s.lut = palette(&scheme[0], &scheme[1], &scheme[2]);
        s.scheme = scheme;
        for p in self.spectrum.panes.get_mut() {
            for pic in [&mut p.shown, &mut p.next].into_iter().flatten() {
                pic.fresh = true;
            }
        }
        let [scheme, low, high] = self.spectrum.scheme.clone();
        self.save_app_setting("colors", |c| {
            c["spectrumScheme"] = json!(scheme);
            c["spectrumLow"] = json!(low);
            c["spectrumHigh"] = json!(high);
        });
    }

    /// Changes one group of the program's own settings, leaving the rest as it was.
    fn save_app_setting(&mut self, group: &str, change: impl FnOnce(&mut Value)) {
        self.save_preference("app.settings", |app| {
            if !app[group].is_object() {
                app[group] = json!({});
            }
            change(&mut app[group]);
        });
    }

    pub(crate) fn save_preference(&mut self, key: &str, change: impl FnOnce(&mut Value)) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        let mut all = crate::session::preferences::load_preferences(&dir);
        let v = all.entry(key.to_string()).or_insert(Value::Null);
        if !v.is_object() {
            *v = json!({});
        }
        change(v);
        if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
            self.chosen = Some(format!("That choice was not saved: {e}"));
        }
    }

    /// Reads what is saved of all this: `editor.settings` and the program's colours.
    pub(crate) fn load_spectrum(&mut self, editor: Option<&Value>, app: Option<&Value>) {
        let s = &mut self.spectrum;
        if let Some(v) = editor {
            s.show = v["showSpectrum"].as_bool().unwrap_or(s.show);
            s.pitch = v["showPitch"].as_bool().unwrap_or(s.pitch);
            if let Some(b) = v["brushSize"].as_f64() {
                s.brush = b.clamp(4.0, 80.0) as f32;
            }
        }
        if let Some(c) = app.map(|a| &a["colors"]) {
            let text = |k: &str| c[k].as_str().unwrap_or_default().to_string();
            s.scheme = [
                text("spectrumScheme"),
                text("spectrumLow"),
                text("spectrumHigh"),
            ];
            s.lut = palette(&s.scheme[0], &s.scheme[1], &s.scheme[2]);
        }
    }

    fn save_shown(&mut self) {
        let (show, pitch) = (self.spectrum.show, self.spectrum.pitch);
        self.save_preference(crate::choices::KEY, |v| {
            v["showSpectrum"] = json!(show);
            v["showPitch"] = json!(pitch);
        });
    }

    /// Asks for one number: a side of the box, an end of the range, or a colour.
    fn ask_box(&mut self, field: &str) {
        let v = self
            .one_box()
            .map(|b| boxes::box_values(&b, f64::from(self.wave.rate), self.nyquist()));
        let s = &self.spectrum;
        let (label, now) = match (field, v) {
            ("from", Some(v)) => ("Start time in seconds", format!("{:.3}", v.start)),
            ("to", Some(v)) => ("End time in seconds", format!("{:.3}", v.end)),
            ("low", Some(v)) => ("Low frequency in hertz", hz_text(v.low)),
            ("high", Some(v)) => ("High frequency in hertz", hz_text(v.high)),
            ("lowest", _) => ("Lowest frequency in hertz", hz_text(s.view.lo)),
            ("highest", _) => (
                "Highest frequency in hertz (empty for the top)",
                s.view.hi.map(hz_text).unwrap_or_default(),
            ),
            _ => return,
        };
        self.ask_text(&format!("{PROMPT}:{field}"), "Spectrum", label, "OK", now);
    }

    /// The number typed. One that is not a number changes nothing.
    pub(crate) fn spectrum_typed(&mut self, key: &str, text: &str) {
        let field = key.rsplit(':').next().unwrap_or_default();
        let text = text.trim().replace(',', ".");
        let n = text.parse::<f64>().ok().filter(|n| n.is_finite());
        match field {
            "highest" if text.is_empty() => self.spectrum.view.hi = None,
            "highest" => {
                if let Some(n) = n.filter(|n| *n >= 0.0) {
                    self.spectrum.view.hi = Some(n);
                }
            }
            "lowest" => {
                if let Some(n) = n.filter(|n| *n >= 0.0) {
                    self.spectrum.view.lo = n;
                }
            }
            _ => {
                let (rate, ny) = (f64::from(self.wave.rate), self.nyquist());
                let (Some(one), Some(n)) = (self.one_box(), n) else {
                    return;
                };
                let mut v = boxes::box_values(&one, rate, ny);
                match field {
                    "from" => v.start = n,
                    "to" => v.end = n,
                    "low" => v.low = n,
                    _ => v.high = n,
                }
                let total = self.wave.length as f64;
                if let Some(b) = boxes::box_from_values(&v, rate, total, ny) {
                    let pane = self.spectrum.owner.unwrap_or(0);
                    self.put_box(b, pane);
                }
            }
        }
    }

    #[cfg(all(feature = "media", not(test)))]
    pub fn open_spectrum_colours(&mut self, side: usize) {
        let [_, low, high] = self.spectrum.scheme.clone();
        self.modal = Some(crate::modal::Modal::of(crate::modal::Kind::Pair(
            crate::color_pair::Pair {
                own: [low, high],
                spectrum: true,
                side,
            },
        )));
    }

    /// Whether a menu row of these works now, and whether it is ticked; None when it is not one.
    pub(crate) fn spectrum_row(&self, label: &str) -> Option<(bool, bool)> {
        let s = &self.spectrum;
        let open = self.scene == Scene::Waveform && self.wave_doc.is_some();
        let two = open && self.wave.channels >= 2;
        Some(match label {
            "Activate Left Channel" => (two, two && s.sides == [true, false]),
            "Activate Right Channel" => (two, two && s.sides == [false, true]),
            "Reduce Selected Area 12 dB"
            | "Reduce Selected Area 24 dB"
            | "Remove Selected Area"
            | "Auto Heal Selection"
            | "Play Selected Area"
            | "Preview Voice Chain on Selected Area"
            | "Apply Voice Chain to Selected Area" => (open && !s.shapes.is_empty(), false),
            "Show Spectrum" => (true, s.show),
            "Show Pitch" => (true, s.pitch),
            "Stack Left and Right Spectrum" => (open && self.wave.channels > 1, s.stacked),
            "Box Select (Spectrum)" => (true, open && self.tool == BOX),
            "Lasso Select (Spectrum)" => (true, open && self.tool == LASSO),
            "Brush Select (Spectrum)" => (true, open && self.tool == BRUSH),
            "Spot Repair (Spectrum)" => (true, open && self.tool == SPOT),
            _ => return None,
        })
    }

    /// Runs one of the menu's spectrum commands. False when `path` is none of them.
    pub(crate) fn spectrum_command(&mut self, path: &str) -> bool {
        let name = path.rsplit(" > ").next().unwrap_or(path);
        if self.spectrum_row(name).is_none() {
            return false;
        }
        let tool = match name {
            "Box Select (Spectrum)" => BOX,
            "Lasso Select (Spectrum)" => LASSO,
            "Brush Select (Spectrum)" => BRUSH,
            "Spot Repair (Spectrum)" => SPOT,
            _ => 0,
        };
        if tool > 0 {
            self.pick_spectral_tool(tool);
            return true;
        }
        match name {
            "Activate Left Channel" => self.solo_side(0),
            "Activate Right Channel" => self.solo_side(1),
            "Show Spectrum" => {
                self.spectrum.show = !self.spectrum.show;
                self.save_shown();
            }
            "Show Pitch" => {
                self.spectrum.pitch = !self.spectrum.pitch;
                self.save_shown();
            }
            "Stack Left and Right Spectrum" => {
                self.spectrum.stacked = !self.spectrum.stacked;
                if self.spectrum.stacked && !self.spectrum.show {
                    self.spectrum.show = true;
                    self.save_shown();
                }
            }
            _ => self.spectral_edit(name),
        }
        true
    }

    /// A spectral tool needs the spectrum, so picking one shows it.
    pub(crate) fn pick_spectral_tool(&mut self, tool: usize) {
        if self.scene != Scene::Waveform {
            self.chosen =
                Some("Open a file in the Waveform editor to select in its spectrum".into());
            return;
        }
        self.tool = tool;
        if !self.spectrum.show {
            self.spectrum.show = true;
            self.save_shown();
        }
    }

    /// Starts an edit, or the playing, of the selected area on its own thread.
    fn spectral_edit(&mut self, name: &str) {
        self.capture_plugins();
        let mask = axis::rasterize(&self.spectrum.shapes, 800, 300);
        let (Some(m), Some(doc)) = (mask, self.wave_doc.as_ref()) else {
            self.chosen = Some(NEEDS_AREA.into());
            return;
        };
        if self.spectrum.job.is_some() {
            self.chosen = Some("Still working on the last one".into());
            return;
        }
        let (slots, levels) = self.wave_chain_now().clone();
        let strength = self.spectrum.strength / 100.0;
        let gain = |db: f32| Job::Gain(10f32.powf(db / 20.0));
        let (label, job) = match name {
            "Reduce Selected Area 12 dB" => ("Spectral Reduce 12 dB", gain(-12.0)),
            "Reduce Selected Area 24 dB" => ("Spectral Reduce 24 dB", gain(-24.0)),
            "Remove Selected Area" => ("Spectral Remove", Job::Gain(0.0)),
            "Play Selected Area" => ("Play Selected Area", Job::Play(slots, levels)),
            "Preview Voice Chain on Selected Area" => {
                ("Preview Voice Chain", Job::Preview(slots, levels))
            }
            "Apply Voice Chain to Selected Area" => {
                ("Voice Chain on Selected Area", Job::Chain(slots, levels))
            }
            _ => ("Spot Repair", Job::Repair(strength)),
        };
        let sides = match self.spectrum.owner {
            Some(k) => [k == 0, k == 1],
            None => self.spectrum.sides,
        };
        let open = work::Open {
            sources: doc.clip_sources(),
            rate: doc.rate,
            length: doc.length(),
            mono: doc.channels < 2,
            sides,
        };
        let mask = crate::dsp::spectral::Mask {
            start: m.start,
            spc: m.spc,
            cols: m.cols,
            rows: m.rows,
            frac_top: m.frac_top as f32,
            frac_per_row: m.frac_per_row as f32,
            data: m.data,
        };
        let making = Making {
            label,
            doc: doc.doc.clone(),
            empties_chain: matches!(job, Job::Chain(..)),
        };
        self.spectrum.job = Some((making, work::start(open, mask, job)));
        self.chosen = Some(format!("{label}\u{2026}"));
    }

    /// Takes what a spectral edit made. True while one is at work.
    pub fn poll_spectrum(&mut self) -> bool {
        // Shapes belong to the file they were drawn on.
        let file = self.wave_doc.as_ref().map(|d| d.source.clone());
        let done = match self.spectrum.job.as_ref() {
            None => None,
            Some((_, rx)) => match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(_) => Some(Err("The work stopped.".to_string())),
                Ok(d) => Some(d),
            },
        };
        if let Some((making, done)) = self.spectrum.job.take().map(|j| j.0).zip(done) {
            self.spectral_done(making, done);
            self.spectrum.file = self.wave_doc.as_ref().map(|d| d.source.clone());
            return false;
        }
        let same = match (&self.spectrum.file, &file) {
            (Some(a), Some(b)) => a.same(b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            // Another edit rewrites the audio too, but keeps the length: the area still fits then.
            let fits = axis::shapes_bounds(&self.spectrum.shapes)
                .is_none_or(|b| b.t1 <= self.wave.length as f64);
            if self.spectrum.file.is_none() || !fits {
                self.spectrum.shapes.clear();
            }
            self.spectrum.file = file;
        }
        if let Some((_, path)) = &self.spectrum.heard {
            let playing =
                self.drive.playing.as_ref() == Some(path) || self.drive.want_preview.is_some();
            if !playing {
                self.spectrum.heard = None;
            }
        }
        false
    }

    fn spectral_done(&mut self, making: Making, done: Result<Done, String>) {
        let label = making.label;
        match done {
            Err(e) => self.chosen = Some(e),
            Ok(Done::Heard(path, start)) => {
                self.drive.want_preview = Some(Some((path.clone(), 0.0)));
                self.spectrum.heard = Some((start, path));
                self.chosen = Some(label.into());
            }
            Ok(Done::Changed(a, pcm)) => {
                let still = self
                    .wave_doc
                    .as_ref()
                    .is_some_and(|d| Arc::ptr_eq(&d.doc, &making.doc));
                if !still {
                    self.chosen = Some(
                        "The file changed while the effect was running, so it was not applied."
                            .into(),
                    );
                    return;
                }
                let b = a + pcm.len() as u64 / 2;
                let mut at = 0;
                let kept = self.selection;
                // The work already left the other side alone.
                let sides = std::mem::replace(&mut self.spectrum.sides, [true; 2]);
                self.bake_between(label, a, b, false, &mut |piece, _| {
                    let to = (at + piece.len()).min(pcm.len());
                    let out = pcm[at..to].to_vec();
                    at = to;
                    out
                });
                self.selection = kept;
                self.spectrum.sides = sides;
                if making.empties_chain {
                    self.clear_wave_chain();
                    self.chosen = Some(
                        "Applied the Voice Chain to the selected area only. Undo takes it back."
                            .into(),
                    );
                }
            }
        }
    }

    /// Waits for the edit being made and the pictures (tests and still pictures).
    pub fn settle_spectrum(&mut self) {
        while self.poll_spectrum() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for p in self.spectrum.panes.get_mut() {
            for pic in [&mut p.shown, &mut p.next].into_iter().flatten() {
                pic.take(true);
                // Each still picture is drawn afresh, so its texture is made again.
                pic.tex = None;
                pic.fresh = true;
            }
        }
        let line = self.spectrum.line.get_mut();
        if let Some(rx) = line.coming.take() {
            line.line = rx.recv().unwrap_or_default();
            line.span = line.asked;
        }
    }

    /// Space with an area selected plays that. True when it did, or stopped it.
    pub(crate) fn play_area(&mut self) -> bool {
        if self.scene != Scene::Waveform
            || !self.spectrum.show
            || self.spectrum.shapes.is_empty()
            || self.playing
            || self.recording
        {
            return false;
        }
        if self.spectrum.heard.take().is_some() {
            self.drive.want_preview = Some(None);
        } else if self.spectrum.job.is_none() {
            self.spectral_edit("Play Selected Area");
        }
        true
    }

    /// Where the sound of the selected area is, in frames of the file.
    fn heard_at(&self) -> Option<f64> {
        let (start, path) = self.spectrum.heard.as_ref()?;
        (self.drive.playing.as_ref() == Some(path))
            .then(|| *start as f64 + self.drive.position * f64::from(self.wave.rate))
    }

    /// Brings the picture of `pane` up to date and returns once the thread for it is started.
    fn want_picture(&self, ctx: &egui::Context, b: Rect, pane: usize) {
        let Some(doc) = self.wave_doc.as_ref() else {
            return;
        };
        let s = &self.spectrum;
        let across = self.across(b);
        let width = f64::from(b.width());
        let of = Of {
            doc: doc.doc.clone(),
            audio: doc.source.clone(),
            spp: across.spp,
            rows: (b.height().round() as usize).clamp(16, 512),
            fft: s.fft,
            view: s.view,
            side: match self.pane_side(pane) {
                Some(k) => Some(k),
                None if doc.channels >= 2 && s.sides == [true, false] => Some(0),
                None if doc.channels >= 2 && s.sides == [false, true] => Some(1),
                None => None,
            },
        };
        let length = doc.length();
        let span = width * across.spp;
        let (from, to) = (across.scroll, across.scroll + span);
        let mut panes = s.panes.borrow_mut();
        let p = &mut panes[pane];
        for pic in [&mut p.shown, &mut p.next].into_iter().flatten() {
            pic.take(false);
        }
        // The next picture takes over when it is whole, or at once when there is none to show.
        if p.next
            .as_ref()
            .is_some_and(|n| n.coming.is_none() || p.shown.is_none())
        {
            p.shown = p.next.take();
        }
        let good = |pic: &Option<Picture>, room: f64| {
            pic.as_ref()
                .is_some_and(|n| n.of.same(&of) && n.covers(from - room, to + room, length))
        };
        // The picture runs a view past each side; the next is made before its edge is reached.
        if good(&p.shown, span * 0.4) || good(&p.next, 0.0) || length == 0 {
            return;
        }
        let start = (from - span).max(0.0) as u64;
        let end = ((to + span).ceil().max(1.0) as u64)
            .min(length)
            .max(start + 1);
        let most = ctx.input(|i| i.max_texture_side).min(4096);
        let columns = (((end - start) as f64 / across.spp).round() as usize).clamp(1, most);
        let hz = axis::row_edges(of.rows, &of.view, self.nyquist())
            .into_iter()
            .map(|v| v as f32)
            .collect();
        let ask = work::Ask {
            rate: doc.rate,
            start,
            end,
            columns,
            hz,
            fft: of.fft,
            side: of.side,
            first: (((from + to) / 2.0 - start as f64) / across.spp).max(0.0) as usize,
        };
        let stop = Arc::new(AtomicBool::new(false));
        p.next = Some(Picture {
            data: vec![0; columns * of.rows],
            of,
            start,
            end,
            columns,
            coming: Some(work::start_picture(
                doc.clip_sources(),
                ask,
                stop.clone(),
                ctx.clone(),
            )),
            stop,
            tex: None,
            fresh: true,
        });
    }

    fn want_pitch(&self, ctx: &egui::Context, b: Rect) {
        let Some(doc) = self.wave_doc.as_ref() else {
            return;
        };
        let across = self.across(b);
        let mut line = self.spectrum.line.borrow_mut();
        if let Some(got) = line.coming.as_ref().map(|rx| rx.try_recv()) {
            match got {
                Ok(v) => {
                    line.line = v;
                    line.span = line.asked;
                    line.coming = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => line.coming = None,
            }
        }
        let now = (doc.doc.clone(), across.scroll, across.spp);
        let same = line
            .of
            .as_ref()
            .is_some_and(|o| Arc::ptr_eq(&o.0, &now.0) && (o.1, o.2) == (now.1, now.2));
        if same {
            return;
        }
        line.of = Some(now);
        let start = across.scroll.max(0.0) as u64;
        let end =
            ((across.scroll + f64::from(b.width()) * across.spp).ceil() as u64).min(doc.length());
        if end <= start || end - start > work::PITCH_SECONDS * u64::from(doc.rate) {
            line.line.clear();
            return;
        }
        line.asked = (start, end);
        let columns = ((b.width() / 2.0) as usize).clamp(1, 1024);
        line.coming = Some(work::start_pitch(
            doc.clip_sources(),
            doc.rate,
            (start, end),
            columns,
            ctx.clone(),
        ));
    }

    /// Spectrum Controls: how the spectrum is drawn, in one place.
    pub(crate) fn spectrum_form(&self, f: &mut crate::form::Form) {
        use crate::form::Face;
        let s = &self.spectrum;
        f.bright = true;
        // Groups beside each other while there is room, as wide as they need.
        let (wide, top) = (f.width(), f.y);
        let words = |f: &mut crate::form::Form, x: f32, text: &str, ink: Color32| {
            let b = f.at(
                x,
                crate::form::measure(text, FONT_SIZE_SMALL, false) + 4.0,
                20.0,
            );
            f.text(b, text, FONT_SIZE_SMALL, ink, Face::Plain);
        };
        let head = |f: &mut crate::form::Form, x: f32, text: &str| {
            let b = f.at(x, 120.0, 14.0);
            f.text(b, text, FONT_SIZE_SMALL, TEXT_FAINT, Face::Strong);
            f.gap(18.0);
        };
        // What is selected comes first, while something is.
        if !s.shapes.is_empty() {
            self.selection_group(f);
        }
        let top = f.y.max(top);
        // All of it fits in a panel as low as Levels: side by side, closer together when there is
        // less width, and in lines without headings when there is less still.
        let roomy = [131.0, 196.0, 152.0, 226.0];
        let close = [108.0, 150.0, 150.0, 114.0];
        let need = |w: &[f32; 4], gap: f32| w.iter().sum::<f32>() + gap * 3.0;
        let tight = need(&roomy, 18.0) > wide && need(&close, 14.0) <= wide;
        if need(&close, 14.0) > wide && f.body.height() < 160.0 {
            self.spectrum_lines(f);
            return;
        }
        let (widths, apart) = if tight { (close, 14.0) } else { (roomy, 18.0) };
        let (mut x, mut row, mut low) = (0.0, top, top);
        for (k, w) in widths.into_iter().enumerate() {
            if x > 0.0 && x + w > wide {
                (x, row) = (0.0, low + 10.0);
            }
            f.y = row;
            match k {
                0 => {
                    head(f, x, "RANGE");
                    let high = s.view.hi.map_or_else(String::new, hz_text);
                    words(f, x, "Low", TEXT);
                    let b = f.at(x + 32.0, if tight { 52.0 } else { 64.0 }, 20.0);
                    f.field(b, &hz_text(s.view.lo), "number:lowest");
                    words(f, x + if tight { 89.0 } else { 102.0 }, "Hz", TEXT);
                    f.gap(24.0);
                    words(f, x, "High", TEXT);
                    let b = f.at(x + 32.0, if tight { 52.0 } else { 64.0 }, 20.0);
                    f.search(b, &high, "top", "number:highest");
                    words(f, x + if tight { 89.0 } else { 102.0 }, "Hz", TEXT);
                    f.gap(24.0);
                    let b = f.at(x, w, 22.0);
                    f.button(b, "Show All", self.freq_zoomed(), "all:");
                    // Less than its height: there is room under it, and no scroll bar for a few dots.
                    f.gap(14.0);
                }
                1 => {
                    head(f, x, "SCALE");
                    words(f, x, "Linear", TEXT);
                    let b = f.at(x + 40.0, if tight { 82.0 } else { 128.0 }, 20.0);
                    f.slide(b, s.view.log as f32, "log:slide");
                    words(f, x + if tight { 128.0 } else { 174.0 }, "Log", TEXT);
                    f.gap(24.0);
                    let b = f.at(x, 60.0, 20.0);
                    f.radio(b, !s.notes, "Hertz", "notes:no");
                    let b = f.at(x + 66.0, 60.0, 20.0);
                    f.radio(b, s.notes, "Notes", "notes:yes");
                    f.gap(20.0);
                }
                2 => {
                    head(f, x, "DETAIL");
                    words(f, x, "Resolution", TEXT);
                    let b = f.at(x + 66.0, if tight { 84.0 } else { 86.0 }, 20.0);
                    f.pick(b, &resolution(s.fft), true, "list:fft");
                    f.gap(24.0);
                    let b = f.at(x, 150.0, 20.0);
                    f.tick(b, s.stacked, "Stack left and right", "stacked:");
                    f.gap(20.0);
                }
                _ => {
                    head(f, x, "COLORS");
                    // The four with a name of their own; the rest are a right-click away.
                    if tight {
                        for i in 0..4 {
                            let at = f.at(x + (i % 2) as f32 * 60.0, 54.0, 14.0);
                            self.swatch(f, at.translate(egui::vec2(0.0, (i / 2) as f32 * 24.0)), i);
                        }
                        f.gap(44.0);
                    } else {
                        for i in 0..4 {
                            let b = f.at(x + i as f32 * 60.0, 54.0, 14.0);
                            self.swatch(f, b, i);
                        }
                        f.gap(18.0);
                        let more = "Right-click the spectrum for your own colors.";
                        words(f, x, more, TEXT_FAINT);
                        f.gap(20.0);
                    }
                }
            }
            low = low.max(f.y);
            x += w + apart;
        }
        f.y = low;
    }

    /// One of the four color schemes with a name, as its colors from quiet to loud.
    fn swatch(&self, f: &mut crate::form::Form, b: Rect, i: usize) {
        f.press(b, &format!("palette:{i}"));
        let wide = b.width() as usize;
        for k in 0..wide {
            let left = b.min.x + k as f32;
            let ink = blend(SWATCHES[i], k as f32 / (wide - 1) as f32);
            f.fill(r(left, b.min.y, left + 1.0, b.max.y), ink);
        }
        let p = PALETTES[i];
        let scheme = self.spectrum.scheme.iter();
        if scheme.zip([p.1, p.2, p.3]).all(|(a, b)| a == b) {
            f.edge(b.expand(2.0), ACCENT);
            f.edge(b.expand(3.0), ACCENT);
        }
    }

    /// The same settings in lines without headings, for a low panel that is not wide either.
    fn spectrum_lines(&self, f: &mut crate::form::Form) {
        use crate::form::Face;
        let s = &self.spectrum;
        let (wide, mut x) = (f.width(), 0.0);
        let mut place = |f: &mut crate::form::Form, need: f32| {
            if x > 0.0 && x + need > wide {
                x = 0.0;
                f.gap(22.0);
            }
            let at = x;
            x += need + 14.0;
            at
        };
        let words = |f: &mut crate::form::Form, x: f32, text: &str| {
            let b = f.at(x, 70.0, 20.0);
            f.text(b, text, FONT_SIZE_SMALL, TEXT, Face::Plain);
        };
        let x = place(f, 100.0);
        words(f, x, "Low");
        let b = f.at(x + 30.0, 50.0, 20.0);
        f.field(b, &hz_text(s.view.lo), "number:lowest");
        words(f, x + 85.0, "Hz");
        let x = place(f, 100.0);
        words(f, x, "High");
        let b = f.at(x + 30.0, 50.0, 20.0);
        let high = s.view.hi.map_or_else(String::new, hz_text);
        f.search(b, &high, "top", "number:highest");
        words(f, x + 85.0, "Hz");
        let x = place(f, 76.0);
        let b = f.at(x, 76.0, 20.0);
        f.button(b, "Show All", self.freq_zoomed(), "all:");
        let x = place(f, 142.0);
        words(f, x, "Linear");
        let b = f.at(x + 38.0, 76.0, 20.0);
        f.slide(b, s.view.log as f32, "log:slide");
        words(f, x + 120.0, "Log");
        let x = place(f, 122.0);
        let b = f.at(x, 60.0, 20.0);
        f.radio(b, !s.notes, "Hertz", "notes:no");
        let b = f.at(x + 62.0, 60.0, 20.0);
        f.radio(b, s.notes, "Notes", "notes:yes");
        let x = place(f, 150.0);
        words(f, x, "Resolution");
        let b = f.at(x + 64.0, 86.0, 20.0);
        f.pick(b, &resolution(s.fft), true, "list:fft");
        let x = place(f, 140.0);
        let b = f.at(x, 140.0, 20.0);
        f.tick(b, s.stacked, "Stack left and right", "stacked:");
        let x = place(f, 184.0);
        for i in 0..4 {
            let b = f.at(x + 3.0 + i as f32 * 47.0, 38.0, 14.0);
            self.swatch(f, b.translate(egui::vec2(0.0, 3.0)), i);
        }
        f.gap(18.0);
    }

    /// The selected area's numbers, to be typed, and how far Repair goes.
    fn selection_group(&self, f: &mut crate::form::Form) {
        use crate::form::{measure, Face};
        let b = f.at(0.0, 160.0, 14.0);
        f.text(b, "SELECTION", FONT_SIZE_SMALL, TEXT_FAINT, Face::Strong);
        f.gap(18.0);
        let (wide, mut x) = (f.width(), 0.0);
        let mut place = |f: &mut crate::form::Form, need: f32| {
            if x > 0.0 && x + need > wide {
                x = 0.0;
                f.gap(24.0);
            }
            let at = x;
            x += need + 14.0;
            at
        };
        let word = |f: &mut crate::form::Form, x: f32, text: &str| {
            let long = measure(&crate::lang::tr(text), FONT_SIZE_SMALL, false) + 6.0;
            let b = f.at(x, long, 20.0);
            f.text(b, text, FONT_SIZE_SMALL, TEXT, Face::Plain);
            long
        };
        if let Some(one) = self.one_box() {
            let v = boxes::box_values(&one, f64::from(self.wave.rate), self.nyquist());
            for (name, now, act, unit) in [
                ("From", format!("{:.3}", v.start), "number:from", "s"),
                ("To", format!("{:.3}", v.end), "number:to", "s"),
                ("Low", hz_text(v.low), "number:low", "Hz"),
                ("High", hz_text(v.high), "number:high", "Hz"),
            ] {
                let at = place(f, 124.0);
                let long = word(f, at, name).max(32.0);
                let b = f.at(at + long, 64.0, 20.0);
                f.field(b, &now, act);
                word(f, at + long + 70.0, unit);
            }
        }
        let at = place(f, 230.0);
        let long = word(f, at, "Repair strength");
        let b = f.at(at + long, 90.0, 20.0);
        f.slide(b, self.spectrum.strength / 100.0, "strength:slide");
        let percent = format!("{}%", self.spectrum.strength.round());
        word(f, at + long + 98.0, &percent);
        f.gap(30.0);
    }

    /// The Repair strength slider: steps of five.
    pub(crate) fn strength_slid(&mut self, share: f32) {
        self.spectrum.strength = (share * 20.0).round().max(1.0) * 5.0;
    }

    /// The Linear to Log slider: five steps.
    pub(crate) fn spectrum_slid(&mut self, share: f32) {
        let log = f64::from((share * 4.0).round() / 4.0);
        if (log - self.spectrum.view.log).abs() > 0.01 {
            self.spectral_act(&format!("log:{log}"), 0.0, 0.0);
        }
    }

    pub(crate) fn fft_rows() -> Vec<(String, String)> {
        std::iter::once(0)
            .chain(FFT_SIZES)
            .map(|n| (fft_name(n), format!("fft:{n}")))
            .collect()
    }

    /// The pointer over the spectrum, or None where the usual one is right.
    pub(crate) fn spectrum_cursor(&self, w: f32, h: f32, at: Pos2) -> Option<egui::CursorIcon> {
        use egui::CursorIcon as C;
        let views = self.spectrum_boxes(w, h);
        let first = views.first()?;
        let inside = at.x >= first.min.x && at.x < first.max.x;
        if at.y >= first.min.y - 8.0 && at.y < first.min.y && inside {
            return Some(C::ResizeVertical);
        }
        let (pane, b) = views.iter().enumerate().find(|(_, b)| b.contains(at))?;
        if self
            .spectrum_bar(*b, pane)
            .iter()
            .any(|(of, ..)| of.contains(at))
        {
            return None;
        }
        Some(match self.box_under(*b, pane, at) {
            Some((_, BoxHit::Move)) => C::Move,
            Some((_, BoxHit::N | BoxHit::S)) => C::ResizeVertical,
            Some((_, BoxHit::E | BoxHit::W)) => C::ResizeHorizontal,
            Some((_, BoxHit::Ne | BoxHit::Sw)) => C::ResizeNeSw,
            Some((_, BoxHit::Nw | BoxHit::Se)) => C::ResizeNwSe,
            None if (BOX..=SPOT).contains(&self.tool) => C::Crosshair,
            None => C::Text,
        })
    }
}

fn floor_of(log: f64) -> f64 {
    if log >= 0.5 {
        axis::MIN_HZ
    } else {
        0.0
    }
}

/// The resolution as its list names it, without the word in front.
fn resolution(fft: usize) -> String {
    let name = fft_name(fft);
    match name.trim_start_matches("Resolution ") {
        n if n.starts_with("Auto") => "Automatic".into(),
        n => n.into(),
    }
}

fn hz_text(hz: f64) -> String {
    let s = format!("{hz:.1}");
    s.strip_suffix(".0").unwrap_or(&s).to_string()
}

fn fft_name(n: usize) -> String {
    match n {
        0 => "Automatic Resolution".into(),
        n => format!("Resolution {n}"),
    }
}

/// The spectrum views of the Waveform editor.
pub(crate) fn draw(ctx: &egui::Context, p: &P, w: f32, h: f32, view: &View) {
    let views = view.spectrum_boxes(w, h);
    if let Some(first) = views.first() {
        p.rect(
            r(
                first.min.x - 1.0,
                first.min.y - 8.0,
                first.max.x + 46.0,
                first.min.y,
            ),
            GUTTER,
        );
    }
    for (pane, b) in views.iter().enumerate() {
        one_view(ctx, p, view, *b, pane);
    }
}

fn one_view(ctx: &egui::Context, p: &P, view: &View, b: Rect, pane: usize) {
    let s = &view.spectrum;
    crate::skin::as_drawn(p.p, || p.rect(b, Color32::from_rgb(8, 8, 13)));
    p.rect(r(b.max.x, b.min.y, b.max.x + 46.0, b.max.y), SURFACE_1);
    if pane > 0 {
        p.rect(r(b.min.x, b.min.y - 3.0, b.max.x + 46.0, b.min.y), GUTTER);
    }
    let within = p.p.with_clip_rect(p.p.clip_rect().intersect(b));
    let q = P { p: &within };
    let (across, up) = (view.across(b), view.up(b));
    view.want_picture(ctx, b, pane);
    // With only the pitch line on, the spectrum stays as a dim backdrop.
    let tint = if s.show {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(90)
    };
    if let Some(pic) = s.panes.borrow_mut()[pane].shown.as_mut() {
        if pic.fresh {
            pic.fresh = false;
            let image = egui::ColorImage::new(
                [pic.columns, pic.of.rows],
                pic.data.iter().map(|v| s.lut[*v as usize]).collect(),
            );
            match pic.tex.as_mut() {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    let name = format!("spectrum-{pane}");
                    pic.tex = Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR));
                }
            }
        }
        if let Some(t) = &pic.tex {
            // Placed by time, so an older picture still lines up while a new one is made.
            let at = r(
                across.x(pic.start as f64),
                b.min.y,
                across.x(pic.end as f64),
                b.max.y,
            );
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            within.image(t.id(), at, uv, tint);
        }
    }
    // The picture is dark in every theme, so what lies on it is light.
    crate::skin::as_drawn(p.p, || {
        if s.pitch {
            view.want_pitch(ctx, b);
            pitch_line(&q, &s.line.borrow(), across, up);
        }
        if let Some((a, z)) = view.selection {
            q.rect(
                r(across.x(a), b.min.y, across.x(z), b.max.y),
                Color32::from_white_alpha(20),
            );
        }
        if view.pane_shows(pane) {
            for shape in &s.shapes {
                draw_shape(&q, shape, b, across, up, false);
            }
        }
        if let (Some(shape), Some((_, on))) = (&s.drawing, &s.hold) {
            if *on == pane {
                draw_shape(&q, shape, b, across, up, true);
            }
        }
        if matches!(view.tool, BRUSH | SPOT) {
            if let Some(at) = s.hover.filter(|at| b.contains(*at)) {
                let c = if view.tool == SPOT {
                    Color32::from_rgb(0xff, 0xd2, 0x7a)
                } else {
                    Color32::WHITE
                };
                within.circle_stroke(at, s.brush / 2.0, egui::Stroke::new(1.0, c));
            }
        }
        let now = f64::from(view.playhead) * f64::from(view.wave.rate);
        q.vline(
            across.x(now).round(),
            b.min.y,
            b.max.y,
            crate::skin::shown(PLAYHEAD),
        );
        if let Some(at) = view.heard_at() {
            q.vline(across.x(at).round(), b.min.y, b.max.y, Color32::WHITE);
        }
    });
    scale(p, view, b, up, pane);
    if view.wave_doc.is_none() {
        q.text_center(
            b.center().x,
            b.center().y,
            "Open a file to see its spectrum.",
            FONT_SIZE,
            TEXT_DIM,
        );
    }
    // Light on a dark ground, so they are read on any colours.
    for (at, to, text) in view.box_marks(b, pane) {
        let font = egui::FontId::proportional(11.0);
        let words = within.layout_no_wrap(text, font, Color32::WHITE);
        let of = to.anchor_size(at, words.size());
        within.rect_filled(
            of.expand2(egui::vec2(3.0, 0.0)),
            2.0,
            Color32::from_black_alpha(150),
        );
        within.galley(of.min, words, Color32::WHITE);
    }
    let bar = view.spectrum_bar(b, pane);
    for (of, words, act) in &bar {
        match act.as_str() {
            "bar" => {
                within.rect_filled(*of, 5.0, SURFACE_2);
                q.outline_round(*of, BORDER_STRONG, 5.0);
            }
            "none" => q.vline(of.center().x, of.min.y + 3.0, of.max.y - 3.0, BORDER_STRONG),
            _ => {
                let over = s.hover.is_some_and(|at| of.contains(at));
                if over {
                    within.rect_filled(*of, 3.0, SURFACE_3);
                }
                let (c, ink) = (of.center(), TEXT);
                let line = egui::Stroke::new(1.4, ink);
                match act.as_str() {
                    "do:Play Selected Area" => {
                        let tip = [(-3.5, -5.0), (5.0, 0.0), (-3.5, 5.0)];
                        let tip = tip.map(|(x, y)| pos2(c.x + x, c.y + y));
                        let none = egui::Stroke::NONE;
                        within.add(egui::Shape::convex_polygon(tip.to_vec(), ink, none));
                    }
                    "cuts" => {
                        let to = pos2(c.x, c.y + 2.0);
                        within.line_segment([pos2(c.x - 3.5, c.y - 1.5), to], line);
                        within.line_segment([to, pos2(c.x + 3.5, c.y - 1.5)], line);
                    }
                    "more" => {
                        for k in [-5.0, 0.0, 5.0] {
                            within.circle_filled(pos2(c.x + k, c.y), 1.5, ink);
                        }
                    }
                    "clear" => {
                        let (a, z) = (pos2(c.x - 4.0, c.y - 4.0), pos2(c.x + 4.0, c.y + 4.0));
                        within.line_segment([a, z], line);
                        within.line_segment([pos2(a.x, z.y), pos2(z.x, a.y)], line);
                    }
                    _ => q.text_center(c.x, c.y, words, FONT_SIZE_SMALL, ink),
                }
            }
        }
    }
}

/// The frequency marks at the right, in hertz or note names.
fn scale(p: &P, view: &View, b: Rect, up: Up, pane: usize) {
    let s = &view.spectrum;
    let marks: Vec<(f64, String)> = if s.notes {
        let (lo, hi) = axis::view_range(&s.view, up.nyquist);
        // Every note once there is room to read them, else every C.
        let every = up.y(493.88) - up.y(523.25) >= 14.0;
        let mut last = f32::MAX;
        (0..=135)
            .filter(|n| every || n % 12 == 0)
            .filter_map(|n| {
                let hz = 440.0 * 2f64.powf(f64::from(n - 69) / 12.0);
                let y = up.y(hz);
                (hz > lo && hz < hi && last - y >= 14.0).then(|| {
                    last = y;
                    (hz, note_name(n))
                })
            })
            .collect()
    } else {
        axis::freq_ticks(&s.view, up.nyquist, f64::from(up.high), 14.0)
            .into_iter()
            .map(|hz| (hz, hertz(hz)))
            .collect()
    };
    p.vline(b.max.x, b.min.y, b.max.y, BORDER);
    for (hz, words) in marks {
        let y = up.y(hz);
        // Clear of the heading.
        if y < b.min.y + 17.0 || y > b.max.y - 6.0 {
            continue;
        }
        p.hline(y.round(), b.max.x, b.max.x + 4.0, BORDER_STRONG);
        p.text(b.max.x + 7.0, y, &words, 10.5, TEXT_FAINT);
    }
    let heading = if s.notes { "Note" } else { "Hz" };
    p.text(b.max.x + 7.0, b.min.y + 8.0, heading, 10.5, TEXT_FAINT);
    if let Some(k) = view.pane_side(pane) {
        let name = if k == 0 { "L" } else { "R" };
        p.text_right(b.max.x + 42.0, b.min.y + 9.0, name, 10.5, ACCENT);
    }
}

fn pitch_line(q: &P, line: &Pitch, across: Across, up: Up) {
    let n = line.line.len();
    if n == 0 {
        return;
    }
    let step = (line.span.1 - line.span.0) as f64 / n as f64;
    let stroke = egui::Stroke::new(2.0, Color32::from_rgb(0xa6, 0xff, 0x4d));
    let mut run: Vec<Pos2> = Vec::new();
    let mut last = 0.0f32;
    let end = |run: &mut Vec<Pos2>| {
        if run.len() > 1 {
            q.p.add(egui::Shape::line(std::mem::take(run), stroke));
        }
        run.clear();
    };
    for (i, hz) in line.line.iter().enumerate() {
        if *hz <= 0.0 {
            end(&mut run);
            last = 0.0;
            continue;
        }
        // Broken at big jumps: those are octave slips, not glides.
        if last > 0.0 && (hz / last).log2().abs() >= 0.35 {
            end(&mut run);
        }
        let at = line.span.0 as f64 + (i as f64 + 0.5) * step;
        run.push(pos2(across.x(at), up.y(f64::from(*hz))));
        last = *hz;
    }
    end(&mut run);
}

/// A selected area: dashed for a box or a lasso, a soft thick line for a brush.
fn draw_shape(q: &P, shape: &SpectralShape, b: Rect, across: Across, up: Up, live: bool) {
    let wash = Color32::from_white_alpha(if live { 41 } else { 31 });
    let dash = egui::Stroke::new(1.0, Color32::WHITE);
    let dashed = |pts: &[Pos2]| {
        q.p.extend(egui::Shape::dashed_line(pts, dash, 4.0, 3.0));
    };
    match shape {
        SpectralShape::Box {
            start,
            end,
            bottom,
            top,
        } => {
            let a = r(
                across.x(*start),
                up.y_frac(*top),
                across.x(*end),
                up.y_frac(*bottom),
            );
            q.rect(a, wash);
            // The outline stays inside the picture, so a box at its edge keeps its border.
            let i = b.shrink(0.5);
            let c = |x: f32, y: f32| {
                pos2(
                    (x.round() + 0.5).clamp(i.min.x, i.max.x),
                    (y.round() + 0.5).clamp(i.min.y, i.max.y),
                )
            };
            dashed(&[
                c(a.min.x, a.min.y),
                c(a.max.x, a.min.y),
                c(a.max.x, a.max.y),
                c(a.min.x, a.max.y),
                c(a.min.x, a.min.y),
            ]);
        }
        SpectralShape::Lasso { points } => {
            let mut pts: Vec<Pos2> = points
                .iter()
                .map(|(t, f)| pos2(across.x(*t), up.y_frac(*f)))
                .collect();
            if !live {
                pts.extend(pts.first().copied());
            }
            dashed(&pts);
        }
        SpectralShape::Brush { points, rx, .. } => {
            let wide = ((rx / across.spp) as f32 * 2.0).max(1.0);
            let c = Color32::from_white_alpha(71);
            let pts: Vec<Pos2> = points
                .iter()
                .map(|(t, f)| pos2(across.x(*t), up.y_frac(*f)))
                .collect();
            match pts.as_slice() {
                [one] => {
                    q.p.circle_filled(*one, wide / 2.0, c);
                }
                _ => {
                    q.p.add(egui::Shape::line(pts, egui::Stroke::new(wide, c)));
                }
            }
        }
    }
}
