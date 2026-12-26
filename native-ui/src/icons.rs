// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Draws the web interface's 16 x 16 icons natively. The markup (paths, rectangles, circles with
//! fill, stroke, width and opacity) is read from `icon_data.rs`, which `reference/gen-icons.py`
//! copies out of the Svelte files, so both interfaces draw the same shapes. They are
//! turned into pixels here, each as strong as the share of it that is covered.

use crate::icon_data::ICONS;
use crate::shell::P;
use egui::epaint::Mesh;
use egui::{pos2, vec2, Color32, Pos2, Rect, Shape};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

struct Sub {
    pts: Vec<Pos2>,
    closed: bool,
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    let end = tag[at..].find('"')?;
    Some(&tag[at..at + end])
}

fn num(tag: &str, name: &str) -> f32 {
    attr(tag, name).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

struct Nums<'a> {
    s: &'a [u8],
    i: usize,
}

impl Nums<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] == b' ' || self.s[self.i] == b',') {
            self.i += 1;
        }
    }
    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip();
        self.s.get(self.i).copied().filter(u8::is_ascii_alphabetic)
    }
    fn more(&mut self) -> bool {
        self.skip();
        self.i < self.s.len() && !self.s[self.i].is_ascii_alphabetic()
    }
    /// An arc flag: one character, 0 or 1, with no separator needed after it.
    fn flag(&mut self) -> bool {
        self.skip();
        let on = self.s.get(self.i) == Some(&b'1');
        self.i += 1;
        on
    }
    fn next(&mut self) -> f32 {
        self.skip();
        let start = self.i;
        if self.i < self.s.len() && (self.s[self.i] == b'-' || self.s[self.i] == b'+') {
            self.i += 1;
        }
        let mut dot = false;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c.is_ascii_digit() {
                self.i += 1;
            } else if c == b'.' && !dot {
                dot = true;
                self.i += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.s[start..self.i])
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(0.0)
    }
}

