// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The graphs in effect windows: the Parametric EQ's bands over the sound itself, the response of
//! the other filters, the points of the Dynamics Curve and of the Phase Curve. Response curves are
//! measured from the effect, by sending a click through it, away from the window's thread.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use egui::{pos2, vec2, Align2, Color32, Pos2, Rect};

use crate::fx_noise::{SCOPE, SHAPED};
use crate::fx_window::{Act, Change, Ctx, Grip, Page};
use crate::graph::{db_at, freq_at, range, x_of, y_of};
use crate::multitrack::Slot;
use crate::phase_curve_ui as phase;
use crate::shell::{r, View};
use crate::theme::*;

const EQ: &str = "altaudio.parametric_eq";
const CURVE_EQ: &str = "altaudio.curve_eq";
const DYNAMICS: &str = "altaudio.dynamics_curve";
const PHASE: &str = phase::PHASE_CURVE;
/// Effects with a fixed response, which can be drawn.
const GRAPHED: [&str; 8] = [
    EQ,
    "altaudio.band_eq_10",
    "altaudio.band_eq_20",
    "altaudio.band_eq_30",
    "altaudio.hum_cut",
    "altaudio.notch",
    "altaudio.precision_filter",
    CURVE_EQ,
];
const GROUND: Color32 = Color32::from_rgb(11, 11, 14);
const BLUE: Color32 = Color32::from_rgb(125, 140, 255);
const ORANGE: Color32 = Color32::from_rgb(216, 150, 79);
const TINY: f32 = 9.0;
/// How many points of the sound's spectrum are drawn.
const POINTS: usize = 200;

type Spectrum = Vec<f32>;
type Line = Vec<(f64, f64)>;

/// What a graph draws that takes work: kept until the settings or the sound change.
#[derive(Default)]
pub struct Kept {
    /// The response, and the settings it is of.
    pub curve: Line,
    /// The noise that was learned, where there is some.
    pub print: Line,
    of: String,
    coming: Option<(String, Receiver<(Line, Line)>)>,
    pub levels: Spectrum,
    /// What the spectrum shows: when it was read, or where the playhead stood.
    heard: Option<Instant>,
    stood: Option<(f32, usize)>,
    levels_coming: Option<Receiver<Spectrum>>,
}

impl Kept {
    /// Whether something is still being worked out.
    pub fn busy(&self) -> bool {
        self.coming.is_some() || self.levels_coming.is_some()
    }
}

/// How `slot` changes each frequency, from 20 Hz to 20 kHz evenly in pitch, in dB.
pub fn response(slot: &Slot, points: usize) -> Vec<(f64, f64)> {
    const RATE: u32 = 48_000;
    const LONG: usize = 16_384;
    let mut slot = slot.clone();
    slot.enabled = true;
    let Some(slot) = crate::chain::effect_slot(&slot).ok() else {
        return Vec::new();
    };
    let Some(mut fx) = crate::dsp::effects::build(&slot, RATE) else {
        return Vec::new();
    };
    let late = fx.latency();
    let mut buf = vec![0f32; (late + LONG) * 2];
    (buf[0], buf[1]) = (1.0, 1.0);
    fx.process(&mut buf);
    let heard: Vec<f64> = buf.as_chunks::<2>().0[late..]
        .iter()
        .map(|f| f64::from(f[0]))
        .collect();
    (0..points)
        .map(|i| {
            let f = 20.0 * 1000f64.powf(i as f64 / (points - 1) as f64);
            // One frequency of a Fourier transform, turning a vector by the same angle each time.
            let (ds, dc) = (std::f64::consts::TAU * f / f64::from(RATE)).sin_cos();
            let (mut c, mut s, mut re, mut im) = (1.0f64, 0.0f64, 0.0f64, 0.0f64);
            for v in &heard {
                re += v * c;
                im -= v * s;
                (c, s) = (c * dc - s * ds, s * dc + c * ds);
            }
            let db = 20.0 * (re * re + im * im).sqrt().max(1e-6).log10();
            (f, db.clamp(-120.0, 40.0))
        })
        .collect()
}

/// The Vox Strip's Tone module, in dB at frequencies.
fn tone(slot: &Slot) -> Line {
    use crate::dsp::effects::{info, vocal, Params};
    let Some(i) = info(vocal::VOCAL) else {
        return Vec::new();
    };
    let p = Params::resolve(&i, &slot.params);
    let all = vocal::tone_curve(&p, 96);
    all.into_iter().map(|[f, db]| (f, db)).collect()
}

