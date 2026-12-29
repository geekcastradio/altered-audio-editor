// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The pointer's shape over everything in the window, as in the normal view: the system's own
//! shapes, and three pictures of this program's own (the Razor's blade, and a bracket with an
//! arrow over a clip's left and right edge).

use egui::{CursorIcon, Pos2, Rect};

use crate::shell::{layout, r, Scene, View};

/// The pointers the program draws itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    Razor,
    TrimLeft,
    TrimRight,
}

pub const OWN: [Own; 3] = [Own::Razor, Own::TrimLeft, Own::TrimRight];

const INK: [u8; 3] = [0x11, 0x11, 0x11];

/// A shape in the picture's own points.
enum Shape {
    Fill(Vec<Pos2>, [u8; 3]),
    /// A line through the points, closed or not, with square ends.
    Line(Vec<Pos2>, bool, f32, [u8; 3]),
}

fn points(p: &[(f32, f32)]) -> Vec<Pos2> {
    p.iter().map(|(x, y)| egui::pos2(*x, *y)).collect()
}

fn turned(p: Vec<Pos2>, angle: f32, about: f32) -> Vec<Pos2> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let turn = |q: Pos2| {
        let (x, y) = (q.x - about, q.y - about);
        egui::pos2(about + x * cos - y * sin, about + x * sin + y * cos)
    };
    p.into_iter().map(turn).collect()
}

impl Own {
    /// Its picture's side, and the point that points, both at 100%.
    fn plan(self) -> (f32, (f32, f32)) {
        match self {
            Own::Razor => (26.0, (4.0, 19.0)),
            Own::TrimLeft => (22.0, (9.0, 11.0)),
            Own::TrimRight => (22.0, (13.0, 11.0)),
        }
    }

    fn shapes(self) -> Vec<Shape> {
        if self == Own::Razor {
            let at = |p: &[(f32, f32)]| turned(points(p), -35.0, 13.0);
            let blade = at(&[(3.0, 9.0), (23.0, 9.0), (23.0, 18.0), (3.0, 18.0)]);
            let back = at(&[(3.0, 9.0), (5.5, 6.0), (20.5, 6.0), (23.0, 9.0)]);
            let slot = at(&[(9.6, 13.2), (16.4, 13.2)]);
            let hole = |x: f32| at(&[(x - 0.1, 13.2), (x + 0.1, 13.2)]);
            return vec![
                Shape::Fill(blade.clone(), [0xec, 0xee, 0xf2]),
                Shape::Line(blade, true, 1.2, INK),
                Shape::Fill(back.clone(), [0xc9, 0xcc, 0xd4]),
                Shape::Line(back, true, 1.2, INK),
                Shape::Line(slot, false, 2.4, INK),
                Shape::Line(hole(6.0), false, 2.4, INK),
                Shape::Line(hole(20.0), false, 2.4, INK),
            ];
        }
        let right = self == Own::TrimRight;
        let at = |p: &[(f32, f32)]| {
            let all = points(p).into_iter();
            all.map(|q| match right {
                true => egui::pos2(22.0 - q.x, q.y),
                false => q,
            })
            .collect::<Vec<_>>()
        };
        let bracket = at(&[(12.0, 3.0), (9.0, 3.0), (9.0, 19.0), (12.0, 19.0)]);
        let shaft = at(&[(20.0, 11.0), (13.0, 11.0)]);
        let head = at(&[(16.0, 8.0), (13.0, 11.0), (16.0, 14.0)]);
        let light = [0xf2, 0xf2, 0xf5];
        vec![
            Shape::Line(bracket.clone(), false, 3.6, INK),
            Shape::Line(shaft.clone(), false, 3.4, INK),
            Shape::Line(head.clone(), false, 3.4, INK),
            Shape::Line(bracket, false, 1.6, light),
            Shape::Line(shaft, false, 1.4, light),
            Shape::Line(head, false, 1.4, light),
        ]
    }

