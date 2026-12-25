// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The Audiform contributors.
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor, adapted from Audiform.

//! The effects dressed as hardware or as a strip of their own: the Opto Leveler and the Tube
//! Preamp with their needle, the Convolution Reverb with its impulse response, the Vox Strip's four
//! modules and the Amp Model with its capture and cabinet.

use egui::{pos2, vec2, Align2, Color32, Pos2, Rect};

use crate::fx_window::{fit, Act, Ctx, Page, SMALL};
use crate::multitrack::Slot;
use crate::shell::r;
use crate::theme::*;

/// The colors a big dial is drawn in.
#[derive(Clone, Copy)]
struct Dress {
    ink: Color32,
    pointer: Color32,
    skirt: Color32,
    edge: Color32,
    cap: Color32,
    cap_edge: Color32,
    grip: Color32,
}

/// In the app's own colors.
const PLAIN: Dress = Dress {
    ink: TEXT_DIM,
    pointer: ACCENT,
    skirt: SURFACE_1,
    edge: BORDER_STRONG,
    cap: SURFACE_3,
    cap_edge: BORDER_STRONG,
    grip: SURFACE_1,
};
const BRASS: Color32 = Color32::from_rgb(217, 164, 65);
const CREAM: Color32 = Color32::from_rgb(234, 223, 196);
/// Like old studio gear.
const HARDWARE: Dress = Dress {
    ink: CREAM,
    pointer: BRASS,
    skirt: Color32::from_rgb(27, 26, 25),
    edge: Color32::BLACK,
    cap: Color32::from_rgb(44, 42, 40),
    cap_edge: Color32::from_rgb(60, 57, 54),
    grip: Color32::from_rgb(12, 11, 11),
};
const AMP: Dress = Dress {
    ink: Color32::from_rgb(233, 220, 192),
    pointer: Color32::from_rgb(242, 193, 78),
    ..HARDWARE
};
const RED: Color32 = Color32::from_rgb(179, 38, 30);
const WARN: Color32 = Color32::from_rgb(240, 180, 106);
const NUMS: [f64; 11] = [
    0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0,
];

/// Draws the effect's own face. The height below it, or None when it is not one of these.
pub fn draw(g: &mut Page, c: &Ctx, slot: &Slot, x: f32, y: f32, w: f32) -> Option<f32> {
    match c.info.id.trim_start_matches("altaudio.") {
        "opto_leveler" | "tube_preamp" => Some(tube(g, c, x, y, w)),
        "convolution_reverb" => Some(reverb(g, c, slot, x, y, w)),
        "vox_strip" => Some(vox(g, c, x, y, w)),
        "amp_model" => Some(amp(g, c, x, y, w)),
        _ => None,
    }
}

fn round(at: Pos2, deg: f32, by: f32) -> Pos2 {
    let a = (deg - 90.0).to_radians();
    at + vec2(a.cos(), a.sin()) * by
}

/// Letters set apart, in the middle of `at` (or from it on, with `left`).
#[allow(clippy::too_many_arguments)]
fn spaced(g: &mut Page, at: Pos2, s: &str, size: f32, apart: f32, left: bool, c: Color32) -> f32 {
    let apart = size * apart;
    let long = |n: usize| {
        let t: String = s.chars().take(n).collect();
        crate::form::measure(&t, size, true) + apart * n as f32
    };
    let count = s.chars().count();
    let whole = long(count) - apart;
    let x = if left { at.x } else { at.x - whole / 2.0 };
    for (n, ch) in s.chars().enumerate() {
        let p = pos2(x + long(n), at.y);
        g.strong(p, Align2::LEFT_CENTER, &ch.to_string(), size, c);
    }
    whole
}

/// A big dial with a scale round it, its name and its number under it: `size` across, its top at
/// `y`. Its height is `size` + 39.
#[allow(clippy::too_many_arguments)]
fn big(
    g: &mut Page,
    c: &Ctx,
    d: &Dress,
    mid: f32,
    y: f32,
    size: f32,
    key: &str,
    label: Option<&str>,
    marks: &[f64],
) {
    let Some(p) = c.info.param(key) else { return };
    let k = size / 120.0;
    let at = pos2(mid, y + size / 2.0);
    let turn = |t: f64| -135.0 + 270.0 * t.clamp(0.0, 1.0) as f32;
    for i in 0..21 {
        let a = -135.0 + 13.5 * i as f32;
        let far = if i % 2 == 0 { 59.0 } else { 57.0 };
        g.line(
            round(at, a, 54.0 * k),
            round(at, a, far * k),
            d.ink,
            1.2 * k,
        );
    }
    for m in marks {
        let a = turn(crate::voice_chain::to_slider(&p.rule, *m));
        let q = round(at, a, 65.0 * k);
        g.strong(
            q,
            Align2::CENTER_CENTER,
            &format!("{m}"),
            9.0 * k.max(0.9),
            d.ink,
        );
    }
    g.circle(at, 46.0 * k, d.skirt, d.edge, 1.5 * k);
    g.circle(at, 36.0 * k, d.cap, d.cap_edge, k);
    for i in 0..24 {
        let a = 15.0 * i as f32;
        g.line(
            round(at, a, 36.0 * k),
            round(at, a, 45.0 * k),
            d.grip,
            2.5 * k,
        );
    }
    let a = turn(c.turn(key));
    g.line(
        round(at, a, 10.0 * k),
        round(at, a, 44.0 * k),
        d.pointer,
        3.5 * k,
    );
    let b = Rect::from_center_size(at, vec2(size, size) * 0.92);
    g.hit(b, Act::Dial(key.into()));
    let name = label.unwrap_or(&p.name).to_uppercase();
    spaced(
        g,
        pos2(mid, y + size + 9.0),
        &name,
        SMALL,
        0.08,
        false,
        d.ink,
    );
    let top = y + size + 19.0;
    c.field(g, r(mid - 36.0, top, mid + 36.0, top + 20.0), key);
}

