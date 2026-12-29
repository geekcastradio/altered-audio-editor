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

    /// A box to type in: what is found takes the place of the rows under it.
    pub fn search(hint: &str) -> Self {
        Self::new(hint, FIND)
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

    pub(crate) fn is_sep(&self) -> bool {
        self.label.is_empty()
    }

    pub fn is_search(&self) -> bool {
        self.act == FIND
    }

    /// Whether the keys can stop on it.
    fn usable(&self) -> bool {
        !self.is_sep() && !self.is_search() && !self.off
    }

    fn opens(&self) -> bool {
        !self.sub.is_empty() && !self.off
    }
}

/// What a search row does.
const FIND: &str = "find:";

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
    /// What is typed in its search box.
    pub find: String,
    /// All of its rows, while the search shows others.
    all: Vec<Item>,
}

/// How round the corners of menus are.
pub(crate) const ROUND: f32 = 6.0;
const MENU_BG: Color32 = Color32::from_rgb(0xe4, 0xe5, 0xe9);
const MENU_TEXT: Color32 = Color32::from_rgb(0x16, 0x17, 0x1a);
const MENU_DIM: Color32 = Color32::from_rgb(0x4c, 0x4f, 0x57);
const MENU_FAINT: Color32 = Color32::from_rgb(0x8b, 0x8e, 0x97);
const MENU_HOVER: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xd0);

const ROW: f32 = 22.0;
const SEP: f32 = 7.0;
const SEARCH: f32 = 29.0;

/// One menu that shows: its box and the box of each row.
pub struct Shown {
    pub all: Rect,
    pub rows: Vec<Rect>,
}

