// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Effects with a window of their own making: Dynamics and the Speech Leveler.

use egui::{pos2, vec2, Align2, Pos2, Rect};

use crate::dynamics_curve::{curve_points, ratio_from_slope, transfer, Curve};
use crate::fx_window::{Act, Change, Ctx, Grip, Page, SMALL};
use crate::multitrack::Slot;
use crate::shell::r;
use crate::theme::*;

/// Draws the effect's own face. The height below it, or None when it has none.
pub fn draw(g: &mut Page, c: &Ctx, slot: &Slot, x: f32, y: f32, w: f32) -> Option<f32> {
    match c.info.id.as_str() {
        "altaudio.dynamics" => Some(dynamics(g, c, x, y, w)),
        "altaudio.speech_leveler" => Some(leveler(g, c, x, y, w)),
        crate::fx_noise::SHAPED => Some(crate::fx_noise::draw(g, c, x, y, w)),
        _ => crate::fx_dressed::draw(g, c, slot, x, y, w),
    }
}

/// What a thing on a face's graph changes.
pub fn moved(c: &Ctx, grip: Grip, across: f64, down: f64) -> Option<Change> {
    if c.info.id == crate::fx_noise::SHAPED {
        return crate::fx_noise::moved(c, grip, across, down);
    }
    if c.info.id != "altaudio.dynamics" {
        return None;
    }
    let now = curve(c);
    let tenth = |v: f64| (v * 10.0).round() / 10.0;
    let (key, v) = match grip {
        Grip::Threshold => ("threshold", tenth(-60.0 + across * 60.0)),
        Grip::Ratio => {
            // From where the point at 0 dB in sits above the threshold.
            let over = -now.threshold;
            let out = 24.0 - down * 84.0 - now.makeup;
            let slope = if over > 0.5 {
                (out - now.threshold) / over
            } else {
                1.0
            };
            let p = &c.info.param("ratio")?.rule;
            ("ratio", tenth(ratio_from_slope(slope, p.min, p.max)))
        }
        _ => return None,
    };
    let name = &c.info.param(key)?.name;
    Some((vec![(key.into(), v)], format!("{} {name}", c.info.name)))
}

fn curve(c: &Ctx) -> Curve {
    Curve {
        threshold: c.value("threshold"),
        ratio: c.value("ratio"),
        knee: c.value("knee"),
        makeup: c.value("makeup"),
    }
}

/// A name, a slider and the number at its end.
#[allow(clippy::too_many_arguments)]
fn row(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32, key: &str, label: &str, unit: &str) {
    let Some(p) = c.info.param(key) else { return };
    let size = FONT_SIZE - 1.0;
    g.text(pos2(x, y + 9.0), Align2::LEFT_CENTER, label, size, TEXT_DIM);
    c.slider(g, r(x + 74.0, y, x + w - 66.0, y + 18.0), key);
    let v = c.value(key);
    let shown = if p.rule.step < 1.0 {
        format!("{v:.1}{unit}")
    } else {
        format!("{v:.0}{unit}")
    };
    g.text(
        pos2(x + w, y + 9.0),
        Align2::RIGHT_CENTER,
        &shown,
        size,
        TEXT,
    );
}

fn dynamics(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    let p = r(x, y, x + 200.0, y + 200.0);
    g.boxed(p, SURFACE_0, BORDER, 0.0);
    g.hit(p, Act::Still);
    let px = |db: f64| p.min.x + ((db + 60.0) / 60.0) as f32 * p.width();
    let py = |db: f64| p.min.y + ((24.0 - db.clamp(-60.0, 24.0)) / 84.0) as f32 * p.height();
    for d in [-50.0, -40.0, -30.0, -20.0, -10.0] {
        g.line(pos2(px(d), p.min.y), pos2(px(d), p.max.y), BORDER, 0.5);
        g.line(pos2(p.min.x, py(d)), pos2(p.max.x, py(d)), BORDER, 0.5);
    }
    g.dashes(
        pos2(px(-60.0), py(-60.0)),
        pos2(px(0.0), py(0.0)),
        TEXT_FAINT,
        3.0,
        3.0,
    );
    let now = curve(c);
    let line: Vec<Pos2> = curve_points(&now, -60.0, 0.0, 60)
        .into_iter()
        .map(|(i, o)| pos2(px(i), py(o)))
        .collect();
    g.path(line, ACCENT, 1.6);
    for (grip, i) in [(Grip::Threshold, now.threshold), (Grip::Ratio, 0.0)] {
        let at = pos2(px(i), py(transfer(i, &now)));
        g.circle(at, 5.0, SURFACE_3, ACCENT, 1.5);
        let b = Rect::from_center_size(at, vec2(16.0, 16.0));
        g.hit(b, Act::Graph(grip, p));
    }
    let (left, room) = (x + 212.0, w - 212.0);
    for (n, (key, label, unit)) in [
        ("threshold", "Threshold", " dB"),
        ("ratio", "Ratio", ":1"),
        ("attack", "Attack", " ms"),
        ("release", "Release", " ms"),
        ("knee", "Knee", " dB"),
        ("makeup", "Output gain", " dB"),
    ]
    .into_iter()
    .enumerate()
    {
        row(g, c, left, y + 24.0 * n as f32, room, key, label, unit);
    }
    c.check(g, pos2(left + 7.0, y + 154.0), "Link channels", "linked");
    y + 206.0
}