/// A tall fader with its name over it and its number under it. `high` is its track's length.
pub fn fader(g: &mut Page, c: &Ctx, mid: f32, y: f32, high: f32, key: &str) {
    let Some(p) = c.info.param(key) else { return };
    g.mid(mid, y + 7.0, &p.name, SMALL, TEXT_DIM);
    let b = r(mid - 5.0, y + 19.0, mid + 5.0, y + 19.0 + high);
    g.boxed(b, Color32::from_black_alpha(115), BORDER_STRONG, 5.0);
    let t = c.turn(key).clamp(0.0, 1.0) as f32;
    let at = b.max.y - 7.0 - (high - 14.0) * t;
    let full = r(b.min.x + 1.0, at, b.max.x - 1.0, b.max.y - 1.0);
    g.boxed(full, ACCENT.gamma_multiply(0.45), Color32::TRANSPARENT, 4.0);
    for m in [0.25, 0.5, 0.75] {
        let my = b.max.y - high * m;
        g.line(
            pos2(b.min.x - 5.0, my),
            pos2(b.min.x - 1.0, my),
            BORDER_STRONG,
            1.0,
        );
    }
    let thumb = r(mid - 13.0, at - 6.0, mid + 13.0, at + 6.0);
    g.boxed(
        thumb,
        Color32::from_rgb(200, 200, 206),
        Color32::from_rgb(14, 14, 16),
        2.0,
    );
    g.line(
        pos2(mid - 10.0, at),
        pos2(mid + 10.0, at),
        Color32::from_rgb(42, 42, 48),
        1.0,
    );
    g.hit(b.expand2(vec2(9.0, 0.0)), Act::Slide(key.into(), b, true));
    let top = b.max.y + 4.0;
    c.field(g, r(mid - 32.0, top, mid + 32.0, top + 20.0), key);
}

// ---- the leveler and the preamp ----

fn tube(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    let opto = c.info.id.ends_with("opto_leveler");
    let high = if opto { 372.0 } else { 357.0 };
    let b = r(x, y, x + w, y + high);
    let ground = Color32::from_rgb(35, 36, 39);
    g.boxed(b, Color32::BLACK, Color32::BLACK, 6.0);
    g.boxed(b.shrink(1.0), ground, Color32::from_rgb(138, 106, 45), 5.0);
    g.boxed(b.shrink(3.0), ground, Color32::from_rgb(26, 26, 28), 4.0);
    let left = x + 13.0;
    let name = c.info.name.to_uppercase();
    let long = spaced(g, pos2(left, y + 21.0), &name, 14.0, 0.12, true, BRASS);
    let what = if opto {
        "optical leveling amplifier"
    } else {
        "vintage tube preamplifier"
    };
    g.text(
        pos2(left + long + 11.0, y + 22.5),
        Align2::LEFT_CENTER,
        what,
        10.0,
        CREAM.gamma_multiply(0.6),
    );
    let rule = |g: &mut Page, y: f32, a: f32| {
        let c = BRASS.gamma_multiply(a);
        g.line(pos2(left, y), pos2(x + w - 13.0, y), c, 1.0);
    };
    rule(g, y + 38.0, 0.35);
    let mid = x + w / 2.0;
    let d = &HARDWARE;
    let main = y + 49.0;
    if opto {
        let out = c.value("meter") >= 0.5;
        big(g, c, d, x + 68.0, main + 23.0, 112.0, "gain", None, &NUMS);
        big(
            g,
            c,
            d,
            x + w - 68.0,
            main + 23.0,
            112.0,
            "peak",
            None,
            &NUMS,
        );
        needle(g, c, r(mid - 121.0, main, mid + 121.0, main + 127.0), out);
        lever(
            g,
            c,
            pos2(mid - 36.0, main + 137.0),
            "mode",
            "Compress",
            "Limit",
        );
        lever(
            g,
            c,
            pos2(mid + 36.0, main + 137.0),
            "meter",
            "Reduction",
            "Output",
        );
    } else {
        big(
            g,
            c,
            d,
            x + 68.0,
            main + 14.0,
            112.0,
            "input",
            None,
            &[-12.0, 0.0, 12.0, 24.0],
        );
        big(g, c, d, x + 190.0, main + 14.0, 112.0, "drive", None, &NUMS);
        big(
            g,
            c,
            d,
            x + w - 68.0,
            main + 14.0,
            112.0,
            "output",
            None,
            &[-24.0, -12.0, 0.0, 12.0],
        );
        let m = x + 360.0;
        needle(g, c, r(m - 106.0, main, m + 106.0, main + 112.0), true);
        lever(
            g,
            c,
            pos2(m, main + 122.0),
            "transformer",
            "Clean",
            "Transformer",
        );
    }
    let row = y + if opto { 256.0 } else { 241.0 };
    rule(g, row, 0.2);
    let small = if opto {
        ["emphasis", "tube", "mix"]
    } else {
        ["low", "high", "mix"]
    };
    for (n, key) in small.into_iter().enumerate() {
        let at = mid + 80.0 * (n as f32 - 1.0);
        big(g, c, d, at, row + 7.0, 58.0, key, None, &[]);
    }
    y + high + 6.0
}