/// One band of an EQ on its graph, by the keys of its settings.
struct Band {
    label: String,
    name: String,
    freq: String,
    gain: Option<String>,
    q: Option<String>,
    on: Option<String>,
}

fn bands(c: &Ctx) -> Vec<Band> {
    let mut names: Vec<&str> = Vec::new();
    for g in c.info.params.iter().filter_map(|p| p.group.as_deref()) {
        if !g.is_empty() && !names.contains(&g) {
            names.push(g);
        }
    }
    let unit = |p: &crate::fx_window::Param, u: &str| p.rule.unit.as_deref() == Some(u);
    names
        .into_iter()
        .filter_map(|g| {
            let of = || {
                let own = |p: &&crate::fx_window::Param| p.group.as_deref() == Some(g);
                c.info.params.iter().filter(own)
            };
            let key = |p: &crate::fx_window::Param| p.rule.key.clone();
            let label = match g {
                "High-pass" => "HP",
                "Low shelf" => "L",
                "High shelf" => "H",
                "Low-pass" => "LP",
                g => g.trim_start_matches("Band "),
            };
            Some(Band {
                label: label.into(),
                name: g.into(),
                freq: key(of().find(|p| unit(p, "Hz"))?),
                gain: of().find(|p| unit(p, "dB")).map(key),
                q: of().find(|p| p.rule.key.ends_with("_q")).map(key),
                on: of().find(|p| p.rule.toggle).map(key),
            })
        })
        .collect()
}

/// A band's width in octaves for a Q, and back.
fn octaves(q: f64) -> f64 {
    2.0 / std::f64::consts::LN_2 * (1.0 / (2.0 * q.max(1e-3))).asinh()
}

fn q_of(octaves: f64) -> f64 {
    let r = 2f64.powf(octaves.max(0.01));
    r.sqrt() / (r - 1.0)
}

fn edges(freq: f64, q: f64) -> [f64; 2] {
    let half = 2f64.powf(octaves(q) / 2.0);
    [freq / half, freq * half]
}

