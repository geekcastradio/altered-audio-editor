// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Draws one clip in its lane, by the web page's rules: the body, the wave as loud as the clip
//! plays it, fades, automation lines with their points, and the handles.

use crate::envelope::{chip_box, chip_label, range_of, value_to_y, EnvKind, EnvRange};
use crate::multitrack::{DemoClip, DemoTrack};
use crate::shell::{r, P};
use crate::theme::*;
use crate::timeline::Timeline;
use crate::waveform::{columns, WaveData};
use egui::{pos2, vec2, Color32, FontId, Pos2, Rect, Shape, Stroke};

/// The title's height; the wave is under it.
pub const TITLE: f32 = 14.0;

/// What of the clip is shown, and where.
pub(crate) struct Lane<'a> {
    /// How much of its file is read, from 0 to 1, while the waveform is not there yet.
    pub read: f32,
    pub left: f32,
    pub right: f32,
    /// The lane's top, and its height without the break under it.
    pub top: f32,
    pub high: f32,
    pub track: &'a DemoTrack,
    pub tl: Timeline,
    pub selected: bool,
    /// Muted, or another track is soloed: drawn in grey.
    pub silent: bool,
    pub amp: f32,
    /// The corners have handles that stretch it.
    pub handles: bool,
    /// The effect setting's line that shows on it.
    pub fx: Option<crate::fx_line::Shown>,
    /// The audio its file was read into.
    pub pcm: Option<&'a crate::audio::Audio>,
    /// The picked points of one of its lines.
    pub picked: Option<&'a crate::line_edit::Picked>,
}

fn white(a: f32) -> Color32 {
    Color32::from_white_alpha((a * 255.0) as u8)
}

fn black(a: f32) -> Color32 {
    Color32::from_black_alpha((a * 255.0) as u8)
}

fn light(c: Color32, by: f32) -> Color32 {
    let up = |v: u8| (f32::from(v) + (255.0 - f32::from(v)) * by) as u8;
    Color32::from_rgb(up(c.r()), up(c.g()), up(c.b()))
}

fn dark(c: Color32, by: f32) -> Color32 {
    let down = |v: u8| (f32::from(v) * (1.0 - by)) as u8;
    Color32::from_rgb(down(c.r()), down(c.g()), down(c.b()))
}

/// The page's greyscale at 80 %, for a track that is not heard.
fn grey(c: Color32) -> Color32 {
    let v = 0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b());
    let v = (v * 0.8) as u8;
    Color32::from_rgba_premultiplied(v, v, v, c.a())
}

/// The lanes' own colour under a clip that is half through.
fn mixed(c: Color32, under: Color32, a: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) * a + f32::from(y) * (1.0 - a)) as u8;
    Color32::from_rgb(
        m(c.r(), under.r()),
        m(c.g(), under.g()),
        m(c.b(), under.b()),
    )
}

/// How loud the clip's fades leave it `t` seconds in.
fn faded(k: &DemoClip, t: f32) -> f32 {
    let (a, b) = (&k.look.fade_in, &k.look.fade_out);
    let mut g = 1.0;
    if a.length > 0.0 && t < a.length {
        g *= a.gain(t.max(0.0) / a.length);
    }
    if b.length > 0.0 && t > k.length - b.length {
        g *= b.gain((k.length - t).max(0.0) / b.length);
    }
    g
}

/// The handle for the clip's level, in its lower left corner.
pub fn gain_box(x0: f32, x1: f32, high: f32) -> Option<Rect> {
    if x1 - x0 < 40.0 || high - 2.0 - (1.0 + TITLE) < 30.0 {
        return None;
    }
    Some(Rect::from_min_size(
        pos2(x0 + 4.0, high - 2.0 - 16.0),
        vec2(14.0, 12.0),
    ))
}

