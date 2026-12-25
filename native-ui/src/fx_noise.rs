// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Shaped Noise Reducer on its graph: the sound, the learned noise and the threshold, which is
//! shaped by five nodes. What lies under the threshold is turned down.

use egui::{pos2, vec2, Align2, Color32, Pos2, Rect};

use crate::fx_window::{Act, Change, Ctx, Grip, Page, SMALL};
use crate::graph::{freq_at, x_of};
use crate::multitrack::Slot;
use crate::shell::r;
use crate::theme::*;

pub const SHAPED: &str = "altaudio.shaped_noise";
/// The spectrum the learned noise is lined up with.
pub const SCOPE: usize = 4096;
const DEEP: f64 = 120.0;
const AMBER: Color32 = Color32::from_rgb(240, 160, 64);
const INK: Color32 = Color32::from_rgb(16, 16, 18);
const PRINT: Color32 = Color32::from_rgb(214, 214, 219);
const TINY: f32 = 9.0;

type Line = Vec<(f64, f64)>;

/// The threshold and the learned noise, in dB at frequencies.
pub fn curves(slot: &Slot) -> (Line, Line) {
    use crate::dsp::effects::{info, shaped, Params};
    let Some(i) = info(SHAPED) else {
        return Default::default();
    };
    let p = Params::resolve(&i, &slot.params);
    let (print, over) = shaped::curves(&p, 48_000, 200, SCOPE);
    let pairs = |l: Vec<[f64; 2]>| l.into_iter().map(|[f, db]| (f, db)).collect();
    (pairs(over), pairs(print))
}

fn key(n: usize, what: &str) -> String {
    format!("s{}_{what}", n + 1)
}

fn px(p: Rect, f: f64) -> f32 {
    p.min.x + p.width() * x_of(f) as f32
}

fn py(p: Rect, db: f64) -> f32 {
    p.min.y + p.height() * (-db.clamp(-DEEP, 0.0) / DEEP) as f32
}

fn line(p: Rect, l: &[(f64, f64)]) -> Vec<Pos2> {
    l.iter()
        .map(|(f, db)| pos2(px(p, *f), py(p, *db)))
        .collect()
}

/// The threshold at `f`.
fn over(c: &Ctx, f: f64) -> f64 {
    let far = |q: &(f64, f64)| (q.0 / f).ln().abs();
    let all = c.win.graph.curve.iter();
    all.min_by(|a, b| far(a).total_cmp(&far(b)))
        .map_or(-60.0, |q| q.1)
}

fn mark(c: &Ctx, n: usize) -> String {
    match c.value(&key(n, "kind")).round() as i32 {
        1 => "L".into(),
        2 => "H".into(),
        _ => format!("{}", n + 1),
    }
}