/// A switch with a lever, the name of each side over and under it.
fn lever(g: &mut Page, c: &Ctx, top: Pos2, key: &str, up: &str, down: &str) {
    let on = c.value(key) >= 0.5;
    let tint = |lit: bool| {
        if lit {
            BRASS
        } else {
            CREAM.gamma_multiply(0.45)
        }
    };
    // The side that is on is where the lever points.
    let word = |g: &mut Page, y: f32, s: &str, lit: bool| {
        spaced(
            g,
            pos2(top.x, y),
            &s.to_uppercase(),
            9.0,
            0.1,
            false,
            tint(lit),
        );
    };
    word(g, top.y + 6.0, down, on);
    word(g, top.y + 52.0, up, !on);
    let b = r(top.x - 11.0, top.y + 14.0, top.x + 11.0, top.y + 44.0);
    g.boxed(b, Color32::from_rgb(34, 35, 38), Color32::BLACK, 11.0);
    let at = b.center();
    g.circle(
        at,
        7.0,
        Color32::from_rgb(70, 72, 77),
        Color32::TRANSPARENT,
        0.0,
    );
    let to = if on {
        at - vec2(0.0, 11.0)
    } else {
        at + vec2(0.0, 11.0)
    };
    let bat = Rect::from_two_pos(at - vec2(3.0, 0.0), to + vec2(3.0, 0.0));
    g.boxed(
        bat,
        Color32::from_rgb(208, 209, 213),
        Color32::from_rgb(141, 143, 148),
        3.0,
    );
    g.hit(b, Act::Do(format!("set:{key}:{}", u8::from(!on))));
}

/// A needle over a scale in dB: how far the sound is turned down, or how loud it comes out.
fn needle(g: &mut Page, c: &Ctx, b: Rect, out: bool) {
    g.boxed(b, Color32::from_rgb(20, 19, 18), Color32::BLACK, 6.0);
    let b = b.shrink(6.0);
    let (w, h) = (b.width(), b.height());
    g.fade(
        b,
        Color32::from_rgb(217, 191, 134),
        Color32::from_rgb(243, 227, 188),
    );
    let pivot = pos2(b.center().x, b.min.y + h * 1.55);
    let radius = h * 1.02;
    let at = |db: f32| {
        // An even spread that gives the top more room, as needle meters do.
        let g = |db: f32| 10f32.powf(db / 20.0);
        let u = (g(db.clamp(-20.0, 3.0)) - g(-20.0)) / (g(3.0) - g(-20.0));
        -48.0 + u * 96.0
    };
    let ink = Color32::from_rgb(42, 36, 32);
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=24)
            .map(|n| round(pivot, from + (to - from) * n as f32 / 24.0, radius))
            .collect()
    };
    g.path(arc(-48.0, 48.0), ink, 1.4);
    g.path(arc(at(0.0), 48.0), RED, 4.0);
    for m in [
        -20.0, -10.0, -7.0, -5.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0,
    ] {
        let (a, tint) = (at(m), if m > 0.0 { RED } else { ink });
        g.line(
            round(pivot, a, radius),
            round(pivot, a, radius + 6.0),
            tint,
            1.2,
        );
        let s = if m > 0.0 {
            format!("+{m}")
        } else {
            format!("{m}")
        };
        g.strong(
            round(pivot, a, radius + 14.0),
            Align2::CENTER_CENTER,
            &s,
            9.0,
            tint,
        );
    }
    let what = if out { "OUTPUT" } else { "GAIN REDUCTION" };
    let brown = Color32::from_rgb(90, 76, 60);
    spaced(
        g,
        pos2(b.center().x, b.max.y - 27.0),
        what,
        8.0,
        0.15,
        false,
        brown,
    );
    let a = at(c.win.extra.needle);
    let tip = round(pivot, a, radius + 4.0);
    // Only the part over the hood is seen.
    let hood = b.max.y - 14.0;
    let share = (hood - tip.y) / (pivot.y - tip.y);
    let foot = tip + (pivot - tip) * share.clamp(0.0, 1.0);
    g.line(foot, tip, Color32::from_rgb(26, 21, 18), 1.6);
    g.boxed(
        r(b.min.x, hood, b.min.x + w, b.max.y),
        Color32::from_rgb(28, 26, 24),
        Color32::TRANSPARENT,
        0.0,
    );
}