/// "1.2 kHz" or "80 Hz".
pub fn hz(v: f64) -> String {
    let trim = |v: f64, n: usize| {
        let s = format!("{v:.n$}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if v >= 1000.0 {
        format!(
            "{} kHz",
            trim(v / 1000.0, if v >= 10_000.0 { 1 } else { 2 })
        )
    } else {
        format!("{v:.0} Hz")
    }
}

fn hz_label(f: f64) -> String {
    if f >= 1000.0 {
        format!("{}k", f / 1000.0)
    } else {
        format!("{f}")
    }
}

fn signed(v: f64) -> String {
    if v > 0.0 {
        format!("+{v}")
    } else {
        format!("{v}")
    }
}

fn eq_x(p: Rect, f: f64) -> f32 {
    p.min.x + x_of(f) as f32 * p.width()
}

fn eq_y(p: Rect, db: f64) -> f32 {
    p.min.y + ((24.0 - db.clamp(-30.0, 30.0)) / 48.0) as f32 * p.height()
}

fn white(alpha: u8) -> Color32 {
    Color32::from_white_alpha(alpha)
}

fn node(g: &mut Page, at: Pos2, half: f32, on: bool, held: bool, lit: Color32) {
    let b = Rect::from_center_size(at, vec2(half * 2.0, half * 2.0));
    let (fill, line) = match (held, on) {
        (true, _) => (lit, Color32::from_rgb(14, 14, 16)),
        (_, true) => (Color32::WHITE, Color32::from_rgb(14, 14, 16)),
        _ => (Color32::TRANSPARENT, white(153)),
    };
    g.boxed(b, fill, line, 0.0);
}

/// Draws the graph of the effect, when it has one. The height below it.
pub fn draw(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    match c.info.id.as_str() {
        EQ => eq(g, c, x, y, w),
        DYNAMICS => dynamics(g, c, x, y, w),
        PHASE => phases(g, c, x, y, w),
        id if GRAPHED.contains(&id) => plain(g, c, x, y, w),
        _ => y,
    }
}

fn eq(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    let p = r(x + 6.0, y + 8.0, x + w - 34.0, y + 212.0);
    g.boxed(p, GROUND, BORDER, 0.0);
    g.hit(p, Act::Still);
    let levels = &c.win.graph.levels;
    if levels.len() > 1 {
        let of = |(n, l): (usize, &f32)| {
            let share = n as f32 / (levels.len() - 1) as f32;
            let down = (-l.clamp(-96.0, 0.0)) / 96.0;
            pos2(p.min.x + share * p.width(), p.min.y + down * p.height())
        };
        let pts: Vec<Pos2> = levels.iter().enumerate().map(of).collect();
        g.draw.push(crate::fx_window::Draw::Area(
            pts.clone(),
            p.max.y,
            ACCENT.gamma_multiply(0.35),
        ));
        g.path(pts, ACCENT.gamma_multiply(0.7), 0.8);
    }
    for f in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0,
    ] {
        let at = eq_x(p, f);
        let major = matches!(f as u32, 100 | 1000 | 10_000);
        g.line(
            pos2(at, p.min.y),
            pos2(at, p.max.y),
            white(if major { 31 } else { 15 }),
            1.0,
        );
        g.mid(at, y + 222.0, &hz_label(f), TINY, TEXT_FAINT);
    }
    for d in [24.0, 12.0, 0.0, -12.0, -24.0] {
        let at = eq_y(p, d);
        let c = white(if d == 0.0 { 64 } else { 15 });
        g.line(pos2(p.min.x, at), pos2(p.max.x, at), c, 1.0);
        g.text(
            pos2(p.max.x + 4.0, at),
            Align2::LEFT_CENTER,
            &signed(d),
            TINY,
            TEXT_FAINT,
        );
    }
    g.text(
        pos2(p.max.x + 8.0, y + 222.0),
        Align2::LEFT_CENTER,
        "dB",
        TINY,
        TEXT_FAINT,
    );
    let curve = &c.win.graph.curve;
    let pts = curve.iter().map(|(f, db)| pos2(eq_x(p, *f), eq_y(p, *db)));
    g.path(pts.collect(), BLUE, 2.0);
    for (n, b) in bands(c).iter().enumerate() {
        let f = c.value(&b.freq);
        let at = pos2(
            eq_x(p, f),
            eq_y(p, b.gain.as_ref().map_or(0.0, |k| c.value(k))),
        );
        let on = b.on.as_ref().is_none_or(|k| c.value(k) >= 0.5);
        let held = matches!(c.held, Some(Grip::Node(i) | Grip::Wide(i)) if i == n);
        if let (Some(q), true) = (&b.q, on) {
            let ends = edges(f, c.value(q)).map(|f| eq_x(p, f));
            g.dashes(
                pos2(ends[0], at.y),
                pos2(ends[1], at.y),
                white(64),
                2.0,
                2.0,
            );
            for e in ends {
                let h = r(e - 2.5, at.y - 6.0, e + 2.5, at.y + 6.0);
                let hot = held || c.pointer.is_some_and(|p| h.expand(2.0).contains(p));
                g.boxed(
                    h,
                    white(if hot { 255 } else { 140 }),
                    Color32::TRANSPARENT,
                    0.0,
                );
                g.hit(h.expand(2.0), Act::Graph(Grip::Wide(n), p));
            }
        }
        node(g, at, 5.0, on, held, BLUE);
        g.strong(
            at + vec2(0.0, -12.0),
            Align2::CENTER_CENTER,
            &b.label,
            10.0,
            Color32::WHITE,
        );
        let round = Rect::from_center_size(at, vec2(20.0, 20.0));
        g.hit(round, Act::Graph(Grip::Node(n), p));
    }
    y + 239.0
}

