// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Right-click menus: how one is laid out, drawn and pressed. What is in each is built fresh when
//! it opens (`context_rows.rs`), so its rows are on, off and checked as things stand. The menu
//! opens at the pointer and is kept inside the window.

use crate::shell::{r, P};
use crate::theme::*;
use egui::{Color32, Pos2, Rect};

/// One row of a menu. `act` says what it does, for the window to carry out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub label: String,
    pub act: String,
    pub shortcut: String,
    pub checked: bool,
    pub off: bool,
    /// The rows of its submenu.
    pub sub: Vec<Item>,
}

impl Item {
    pub fn new(label: &str, act: &str) -> Self {
        Self {
            label: label.into(),
            act: act.into(),
            ..Default::default()
        }
    }

    /// A line between rows.
    pub fn sep() -> Self {
        Self::default()
    }

    pub fn sub(label: &str, rows: Vec<Item>) -> Self {
        Self {
            label: label.into(),
            off: rows.is_empty(),
            sub: rows,
            ..Default::default()
        }
    }

    pub fn on(mut self, on: bool) -> Self {
        self.off = !on;
        self
    }

    pub fn check(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }

    fn is_sep(&self) -> bool {
        self.label.is_empty()
    }

    fn opens(&self) -> bool {
        !self.sub.is_empty() && !self.off
    }
}

/// An open right-click menu.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenContext {
    /// What was pressed: "clip", "lane" and so on.
    pub target: String,
    /// The pointer position it opened at.
    pub at: Pos2,
    pub rows: Vec<Item>,
    /// The rows that have their submenus open, from the outer menu in.
    pub path: Vec<usize>,
    /// The row under the pointer: which of the open menus, and the row in it.
    pub hover: Option<(usize, usize)>,
}

const MENU_BG: Color32 = Color32::from_rgb(0xe4, 0xe5, 0xe9);
const MENU_TEXT: Color32 = Color32::from_rgb(0x16, 0x17, 0x1a);
const MENU_DIM: Color32 = Color32::from_rgb(0x4c, 0x4f, 0x57);
const MENU_FAINT: Color32 = Color32::from_rgb(0x8b, 0x8e, 0x97);
const MENU_HOVER: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xd0);

const ROW: f32 = 22.0;
const SEP: f32 = 7.0;

/// One menu that shows: its box and the box of each row.
pub struct Shown {
    pub all: Rect,
    pub rows: Vec<Rect>,
}

fn width(rows: &[Item]) -> f32 {
    let words = |s: &str| crate::form::measure(s, FONT_SIZE, false);
    let of = |i: &Item| {
        let end = if !i.sub.is_empty() {
            24.0
        } else if i.shortcut.is_empty() {
            14.0
        } else {
            36.0 + words(&i.shortcut)
        };
        22.0 + words(&i.label) + end
    };
    rows.iter().map(of).fold(190.0, f32::max).ceil()
}

/// Lays a menu out with its top left corner at `at`, or as near as the window lets it. A menu taller
/// than the window has its rows closer together.
fn lay(rows: &[Item], at: Pos2, ww: f32, wh: f32) -> Shown {
    let seps = rows.iter().filter(|i| i.is_sep()).count() as f32;
    let full = rows.len() as f32 - seps;
    let row = ((wh - 12.0 - seps * SEP) / full.max(1.0)).clamp(12.0, ROW);
    let (w, h) = (width(rows), full * row + seps * SEP + 8.0);
    let x = at.x.min(ww - w - 2.0).max(0.0);
    let mut y = at.y.min(wh - h - 2.0).max(0.0);
    let all = r(x, y, x + w, y + h);
    y += 4.0;
    let place = |i: &Item| {
        let high = if i.is_sep() { SEP } else { row };
        let b = r(x + 1.0, y, x + w - 1.0, y + high);
        y += high;
        b
    };
    let rows = rows.iter().map(place).collect();
    Shown { all, rows }
}

impl OpenContext {
    pub fn new(target: &str, at: Pos2, rows: Vec<Item>) -> Self {
        Self {
            target: target.into(),
            at,
            rows,
            path: Vec::new(),
            hover: None,
        }
    }

    /// The menus that show, from the outer one in, each with its rows.
    pub fn shown(&self, ww: f32, wh: f32) -> Vec<(Shown, &[Item])> {
        let mut rows = &self.rows[..];
        let mut out = vec![(lay(rows, self.at, ww, wh), rows)];
        for n in &self.path {
            let Some(item) = rows.get(*n).filter(|i| i.opens()) else {
                break;
            };
            let (main, row) = out
                .last()
                .map(|(b, _)| (b.all, b.rows[*n]))
                .unwrap_or((Rect::NOTHING, Rect::NOTHING));
            rows = &item.sub;
            // To the right, or to the left when there is no room, level with the row.
            let wide = width(rows);
            let x = if main.max.x - 1.0 + wide <= ww {
                main.max.x - 1.0
            } else {
                main.min.x - wide + 2.0
            };
            out.push((lay(rows, egui::pos2(x, row.min.y - 4.0), ww, wh), rows));
        }
        out
    }