// ---- the reverb ----

fn plain_button(g: &mut Page, b: Rect, label: &str, on: bool, hot: bool, act: &str) {
    let (line, c) = match (on, hot) {
        (false, _) => (BORDER_STRONG.gamma_multiply(0.5), TEXT_FAINT),
        (_, true) => (ACCENT, ACCENT),
        _ => (BORDER_STRONG, TEXT),
    };
    g.boxed(b, SURFACE_0, line, 3.0);
    g.mid(b.center().x, b.center().y, label, FONT_SIZE - 1.0, c);
    g.hit(b, if on { Act::Do(act.into()) } else { Act::Still });
}

fn reverb(g: &mut Page, c: &Ctx, slot: &Slot, x: f32, y: f32, w: f32) -> f32 {
    let e = &c.win.extra;
    let said = match (&e.ir, &e.named) {
        (Some(ir), _) => {
            let sort = match ir.channels {
                1 => "mono".to_string(),
                2 => "stereo".into(),
                4 => "true stereo (4 channels)".into(),
                n => format!("{n} channels, used as stereo"),
            };
            let khz = f64::from(ir.rate) / 1000.0;
            format!(
                "{} \u{b7} {:.2} s \u{b7} {sort} \u{b7} {khz:.1} kHz",
                ir.name, ir.seconds
            )
        }
        (None, Some(name)) => name.clone(),
        _ => "no impulse response loaded".into(),
    };
    g.text(
        pos2(x, y + 7.0),
        Align2::LEFT_CENTER,
        &fit(&said, w, SMALL),
        SMALL,
        TEXT_DIM,
    );
    let b = r(x, y + 25.0, x + w, y + 121.0);
    g.boxed(b, SURFACE_0, BORDER, 3.0);
    for share in [0.25, 0.5, 0.75] {
        let gy = b.min.y + b.height() * share;
        g.line(pos2(b.min.x, gy), pos2(b.max.x, gy), BORDER, 1.0);
    }
    let mut below = b.max.y + 10.0;
    if let Some(ir) = &e.ir {
        let pre = c.value("predelay") / 1000.0;
        let keep = c.value("length") / 100.0;
        let total = (ir.seconds + pre).max(1e-6);
        let px = |s: f64| b.min.x + (s / total) as f32 * b.width();
        let kept = px(pre + ir.seconds * keep);
        let last = (ir.shape.len().max(2) - 1) as f64;
        let pts: Vec<Pos2> = ir
            .shape
            .iter()
            .enumerate()
            .map(|(n, v)| {
                let up = v * (b.height() - 6.0);
                pos2(px(pre + ir.seconds * n as f64 / last), b.max.y - up)
            })
            .collect();
        g.area(pts.clone(), b.max.y, SURFACE_3);
        let lit: Vec<Pos2> = pts.into_iter().filter(|p| p.x <= kept + 0.5).collect();
        g.area(lit, b.max.y, ACCENT.gamma_multiply(0.55));
        if keep < 0.999 {
            g.dashes(pos2(kept, b.min.y), pos2(kept, b.max.y), TEXT_DIM, 3.0, 3.0);
        }
        if pre > 0.0 {
            let at = px(pre);
            g.dashes(pos2(at, b.min.y), pos2(at, b.max.y), ACCENT_DIM, 3.0, 3.0);
        }
        let path = ir.path.to_string_lossy();
        g.text(
            pos2(x, below + 2.0),
            Align2::LEFT_CENTER,
            &fit(&path, w, 10.0),
            10.0,
            TEXT_FAINT,
        );
        below += 18.0;
    } else {
        let why = e.failed.as_ref().or(e.missing.as_ref());
        let text = why.map_or(
            "Load any audio file of a space's echo: a room, hall, plate, spring, or something stranger.",
            String::as_str,
        );
        let lines = crate::form::wrap(text, SMALL, false, w - 40.0);
        let first = b.center().y - 7.5 * (lines.len() as f32 - 1.0);
        for (n, l) in lines.iter().enumerate() {
            g.mid(b.center().x, first + 15.0 * n as f32, l, SMALL, TEXT_DIM);
        }
    }
    if let (Some(why), Some(_)) = (&e.failed, &e.ir) {
        g.text(
            pos2(x, below + 2.0),
            Align2::LEFT_CENTER,
            &fit(why, w, SMALL),
            SMALL,
            WARN,
        );
        below += 18.0;
    }
    let label = match (e.busy, slot.data.is_some()) {
        (true, _) => "Loading\u{2026}",
        (_, true) => "Load Another\u{2026}",
        _ => "Load Impulse Response\u{2026}",
    };
    let long = crate::form::measure(label, FONT_SIZE - 1.0, false) + 22.0;
    plain_button(
        g,
        r(x, below, x + long, below + 23.0),
        label,
        !e.busy,
        true,
        "load:impulse",
    );
    plain_button(
        g,
        r(x + long + 6.0, below, x + long + 54.0, below + 23.0),
        "Clear",
        slot.data.is_some(),
        false,
        "clear:impulse",
    );
    let top = below + 33.0;
    let line = x + w - 141.0;
    for (n, (key, label)) in [
        ("predelay", "Pre-delay"),
        ("length", "Length"),
        ("width", "Width"),
        ("low_cut", "Low cut"),
        ("high_cut", "High cut"),
    ]
    .into_iter()
    .enumerate()
    {
        let at = x + 36.0 + 91.75 * n as f32;
        big(g, c, &PLAIN, at, top + 33.0, 64.0, key, Some(label), &[]);
    }
    g.line(pos2(line, top), pos2(line, top + 169.0), BORDER, 1.0);
    for (n, key) in ["dry", "wet"].into_iter().enumerate() {
        let at = x + w - 100.0 + 68.0 * n as f32;
        fader(g, c, at, top, 110.0, key);
        let p = c.info.param(key);
        let off = p.is_some_and(|p| c.value(key) <= p.rule.min + 1e-9);
        let name = p.map_or("", |p| p.name.as_str());
        let s = if off {
            format!("{name}: off")
        } else {
            name.to_string()
        };
        g.mid(at, top + 162.0, &s, 10.0, TEXT_DIM);
    }
    top + 169.0 + 12.0
}