/// The response of an effect whose settings are only below it, and the Curve EQ's points.
fn plain(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    let p = r(x, y, x + w, y + 110.0);
    let (top, bottom) = plain_range(c);
    g.boxed(p, SURFACE_0, BORDER, 0.0);
    g.hit(p, Act::Still);
    let px = |f: f64| p.min.x + x_of(f) as f32 * p.width();
    let py = |db: f64| p.min.y + y_of(db, top, bottom) as f32 * p.height();
    for f in [100.0, 1000.0, 10_000.0] {
        g.line(pos2(px(f), p.min.y), pos2(px(f), p.max.y), BORDER, 1.0);
    }
    for d in [12.0, 0.0, -12.0] {
        if d < top && d > bottom {
            let c = if d == 0.0 { BORDER_STRONG } else { BORDER };
            g.line(pos2(p.min.x, py(d)), pos2(p.max.x, py(d)), c, 1.0);
        }
    }
    let curve = &c.win.graph.curve;
    let pts = curve.iter().map(|(f, db)| pos2(px(*f), py(*db)));
    g.path(pts.collect(), ACCENT, 1.5);
    if c.info.id == CURVE_EQ {
        for (n, b) in bands(c).iter().enumerate() {
            let Some(gain) = &b.gain else { continue };
            let at = pos2(px(c.value(&b.freq)), py(c.value(gain)));
            let held = c.held == Some(Grip::Node(n));
            let fill = if held { ACCENT } else { SURFACE_2 };
            g.circle(at, 4.5, fill, ACCENT, 1.5);
            let b = Rect::from_center_size(at, vec2(14.0, 14.0));
            g.hit(b, Act::Graph(Grip::Node(n), p));
        }
    }
    for (share, s, align) in [
        (1.0 / 3.0, "100", Align2::CENTER_CENTER),
        (2.0 / 3.0, "1k", Align2::CENTER_CENTER),
        (0.99, "10k", Align2::RIGHT_CENTER),
    ] {
        let at = pos2(p.min.x + p.width() * share, p.max.y + 10.0);
        g.text(at, align, s, 10.0, TEXT_FAINT);
    }
    y + 128.0
}

fn plain_range(c: &Ctx) -> (f64, f64) {
    let dbs: Vec<f64> = c.win.graph.curve.iter().map(|p| p.1).collect();
    let gains: Vec<(f64, f64)> = c
        .info
        .params
        .iter()
        .filter(|p| p.rule.unit.as_deref() == Some("dB") && !p.hidden)
        .map(|p| (p.rule.min, p.rule.max))
        .collect();
    range(&dbs, &gains)
}

// ---- the Dynamics Curve ----

/// Where each point starts: on a straight line, so a new effect changes nothing.
const START: [f64; 8] = [-60.0, 0.0, -40.0, -30.0, -20.0, -10.0, -5.0, -80.0];

fn in_key(i: usize) -> String {
    format!("p{}_in", i + 1)
}

fn out_key(i: usize) -> String {
    format!("p{}_out", i + 1)
}

fn raw(c: &Ctx, key: &str, usual: f64) -> f64 {
    c.slot()["params"][key].as_f64().unwrap_or(usual)
}

fn level_count(c: &Ctx) -> usize {
    raw(c, "points", 2.0).round().clamp(2.0, 8.0) as usize
}

/// The points in use, lowest input first: which one, its input and its output.
fn level_points(c: &Ctx) -> Vec<(usize, f64, f64)> {
    let mut all: Vec<_> = (0..level_count(c))
        .map(|i| {
            let (a, b) = (raw(c, &in_key(i), START[i]), raw(c, &out_key(i), START[i]));
            (i, a, b)
        })
        .collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    all
}

/// Whether a group of dials shows: the points not in use stay out of the way.
pub fn curve_group_shown(effect: &str, c: &Ctx, group: &str) -> bool {
    if effect != DYNAMICS {
        return true;
    }
    let n = group
        .strip_prefix("Point ")
        .and_then(|n| n.parse::<usize>().ok());
    n.is_none_or(|n| n <= level_count(c))
}

/// The level that comes out for each level that goes in, corners rounded as the effect does.
fn level_curve(pts: &[(usize, f64, f64)], knee: f64) -> impl Fn(f64) -> f64 {
    let pts: Vec<(f32, f32)> = pts.iter().map(|p| (p.1 as f32, p.2 as f32)).collect();
    let half = (knee / 0.25 / 2.0).round() as i32;
    move |x| {
        let at = |j: i32| {
            let x = (x + f64::from(j) * 0.25) as f32;
            f64::from(crate::dsp::effects::curve_dynamics::curve_linear(&pts, x))
        };
        (-half..=half).map(at).sum::<f64>() / f64::from(2 * half + 1)
    }
}

fn dyn_x(p: Rect, db: f64) -> f32 {
    p.min.x + ((db.clamp(-100.0, 0.0) + 100.0) / 100.0) as f32 * p.width()
}

fn dyn_y(p: Rect, db: f64) -> f32 {
    p.min.y + ((12.0 - db.clamp(-100.0, 12.0)) / 112.0) as f32 * p.height()
}