/// A clip. It keeps its own colours in every theme: a stronger tint, a dark waveform and a dark
/// name on light lanes.
pub(crate) fn clip(p: &P, l: &Lane, k: &DemoClip, file: Option<&WaveData>, under: Color32) {
    crate::skin::as_drawn(p.p, || draw(p, l, k, file, crate::skin::shown(under)));
}

fn draw(p: &P, l: &Lane, k: &DemoClip, file: Option<&WaveData>, under: Color32) {
    let day = crate::skin::is_light();
    let strength = if day { 0.42 } else { 0.2 };
    let tl = l.tl;
    let (x0, x1) = (tl.x(l.left, k.start), tl.x(l.left, k.start + k.length));
    if x1 < l.left || x0 > l.right {
        return;
    }
    let (left, right) = (x0.max(l.left), x1.min(l.right));
    let colour = |c: Color32| if l.silent { grey(c) } else { c };
    let own = k.more.tint.unwrap_or(l.track.colour);
    let quiet = k.muted || k.take.as_ref().is_some_and(|t| !t.active);
    let through = if quiet { 0.35 } else { 1.0 };
    let y = |v: f32| l.top + v;
    let bottom = l.high - 2.0;
    // The body.
    let fill = colour(mixed(own, under, strength * through));
    // Laid over what is there, so a clip under this one shows through.
    let [red, green, blue, _] = colour(own).to_array();
    let share = (255.0 * strength * through).round() as u8;
    let over = Color32::from_rgba_unmultiplied(red, green, blue, share);
    p.rect(r(left, y(1.0), right, y(1.0 + bottom)), over);
    let body = r(left, y(1.0 + TITLE), right, y(1.0 + bottom));
    match file {
        Some(f) if f.is_stand_in() => {
            let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(body));
            let p = P { p: &inside };
            let ink = colour(if day {
                dark(own, 0.55)
            } else {
                light(own, 0.55)
            });
            p.hline(body.center().y, left, right, ink.gamma_multiply(0.5));
            // A thin bar along the clip's foot says how far the file is; the percent where it fits.
            let done = (x0 + (x1 - x0) * l.read.clamp(0.0, 1.0)).clamp(left, right);
            let foot = body.max.y - 4.0;
            p.rect(r(left, foot, right, body.max.y), ink.gamma_multiply(0.25));
            p.rect(r(left, foot, done, body.max.y), ink);
            let words = match (l.read * 100.0) as u32 {
                0 => "Reading...".to_string(),
                n => format!("Reading {n}%"),
            };
            if right - left > crate::form::measure(&words, 11.0, false) + 12.0 {
                p.text(left + 8.0, body.max.y - 26.0, &words, 11.0, ink);
            }
        }
        Some(f) => wave(
            p,
            l,
            k,
            f,
            (x0, x1),
            body,
            colour(mixed(
                if day {
                    dark(own, 0.55)
                } else {
                    light(own, 0.55)
                },
                fill,
                through,
            )),
        ),
        None => {
            let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(body));
            let p = P { p: &inside };
            p.text(
                left + 8.0,
                body.max.y - 26.0,
                "Media offline",
                11.0,
                colour(crate::skin::shown(DANGER)),
            );
        }
    }
    title(
        p,
        l,
        k,
        (x0, x1),
        (left, right),
        if quiet { 0.35 } else { 1.0 },
    );
    fades(p, l, k, (x0, x1), body);
    automation(p, l, k, (x0, x1), body);
    // A raised edge, then the outline.
    p.rect(r(left, y(1.0), right, y(2.0)), white(0.28 * through));
    if x0 >= l.left {
        p.rect(
            r(x0 + 1.0, y(1.0), x0 + 2.0, y(bottom)),
            white(0.28 * through),
        );
    }
    p.rect(
        r(left, y(bottom), right, y(bottom + 1.0)),
        black(0.55 * through),
    );
    if x1 <= l.right {
        p.rect(
            r(x1 - 2.0, y(1.0), x1 - 1.0, y(bottom)),
            black(0.55 * through),
        );
    }
    let edge = r(x0, y(1.0), x1, y(1.0 + bottom));
    let line = |w: f32, c: Color32| {
        p.p.rect_stroke(edge, 0.0, Stroke::new(w, c), egui::StrokeKind::Middle);
    };
    if l.selected {
        let (wash, halo, edge) = if day {
            (
                Color32::from_rgba_unmultiplied(28, 120, 196, 41),
                white(0.85),
                Color32::from_rgb(0x0b, 0x3d, 0x6b),
            )
        } else {
            (white(0.14), black(0.7), Color32::WHITE)
        };
        p.rect(r(left, y(1.0), right, y(1.0 + bottom)), wash);
        line(4.0, halo);
        line(2.0, edge);
    } else {
        p.p.rect_stroke(
            edge,
            0.0,
            Stroke::new(1.0, colour(own)),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(b) = gain_box(x0.max(l.left), x1, l.high) {
        gain(p, b.translate(vec2(0.0, l.top)), k.look.gain_db);
    }
}

fn wave(
    p: &P,
    l: &Lane,
    k: &DemoClip,
    f: &WaveData,
    (x0, x1): (f32, f32),
    body: Rect,
    ink: Color32,
) {
    let skip = (l.left - x0).max(0.0).floor();
    let width = (x1.min(l.right) - x0 - skip).max(0.0).ceil() as usize;
    let rate = f64::from(f.rate);
    let per_px = rate / f64::from(l.tl.pps) / f64::from(k.ratio());
    let from = f64::from(k.offset) * rate;
    let scroll = from + f64::from(skip) * per_px;
    let rows = f.channels.max(1);
    let each = body.height() / rows as f32;
    let level = 10f32.powf(k.look.gain_db / 20.0) * l.amp;
    let straight = k.looped.is_none() && !k.more.reversed && k.ratio() == 1.0;
    if let Some(pcm) = l.pcm.filter(|_| straight && per_px <= crate::exact::LANES) {
        // Zoomed in close: the file's own samples. They may be kept at another rate than its peaks.
        let by = pcm.frames() as f64 / (f.length.max(1)) as f64;
        let (step, start) = (per_px * by, from * by);
        let at = scroll * by;
        let end = (start + f64::from(k.length) * rate * by).round() as i64;
        let first = (at.floor() as i64 - 1).max(start.round() as i64);
        let last = ((at + width as f64 * step).ceil() as i64 + 1).min(end);
        let samples = crate::exact::Samples::read(pcm, first, last);
        let cut = r(x0 + skip, body.min.y, x1.min(l.right), body.max.y);
        let cut = p.p.with_clip_rect(p.p.clip_rect().intersect(cut));
        for ch in 0..rows {
            let mid = body.min.y + each * (ch as f32 + 0.5);
            let half = each / 2.0 - 1.0;
            let sign = if k.inverted { -level } else { level };
            let x = |n: i64| x0 + ((n as f64 - start) / step) as f32;
            let y = |n: i64| {
                let g = sign * faded(k, (x(n) - x0) / l.tl.pps);
                mid - (samples.at(n, ch) * g).clamp(-1.0, 1.0) * half
            };
            let line = crate::exact::points(first..last.max(first), x, y, step);
            crate::exact::draw(&P { p: &cut }, line, step, ink);
        }
        return;
    }
    // One shape for the whole clip: a long session has thousands of clips and a line a pixel.
    let mut mesh = egui::Mesh::default();
    mesh.reserve_triangles(width * rows * 2);
    mesh.reserve_vertices(width * rows * 4);
    for ch in 0..rows {
        let cols = match k.looped.filter(|q| q.1 > 0.0) {
            None if k.more.reversed => {
                // Read from the file's end, then turned round.
                let long = f64::from(k.length) * rate / f64::from(k.ratio());
                let end = f.length as f64 - from;
                let at = end - long + (long - f64::from(skip) * per_px - width as f64 * per_px);
                let mut cols = columns(f, ch, at, per_px, width);
                cols.reverse();
                cols
            }
            None => columns(f, ch, scroll, per_px, width),
            // Each round of the loop is read from its place in the file.
            Some((from, long)) => {
                let (from, long) = (f64::from(from) * rate, f64::from(long) * rate);
                let mut cols = Vec::with_capacity(width);
                let mut at = (scroll - from).rem_euclid(long);
                while cols.len() < width {
                    let n =
                        (((long - at) / per_px).ceil().max(1.0) as usize).min(width - cols.len());
                    cols.extend(columns(f, ch, from + at, per_px, n));
                    at = (at + n as f64 * per_px).rem_euclid(long);
                }
                cols
            }
        };
        let mid = body.min.y + each * (ch as f32 + 0.5);
        let half = each / 2.0 - 1.0;
        for (i, (lo, hi)) in cols.iter().enumerate() {
            let x = x0 + skip + i as f32;
            let t = (x + 0.5 - x0) / l.tl.pps;
            let g = level * faded(k, t);
            let (lo, hi) = if k.inverted { (-hi, -lo) } else { (*lo, *hi) };
            let a = mid - (hi * g).clamp(-1.0, 1.0) * half;
            let b = mid - (lo * g).clamp(-1.0, 1.0) * half;
            // Whole pixels, and never less than one: quiet sound is still a line.
            let (a, b) = (a.floor(), b.ceil().max(a.floor() + 1.0));
            mesh.add_colored_rect(r(x.round(), a, x.round() + 1.0, b), ink);
        }
    }
    p.p.add(mesh);
}

fn title(
    p: &P,
    l: &Lane,
    k: &DemoClip,
    (x0, x1): (f32, f32),
    (left, right): (f32, f32),
    seen: f32,
) {
    let over = r(left, l.top + 1.0, right, l.top + TITLE + 4.0);
    let mut name = k.name.clone();
    if let Some(s) = k.stretch.filter(|_| k.looped.is_none()) {
        let ratio = k.ratio();
        if (ratio - 1.0).abs() > 1e-6 {
            let shown = (f64::from(ratio) * 1000.0).round() / 10.0;
            name += &format!("  {shown}%");
        } else if s.pitch != 0.0 {
            name += "  ";
        }
        if !s.keep_pitch {
            name += " tape";
        }
        if s.keep_pitch && s.pitch != 0.0 {
            let v = (s.pitch * 100.0).round() / 100.0;
            name += &format!("  {}{v} st", if v > 0.0 { "+" } else { "" });
        }
    }
    let ink = if crate::skin::is_light() {
        Color32::from_rgb(0x15, 0x15, 0x1a)
    } else {
        Color32::from_rgb(0xee, 0xf0, 0xf4)
    };
    let ink = ink.gamma_multiply(seen);
    let handles = l.handles && k.looped.is_none() && !k.locked && x1 - x0 > 26.0;
    let indent = if handles { 17.0 } else { 7.0 };
    // Cut off only where it does not fit: each cut is a drawing step of its own.
    let from = x0.max(l.left) + indent;
    let fits = x0 >= l.left && from + crate::form::measure(&name, 11.0, false) + 2.0 < right;
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(match fits {
        true => Rect::EVERYTHING,
        false => over,
    }));
    let q = P { p: &inside };
    if handles {
        crate::corner::handles(&q, r(x0, l.top + 1.0, x1, l.top + 1.0 + TITLE), k);
    }
    if from < right {
        q.own_text(from, l.top + 10.0, &name, 11.0, ink);
    }
    // Which automation lines show, and what else the clip is.
    let label = chip_label(l.tl.volume, l.tl.pan, l.tl.fx);
    let mut tag_right = right - 14.0;
    if let Some((x, w)) = chip_box(f64::from(x0), f64::from(x1), &label) {
        let (x, w) = (x as f32, w as f32);
        if x >= left && x + w <= right {
            let b = r(x, l.top + 2.0, x + w, l.top + TITLE);
            p.p.rect_filled(b, 3.0, Color32::from_rgba_unmultiplied(14, 14, 16, 140));
            let ink = Color32::from_gray(0xf2);
            let wide = p.text(x + 6.0, l.top + 8.0, &label, 10.0, ink);
            crate::menus::wedge(p, pos2(x + 13.0 + wide, l.top + 8.0), true, 1.0, ink);
            tag_right = x - 6.0;
        }
    }
    let tag: Vec<&str> = [
        (k.looped.is_some(), "Looped"),
        (k.more.grouped, "Grouped"),
        (k.locked, "Locked"),
    ]
    .iter()
    .filter(|t| t.0)
    .map(|t| t.1)
    .collect();
    if !tag.is_empty() {
        let tag = tag.join("  ");
        let w = crate::form::measure(&tag, 10.0, false);
        if tag_right - left > w + 40.0 {
            p.text(
                tag_right - w,
                l.top + 8.0,
                &tag,
                10.0,
                Color32::from_rgb(0x0e, 0x0e, 0x10),
            );
        }
    }
}