// ---- the strip ----

struct Module {
    name: &'static str,
    power: &'static str,
    style: &'static str,
    trim: &'static str,
}

const MODULES: [Module; 4] = [
    Module {
        name: "Dynamics",
        power: "dyn_on",
        style: "dyn_style",
        trim: "dyn_trim",
    },
    Module {
        name: "Tone",
        power: "tone_on",
        style: "tone_style",
        trim: "tone_trim",
    },
    Module {
        name: "Effects",
        power: "fx_on",
        style: "fx_style",
        trim: "fx_trim",
    },
    Module {
        name: "Space",
        power: "space_on",
        style: "space_style",
        trim: "space_trim",
    },
];

fn vox(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    g.text(
        pos2(x, y + 11.0),
        Align2::LEFT_CENTER,
        "Dynamics, Tone, Effects and Space, in signal order",
        SMALL,
        TEXT_DIM,
    );
    let on = c.value("low_cut") >= 0.5;
    let b = r(x + w - 62.0, y, x + w, y + 23.0);
    let (line, tint) = if on {
        (ACCENT, ACCENT)
    } else {
        (BORDER_STRONG, TEXT_DIM)
    };
    g.boxed(b, SURFACE_0, line, 3.0);
    g.mid(b.center().x, b.center().y, "Low Cut", FONT_SIZE - 1.0, tint);
    g.hit(b, Act::Flip("low_cut".into()));
    let top = y + 31.0;
    let wide = (w - 24.0) / 4.0;
    for (n, m) in MODULES.iter().enumerate() {
        let left = x + n as f32 * (wide + 8.0);
        module(g, c, m, r(left, top, left + wide, top + 395.0));
    }
    let b = r(x, top + 403.0, x + w, top + 501.0);
    g.boxed(b, SURFACE_1, BORDER, 4.0);
    big(
        g,
        c,
        &PLAIN,
        b.min.x + 65.0,
        b.min.y + 7.0,
        44.0,
        "input",
        None,
        &[],
    );
    big(
        g,
        c,
        &PLAIN,
        b.max.x - 65.0,
        b.min.y + 7.0,
        44.0,
        "output",
        None,
        &[],
    );
    let (a, z) = (b.min.x + 109.0, b.max.x - 109.0);
    let each = (z - a + 2.0) / 30.0;
    let out = ((c.win.extra.meter[1] + 60.0) / 60.0).clamp(0.0, 1.0) * 30.0;
    for i in 0..30 {
        let left = a + each * i as f32;
        let tint = match (out > i as f32, i >= 27) {
            (false, _) => SURFACE_3,
            (true, true) => DANGER,
            _ => ACCENT,
        };
        let at = b.center().y;
        g.boxed(
            r(left, at - 5.0, left + each - 2.0, at + 5.0),
            tint,
            tint,
            1.0,
        );
    }
    b.max.y + 12.0
}