fn dynamics(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    let p = r(x + 30.0, y + 8.0, x + w - 10.0, y + 280.0);
    g.boxed(p, GROUND, BORDER, 0.0);
    g.hit(p, Act::Graph(Grip::Ground, p));
    for d in [-100.0, -80.0, -60.0, -40.0, -20.0, 0.0] {
        let (ax, ay) = (dyn_x(p, d), dyn_y(p, d));
        g.line(pos2(ax, p.min.y), pos2(ax, p.max.y), white(20), 1.0);
        g.line(pos2(p.min.x, ay), pos2(p.max.x, ay), white(20), 1.0);
        let s = format!("{d}");
        g.mid(ax, y + 291.0, &s, TINY, TEXT_FAINT);
        g.text(
            pos2(p.min.x - 4.0, ay),
            Align2::RIGHT_CENTER,
            &s,
            TINY,
            TEXT_FAINT,
        );
    }
    let ends = [-100.0, 0.0].map(|d| pos2(dyn_x(p, d), dyn_y(p, d)));
    g.dashes(ends[0], ends[1], white(71), 4.0, 4.0);
    let pts = level_points(c);
    let out = level_curve(&pts, raw(c, "knee", 0.0));
    let line = (0..=200).map(|n| {
        let i = -100.0 + f64::from(n) / 2.0;
        pos2(dyn_x(p, i), dyn_y(p, out(i)))
    });
    g.path(line.collect(), ORANGE, 2.0);
    for (n, i, o) in pts {
        let at = pos2(dyn_x(p, i), dyn_y(p, o));
        node(g, at, 4.0, true, c.held == Some(Grip::Node(n)), ORANGE);
        let b = Rect::from_center_size(at, vec2(18.0, 18.0));
        g.hit(b, Act::Graph(Grip::Node(n), p));
    }
    g.button(r(x, y + 300.0, x + 46.0, y + 320.0), "Reset", true, "reset");
    g.text(
        pos2(x + 54.0, y + 310.0),
        Align2::LEFT_CENTER,
        "Drag a point. Click to add. Double-click a point to remove it.",
        SMALL_HINT,
        TEXT_FAINT,
    );
    y + 329.0
}

const SMALL_HINT: f32 = 11.0;

// ---- the Phase Curve ----

const LOW: f64 = 10.0;
const HIGH: f64 = 24_000.0;

fn ph_x(p: Rect, f: f64) -> f32 {
    p.min.x + ((f.clamp(LOW, HIGH) / LOW).ln() / (HIGH / LOW).ln()) as f32 * p.width()
}

fn ph_y(p: Rect, deg: f64, most: f64) -> f32 {
    p.min.y + ((most - deg) / (2.0 * most)) as f32 * p.height()
}

fn phases(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    let p = r(x + 6.0, y + 8.0, x + w - 40.0, y + 202.0);
    let slot = c.slot();
    let most = phase::range_of(&slot);
    g.boxed(p, GROUND, BORDER, 0.0);
    g.hit(p, Act::Graph(Grip::Ground, p));
    for f in [10.0, 30.0, 100.0, 300.0, 1000.0, 3000.0, 10_000.0] {
        let at = ph_x(p, f);
        g.line(pos2(at, p.min.y), pos2(at, p.max.y), white(20), 1.0);
        g.mid(at, y + 212.0, &hz_label(f), TINY, TEXT_FAINT);
    }
    for k in [1.0, 0.5, 0.0, -0.5, -1.0] {
        let d = most * k;
        let at = ph_y(p, d, most);
        let c = white(if d == 0.0 { 71 } else { 20 });
        g.line(pos2(p.min.x, at), pos2(p.max.x, at), c, 1.0);
        g.text(
            pos2(p.max.x + 4.0, at),
            Align2::LEFT_CENTER,
            &format!("{}\u{b0}", signed(d)),
            TINY,
            TEXT_FAINT,
        );
    }
    let pts = phase::curve_points(&slot);
    let smooth = raw(c, "spline", 1.0) >= 0.5;
    let line = (0..=200).map(|n| {
        let f = LOW * (HIGH / LOW).powf(f64::from(n) / 200.0);
        pos2(ph_x(p, f), ph_y(p, phase::curve_at(&pts, smooth, f), most))
    });
    g.path(line.collect(), BLUE, 2.0);
    for q in pts {
        let at = pos2(ph_x(p, q.hz), ph_y(p, q.deg, most));
        let held = c.held == Some(Grip::Node(q.index));
        node(g, at, 4.0, true, held, BLUE);
        let b = Rect::from_center_size(at, vec2(18.0, 18.0));
        g.hit(b, Act::Graph(Grip::Node(q.index), p));
    }
    g.button(r(x, y + 219.0, x + 46.0, y + 239.0), "Reset", true, "reset");
    y + 248.0
}