pub fn draw(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    // The two faders.
    let b = r(x, y, x + 136.0, y + 240.0);
    g.boxed(b, Color32::from_black_alpha(46), BORDER, 3.0);
    crate::fx_dressed::fader(g, c, x + 35.0, y + 5.0, 178.0, "threshold");
    crate::fx_dressed::fader(g, c, x + 101.0, y + 5.0, 178.0, "reduction");
    graph(g, c, r(x + 146.0, y + 8.0, x + w - 34.0, y + 222.0));
    let mut y = y + 246.0;
    // The settings of one node.
    let n = c.win.band.min(4);
    let wells = Color32::from_black_alpha(46);
    g.boxed(r(x, y, x + w, y + 49.0), wells, BORDER, 3.0);
    let (top, foot) = (y + 23.0, y + 43.0);
    for i in 0..5 {
        let q = r(
            x + 7.0 + 24.0 * i as f32,
            top,
            x + 31.0 + 24.0 * i as f32,
            foot,
        );
        let off = c.value(&key(i, "on")) < 0.5;
        pick(g, q, &mark(c, i), i == n, off, &format!("band:{i}"));
    }
    let on = c.value(&key(n, "on")) >= 0.5;
    let q = r(x + 137.0, top, x + 165.0, foot);
    c.switch(g, q, if on { "On" } else { "Off" }, on, &key(n, "on"));
    let name = |g: &mut Page, q: Rect, s: &str| {
        g.mid(q.center().x, q.min.y - 11.0, s, SMALL, TEXT_DIM);
    };
    let kind = key(n, "kind");
    let q = r(x + 174.0, top, x + 243.0, foot);
    name(g, q, "Shape");
    let shown = c.info.param(&kind).map(|p| p.shown(c.value(&kind)));
    g.pick(q, &shown.unwrap_or_default(), Act::List(kind));
    for (i, (what, s)) in [("gain", "Gain"), ("freq", "Frequency"), ("q", "Q")]
        .into_iter()
        .enumerate()
    {
        let left = x + 252.0 + 74.0 * i as f32;
        let q = r(left, top, left + 64.0, foot);
        name(g, q, s);
        c.field(g, q, &key(n, what));
    }
    y += 55.0;
    g.boxed(r(x, y, x + w, y + 49.0), wells, BORDER, 3.0);
    let (top, foot) = (y + 23.0, y + 43.0);
    for (i, (k, s)) in [
        ("attack", "Attack"),
        ("release", "Release"),
        ("knee", "Knee"),
    ]
    .into_iter()
    .enumerate()
    {
        let left = x + 7.0 + 74.0 * i as f32;
        let q = r(left, top, left + 64.0, foot);
        name(g, q, s);
        c.field(g, q, k);
    }
    let q = r(x + 229.0, top, x + 293.0, foot);
    name(g, q, "Print");
    c.switch(g, q, "Adaptive", c.value("adaptive") >= 0.5, "adaptive");
    let q = r(x + 303.0, top, x + 401.0, foot);
    name(g, q, "Listen to");
    let removed = c.value("monitor").round() == 1.0;
    let half = q.min.x + 42.0;
    pick(
        g,
        r(q.min.x, top, half, foot),
        "Audio",
        !removed,
        false,
        "set:monitor:0",
    );
    pick(
        g,
        r(half, top, q.max.x, foot),
        "Removed",
        removed,
        false,
        "set:monitor:1",
    );
    y + 55.0
}

/// One of a few buttons side by side, of which one is chosen.
fn pick(g: &mut Page, b: Rect, label: &str, on: bool, faint: bool, act: &str) {
    if on {
        g.boxed(b, AMBER, AMBER, 0.0);
        g.strong(b.center(), Align2::CENTER_CENTER, label, SMALL, INK);
    } else {
        g.boxed(b, SURFACE_3, BORDER_STRONG, 0.0);
        let c = if faint { TEXT_FAINT } else { TEXT_DIM };
        g.mid(b.center().x, b.center().y, label, SMALL, c);
    }
    g.hit(b, Act::Do(act.into()));
}