fn module(g: &mut Page, c: &Ctx, m: &Module, b: Rect) {
    let live = c.value(m.power) >= 0.5;
    g.boxed(b, SURFACE_1, BORDER, 4.0);
    let led = pos2(b.min.x + 17.0, b.min.y + 17.0);
    g.circle(led, 8.0, SURFACE_0, BORDER_STRONG, 1.0);
    let tint = if live { ACCENT } else { TEXT_FAINT };
    g.circle(led, 3.5, tint, tint, 0.0);
    g.hit(
        Rect::from_center_size(led, vec2(18.0, 18.0)),
        Act::Flip(m.power.into()),
    );
    spaced(
        g,
        pos2(b.min.x + 31.0, led.y),
        &m.name.to_uppercase(),
        SMALL,
        0.08,
        true,
        TEXT,
    );
    let was = g.dim;
    if !live {
        g.dim *= 0.45;
    }
    // The style, with a step each way.
    let row = r(b.min.x + 9.0, b.min.y + 31.0, b.max.x - 9.0, b.min.y + 67.0);
    let choices = c
        .info
        .param(m.style)
        .map_or_else(Vec::new, |p| p.rule.choices.clone());
    let (count, now) = (
        choices.len().max(1),
        c.value(m.style).round().max(0.0) as usize,
    );
    for (left, to, s) in [
        (row.min.x, (now + count - 1) % count, "\u{2039}"),
        (row.max.x - 18.0, (now + 1) % count, "\u{203a}"),
    ] {
        let q = r(left, row.min.y, left + 18.0, row.max.y);
        g.boxed(q, SURFACE_0, BORDER_STRONG, 3.0);
        g.mid(q.center().x, q.center().y - 1.0, s, 14.0, TEXT_DIM);
        g.hit(q, Act::Do(format!("set:{}:{to}", m.style)));
    }
    let q = r(row.min.x + 21.0, row.min.y, row.max.x - 21.0, row.max.y);
    g.boxed(q, SURFACE_0, BORDER, 3.0);
    let style = choices.get(now).cloned().unwrap_or_default();
    let mid = q.center().x;
    g.strong(
        pos2(mid, q.min.y + 15.0),
        Align2::CENTER_CENTER,
        &fit(&style, q.width() - 6.0, FONT_SIZE - 1.0),
        FONT_SIZE - 1.0,
        TEXT,
    );
    let first = mid - 3.5 * (count as f32 - 1.0);
    for i in 0..count {
        let tint = if i == now { ACCENT } else { BORDER_STRONG };
        let at = pos2(first + 7.0 * i as f32, q.min.y + 28.5);
        g.circle(at, 2.0, tint, tint, 0.0);
    }
    let top = b.min.y + 74.0;
    let mid = b.center().x;
    match m.power {
        "dyn_on" => {
            let e = &c.win.extra.meter;
            for (left, name, db, tint) in [
                (mid - 55.0, "GR", e[0], ACCENT),
                (mid - 38.0, "DS", e[2], TEXT_DIM),
            ] {
                let q = r(left, top, left + 12.0, top + 190.0);
                g.boxed(q, SURFACE_0, BORDER, 2.0);
                let db = if live { db } else { 0.0 };
                let full = (db / 24.0).clamp(0.0, 1.0) * 188.0;
                if full > 0.5 {
                    g.boxed(
                        r(
                            q.min.x + 1.0,
                            q.min.y + 1.0,
                            q.max.x - 1.0,
                            q.min.y + 1.0 + full,
                        ),
                        tint,
                        tint,
                        1.0,
                    );
                }
                g.mid(q.center().x, q.max.y - 7.0, name, 8.0, TEXT_DIM);
            }
            big(g, c, &PLAIN, mid + 19.0, top, 74.0, "comp", None, &[]);
            big(
                g,
                c,
                &PLAIN,
                mid + 19.0,
                top + 115.0,
                74.0,
                "deess",
                None,
                &[],
            );
        }
        "tone_on" => tone(g, c, r(b.min.x + 9.0, top, b.max.x - 9.0, top + 64.0)),
        "fx_on" => big(g, c, &PLAIN, mid, top + 38.0, 112.0, "fx", None, &[]),
        _ => {
            big(g, c, &PLAIN, mid - 38.0, top, 74.0, "reverb", None, &[]);
            big(g, c, &PLAIN, mid + 38.0, top, 74.0, "delay", None, &[]);
            let y = top + 119.0;
            let bpm = c.value("tempo");
            let sync = c.win.extra.tempo.filter(|t| (t - bpm).abs() > 0.05);
            let left = mid - if sync.is_some() { 86.0 } else { 63.0 };
            let shown = c.info.param("note").map(|p| p.shown(c.value("note")));
            // Slap has a short echo of its own.
            let act = if style == "Slap" {
                Act::Still
            } else {
                Act::List("note".into())
            };
            g.pick(
                r(left, y, left + 78.0, y + 21.0),
                &shown.unwrap_or_default(),
                act,
            );
            g.text(
                pos2(left + 83.0, y + 10.5),
                Align2::LEFT_CENTER,
                &format!("{bpm:.0} BPM"),
                SMALL,
                TEXT_DIM,
            );
            if let Some(t) = sync {
                let q = r(left + 134.0, y, left + 172.0, y + 21.0);
                g.button(q, "Sync", true, &format!("set:tempo:{t}"));
            }
        }
    }
    g.dim = was;
    big(
        g,
        c,
        &PLAIN,
        mid,
        b.min.y + 308.0,
        40.0,
        m.trim,
        Some("Trim"),
        &[],
    );
}