fn fades(p: &P, l: &Lane, k: &DemoClip, (x0, x1): (f32, f32), body: Rect) {
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(body));
    let (fi, fo) = (
        x0 + k.look.fade_in.length * l.tl.pps,
        x1 - k.look.fade_out.length * l.tl.pps,
    );
    let ends = [
        (&k.look.fade_in, x0, fi, true),
        (&k.look.fade_out, fo, x1, false),
    ];
    for (fade, from, to, rising) in ends {
        if fade.length <= 0.0 || to - from < 1.0 {
            continue;
        }
        // Only the part in view, a point for every two pixels.
        let (a, b) = (from.max(body.min.x - 2.0), to.min(body.max.x + 2.0));
        if b <= a {
            continue;
        }
        let n = (((b - a) / 2.0).ceil() as usize).max(2);
        let curve: Vec<Pos2> = (0..=n)
            .map(|i| {
                let x = a + (b - a) * i as f32 / n as f32;
                let t = (x - from) / (to - from);
                let g = fade.gain(if rising { t } else { 1.0 - t });
                pos2(x, body.max.y - g * body.height())
            })
            .collect();
        // The silent side is shaded.
        for w in curve.windows(2) {
            inside.rect_filled(r(w[0].x, body.min.y, w[1].x, w[0].y), 0.0, black(0.2));
        }
        inside.add(Shape::line(curve, Stroke::new(1.0, white(0.7))));
    }
    if x1 - x0 <= 30.0 {
        return;
    }
    for (at, fade, rising) in [(fi, &k.look.fade_in, true), (fo, &k.look.fade_out, false)] {
        if at < l.left - 8.0 || at > l.right + 8.0 {
            continue;
        }
        let bx = at.clamp(x0 + 8.0, x1 - 8.0).round() - 6.0;
        let b = Rect::from_min_size(pos2(bx, l.top + 1.0 + TITLE + 3.0), vec2(13.0, 13.0));
        p.rect(b, Color32::from_rgba_unmultiplied(14, 14, 16, 153));
        let light = Color32::from_rgba_unmultiplied(226, 232, 240, 184);
        for i in 0..13 {
            let t = (i as f32 + 0.5) / 13.0;
            let g = fade.gain(if rising { t } else { 1.0 - t });
            let x = b.min.x + i as f32;
            p.rect(r(x, b.max.y - g * 13.0, x + 1.0, b.max.y), light);
        }
        p.outline(b, Color32::from_rgba_unmultiplied(235, 238, 244, 178));
    }
}