fn cubic(a: Pos2, b: Pos2, c: Pos2, d: Pos2, out: &mut Vec<Pos2>) {
    for k in 1..=12 {
        let t = k as f32 / 12.0;
        let u = 1.0 - t;
        out.push(pos2(
            u * u * u * a.x + 3.0 * u * u * t * b.x + 3.0 * u * t * t * c.x + t * t * t * d.x,
            u * u * u * a.y + 3.0 * u * u * t * b.y + 3.0 * u * t * t * c.y + t * t * t * d.y,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn arc(
    from: Pos2,
    rx: f32,
    ry: f32,
    rot: f32,
    large: bool,
    sweep: bool,
    to: Pos2,
    out: &mut Vec<Pos2>,
) {
    if rx == 0.0 || ry == 0.0 || from == to {
        out.push(to);
        return;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    let phi = rot.to_radians();
    let (cp, sp) = (phi.cos(), phi.sin());
    let dx = (from.x - to.x) / 2.0;
    let dy = (from.y - to.y) / 2.0;
    let x1 = cp * dx + sp * dy;
    let y1 = -sp * dx + cp * dy;
    let lam = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lam > 1.0 {
        rx *= lam.sqrt();
        ry *= lam.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut k = (num / den).max(0.0).sqrt();
    if large == sweep {
        k = -k;
    }
    let cxp = k * rx * y1 / ry;
    let cyp = -k * ry * x1 / rx;
    let cx = cp * cxp - sp * cyp + (from.x + to.x) / 2.0;
    let cy = sp * cxp + cp * cyp + (from.y + to.y) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let t1 = ang(1.0, 0.0, (x1 - cxp) / rx, (y1 - cyp) / ry);
    let mut dt = ang(
        (x1 - cxp) / rx,
        (y1 - cyp) / ry,
        (-x1 - cxp) / rx,
        (-y1 - cyp) / ry,
    );
    if !sweep && dt > 0.0 {
        dt -= std::f32::consts::TAU;
    } else if sweep && dt < 0.0 {
        dt += std::f32::consts::TAU;
    }
    for i in 1..=16 {
        let t = t1 + dt * i as f32 / 16.0;
        let (ex, ey) = (rx * t.cos(), ry * t.sin());
        out.push(pos2(cp * ex - sp * ey + cx, sp * ex + cp * ey + cy));
    }
}

fn parse_path(d: &str) -> Vec<Sub> {
    let mut n = Nums {
        s: d.as_bytes(),
        i: 0,
    };
    let mut subs: Vec<Sub> = Vec::new();
    let (mut cur, mut start) = (pos2(0.0, 0.0), pos2(0.0, 0.0));
    let mut last_c: Option<Pos2> = None;
    let mut cmd = b'M';
    loop {
        if let Some(c) = n.peek_cmd() {
            cmd = c;
            n.i += 1;
        } else if !n.more() {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let off = |p: Pos2, cur: Pos2| {
            if rel {
                pos2(cur.x + p.x, cur.y + p.y)
            } else {
                p
            }
        };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let p = off(pos2(n.next(), n.next()), cur);
                subs.push(Sub {
                    pts: vec![p],
                    closed: false,
                });
                cur = p;
                start = p;
                cmd = if rel { b'l' } else { b'L' };
                last_c = None;
            }
            b'L' | b'H' | b'V' => {
                let p = match cmd.to_ascii_uppercase() {
                    b'H' => {
                        let x = n.next();
                        pos2(if rel { cur.x + x } else { x }, cur.y)
                    }
                    b'V' => {
                        let y = n.next();
                        pos2(cur.x, if rel { cur.y + y } else { y })
                    }
                    _ => off(pos2(n.next(), n.next()), cur),
                };
                if let Some(s) = subs.last_mut() {
                    s.pts.push(p);
                }
                cur = p;
                last_c = None;
            }
            b'C' | b'S' => {
                let c1 = if cmd.eq_ignore_ascii_case(&b'C') {
                    off(pos2(n.next(), n.next()), cur)
                } else {
                    last_c.map_or(cur, |l| pos2(2.0 * cur.x - l.x, 2.0 * cur.y - l.y))
                };
                let c2 = off(pos2(n.next(), n.next()), cur);
                let p = off(pos2(n.next(), n.next()), cur);
                if let Some(s) = subs.last_mut() {
                    cubic(cur, c1, c2, p, &mut s.pts);
                }
                last_c = Some(c2);
                cur = p;
            }
            b'A' => {
                let (rx, ry, rot) = (n.next(), n.next(), n.next());
                let (large, sweep) = (n.flag(), n.flag());
                let p = off(pos2(n.next(), n.next()), cur);
                if let Some(s) = subs.last_mut() {
                    arc(cur, rx, ry, rot, large, sweep, p, &mut s.pts);
                }
                cur = p;
                last_c = None;
            }
            b'Z' => {
                if let Some(s) = subs.last_mut() {
                    s.closed = true;
                }
                cur = start;
                last_c = None;
            }
            _ => break,
        }
    }
    subs
}

fn rounded(x: f32, y: f32, w: f32, h: f32, rx: f32) -> Sub {
    let rx = rx.min(w / 2.0).min(h / 2.0);
    if rx <= 0.0 {
        return Sub {
            pts: vec![
                pos2(x, y),
                pos2(x + w, y),
                pos2(x + w, y + h),
                pos2(x, y + h),
            ],
            closed: true,
        };
    }
    let mut pts = Vec::new();
    for (cx, cy, a0) in [
        (x + w - rx, y + rx, -90.0_f32),
        (x + w - rx, y + h - rx, 0.0),
        (x + rx, y + h - rx, 90.0),
        (x + rx, y + rx, 180.0),
    ] {
        for k in 0..=6 {
            let a = (a0 + 90.0 * k as f32 / 6.0).to_radians();
            pts.push(pos2(cx + rx * a.cos(), cy + rx * a.sin()));
        }
    }
    Sub { pts, closed: true }
}

/// The Libraries panel's icons, as in `LibrariesPanel.svelte`.
const MORE: &[(&str, f32, &str)] = &[
    ("polarity", 16.0, "<circle cx=\"8\" cy=\"8\" r=\"4.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\" /><path d=\"M3.5 13.5l9-11\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\" />"),
    ("lib-filter", 16.0, "<path d=\"M2 3h12l-4.5 5.5V13l-3-1.5V8.5z\" fill=\"currentColor\" />"),
    ("lib-group", 16.0, "<path d=\"M2 3h12v2H2zM2 7h12v2H2zM2 11h8v2H2z\" fill=\"currentColor\" />"),
    ("lib-sort", 16.0, "<path d=\"M5 2v10M2 9.5l3 3 3-3\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" /><path d=\"M10 3h5v2h-5zM10 7h4v2h-4zM10 11h3v2h-3z\" fill=\"currentColor\" />"),
    ("lib-tiles", 16.0, "<path d=\"M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z\" fill=\"currentColor\" />"),
    ("lib-rows", 16.0, "<path d=\"M2 3h12v2H2zM2 7h12v2H2zM2 11h12v2H2z\" fill=\"currentColor\" />"),
    ("lib-add", 16.0, "<path d=\"M8 2v12M2 8h12\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" />"),
    ("lib-down", 16.0, "<path d=\"M4 6l4 4 4-4\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" />"),
    ("lib-right", 16.0, "<path d=\"M6 4l4 4-4 4\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" />"),
    ("lib-more", 16.0, "<path d=\"M7 2.5h2v2H7zM7 7h2v2H7zM7 11.5h2v2H7z\" fill=\"currentColor\" />"),
    ("lib-play", 16.0, "<path d=\"M5 3.5v9l7-4.5z\" fill=\"currentColor\" />"),
    ("lib-stop", 16.0, "<path d=\"M4 4h8v8H4z\" fill=\"currentColor\" />"),
];

/// An icon's pixels: from the left and top in whole pixels, how many alike in a row, how covered.
type Ink = Vec<(i32, i32, i32, u8)>;
/// An icon's name, its size and where it lies between two pixels.
type Key = (&'static str, u32, u8, u8);

thread_local! {
    /// Icons already worked out, by name, size and where they lie between two pixels.
    static MADE: RefCell<HashMap<Key, Rc<Ink>>> = RefCell::default();
}

/// Lines drawn over each pixel, one below the other.
const FINE: usize = 8;
/// Places between two pixels that are told apart.
const STEPS: f32 = 8.0;

/// Draws icon `name` centred at (`cx`, `cy`), `size` pixels square, in `colour`. Each pixel is as
/// strong as the share of it that is covered, as the browser draws the same markup.
pub(crate) fn draw(p: &P, name: &str, cx: f32, cy: f32, size: f32, colour: Color32) {
    let Some((name, view, markup)) = ICONS.iter().chain(MORE).find(|(n, _, _)| *n == name) else {
        return;
    };
    let dots = p.p.ctx().pixels_per_point();
    let from = pos2((cx - size / 2.0) * dots, (cy - size / 2.0) * dots);
    let (fx, fy) = (
        ((from.x - from.x.floor()) * STEPS).round() as u8,
        ((from.y - from.y.floor()) * STEPS).round() as u8,
    );
    let key = (*name, (size * dots).to_bits(), fx, fy);
    let ink = MADE.with_borrow_mut(|made| {
        if made.len() > 4000 {
            made.clear();
        }
        let make = || {
            let at = pos2(f32::from(fx) / STEPS, f32::from(fy) / STEPS);
            Rc::new(ink(markup, *view, size * dots, at))
        };
        made.entry(key).or_insert_with(make).clone()
    });
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(ink.len() * 4);
    mesh.reserve_triangles(ink.len() * 2);
    for &(x, y, n, a) in ink.iter() {
        let (x, y) = (from.x.floor() + x as f32, from.y.floor() + y as f32);
        let b = Rect::from_min_max(
            pos2(x / dots, y / dots),
            pos2((x + n as f32) / dots, (y + 1.0) / dots),
        );
        mesh.add_colored_rect(b, colour.gamma_multiply(f32::from(a) / 255.0));
    }
    p.p.add(Shape::mesh(mesh));
}

/// Which pixels an icon covers, drawn `size` pixels square with its corner at `at`.
fn ink(markup: &str, view: f32, size: f32, at: Pos2) -> Ink {
    let k = size / view;
    let n = size.ceil() as usize + 2;
    let mut all = vec![0.0f32; n * n];
    for el in markup.split('<').skip(1) {
        let tag = format!(" {}", el.trim_end());
        let mut subs = match el.split_whitespace().next().unwrap_or("") {
            "path" => attr(&tag, "d").map(parse_path).unwrap_or_default(),
            "rect" => vec![rounded(
                num(&tag, "x"),
                num(&tag, "y"),
                num(&tag, "width"),
                num(&tag, "height"),
                num(&tag, "rx"),
            )],
            "circle" => vec![round(
                pos2(num(&tag, "cx"), num(&tag, "cy")),
                num(&tag, "r"),
                48,
            )],
            _ => continue,
        };
        for q in subs.iter_mut().flat_map(|s| s.pts.iter_mut()) {
            *q = pos2(at.x + q.x * k, at.y + q.y * k);
        }
        let share = |name: &str| attr(&tag, name).and_then(|v| v.parse::<f32>().ok());
        let opacity = share("opacity").unwrap_or(1.0);
        let stroke = attr(&tag, "stroke").filter(|s| *s != "none");
        let fill = attr(&tag, "fill");
        if fill.map_or(stroke.is_none(), |f| f != "none") {
            let area: Vec<Vec<Pos2>> = subs.iter().map(|s| s.pts.clone()).collect();
            lay(&mut all, n, &area, opacity, false);
        }
        if let Some(what) = stroke {
            let half = share("stroke-width").unwrap_or(1.0) * k / 2.0;
            let round = attr(&tag, "stroke-linecap") == Some("round");
            let dash = attr(&tag, "stroke-dasharray").and_then(|d| {
                let mut it = d.split_whitespace().filter_map(|v| v.parse::<f32>().ok());
                Some((it.next()? * k, it.next()? * k))
            });
            let mut area = Vec::new();
            for s in subs {
                match dash {
                    Some(d) => dashes(s, d)
                        .iter()
                        .for_each(|s| outline(s, half, round, &mut area)),
                    None => outline(&s, half, round, &mut area),
                }
            }
            // A line in the panel's own colour cuts through what is under it.
            lay(&mut all, n, &area, opacity, what != "currentColor");
        }
    }
    let mut out: Ink = Vec::new();
    for (i, v) in all.iter().enumerate() {
        let a = (v * 255.0).round() as u8;
        let (x, y) = ((i % n) as i32, (i / n) as i32);
        if a < 4 {
            continue;
        }
        match out.last_mut() {
            Some(l) if l.1 == y && l.0 + l.2 == x && l.3 == a => l.2 += 1,
            _ => out.push((x, y, 1, a)),
        }
    }
    out
}

fn round(c: Pos2, radius: f32, corners: usize) -> Sub {
    let turn = std::f32::consts::TAU / corners as f32;
    let at = |i: usize| c + vec2((i as f32 * turn).cos(), (i as f32 * turn).sin()) * radius;
    Sub {
        pts: (0..corners).map(at).collect(),
        closed: true,
    }
}

/// The pieces of a dashed line.
fn dashes(s: Sub, (on, off): (f32, f32)) -> Vec<Sub> {
    let mut line = s.pts;
    if s.closed {
        line.extend(line.first().copied());
    }
    let mut out: Vec<Sub> = Vec::new();
    let (mut left, mut drawn) = (on, true);
    let open = |p: Pos2| Sub {
        pts: vec![p],
        closed: false,
    };
    out.extend(line.first().map(|p| open(*p)));
    for w in line.windows(2) {
        let long = (w[1] - w[0]).length();
        let mut gone = 0.0;
        while gone < long {
            let step = left.min(long - gone);
            gone += step;
            left -= step;
            let p = w[0] + (w[1] - w[0]) * (gone / long);
            if let Some(l) = out.last_mut().filter(|_| drawn) {
                l.pts.push(p);
            }
            if left <= 1e-4 {
                drawn = !drawn;
                left = if drawn { on } else { off };
                if drawn {
                    out.push(open(p));
                }
            }
        }
    }
    out
}

/// The areas a line covers, all turning the same way so that they add up.
fn outline(s: &Sub, half: f32, ends_round: bool, out: &mut Vec<Vec<Pos2>>) {
    let mut pts = s.pts.clone();
    pts.dedup_by(|a, b| (*a - *b).length() < 1e-4);
    if s.closed && pts.len() > 2 && (pts[0] - pts[pts.len() - 1]).length() < 1e-4 {
        pts.pop();
    }
    let n = pts.len();
    if n < 2 {
        return;
    }
    let mut push = |mut a: Vec<Pos2>| {
        let turn: f32 = (0..a.len())
            .map(|i| {
                let (u, v) = (a[i], a[(i + 1) % a.len()]);
                u.x * v.y - v.x * u.y
            })
            .sum();
        if turn < 0.0 {
            a.reverse();
        }
        out.push(a);
    };
    let side = |a: Pos2, b: Pos2| {
        let d = (b - a).normalized();
        vec2(-d.y, d.x) * half
    };
    let lines = if s.closed { n } else { n - 1 };
    for i in 0..lines {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let o = side(a, b);
        push(vec![a + o, b + o, b - o, a - o]);
    }
    let bends = if s.closed { 0..n } else { 1..n - 1 };
    for i in bends {
        let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (o, q) = (side(a, b), side(b, c));
        // The outer side of the bend.
        let turn = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        let (o, q) = if turn > 0.0 { (-o, -q) } else { (o, q) };
        let mid = o + q;
        // A sharp bend is cut off, as in the browser.
        let long = half * half * 2.0 / mid.length_sq().max(1e-6);
        match (mid * long).length() <= half * 4.0 {
            true => push(vec![b, b + o, b + mid * long, b + q]),
            false => push(vec![b, b + o, b + q]),
        }
    }
    if ends_round && !s.closed {
        push(round(pts[0], half, 24).pts);
        push(round(pts[n - 1], half, 24).pts);
    }
}

/// Lays `area` over the picture, `n` pixels wide. With `cut` it takes away what is there.
fn lay(all: &mut [f32], n: usize, area: &[Vec<Pos2>], strength: f32, cut: bool) {
    let mut row = vec![0.0f32; n];
    for y in 0..n {
        row.fill(0.0);
        for f in 0..FINE {
            let at = y as f32 + (f as f32 + 0.5) / FINE as f32;
            let mut cross: Vec<(f32, i32)> = Vec::new();
            for a in area {
                for i in 0..a.len() {
                    let (u, v) = (a[i], a[(i + 1) % a.len()]);
                    if (u.y <= at) != (v.y <= at) {
                        let x = u.x + (v.x - u.x) * (at - u.y) / (v.y - u.y);
                        cross.push((x, if u.y < v.y { 1 } else { -1 }));
                    }
                }
            }
            cross.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut inside = 0;
            for w in cross.windows(2) {
                inside += w[0].1;
                if inside == 0 {
                    continue;
                }
                let (a, b) = (w[0].0.max(0.0), w[1].0.min(n as f32));
                let mut x = a.floor();
                while x < b {
                    let part = b.min(x + 1.0) - a.max(x);
                    row[x as usize] += part / FINE as f32;
                    x += 1.0;
                }
            }
        }
        for (x, v) in row.iter().enumerate() {
            let v = (v * strength).clamp(0.0, 1.0);
            let was = &mut all[y * n + x];
            *was = if cut {
                *was * (1.0 - v)
            } else {
                *was + v * (1.0 - *was)
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_cover_their_pixels() {
        let find = |name: &str| ICONS.iter().chain(MORE).find(|i| i.0 == name).unwrap();
        let share = |i: &Ink, x: i32, y: i32| {
            let hit = i.iter().find(|l| l.1 == y && l.0 <= x && x < l.0 + l.2);
            hit.map_or(0, |l| l.3)
        };
        // Whole squares are whole, and nothing is drawn between them.
        let tiles = ink(find("lib-tiles").2, 16.0, 16.0, pos2(0.0, 0.0));
        assert_eq!((share(&tiles, 2, 2), share(&tiles, 7, 2)), (255, 0));
        // A line one and a half wide is one pixel and two quarters, and stops where it ends.
        let line = ink(
            "<path d=\"M2 8.5h6\" stroke=\"currentColor\" stroke-width=\"1.5\" />",
            16.0,
            16.0,
            pos2(0.0, 0.0),
        );
        assert_eq!((share(&line, 3, 8), share(&line, 8, 8)), (255, 0));
        assert!((60..70).contains(&share(&line, 3, 7)));
        // Every icon has something to show.
        for (name, view, markup) in ICONS.iter().chain(MORE) {
            let all = ink(markup, *view, 14.0, pos2(0.0, 0.0));
            assert!(!all.is_empty() || markup.contains("<text"), "{name}");
        }
    }
}