fn tone(g: &mut Page, c: &Ctx, b: Rect) {
    g.boxed(b, SURFACE_0, BORDER, 3.0);
    let mid = b.center().y;
    g.line(pos2(b.min.x, mid), pos2(b.max.x, mid), BORDER, 1.0);
    let px = |f: f64| b.min.x + ((f / 20.0).log10() / 3.0) as f32 * b.width();
    for f in [100.0, 1000.0, 10_000.0] {
        g.line(pos2(px(f), b.min.y), pos2(px(f), b.max.y), BORDER, 1.0);
    }
    let up = f64::from(b.height()) / 2.0 - 4.0;
    let line: Vec<Pos2> = c
        .win
        .graph
        .curve
        .iter()
        .map(|(f, db)| pos2(px(*f), mid - (db.clamp(-15.0, 15.0) / 15.0 * up) as f32))
        .collect();
    if line.len() > 1 {
        g.path(line, ACCENT, 2.0);
    }
    let each = b.width() / 4.0;
    for (n, key) in ["low", "mid", "high", "air"].into_iter().enumerate() {
        let Some(p) = c.info.param(key) else { continue };
        let at = b.min.x + each * (n as f32 + 0.5);
        let q = r(at - 11.0, b.max.y + 8.0, at + 11.0, b.max.y + 112.0);
        let track = r(at - 4.0, q.min.y, at + 4.0, q.max.y);
        g.boxed(track, SURFACE_2, BORDER_STRONG, 4.0);
        let t = c.turn(key).clamp(0.0, 1.0) as f32;
        let y = q.max.y - 7.0 - (q.height() - 14.0) * t;
        g.boxed(
            r(track.min.x, y, track.max.x, track.max.y),
            ACCENT,
            ACCENT,
            4.0,
        );
        g.circle(pos2(at, y), 7.0, ACCENT, ACCENT, 1.0);
        g.hit(q, Act::Slide(key.into(), q, true));
        let c1 = if key == "air" { TEXT } else { TEXT_DIM };
        spaced(
            g,
            pos2(at, q.max.y + 10.0),
            &p.name.to_uppercase(),
            9.0,
            0.06,
            false,
            c1,
        );
        g.mid(at, q.max.y + 25.0, &p.shown(c.value(key)), 9.0, ACCENT);
    }
}

// ---- the amp ----