/// The y of a line's value in a clip's or lane's box.
pub(crate) fn range_y(range: EnvRange, v: f64, body: Rect) -> f32 {
    let (top, high) = (f64::from(body.min.y) + 2.0, f64::from(body.height()) - 4.0);
    value_to_y(v, top, high, range) as f32
}

fn automation(p: &P, l: &Lane, k: &DemoClip, (x0, x1): (f32, f32), body: Rect) {
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(body));
    let fx = l.fx.as_ref();
    let lines = [
        (
            l.tl.volume,
            EnvKind::Volume,
            Color32::from_rgb(255, 215, 94),
        ),
        (l.tl.pan, EnvKind::Pan, Color32::from_rgb(120, 235, 255)),
        // An effect setting: the top is the control's highest value.
        (fx.is_some(), EnvKind::Fx, Color32::from_rgb(205, 150, 255)),
    ];
    for (on, kind, c) in lines {
        if !on {
            continue;
        }
        let points = crate::line_edit::line(k, kind, fx);
        let points = if k.looped.is_some() { &[] } else { points };
        let range = fx
            .filter(|_| kind == EnvKind::Fx)
            .map_or(range_of(kind), |f| f.range);
        let rest = fx.filter(|_| kind == EnvKind::Fx).map_or(0.0, |f| f.rest);
        let stroke = |c| Stroke::new(1.5, c);
        if points.is_empty() {
            let y = range_y(range, rest, body);
            let (a, b) = (x0.max(body.min.x), x1.min(body.max.x));
            p.p.line_segment([pos2(a, y), pos2(b, y)], stroke(c.gamma_multiply(0.8)));
            continue;
        }
        let at = |q: &(f32, f64)| pos2(x0 + q.0 * l.tl.pps, range_y(range, q.1, body));
        let mut line = vec![pos2(x0, at(&points[0]).y)];
        if kind == EnvKind::Fx && fx.is_some_and(|f| f.steps) {
            // On and off: each point holds until the next one.
            for w in points.windows(2) {
                line.push(at(&w[0]));
                line.push(at(&(w[1].0, w[0].1)));
            }
            line.extend(points.last().map(at));
        } else {
            line.extend(points.iter().map(at));
        }
        line.push(pos2(x1, at(&points[points.len() - 1]).y));
        inside.add(Shape::line(line, stroke(c)));
        let picked = l.picked.filter(|q| q.kind == kind).map(|q| &q.at);
        for (n, q) in points.iter().enumerate() {
            let q = at(q).round();
            if !(l.left - 6.0..l.right + 6.0).contains(&q.x) {
                continue;
            }
            let square = |half: f32, c: Color32| {
                inside.rect_filled(Rect::from_center_size(q, vec2(half, half)), 0.0, c);
            };
            if picked.is_some_and(|all| all.contains(&n)) {
                // Picked: larger, with a dark outline and a bright rim.
                square(10.0, black(0.8));
                square(8.0, Color32::WHITE);
                square(4.0, c);
            } else {
                square(6.0, c);
            }
        }
    }
}