    /// The menu and the row under `at`: the innermost menu there, and None for its row on a line.
    fn under(&self, at: Pos2, ww: f32, wh: f32) -> Option<(usize, Option<usize>)> {
        let all = self.shown(ww, wh);
        let (n, (b, rows)) = all
            .iter()
            .enumerate()
            .rev()
            .find(|(_, (b, _))| b.all.contains(at))?;
        let row = b.rows.iter().position(|b| b.contains(at));
        Some((n, row.filter(|i| !rows[*i].is_sep())))
    }

    /// The box of the row called `label` in one of the menus that show, for tests and pictures.
    pub fn row_named(&self, label: &str, ww: f32, wh: f32) -> Option<Rect> {
        self.shown(ww, wh).iter().rev().find_map(|(b, rows)| {
            let n = rows.iter().position(|i| i.label == label)?;
            b.rows.get(n).copied()
        })
    }
}

/// The pointer moved: tracks the row under it and opens a submenu on rest.
pub fn pointer_moved(open: &mut Option<OpenContext>, at: Pos2, ww: f32, wh: f32) {
    let Some(o) = open.as_mut() else { return };
    let Some((n, row)) = o.under(at, ww, wh) else {
        o.hover = None;
        return;
    };
    o.hover = row.map(|i| (n, i));
    if let Some(i) = row {
        let opens = o.shown(ww, wh)[n].1[i].opens();
        o.path.truncate(n);
        if opens {
            o.path.push(i);
        }
    }
}

/// What a press did to an open right-click menu.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Stayed open (a press on a row that does nothing, such as a submenu or an off item).
    Kept,
    /// Closed without choosing.
    Closed,
    /// An item was chosen: what it does.
    Chose(String),
}

/// A press at `at`.
pub fn pressed(open: &mut Option<OpenContext>, at: Pos2, ww: f32, wh: f32) -> Outcome {
    pointer_moved(open, at, ww, wh);
    let Some(o) = open.as_ref() else {
        return Outcome::Closed;
    };
    let Some((n, row)) = o.under(at, ww, wh) else {
        *open = None;
        return Outcome::Closed;
    };
    let act = row.and_then(|i| {
        let item = &o.shown(ww, wh)[n].1[i];
        (item.sub.is_empty() && !item.off).then(|| item.act.clone())
    });
    match act {
        Some(act) => {
            *open = None;
            Outcome::Chose(act)
        }
        None => Outcome::Kept,
    }
}

fn list(p: &P, of: &Shown, rows: &[Item], hover: Option<usize>) {
    let b = of.all;
    // The shadow, a black outline and the light edge.
    p.rect(
        r(b.min.x, b.min.y + 6.0, b.max.x + 2.0, b.max.y + 10.0),
        Color32::from_black_alpha(36),
    );
    p.rect(b.expand(1.0), Color32::BLACK);
    p.rect(b, MENU_BG);
    p.outline(b, Color32::from_rgb(0xf5, 0xf6, 0xf8));
    for (i, (row, rect)) in rows.iter().zip(&of.rows).enumerate() {
        if row.is_sep() {
            let line = Color32::from_rgb(0xb4, 0xb7, 0xbf);
            p.hline(rect.center().y, rect.min.x, rect.max.x, line);
            continue;
        }
        let active = hover == Some(i) && !row.off;
        let (fg, dim) = if active {
            (Color32::WHITE, Color32::from_rgb(0xdb, 0xe6, 0xfb))
        } else if row.off {
            (MENU_FAINT, MENU_FAINT)
        } else {
            (MENU_TEXT, MENU_DIM)
        };
        if active {
            p.rect(*rect, MENU_HOVER);
        }
        let cy = rect.center().y - 1.0;
        if row.checked {
            let ink = if active { fg } else { MENU_HOVER };
            p.text_center(rect.min.x + 10.0, cy, "\u{2713}", FONT_SIZE, ink);
        }
        p.text(rect.min.x + 20.0, cy, &row.label, FONT_SIZE, fg);
        if !row.sub.is_empty() {
            let (x, y) = (rect.max.x - 17.0, rect.center().y);
            p.p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x, y - 3.5),
                    egui::pos2(x + 6.0, y),
                    egui::pos2(x, y + 3.5),
                ],
                fg,
                egui::Stroke::NONE,
            ));
        } else if !row.shortcut.is_empty() {
            p.text_right(rect.max.x - 12.0, cy, &row.shortcut, FONT_SIZE, dim);
        }
    }
}

/// Draws the open right-click menu (and its submenus) over the window.
pub(crate) fn draw(p: &P, o: &OpenContext, ww: f32, wh: f32) {
    for (n, (of, rows)) in o.shown(ww, wh).iter().enumerate() {
        let under = o.hover.filter(|h| h.0 == n).map(|h| h.1);
        list(p, of, rows, under.or(o.path.get(n).copied()));
    }
}