fn width(rows: &[Item]) -> f32 {
    let words = |s: &str| crate::form::measure(&crate::lang::tr(s), FONT_SIZE, false);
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
    let count = |f: fn(&Item) -> bool| rows.iter().filter(|i| f(i)).count() as f32;
    let (seps, boxes) = (count(Item::is_sep), count(Item::is_search));
    let full = rows.len() as f32 - seps - boxes;
    let other = seps * SEP + boxes * SEARCH;
    let row = ((wh - 12.0 - other) / full.max(1.0)).clamp(12.0, ROW);
    let (w, h) = (width(rows).min(ww - 16.0), full * row + other + 8.0);
    let x = at.x.min(ww - w - 2.0).max(0.0);
    let mut y = at.y.min(wh - h - 2.0).max(0.0);
    let all = r(x, y, x + w, y + h);
    y += 4.0;
    let place = |i: &Item| {
        let high = match i {
            i if i.is_sep() => SEP,
            i if i.is_search() => SEARCH,
            _ => row,
        };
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
            find: String::new(),
            all: Vec::new(),
        }
    }

    /// Whether it has a search box.
    pub fn searches(&self) -> bool {
        self.rows.iter().any(Item::is_search)
    }

    /// Puts what `found` gives for the text under the search box, or the menu's own rows when
    /// nothing is typed. The menu stays where it is.
    pub fn search(&mut self, text: String, ww: f32, wh: f32, found: impl Fn(&str) -> Vec<Item>) {
        if self.all.is_empty() {
            self.at = self.shown(ww, wh)[0].0.all.min;
            self.all = self.rows.clone();
        }
        self.find = text;
        self.path.clear();
        self.hover = None;
        self.rows = self.all.clone();
        let query = self.find.trim();
        if query.is_empty() {
            return;
        }
        let Some(at) = self.rows.iter().position(Item::is_search) else {
            return;
        };
        self.rows.truncate(at + 1);
        let used = lay(&self.rows, self.at, ww, wh).all.height();
        let mut rows = found(query);
        rows.truncate((((wh - 8.0 - used) / ROW) as usize).max(1));
        if rows.is_empty() {
            rows.push(Item::new("No matches", "").on(false));
        }
        self.rows.append(&mut rows);
    }

    /// The rows of the menu `level` submenus in.
    fn level(&self, level: usize) -> &[Item] {
        let mut rows = &self.rows[..];
        for n in self.path.iter().take(level) {
            match rows.get(*n) {
                Some(i) => rows = &i.sub,
                None => return &[],
            }
        }
        rows
    }

    /// A key: the arrows move in the menu, Enter and Space choose. What was chosen, if anything.
    pub fn key(&mut self, key: &str) -> Option<String> {
        let level = self.hover.map_or(self.path.len(), |h| h.0);
        let now = self.hover.map(|h| h.1);
        let rows = self.level(level);
        match key {
            "ArrowDown" | "ArrowUp" => {
                let n = rows.len();
                let to = (1..=n)
                    .map(|k| match (key, now) {
                        ("ArrowDown", Some(i)) => (i + k) % n,
                        ("ArrowDown", None) => k - 1,
                        (_, Some(i)) => (i + n - k) % n,
                        (_, None) => n - k,
                    })
                    .find(|i| rows[*i].usable());
                self.path.truncate(level);
                self.hover = to.map(|i| (level, i));
            }
            "ArrowRight" | "Enter" | "Space" => {
                // Enter in the search box takes the first one found.
                let first = || rows.iter().position(Item::usable);
                let typed = key == "Enter" && !self.find.trim().is_empty();
                let i = now.or_else(|| first().filter(|_| typed))?;
                let item = rows.get(i)?;
                if item.opens() {
                    let first = item.sub.iter().position(Item::usable);
                    self.path.truncate(level);
                    self.path.push(i);
                    self.hover = first.map(|k| (level + 1, k));
                } else if key != "ArrowRight" && item.usable() {
                    return Some(item.act.clone());
                }
            }
            "ArrowLeft" if level > 0 => {
                self.path.truncate(level);
                let from = self.path.pop();
                self.hover = from.map(|i| (level - 1, i));
            }
            _ => {}
        }
        None
    }

    /// Jumps to the next row that starts with a letter.
    pub fn jump(&mut self, letter: &str) {
        let level = self.hover.map_or(self.path.len(), |h| h.0);
        let rows = self.level(level);
        let from = self.hover.map_or(0, |h| h.1 + 1);
        let low = letter.to_lowercase();
        let n = rows.len();
        let to = (0..n).map(|k| (from + k) % n).find(|i| {
            let starts = rows[*i].label.to_lowercase().starts_with(&low);
            rows[*i].usable() && starts
        });
        if let Some(i) = to {
            self.path.truncate(level);
            self.hover = Some((level, i));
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
        Some((
            n,
            row.filter(|i| !rows[*i].is_sep() && !rows[*i].is_search()),
        ))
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

fn list(p: &P, of: &Shown, rows: &[Item], hover: Option<usize>, find: &str) {
    let b = of.all;
    // The shadow, a black outline and the light edge.
    let under = r(b.min.x, b.min.y + 6.0, b.max.x + 2.0, b.max.y + 10.0);
    p.p.rect_filled(under, ROUND, Color32::from_black_alpha(36));
    p.p.rect_filled(b.expand(1.0), ROUND + 1.0, Color32::BLACK);
    p.p.rect_filled(b, ROUND, MENU_BG);
    p.outline_round(b, Color32::from_rgb(0xf5, 0xf6, 0xf8), ROUND);
    for (i, (row, rect)) in rows.iter().zip(&of.rows).enumerate() {
        if row.is_sep() {
            let line = Color32::from_rgb(0xb4, 0xb7, 0xbf);
            p.hline(rect.center().y, rect.min.x, rect.max.x, line);
            continue;
        }
        if row.is_search() {
            let b = r(
                rect.min.x + 6.0,
                rect.min.y + 3.0,
                rect.max.x - 6.0,
                rect.min.y + 25.0,
            );
            p.p.rect_filled(b, 3.0, Color32::WHITE);
            p.outline_round(b, Color32::from_rgb(0x10, 0x10, 0x10), 3.0);
            let (words, ink) = match find {
                "" => (row.label.as_str(), Color32::from_rgb(0x75, 0x75, 0x75)),
                t => (t, MENU_TEXT),
            };
            let (x, y) = (b.min.x + 7.0, b.center().y);
            let wide = p.text(x, y - 0.5, words, FONT_SIZE, ink);
            let x = x + if find.is_empty() { -1.0 } else { wide + 1.0 };
            p.rect(r(x, y - 7.0, x + 1.0, y + 7.0), MENU_TEXT);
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
        // A path that is wider than the window loses its middle.
        let keys = match (row.shortcut.is_empty(), row.sub.is_empty()) {
            (false, true) => 24.0 + p.width(&row.shortcut, FONT_SIZE),
            (_, false) => 20.0,
            _ => 6.0,
        };
        let x = rect.min.x + 20.0;
        let words = crate::lang::tr(&row.label);
        let words = crate::menus::shorten(&words, FONT_SIZE, rect.max.x - keys - x);
        p.own_text(x, cy, &words, FONT_SIZE, fg);
        if !row.sub.is_empty() {
            let (x, y) = (rect.max.x - 16.0, rect.center().y);
            p.p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x, y - 2.5),
                    egui::pos2(x + 4.5, y),
                    egui::pos2(x, y + 2.5),
                ],
                dim,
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
        list(p, of, rows, under.or(o.path.get(n).copied()), &o.find);
    }
}