fn gain(p: &P, b: Rect, db: f32) {
    p.p.rect_filled(b, 3.0, Color32::from_rgba_unmultiplied(14, 14, 16, 128));
    let s = Stroke::new(1.2, white(0.9));
    let cx = b.center().x;
    let line = |a: Pos2, c: Pos2| {
        p.p.line_segment([a, c], s);
    };
    let (t, m) = (b.min.y, b.max.y);
    line(pos2(cx, t + 2.5), pos2(cx, m - 2.5));
    for dx in [-2.5, 2.5] {
        line(pos2(cx + dx, t + 5.0), pos2(cx, t + 2.5));
        line(pos2(cx + dx, m - 5.0), pos2(cx, m - 2.5));
    }
    let db = (f64::from(db) * 10.0).round() / 10.0;
    if db != 0.0 {
        let text = format!("{}{db:.1} dB", if db > 0.0 { "+" } else { "" });
        let w = crate::form::measure(&text, 10.0, false);
        let back = r(b.max.x + 3.0, t, b.max.x + 11.0 + w, m);
        p.p.rect_filled(back, 3.0, Color32::from_rgba_unmultiplied(14, 14, 16, 140));
        p.p.text(
            pos2(b.max.x + 7.0, b.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            FontId::proportional(10.0),
            Color32::from_gray(0xf2),
        );
    }
}
