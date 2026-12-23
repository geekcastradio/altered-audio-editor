// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The menu bar's drop-down menus and submenus. What is in each menu (labels, shortcuts, checks,
//! which items are off, and where each row sits) is read from `data/menu-dump-*.json`, which
//! `reference/menu-dump.cjs` writes by opening every menu of the web interface in three states
//! (no session, the Waveform editor with a file, the Multitrack editor with the demo session). So
//! the native menus show the same entries in the same places as the web ones, and a menu is
//! compared with the web picture of it. Choosing an item only closes the menu and notes which one
//! was chosen: nothing runs behind the items yet.

use crate::shell::{r, Scene, P};
use crate::theme::*;
use egui::{pos2, Color32, Pos2, Rect, Stroke};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Item,
    Submenu,
    Sep,
    Search,
}

/// One row of a drop-down, its box relative to the drop-down's top left corner.
#[derive(Deserialize, Debug, Clone)]
pub struct Row {
    pub kind: Kind,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub shortcut: String,
    #[serde(default)]
    pub check: String,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub placeholder: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// A drop-down or a submenu: its box in the window and its rows.
#[derive(Deserialize, Debug, Clone)]
pub struct Dropdown {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rows: Vec<Row>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Bar {
    pub x: f32,
    pub width: f32,
}

/// One menu of the bar.
#[derive(Deserialize, Debug, Clone)]
pub struct Menu {
    pub label: String,
    pub bar: Bar,
    #[serde(flatten)]
    pub dropdown: Dropdown,
    /// Submenus by the index of the row that opens them.
    #[serde(default)]
    pub subs: HashMap<String, Dropdown>,
}

static EMPTY: OnceLock<Vec<Menu>> = OnceLock::new();
static WAVEFORM: OnceLock<Vec<Menu>> = OnceLock::new();
static MULTITRACK: OnceLock<Vec<Menu>> = OnceLock::new();

fn parse(text: &str) -> Vec<Menu> {
    serde_json::from_str(text).expect("menu dump")
}

/// The menus for a scene.
pub fn menus_for(scene: Scene) -> &'static [Menu] {
    match scene {
        Scene::Empty => EMPTY.get_or_init(|| parse(include_str!("../data/menu-dump-empty.json"))),
        Scene::Waveform => {
            WAVEFORM.get_or_init(|| parse(include_str!("../data/menu-dump-waveform.json")))
        }
        Scene::Multitrack | Scene::Mixer => {
            MULTITRACK.get_or_init(|| parse(include_str!("../data/menu-dump-multitrack.json")))
        }
    }
}

/// Which menu is open, which row of it is under the pointer, and which submenu is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Open {
    pub menu: usize,
    /// The row of the menu that has its submenu open.
    pub sub: Option<usize>,
    /// The row under the pointer: (in the submenu, row index).
    pub hover: Option<(bool, usize)>,
}

fn abs(d: &Dropdown, row: &Row) -> Rect {
    r(
        d.x + row.x,
        d.y + row.y,
        d.x + row.x + row.w,
        d.y + row.y + row.h,
    )
}

fn inside(d: &Dropdown, at: Pos2) -> bool {
    r(d.x, d.y, d.x + d.w, d.y + d.h).contains(at)
}

/// The row of `d` under `at`, if it is a row that takes the pointer.
fn row_at(d: &Dropdown, at: Pos2) -> Option<usize> {
    d.rows
        .iter()
        .position(|row| row.kind != Kind::Sep && abs(d, row).contains(at))
}

/// What a click or move at `at` did to the open state of the menus.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing for the menus: the point is not theirs and none is open.
    Ignored,
    /// The menus took the pointer (it moved over one, or opened or closed one).
    Handled,
    /// An item was chosen: the menu index and the label.
    Chose(String),
}

/// The bar label under `at`.
fn bar_at(menus: &[Menu], at: Pos2) -> Option<usize> {
    if !(0.0..24.0).contains(&at.y) {
        return None;
    }
    menus
        .iter()
        .position(|m| at.x >= m.bar.x && at.x < m.bar.x + m.bar.width)
}

/// The pointer moved to `at`. Moves the open menu to another label, opens a submenu and tracks the row.
pub fn pointer_moved(menus: &[Menu], open: &mut Option<Open>, at: Pos2) {
    let Some(o) = open.as_mut() else { return };
    if let Some(i) = bar_at(menus, at) {
        if i != o.menu {
            *o = Open {
                menu: i,
                ..Open::default()
            };
        } else {
            o.hover = None;
        }
        return;
    }
    let m = &menus[o.menu];
    // The submenu, if one is open, is on top.
    if let Some(si) = o.sub {
        if let Some(sd) = m.subs.get(&si.to_string()) {
            if inside(sd, at) {
                o.hover = row_at(sd, at).map(|i| (true, i));
                return;
            }
        }
    }
    if inside(&m.dropdown, at) {
        let hit = row_at(&m.dropdown, at);
        o.hover = hit.map(|i| (false, i));
        match hit {
            Some(i) if m.dropdown.rows[i].kind == Kind::Submenu => o.sub = Some(i),
            Some(_) => o.sub = None,
            None => {}
        }
    } else {
        o.hover = None;
    }
}