// ---- what is done on them ----

/// Effects whose points are added and taken away.
pub fn curved(effect: &str) -> bool {
    matches!(effect, DYNAMICS | PHASE)
}

fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// What a thing on a graph dragged to `at` changes.
pub fn moved(c: &Ctx, grip: Grip, p: Rect, at: Pos2) -> Option<Change> {
    let across = f64::from((at.x - p.min.x) / p.width());
    let down = f64::from((at.y - p.min.y) / p.height());
    match (c.info.id.as_str(), grip) {
        (EQ, Grip::Node(n)) => {
            let b = bands(c).into_iter().nth(n)?;
            let mut out = vec![(b.freq, freq_at(across))];
            if let Some(k) = b.gain {
                out.push((k, tenth(24.0 - down * 48.0)));
            }
            Some((out, format!("{} Point", b.name)))
        }
        (EQ, Grip::Wide(n)) => {
            let b = bands(c).into_iter().nth(n)?;
            let from = c.value(&b.freq).max(1.0);
            let far = 2.0 * (freq_at(across).max(1.0) / from).log2().abs();
            let q = (q_of(far) * 100.0).round() / 100.0;
            Some((vec![(b.q?, q)], format!("{} Width", b.name)))
        }
        (CURVE_EQ, Grip::Node(n)) => {
            let b = bands(c).into_iter().nth(n)?;
            let (top, bottom) = plain_range(c);
            let out = vec![
                (b.freq, freq_at(across)),
                (b.gain?, db_at(down, top, bottom)),
            ];
            Some((out, format!("{} Point", c.info.name)))
        }
        (DYNAMICS, Grip::Node(n)) => {
            let (i, o) = levels_at(across, down);
            let out = vec![(in_key(n), i), (out_key(n), o)];
            Some((out, format!("Curve Point {}", n + 1)))
        }
        (PHASE, Grip::Node(n)) => {
            let (f, deg) = phase_at(c, across, down);
            let out = vec![(phase::freq_key(n), f), (phase::phase_key(n), deg)];
            Some((out, format!("Phase Point {}", n + 1)))
        }
        _ => crate::fx_faces::moved(c, grip, across, down),
    }
}

fn levels_at(across: f64, down: f64) -> (f64, f64) {
    (
        tenth(-100.0 + across.clamp(0.0, 1.0) * 100.0),
        tenth(12.0 - down.clamp(0.0, 1.0) * 112.0),
    )
}

fn phase_at(c: &Ctx, across: f64, down: f64) -> (f64, f64) {
    let most = phase::range_of(&c.slot());
    (
        tenth(LOW * (HIGH / LOW).powf(across.clamp(0.0, 1.0))),
        tenth((most - down * 2.0 * most).clamp(-most, most)),
    )
}

fn listed(m: serde_json::Map<String, serde_json::Value>) -> Vec<(String, f64)> {
    m.into_iter()
        .filter_map(|(k, v)| Some((k, v.as_f64()?)))
        .collect()
}

/// A press on the empty graph puts a point there.
pub fn add(c: &Ctx, p: Rect, at: Pos2) -> Option<Change> {
    let across = f64::from((at.x - p.min.x) / p.width());
    let down = f64::from((at.y - p.min.y) / p.height());
    if c.info.id == PHASE {
        let (f, deg) = phase_at(c, across, down);
        let m = phase::add_point(&c.slot(), f, deg)?;
        return Some((listed(m), "Add Phase Point".into()));
    }
    let n = level_count(c);
    if c.info.id != DYNAMICS || n >= START.len() {
        return None;
    }
    let (i, o) = levels_at(across, down);
    let out = vec![
        ("points".into(), n as f64 + 1.0),
        (in_key(n), i),
        (out_key(n), o),
    ];
    Some((out, "Add Curve Point".into()))
}