fn amp(g: &mut Page, c: &Ctx, x: f32, y: f32, w: f32) -> f32 {
    let e = &c.win.extra;
    let ground = g.draw.len();
    let (left, right) = (x + 13.0, x + w - 13.0);
    let mut at = y + 11.0;
    let holds =
        |g: &mut Page, at: f32, what: &str, kind: &str, name: Option<String>, more: &str| {
            let b = r(left, at, right, at + 38.0);
            g.boxed(b, SURFACE_0, BORDER, 3.0);
            g.strong(
                pos2(left + 9.0, b.center().y),
                Align2::LEFT_CENTER,
                what,
                SMALL,
                TEXT_DIM,
            );
            let mut end = b.max.x - 9.0;
            let has = name.is_some();
            for (label, act, wide, show) in [
                ("Clear", "clear", 46.0, has),
                ("Load...", "load", 54.0, true),
            ] {
                if show {
                    let q = r(end - wide, at + 9.0, end, at + 29.0);
                    g.button(q, label, !e.busy, &format!("{act}:{kind}"));
                    end -= wide + 4.0;
                }
            }
            let room = end - left - 85.0;
            let tx = left + 81.0;
            match name {
                Some(n) => {
                    let size = FONT_SIZE - 1.0;
                    let n = fit(&n, room, size);
                    g.text(pos2(tx, at + 13.0), Align2::LEFT_CENTER, &n, size, TEXT);
                    let more = fit(more, room, 10.0);
                    g.text(
                        pos2(tx, at + 27.0),
                        Align2::LEFT_CENTER,
                        &more,
                        10.0,
                        TEXT_DIM,
                    );
                }
                None => {
                    let s = fit(more, room, SMALL);
                    g.text(
                        pos2(tx, b.center().y),
                        Align2::LEFT_CENTER,
                        &s,
                        SMALL,
                        TEXT_DIM,
                    );
                }
            }
            at + 44.0
        };
    let warn = |g: &mut Page, mut at: f32, s: &str| {
        for l in crate::form::wrap(s, 10.5, false, right - left) {
            g.text(pos2(left, at + 5.0), Align2::LEFT_CENTER, &l, 10.5, WARN);
            at += 14.0;
        }
        at + 5.0
    };
    let (name, more) = match &e.amp.model {
        Some(m) => {
            let rate = m
                .rate
                .map(|r| format!(" \u{b7} {} kHz", crate::fx_files::khz(r)));
            let gear = if m.gear.is_empty() {
                String::new()
            } else {
                format!(" \u{b7} {}", m.gear)
            };
            (
                Some(m.name.clone()),
                format!("{}{}{gear}", m.kind, rate.unwrap_or_default()),
            )
        }
        None => (
            None,
            "None loaded: sound passes through the gate and tone only.".into(),
        ),
    };
    at = holds(g, at, "Capture", "capture", name, &more);
    if let Some(s) = &e.failed {
        at = warn(g, at, s);
    }
    if let Some(s) = &e.amp.problem {
        at = warn(g, at, s);
    }
    let own = e.amp.model.as_ref().and_then(|m| m.rate);
    if let Some(own) = own.filter(|o| (o - f64::from(e.rate)).abs() > 1.0) {
        let (own, here) = (
            crate::fx_files::khz(own),
            crate::fx_files::khz(f64::from(e.rate)),
        );
        let s = format!("This capture was made at {own} kHz and plays here at {here} kHz, so its tone shifts a little. A session at {own} kHz plays it exactly.");
        at = warn(g, at, &s);
    }
    let (name, more) = match &e.amp.cabinet {
        Some((n, ms, rate)) => (
            Some(n.clone()),
            format!("{ms} ms \u{b7} {} kHz", crate::fx_files::khz(*rate)),
        ),
        None => (
            None,
            "None: load an impulse response for captures of an amp alone.".into(),
        ),
    };
    at = holds(g, at, "Cabinet", "cabinet", name, &more);
    at += 8.0;
    lamp(g, c, r(left, at, left + 58.0, at + 22.0), "gate", "Gate");
    // Every dial stands on the same line.
    let foot = at + 134.0;
    for (n, (key, size, label)) in [
        ("gate_db", 54.0, "Threshold"),
        ("input", 72.0, "Input"),
        ("bass", 64.0, "Bass"),
        ("middle", 64.0, "Middle"),
        ("treble", 64.0, "Treble"),
        ("output", 72.0, "Output"),
    ]
    .into_iter()
    .enumerate()
    {
        let mid = left + 36.0 + (right - left - 72.0) / 5.0 * n as f32;
        let top = foot - size - 39.0;
        big(g, c, &AMP, mid, top, size, key, Some(label), &[]);
    }
    let mid = x + w / 2.0;
    let b = r(mid - 86.0, foot + 10.0, mid + 5.0, foot + 32.0);
    lamp(g, c, b, "level", "Level Match");
    let b = r(mid + 15.0, foot + 10.0, mid + 85.0, foot + 32.0);
    lamp(g, c, b, "cab", "Cabinet");
    let end = foot + 45.0;
    // The plate goes under what was drawn on it.
    g.boxed(r(x, y, x + w, end), SURFACE_1, BORDER, 5.0);
    let plate = g.draw.pop();
    g.draw.splice(ground..ground, plate);
    end + 6.0
}

/// A button with a lamp in it.
fn lamp(g: &mut Page, c: &Ctx, b: Rect, key: &str, label: &str) {
    let on = c.value(key) >= 0.5;
    g.boxed(b, SURFACE_3, BORDER_STRONG, 3.0);
    let at = pos2(b.min.x + 12.0, b.center().y);
    let green = Color32::from_rgb(95, 211, 141);
    if on {
        g.circle(
            at,
            5.5,
            green.gamma_multiply(0.25),
            Color32::TRANSPARENT,
            0.0,
        );
        g.circle(at, 3.5, green, green, 0.0);
    } else {
        g.circle(at, 3.0, SURFACE_0, BORDER_STRONG, 1.0);
    }
    let tx = pos2(b.min.x + 22.0, b.center().y);
    g.text(tx, Align2::LEFT_CENTER, label, SMALL, TEXT);
    g.hit(b, Act::Flip(key.into()));
}