/// A press at `at`.
pub fn pressed(menus: &[Menu], open: &mut Option<Open>, at: Pos2) -> Outcome {
    if let Some(i) = bar_at(menus, at) {
        *open = match *open {
            Some(o) if o.menu == i => None,
            _ => Some(Open {
                menu: i,
                ..Open::default()
            }),
        };
        return Outcome::Handled;
    }
    let Some(o) = *open else {
        return Outcome::Ignored;
    };
    let m = &menus[o.menu];
    if let Some(si) = o.sub {
        if let Some(sd) = m.subs.get(&si.to_string()) {
            if let Some(i) = row_at(sd, at) {
                let row = &sd.rows[i];
                if row.kind == Kind::Item && !row.disabled {
                    *open = None;
                    return Outcome::Chose(format!(
                        "{} > {} > {}",
                        m.label, m.dropdown.rows[si].label, row.label
                    ));
                }
                return Outcome::Handled;
            }
        }
    }
    if let Some(i) = row_at(&m.dropdown, at) {
        let row = &m.dropdown.rows[i];
        if row.kind == Kind::Item && !row.disabled {
            *open = None;
            return Outcome::Chose(format!("{} > {}", m.label, row.label));
        }
        return Outcome::Handled;
    }
    // Anywhere else closes the menu and the press is not used.
    let inside_any = inside(&m.dropdown, at)
        || o.sub
            .and_then(|si| m.subs.get(&si.to_string()))
            .is_some_and(|sd| inside(sd, at));
    *open = None;
    if inside_any {
        Outcome::Handled
    } else {
        Outcome::Ignored
    }
}

fn arrow(p: &P, cx: f32, cy: f32, c: Color32) {
    let s = Stroke::new(1.4, c);
    p.p.line_segment([pos2(cx - 2.0, cy - 3.0), pos2(cx + 2.0, cy)], s);
    p.p.line_segment([pos2(cx + 2.0, cy), pos2(cx - 2.0, cy + 3.0)], s);
}

fn dropdown(p: &P, d: &Dropdown, hover: Option<usize>) {
    // The shadow, a few soft steps.
    for (k, a) in [(10.0, 10u8), (6.0, 16), (3.0, 26)] {
        p.rect(
            r(d.x - k * 0.4, d.y + 2.0, d.x + d.w + k * 0.4, d.y + d.h + k),
            Color32::from_black_alpha(a),
        );
    }
    let box_ = r(d.x, d.y, d.x + d.w, d.y + d.h);
    p.rect(box_, SURFACE_2);
    p.outline(box_, BORDER_STRONG);
    for (i, row) in d.rows.iter().enumerate() {
        let rect = abs(d, row);
        match row.kind {
            Kind::Sep => p.hline(rect.min.y + 0.5, rect.min.x, rect.max.x, BORDER),
            Kind::Search => {
                let b = r(
                    rect.min.x + 6.0,
                    rect.min.y + 3.0,
                    rect.max.x - 6.0,
                    rect.max.y - 4.0,
                );
                p.rect(b, SURFACE_0);
                p.outline(b, BORDER_STRONG);
                // The box has the keyboard focus when the menu opens, so it shows its focus ring.
                p.outline(b.expand(1.0), Color32::WHITE);
                p.text(
                    b.min.x + 6.0,
                    b.center().y - 1.0,
                    &row.placeholder,
                    FONT_SIZE,
                    TEXT_FAINT,
                );
            }
            Kind::Item | Kind::Submenu => {
                let active = hover == Some(i);
                let (bg, fg, dim) = match (active, row.disabled) {
                    (true, false) => (Some(ACCENT_DIM), Color32::WHITE, Color32::WHITE),
                    (true, true) => (Some(SURFACE_3), TEXT_DIM, TEXT_DIM),
                    (false, true) => (None, TEXT_FAINT, TEXT_FAINT),
                    (false, false) => (None, TEXT, TEXT_DIM),
                };
                if let Some(bg) = bg {
                    p.rect(rect, bg);
                }
                let cy = rect.center().y - 1.0;
                if !row.check.is_empty() {
                    p.text_center(rect.min.x + 12.0, cy, &row.check, FONT_SIZE, fg);
                }
                p.text(rect.min.x + 24.0, cy, &row.label, FONT_SIZE, fg);
                let right = rect.max.x - 6.0 - 18.0;
                if !row.shortcut.is_empty() {
                    p.text_right(right, cy, &row.shortcut, FONT_SIZE_SMALL, dim);
                }
                if row.kind == Kind::Submenu {
                    arrow(p, rect.max.x - 6.0 - 9.0, cy, fg);
                }
            }
        }
    }
}

/// Draws the open menu (and its submenu) over the window.
pub(crate) fn draw(p: &P, menus: &[Menu], open: &Open) {
    let m = &menus[open.menu];
    // The label of the open menu is lit.
    let lit = r(m.bar.x, 0.0, m.bar.x + m.bar.width, 24.0);
    p.rect(lit, SURFACE_3);
    p.text(m.bar.x + 9.5, 11.0, &m.label, FONT_SIZE, TEXT);
    let hover_main = open.hover.and_then(|(s, i)| (!s).then_some(i));
    dropdown(p, &m.dropdown, hover_main.or(open.sub));
    if let Some(si) = open.sub {
        if let Some(sd) = m.subs.get(&si.to_string()) {
            let hover_sub = open.hover.and_then(|(s, i)| s.then_some(i));
            dropdown(p, sd, hover_sub);
        }
    }
}