/// A double press: a filter goes on or off, a curve's point goes away.
pub fn toggled(c: &Ctx, grip: Grip) -> Option<Change> {
    let Grip::Node(n) = grip else { return None };
    match c.info.id.as_str() {
        SHAPED => Some(crate::fx_noise::toggled(c, n)),
        EQ => {
            let b = bands(c).into_iter().nth(n)?;
            let key = b.on?;
            let on = c.value(&key) >= 0.5;
            let label = format!("{} {}", b.name, if on { "Off" } else { "On" });
            Some((vec![(key, f64::from(!on))], label))
        }
        PHASE => {
            let m = phase::remove_point(&c.slot(), n)?;
            Some((listed(m), "Remove Phase Point".into()))
        }
        DYNAMICS => {
            let count = level_count(c);
            if count <= 2 || n >= count {
                return None;
            }
            let last = count - 1;
            let mut out = vec![("points".to_string(), last as f64)];
            if n != last {
                out.push((in_key(n), raw(c, &in_key(last), START[last])));
                out.push((out_key(n), raw(c, &out_key(last), START[last])));
            }
            Some((out, "Remove Curve Point".into()))
        }
        _ => None,
    }
}

/// The wheel over a band's node makes it narrower or wider.
pub fn wheeled(c: &Ctx, grip: Grip, lines: f32) -> Option<Change> {
    let by = if lines > 0.0 { 1.15 } else { 1.0 / 1.15 };
    let n = match (c.info.id.as_str(), grip) {
        (SHAPED, Grip::Node(n)) => return Some(crate::fx_noise::wheeled(c, n, by)),
        (EQ, Grip::Node(n)) => n,
        _ => return None,
    };
    let b = bands(c).into_iter().nth(n)?;
    let key = b.q?;
    let q = (c.value(&key) * by * 100.0).round() / 100.0;
    Some((vec![(key, q)], format!("{} Width", b.name)))
}

/// The curve as it was new.
pub fn reset(c: &Ctx) -> Option<Change> {
    let to = |all: &[(&str, f64)]| all.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    match c.info.id.as_str() {
        DYNAMICS => Some((
            to(&[
                ("points", 2.0),
                ("p1_in", -60.0),
                ("p1_out", -60.0),
                ("p2_in", 0.0),
                ("p2_out", 0.0),
                ("knee", 0.0),
            ]),
            "Reset Dynamics Curve".into(),
        )),
        PHASE => Some((
            to(&[
                ("points", 2.0),
                ("p1_freq", 20.0),
                ("p1_phase", 0.0),
                ("p2_freq", 20_000.0),
                ("p2_phase", 0.0),
            ]),
            "Reset Phase Curve".into(),
        )),
        _ => None,
    }
}

/// What the thing held, or under the pointer, is at.
pub fn tips(g: &mut Page, c: &Ctx) {
    let under = c.pointer.and_then(|p| g.find(p).cloned());
    let (n, p) = match (c.held, under) {
        (Some(Grip::Node(n) | Grip::Wide(n)), Some(Act::Graph(_, p))) => (n, p),
        (None, Some(Act::Graph(Grip::Node(n) | Grip::Wide(n), p))) => (n, p),
        _ => return,
    };
    let (at, text) = match c.info.id.as_str() {
        SHAPED => crate::fx_noise::tip(c, n, p),
        EQ => {
            let Some(b) = bands(c).into_iter().nth(n) else {
                return;
            };
            let f = c.value(&b.freq);
            let mut parts = vec![b.name.clone(), hz(f)];
            let gain = b.gain.as_ref().map(|k| c.value(k));
            if let Some(v) = gain {
                parts.push(format!("{}{v:.1} dB", if v > 0.0 { "+" } else { "" }));
            }
            if let Some(k) = &b.q {
                parts.push(format!("Q {:.2}", c.value(k)));
            }
            if b.on.as_ref().is_some_and(|k| c.value(k) < 0.5) {
                parts.push("off".into());
            }
            let at = pos2(eq_x(p, f) - 60.0, eq_y(p, gain.unwrap_or(0.0)) - 30.0);
            (at, parts.join(" \u{b7} "))
        }
        DYNAMICS => {
            let Some((_, i, o)) = level_points(c).into_iter().find(|q| q.0 == n) else {
                return;
            };
            let at = pos2(dyn_x(p, i) + 8.0, dyn_y(p, o) - 28.0);
            (at, format!("in {i:.1} dB \u{b7} out {o:.1} dB"))
        }
        PHASE => {
            let slot = c.slot();
            let pts = phase::curve_points(&slot);
            let Some(q) = pts.iter().find(|q| q.index == n) else {
                return;
            };
            let at = pos2(
                ph_x(p, q.hz) - 50.0,
                ph_y(p, q.deg, phase::range_of(&slot)) - 28.0,
            );
            let sign = if q.deg > 0.0 { "+" } else { "" };
            (at, format!("{} \u{b7} {sign}{:.1}\u{b0}", hz(q.hz), q.deg))
        }
        _ => return,
    };
    let w = crate::form::measure(&text, FONT_SIZE_SMALL, false) + 14.0;
    let x =
        at.x.clamp(g.win.min.x + 8.0, (g.win.max.x - w - 8.0).max(g.win.min.x));
    let y = at.y.max(p.min.y - 6.0);
    let b = r(x, y, x + w, y + 20.0);
    g.boxed(b, SURFACE_2, BORDER_STRONG, 2.0);
    g.mid(b.center().x, b.center().y, &text, FONT_SIZE_SMALL, TEXT);
}