    /// The picture at `scale`: RGBA, its side in pixels, and the pixel that points.
    pub fn picture(self, scale: f32) -> (Vec<u8>, u16, (u16, u16)) {
        const SUB: usize = 4;
        let (side, spot) = self.plan();
        let n = (side * scale).round() as usize;
        let shapes = self.shapes();
        let mut out = vec![0u8; n * n * 4];
        for (i, px) in out.chunks_exact_mut(4).enumerate() {
            let (mut sum, mut hits) = ([0u32; 3], 0u32);
            for s in 0..SUB * SUB {
                let part = |k: usize| (k as f32 + 0.5) / SUB as f32;
                let q = egui::pos2(
                    ((i % n) as f32 + part(s % SUB)) / scale,
                    ((i / n) as f32 + part(s / SUB)) / scale,
                );
                let top = shapes.iter().rev().find_map(|s| s.colour_at(q));
                if let Some(c) = top {
                    hits += 1;
                    sum.iter_mut().zip(c).for_each(|(a, b)| *a += u32::from(b));
                }
            }
            if hits > 0 {
                for (to, of) in px.iter_mut().zip(sum) {
                    *to = (of / hits) as u8;
                }
                px[3] = (hits * 255 / (SUB * SUB) as u32) as u8;
            }
        }
        let at = |v: f32| (v * scale).round() as u16;
        (out, n as u16, (at(spot.0), at(spot.1)))
    }
}

impl Shape {
    fn colour_at(&self, q: Pos2) -> Option<[u8; 3]> {
        match self {
            Shape::Fill(p, c) => inside(p, q).then_some(*c),
            Shape::Line(p, closed, wide, c) => {
                let last = closed.then(|| (p[p.len() - 1], p[0]));
                let near = |(a, b): (Pos2, Pos2)| near_line(a, b, q) <= wide / 2.0;
                let any = p.windows(2).map(|w| (w[0], w[1])).chain(last).any(near);
                any.then_some(*c)
            }
        }
    }
}

fn inside(p: &[Pos2], q: Pos2) -> bool {
    let mut within = false;
    for (i, a) in p.iter().enumerate() {
        let b = p[(i + 1) % p.len()];
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            within = !within;
        }
    }
    within
}

fn near_line(a: Pos2, b: Pos2, q: Pos2) -> f32 {
    let along = b - a;
    let t = ((q - a).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + along * t - q).length()
}

/// The shape for what a press on a panel's thing would ask for.
fn of_act(act: &str) -> Option<CursorIcon> {
    let starts = |all: &[&str]| all.iter().any(|k| act.starts_with(k));
    if starts(&["number:", "words:", "area:"]) {
        return Some(CursorIcon::Text);
    }
    if act.starts_with("knob:") && act != "knob:mix" {
        return Some(CursorIcon::ResizeVertical);
    }
    if starts(&["time:", "edge:"]) {
        return Some(CursorIcon::ResizeHorizontal);
    }
    None
}

impl View {
    /// The pointer over a dialog, an effect's window or a panel. None where the usual arrow is
    /// right; the outer None where none of them is under `at`.
    fn panel_pointer(&self, w: f32, h: f32, at: Pos2) -> Option<Option<CursorIcon>> {
        #[cfg(all(feature = "media", not(test)))]
        if let Some(c) = self.over_pointer(w, h, at) {
            return Some(c);
        }
        for id in crate::small_panels::BUILT {
            let rect = self.dock.rect(w, h, id);
            if rect.contains(at) {
                let act = self.small_form(id, rect).hit(at);
                return Some(act.and_then(|a| of_act(&a)));
            }
        }
        None
    }