fn graph(g: &mut Page, c: &Ctx, p: Rect) {
    g.boxed(p, Color32::from_rgb(11, 11, 14), BORDER, 0.0);
    g.hit(p, Act::Still);
    let k = &c.win.graph;
    if k.levels.len() > 1 {
        let last = (k.levels.len() - 1) as f64;
        let pts: Vec<Pos2> = k
            .levels
            .iter()
            .enumerate()
            .map(|(n, l)| {
                let f = 20.0 * 1000f64.powf(n as f64 / last);
                pos2(px(p, f), py(p, f64::from(*l)))
            })
            .collect();
        g.area(pts.clone(), p.max.y, ACCENT.gamma_multiply(0.3));
        g.path(pts, ACCENT.gamma_multiply(0.6), 0.8);
    }
    for f in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0,
    ] {
        let x = px(p, f);
        let main = [100.0, 1000.0, 10_000.0].contains(&f);
        let a = if main { 31 } else { 15 };
        g.line(
            pos2(x, p.min.y),
            pos2(x, p.max.y),
            Color32::from_white_alpha(a),
            1.0,
        );
        let s = if f >= 1000.0 {
            format!("{}k", f / 1000.0)
        } else {
            format!("{f}")
        };
        g.mid(x, p.max.y + 10.0, &s, TINY, TEXT_FAINT);
    }
    for n in 0..7 {
        let db = f64::from(n) * -20.0 + 0.0;
        let y = py(p, db);
        g.line(
            pos2(p.min.x, y),
            pos2(p.max.x, y),
            Color32::from_white_alpha(15),
            1.0,
        );
        let at = pos2(p.max.x + 4.0, y);
        g.text(at, Align2::LEFT_CENTER, &format!("{db}"), TINY, TEXT_FAINT);
    }
    if k.print.len() > 1 {
        g.path(line(p, &k.print), PRINT, 1.4);
    }
    if k.curve.len() > 1 {
        g.path(line(p, &k.curve), AMBER, 2.0);
    }
    for (n, (s, tint, high)) in [
        ("Sound", ACCENT.gamma_multiply(0.45), 8.0),
        ("Learned noise", PRINT, 3.0),
        ("Threshold", AMBER, 3.0),
    ]
    .into_iter()
    .enumerate()
    {
        let y = p.max.y - 37.0 + 12.0 * n as f32;
        let at = pos2(p.min.x + 12.0, y);
        let b = Rect::from_center_size(at, vec2(8.0, high));
        g.boxed(b, tint, Color32::TRANSPARENT, 0.0);
        let at = pos2(p.min.x + 20.0, y);
        g.text(at, Align2::LEFT_CENTER, s, TINY, TEXT_DIM);
    }
    for n in 0..5 {
        let f = c.value(&key(n, "freq"));
        let at = pos2(px(p, f), py(p, over(c, f)));
        let on = c.value(&key(n, "on")) >= 0.5;
        let held = c.held == Some(Grip::Node(n));
        let (fill, rim, ink) = match (on, held) {
            (true, true) => (Color32::from_rgb(255, 210, 138), INK, INK),
            (true, _) => (AMBER, INK, INK),
            _ => (Color32::TRANSPARENT, AMBER.gamma_multiply(0.8), AMBER),
        };
        g.circle(at, 6.0, fill, rim, 1.0);
        g.strong(at, Align2::CENTER_CENTER, &mark(c, n), TINY, ink);
        let b = Rect::from_center_size(at, vec2(20.0, 20.0));
        g.hit(b, Act::Graph(Grip::Node(n), p));
    }
}

/// Where a node that is taken hold of starts from: its gain, and how far down the graph it is.
pub fn start(c: &Ctx, grip: Grip, p: Rect, at: Pos2) -> Option<(f64, f64)> {
    let (SHAPED, Grip::Node(n)) = (c.info.id.as_str(), grip) else {
        return None;
    };
    let down = f64::from((at.y - p.min.y) / p.height());
    Some((c.value(&key(n, "gain")), down))
}

pub fn moved(c: &Ctx, grip: Grip, across: f64, down: f64) -> Option<Change> {
    let (Grip::Node(n), Some((gain, from))) = (grip, c.win.from) else {
        return None;
    };
    let gain = ((gain + (from - down) * DEEP) * 10.0).round() / 10.0;
    let out = vec![
        (key(n, "freq"), freq_at(across).round()),
        (key(n, "gain"), gain),
    ];
    Some((out, format!("Noise Shape {}", n + 1)))
}

pub fn toggled(c: &Ctx, n: usize) -> Change {
    let on = c.value(&key(n, "on")) >= 0.5;
    let label = format!("Noise Shape {} {}", n + 1, if on { "Off" } else { "On" });
    (vec![(key(n, "on"), f64::from(!on))], label)
}

pub fn wheeled(c: &Ctx, n: usize, by: f64) -> Change {
    let q = (c.value(&key(n, "q")) * by * 100.0).round() / 100.0;
    (
        vec![(key(n, "q"), q)],
        format!("Noise Shape {} Width", n + 1),
    )
}

/// Where the hint of a node goes, and its words.
pub fn tip(c: &Ctx, n: usize, p: Rect) -> (Pos2, String) {
    let f = c.value(&key(n, "freq"));
    let v = c.value(&key(n, "gain"));
    let kind = c.value(&key(n, "kind")).round() as usize;
    let mut parts = vec![
        ["Bell", "Low shelf", "High shelf"]
            .get(kind)
            .unwrap_or(&"Band")
            .to_string(),
        crate::fx_graphs::hz(f),
        format!("{}{v:.1} dB", if v > 0.0 { "+" } else { "" }),
    ];
    if kind == 0 {
        parts.push(format!("Q {:.2}", c.value(&key(n, "q"))));
    }
    if c.value(&key(n, "on")) < 0.5 {
        parts.push("off".into());
    }
    let at = pos2(px(p, f) - 60.0, py(p, over(c, f)) - 34.0);
    (at, parts.join(" \u{b7} "))
}