impl View {
    /// Starts what the open graph needs and takes in what is done. True while something is coming.
    pub(crate) fn fx_graph_tick(&mut self) -> bool {
        let Some(id) = self.fx.as_ref().map(|f| f.slot) else {
            return false;
        };
        let Some(at) = self.fx_spot(id) else {
            return false;
        };
        let Some(mut slot) = self.fx_chain(at).0.into_iter().nth(at.row) else {
            return false;
        };
        let (playing, playhead) = (self.playing, self.playhead);
        let edits = self.master.markers.len() + self.tracks.len();
        let Some(f) = &mut self.fx else { return false };
        slot.params.extend(f.draft.clone());
        let mut waits = false;
        let vox = crate::dsp::effects::vocal::VOCAL;
        let own = slot.effect == SHAPED || slot.effect == vox;
        if own || GRAPHED.contains(&slot.effect.as_str()) {
            let k = &mut f.graph;
            if let Some((of, rx)) = &k.coming {
                match rx.try_recv() {
                    Ok(lines) => {
                        ((k.curve, k.print), k.of) = (lines, of.clone());
                        k.coming = None;
                    }
                    Err(TryRecvError::Empty) => waits = true,
                    Err(_) => k.coming = None,
                }
            }
            let now = stamp(&slot.effect, &slot.params);
            if k.coming.is_none() && k.of != now {
                let (tx, rx) = std::sync::mpsc::channel();
                let points = if slot.effect == EQ { 240 } else { 160 };
                let s = slot.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(match s.effect.as_str() {
                        SHAPED => crate::fx_noise::curves(&s),
                        e if e == vox => (tone(&s), Vec::new()),
                        _ => (response(&s, points), Vec::new()),
                    });
                });
                k.coming = Some((now, rx));
                waits = true;
            }
        }
        let behind = slot.effect == EQ || slot.effect == SHAPED;
        if !behind {
            return waits;
        }
        if let Some(rx) = &f.graph.levels_coming {
            match rx.try_recv() {
                Ok(l) => {
                    f.graph.levels = l;
                    f.graph.levels_coming = None;
                }
                Err(TryRecvError::Empty) => return true,
                Err(_) => f.graph.levels_coming = None,
            }
        }
        if playing {
            let old = f
                .graph
                .heard
                .is_none_or(|t| t.elapsed() > Duration::from_millis(45));
            if old {
                f.graph.heard = Some(Instant::now());
                f.graph.stood = None;
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    use crate::engine::scope::{latest, rate, spectrum};
                    let _ = tx.send(spectrum(&latest(4096), rate(), POINTS));
                });
                f.graph.levels_coming = Some(rx);
            }
            return true;
        }
        if f.graph.stood == Some((playhead, edits)) {
            return waits;
        }
        f.graph.stood = Some((playhead, edits));
        let shaped = slot.effect == SHAPED;
        let rate = self.output_rate().unwrap_or(48_000);
        let sources = self.sources(rate);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // The learned noise is lined up with a spectrum of its own size.
            let long = if shaped { SCOPE } else { 8192 };
            let end = (f64::from(playhead) * f64::from(rate)) as u64;
            let mut buf = vec![0.0f32; long * 2];
            let from = end.saturating_sub(long as u64);
            crate::sound::mix_into(&sources, from, &mut buf, &mut Vec::new(), false);
            let frames: Vec<[f32; 2]> = buf.as_chunks::<2>().0.to_vec();
            let _ = tx.send(crate::engine::scope::spectrum(&frames, rate, POINTS));
        });
        if let Some(f) = &mut self.fx {
            f.graph.levels_coming = Some(rx);
        }
        true
    }
}

fn stamp(effect: &str, params: &BTreeMap<String, f64>) -> String {
    format!("{effect}{params:?}")
}