/// A slider with its name at the left, marks under it and its number at the right.
#[allow(clippy::too_many_arguments)]
fn marked(
    g: &mut Page,
    c: &Ctx,
    x: f32,
    y: f32,
    w: f32,
    key: &str,
    label: &str,
    unit: &str,
    marks: &[f64],
) {
    let Some(p) = c.info.param(key) else { return };
    let size = FONT_SIZE - 1.0;
    let lines = crate::form::wrap(label, size, false, 102.0);
    for (n, l) in lines.iter().enumerate() {
        let up = 7.5 * (lines.len() as f32 - 1.0);
        let at = pos2(x + 102.0, y + 15.0 - up + 15.0 * n as f32);
        g.text(at, Align2::RIGHT_CENTER, l, size, TEXT_DIM);
    }
    let b = r(x + 110.0, y, x + w - 94.0, y + 14.0);
    c.slider(g, b, key);
    let mut last = f32::MIN;
    for m in marks {
        let share = ((m - p.rule.min) / (p.rule.max - p.rule.min)) as f32;
        let at = b.min.x + b.width() * share;
        // Marks that would lie over each other are left out.
        if at - last > 24.0 {
            g.mid(at, y + 25.0, &format!("{m}"), 9.0, TEXT_FAINT);
            last = at;
        }
    }
    let v = c.value(key);
    let shown = if p.rule.step < 1.0 {
        format!("{v:.1}{unit}")
    } else {
        format!("{v:.0}{unit}")
    };
    g.text(
        pos2(x + w, y + 15.0),
        Align2::RIGHT_CENTER,
        &shown,
        size,
        ACCENT,
    );
}

fn leveler(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    let (x, w) = (x + 10.0, w - 20.0);
    let mut y = y + 8.0;
    marked(
        g,
        c,
        x,
        y,
        w,
        "target",
        "Target Volume Level",
        " dB (RMS)",
        &[-40.0, -30.0, -20.0, -10.0],
    );
    y += 39.0;
    marked(
        g,
        c,
        x,
        y,
        w,
        "amount",
        "Leveling Amount",
        " %",
        &[0.0, 50.0, 100.0],
    );
    y += 39.0;
    marked(
        g,
        c,
        x,
        y,
        w,
        "range",
        "Target Dynamic Range",
        " dB",
        &[0.0, 20.0, 40.0, 60.0],
    );
    y += 48.0;
    c.check(
        g,
        pos2(x + w / 2.0 - 50.0, y),
        "Boost Low Signals",
        "boost_low",
    );
    y += 18.0;
    g.line(pos2(x, y), pos2(x + w, y), BORDER, 1.0);
    y += 18.0;
    let open = !c.win.folded;
    let at = pos2(x + 9.0, y);
    let tip = if open {
        [(-3.0, -2.0), (3.0, -2.0), (0.0, 2.5), (-3.0, -2.0)]
    } else {
        [(-2.0, -3.0), (-2.0, 3.0), (2.5, 0.0), (-2.0, -3.0)]
    };
    g.path(tip.map(|(a, b)| at + vec2(a, b)).to_vec(), ACCENT, 1.4);
    let size = FONT_SIZE - 1.0;
    g.text(
        pos2(x + 17.0, y),
        Align2::LEFT_CENTER,
        "Advanced",
        size,
        ACCENT,
    );
    g.hit(r(x, y - 10.0, x + 80.0, y + 10.0), Act::Do("fold".into()));
    y += 18.0;
    if !open {
        return y;
    }
    for (on, name, key, label, unit, marks) in [
        (
            "comp_on",
            "Compressor",
            "comp_thr",
            "Threshold",
            " dB",
            [-9.0, -5.0, -1.0],
        ),
        (
            "gate_on",
            "Noise Gate",
            "gate_off",
            "Noise Offset",
            " dB",
            [0.0, 10.0, 25.0],
        ),
    ] {
        let lit = c.value(on) >= 0.5;
        let b = r(x, y + 7.0, x + w, y + 64.0);
        g.boxed(b, SURFACE_2, BORDER, 3.0);
        let long = crate::form::measure(name, size, false) + 34.0;
        g.boxed(
            r(x + 8.0, y, x + 8.0 + long, y + 14.0),
            SURFACE_2,
            SURFACE_2,
            0.0,
        );
        c.check(g, pos2(x + 20.0, y + 7.0), name, on);
        if !lit {
            g.dim = 0.45;
        }
        let from = g.hits.len();
        marked(g, c, x + 9.0, y + 25.0, w - 18.0, key, label, unit, &marks);
        if !lit {
            g.dim = 1.0;
            for h in &mut g.hits[from..] {
                h.1 = Act::Still;
            }
        }
        y += 72.0;
    }
    let b = r(x, y + 7.0, x + w, y + 174.0);
    g.boxed(b, SURFACE_2, BORDER, 3.0);
    let name = "Limits and timing";
    let long = crate::form::measure(name, size, false) + 8.0;
    g.boxed(
        r(x + 8.0, y, x + 8.0 + long, y + 14.0),
        SURFACE_2,
        SURFACE_2,
        0.0,
    );
    g.text(
        pos2(x + 12.0, y + 7.0),
        Align2::LEFT_CENTER,
        name,
        size,
        TEXT,
    );
    for (n, (key, label, unit, marks)) in [
        ("max_gain", "Most boost", " dB", [0.0, 15.0, 30.0]),
        ("max_cut", "Most cut", " dB", [0.0, 15.0, 30.0]),
        ("speed", "Response", " ms", [100.0, 1000.0, 10_000.0]),
        ("floor", "Ignore below", " dB", [-80.0, -50.0, -20.0]),
    ]
    .into_iter()
    .enumerate()
    {
        let top = y + 24.0 + 37.0 * n as f32;
        marked(g, c, x + 9.0, top, w - 18.0, key, label, unit, &marks);
    }
    let _ = SMALL;
    y + 182.0
}