    /// The pointer over a dialog or an effect's window; the outer None where neither is.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn over_pointer(&self, w: f32, h: f32, at: Pos2) -> Option<Option<CursorIcon>> {
        if let Some(p) = self.modal_placed(w, h) {
            let act = p.body.hit(at).filter(|_| p.inside.contains(at));
            return Some(act.and_then(|a| of_act(&a)));
        }
        let page = self.fx_page(w, h, None)?;
        let over = page.win.contains(at);
        over.then(|| page.find(at).and_then(|a| a.pointer()))
    }

    /// The pointer over the Mixer: its faders, pans and the levels of its sends.
    fn mixer_pointer(&self, editor: Rect, at: Pos2) -> Option<CursorIcon> {
        let (who, p) = self.mixer_under(editor, at)?;
        if p.fader.contains(at) {
            return Some(CursorIcon::ResizeVertical);
        }
        let pans = who != crate::mixer::Who::Master && !self.in_room();
        (pans && p.pan.contains(at)).then_some(CursorIcon::ResizeHorizontal)
    }

    /// The pointer over the overview and the tracks' scroll bar.
    pub(crate) fn overview_pointer(&self, editor: Rect, at: Pos2) -> Option<CursorIcon> {
        use crate::lanes_look::Hold;
        use CursorIcon as C;
        let tl = self.timeline();
        let long = crate::rows::length(&self.tracks, &self.master.buses);
        let strip = crate::lanes_look::strip(editor);
        if strip.contains(at) {
            let (x, wide) = crate::lanes_look::window(editor, tl, self.end);
            let px = at.x - strip.min.x;
            let edge = (px - x).abs() <= 5.0 || (px - x - wide).abs() <= 5.0;
            return Some(match edge {
                true => C::ResizeHorizontal,
                false if px > x && px < x + wide => C::Grab,
                false => C::PointingHand,
            });
        }
        let hold = crate::lanes_look::pressed(editor, long, tl, self.end, at);
        if !matches!(hold, Some((Hold::Bar(_), _))) {
            return None;
        }
        let thumb = crate::lanes_look::bar(editor, long, tl).1;
        let end = (at.y - thumb.min.y).abs() < 7.0 || (at.y - thumb.max.y).abs() < 7.0;
        Some(if end {
            C::ResizeVertical
        } else {
            C::PointingHand
        })
    }

    /// The pointer over the parts of the window that are not lanes.
    pub(crate) fn plain_pointer(&self, w: f32, h: f32, at: Pos2) -> Option<CursorIcon> {
        if self.dialog.is_some() {
            return None;
        }
        if let Some(c) = self.panel_pointer(w, h, at) {
            return c;
        }
        let l = layout(w, h);
        // The search box over the list of files.
        let f = l.files;
        let search = r(
            f.min.x + 128.0,
            f.min.y + 29.0,
            f.max.x - 4.0,
            f.min.y + 47.0,
        );
        if f != crate::dock::HIDDEN && search.contains(at) {
            return Some(CursorIcon::Text);
        }
        if self.scene == Scene::Mixer && l.editor.contains(at) {
            return self.mixer_pointer(l.editor, at);
        }
        None
    }

    /// The program's own pointer over `at`, which is shown in place of what `pointer_shape` gives.
    pub fn own_pointer(&self, w: f32, h: f32, at: Pos2) -> Option<Own> {
        if self.scene != Scene::Multitrack
            || !self.nothing_open()
            || self.panel_pointer(w, h, at).is_some()
        {
            return None;
        }
        if self.lane_cursor(w, h, at) == Some(CursorIcon::Crosshair) {
            return Some(Own::Razor);
        }
        self.trim_under(w, h, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_have_their_point_on_them_and_clear_corners() {
        for own in OWN {
            for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
                let (px, n, (x, y)) = own.picture(scale);
                let n = usize::from(n);
                assert_eq!(px.len(), n * n * 4);
                assert!(usize::from(x) < n && usize::from(y) < n);
                assert_eq!(px[3], 0, "{own:?}: the corner is clear");
                let shown = px.chunks(4).filter(|p| p[3] > 0).count();
                assert!(shown * 10 > n * n, "{own:?}: {shown} of {}", n * n);
            }
        }
        // The blade's corner and the bracket's bar are where they point.
        let (px, n, (x, y)) = Own::TrimLeft.picture(1.0);
        assert!(px[(usize::from(y) * usize::from(n) + usize::from(x)) * 4 + 3] > 200);
    }

    #[test]
    fn a_panels_things_have_their_shapes() {
        assert_eq!(of_act("words:search"), Some(CursorIcon::Text));
        assert_eq!(of_act("knob:input"), Some(CursorIcon::ResizeVertical));
        assert_eq!(of_act("knob:mix"), None);
        assert_eq!(of_act("time:sel:start"), Some(CursorIcon::ResizeHorizontal));
        assert_eq!(of_act("slot:2"), None);
    }
}
