// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Draws the web interface's 16 x 16 icons natively. The markup (paths, rectangles, circles with
//! fill, stroke, width and opacity) is read from `icon_data.rs`, which `reference/gen-icons.py`
//! copies out of the Svelte files, so both interfaces draw the same shapes. Dashed strokes are
//! drawn; round line caps are not (the web page draws them, these icons lose a pixel or two).

use crate::icon_data::ICONS;
use crate::shell::P;
use egui::epaint::{Mesh, PathShape};
use egui::{pos2, Color32, Pos2, Shape, Stroke};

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

fn area(p: &[Pos2]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (u, v) = (p[i], p[(i + 1) % p.len()]);
        a += u.x * v.y - v.x * u.y;
    }
    a / 2.0
}

/// Fills a simple polygon by ear clipping (so concave shapes fill correctly).
fn fill(pts: &[Pos2], colour: Color32) -> Option<Shape> {
    if pts.len() < 3 {
        return None;
    }
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    if area(pts) < 0.0 {
        idx.reverse();
    }
    let mut mesh = Mesh::default();
    for p in pts {
        mesh.colored_vertex(*p, colour);
    }
    let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut guard = 0;
    while idx.len() > 3 && guard < 500 {
        guard += 1;
        let n = idx.len();
        let mut clipped = false;
        for i in 0..n {
            let (a, b, c) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            if cross(pts[a], pts[b], pts[c]) <= 0.0 {
                continue;
            }
            let inside = idx.iter().any(|&o| {
                o != a && o != b && o != c && {
                    let (d1, d2, d3) = (
                        cross(pts[a], pts[b], pts[o]),
                        cross(pts[b], pts[c], pts[o]),
                        cross(pts[c], pts[a], pts[o]),
                    );
                    d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
                }
            });
            if !inside {
                mesh.add_triangle(a as u32, b as u32, c as u32);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        mesh.add_triangle(idx[0] as u32, idx[1] as u32, idx[2] as u32);
    }
    Some(Shape::mesh(mesh))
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

/// Draws icon `name` centred at (`cx`, `cy`), `size` pixels square, in `colour`.
pub(crate) fn draw(p: &P, name: &str, cx: f32, cy: f32, size: f32, colour: Color32) {
    let Some((_, view, markup)) = ICONS.iter().chain(MORE).find(|(n, _, _)| *n == name) else {
        return;
    };
    let k = size / view;
    let (ox, oy) = (cx - size / 2.0, cy - size / 2.0);
    for el in markup.split('<').skip(1) {
        let tag = format!(" {}", el.trim_end());
        let kind = el.split_whitespace().next().unwrap_or("");
        let subs = match kind {
            "path" => attr(&tag, "d").map(parse_path).unwrap_or_default(),
            "rect" => vec![rounded(
                num(&tag, "x"),
                num(&tag, "y"),
                num(&tag, "width"),
                num(&tag, "height"),
                num(&tag, "rx"),
            )],
            "circle" => {
                let (ccx, ccy, cr) = (num(&tag, "cx"), num(&tag, "cy"), num(&tag, "r"));
                let centre = pos2(ox + ccx * k, oy + ccy * k);
                let opacity = attr(&tag, "opacity")
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(1.0);
                let col = colour.gamma_multiply(opacity);
                if attr(&tag, "fill").is_none_or(|f| f != "none") {
                    p.p.circle_filled(centre, cr * k, col);
                }
                if attr(&tag, "stroke").is_some_and(|v| v != "none") {
                    let w = attr(&tag, "stroke-width")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(1.0);
                    p.p.circle_stroke(centre, cr * k, Stroke::new(w * k, col));
                }
                continue;
            }
            _ => continue,
        };
        let opacity = attr(&tag, "opacity")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(1.0);
        let col = colour.gamma_multiply(opacity);
        let filled = attr(&tag, "fill").is_none_or(|f| f != "none");
        let stroked = attr(&tag, "stroke").is_some_and(|s| s != "none");
        let width = attr(&tag, "stroke-width")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(1.0)
            * k;
        for s in subs {
            let pts: Vec<Pos2> = s
                .pts
                .iter()
                .map(|q| pos2(ox + q.x * k, oy + q.y * k))
                .collect();
            if filled && !stroked || (filled && attr(&tag, "fill").is_some()) {
                if let Some(sh) = fill(&pts, col) {
                    p.p.add(sh);
                }
            }
            if stroked && pts.len() >= 2 {
                let st = Stroke::new(width, col);
                if let Some((dash, gap)) = attr(&tag, "stroke-dasharray").and_then(|d| {
                    let mut it = d.split_whitespace().filter_map(|v| v.parse::<f32>().ok());
                    Some((it.next()?, it.next()?))
                }) {
                    let mut line = pts.clone();
                    if s.closed {
                        line.push(pts[0]);
                    }
                    for shape in Shape::dashed_line(&line, st, dash * k, gap * k) {
                        p.p.add(shape);
                    }
                    continue;
                }
                p.p.add(Shape::Path(PathShape {
                    points: pts,
                    closed: s.closed,
                    fill: Color32::TRANSPARENT,
                    stroke: st.into(),
                }));
            }
        }
    }
}
