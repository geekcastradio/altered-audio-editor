// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Right-click menus. What is in the menu of a clip, a track header, empty lane space, the ruler,
//! the Files panel and a Voice Chain slot (labels, shortcuts, which rows are off, the size and
//! place of every row) is read from `data/context-dump.json`, which `reference/context-dump.cjs`
//! writes by right-clicking those things in the web interface's Multitrack editor with the demo
//! session. The menu opens at the pointer and is kept inside the window, as the web one is.
//! Choosing an item only closes the menu and notes which one was chosen.

use crate::menus::{Dropdown, Kind, Row};
use crate::shell::{r, P};
use crate::theme::*;
use egui::{Color32, Pos2, Rect};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize, Debug, Clone)]
struct Entry {
    #[serde(flatten)]
    dropdown: Dropdown,
    #[serde(default)]
    subs: HashMap<String, Dropdown>,
}

static DUMP: OnceLock<HashMap<String, Entry>> = OnceLock::new();

fn dump() -> &'static HashMap<String, Entry> {
    DUMP.get_or_init(|| {
        serde_json::from_str(include_str!("../data/context-dump.json")).expect("context dump")
    })
}

/// The things a right-click can land on.
pub fn target_names() -> Vec<&'static str> {
    let mut v: Vec<&str> = dump().keys().map(String::as_str).collect();
    v.sort_unstable();
    v
}

/// An open right-click menu.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenContext {
    pub target: String,
    /// The pointer position it opened at.
    pub at: Pos2,
    /// The row that has its submenu open.
    pub sub: Option<usize>,
    /// The row under the pointer: (in the submenu, row index).
    pub hover: Option<(bool, usize)>,
}

const MENU_BG: Color32 = Color32::from_rgb(0xe4, 0xe5, 0xe9);
const MENU_TEXT: Color32 = Color32::from_rgb(0x16, 0x17, 0x1a);
const MENU_DIM: Color32 = Color32::from_rgb(0x4c, 0x4f, 0x57);
const MENU_FAINT: Color32 = Color32::from_rgb(0x8b, 0x8e, 0x97);
const MENU_HOVER: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xd0);

/// Where a menu of size `w` x `h` opened at `at` sits in a window `ww` x `wh`: at the pointer,
/// pulled back inside the window.
fn placed(d: &Dropdown, at: Pos2, ww: f32, wh: f32) -> (f32, f32) {
    let x = at.x.min(ww - d.w - 2.0).max(0.0);
    let y = at.y.min(wh - d.h - 2.0).max(0.0);
    (x, y)
}

fn abs(origin: (f32, f32), row: &Row) -> Rect {
    r(
        origin.0 + row.x,
        origin.1 + row.y,
        origin.0 + row.x + row.w,
        origin.1 + row.y + row.h,
    )
}

fn row_at(d: &Dropdown, origin: (f32, f32), at: Pos2) -> Option<usize> {
    d.rows
        .iter()
        .position(|row| row.kind != Kind::Sep && abs(origin, row).contains(at))
}

fn box_contains(d: &Dropdown, origin: (f32, f32), at: Pos2) -> bool {
    r(origin.0, origin.1, origin.0 + d.w, origin.1 + d.h).contains(at)
}

/// The submenu opens to the right of the main menu, or to the left if there is no room, level with
/// its row.
fn sub_origin(
    main: &Dropdown,
    main_at: (f32, f32),
    row: &Row,
    sub: &Dropdown,
    ww: f32,
    wh: f32,
) -> (f32, f32) {
    let right = main_at.0 + main.w - 1.0;
    let x = if right + sub.w <= ww {
        right
    } else {
        main_at.0 - sub.w + 2.0
    };
    let y = (main_at.1 + row.y - 4.0).min(wh - sub.h - 2.0).max(0.0);
    (x, y)
}

/// Opens the menu for `target` at `at`.
pub fn open(target: &str, at: Pos2) -> Option<OpenContext> {
    dump().get(target)?;
    Some(OpenContext {
        target: target.to_string(),
        at,
        sub: None,
        hover: None,
    })
}

/// The pointer moved: tracks the row under it and opens a submenu on rest.
pub fn pointer_moved(open: &mut Option<OpenContext>, at: Pos2, ww: f32, wh: f32) {
    let Some(o) = open.as_mut() else { return };
    let Some(e) = dump().get(&o.target) else {
        return;
    };
    let origin = placed(&e.dropdown, o.at, ww, wh);
    if let Some(si) = o.sub {
        if let Some(sd) = e.subs.get(&si.to_string()) {
            let so = sub_origin(&e.dropdown, origin, &e.dropdown.rows[si], sd, ww, wh);
            if box_contains(sd, so, at) {
                o.hover = row_at(sd, so, at).map(|i| (true, i));
                return;
            }
        }
    }
    if box_contains(&e.dropdown, origin, at) {
        let hit = row_at(&e.dropdown, origin, at);
        o.hover = hit.map(|i| (false, i));
        match hit {
            Some(i) if e.dropdown.rows[i].kind == Kind::Submenu => o.sub = Some(i),
            Some(_) => o.sub = None,
            None => {}
        }
    } else {
        o.hover = None;
    }
}

/// What a press did to an open right-click menu.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Stayed open (a press on a row that does nothing, such as a submenu or an off item).
    Kept,
    /// Closed without choosing.
    Closed,
    /// An item was chosen: its target and label.
    Chose(String),
}

/// A press at `at`.
pub fn pressed(open: &mut Option<OpenContext>, at: Pos2, ww: f32, wh: f32) -> Outcome {
    let Some(o) = open.clone() else {
        return Outcome::Closed;
    };
    let Some(e) = dump().get(&o.target) else {
        *open = None;
        return Outcome::Closed;
    };
    let origin = placed(&e.dropdown, o.at, ww, wh);
    if let Some(si) = o.sub {
        if let Some(sd) = e.subs.get(&si.to_string()) {
            let so = sub_origin(&e.dropdown, origin, &e.dropdown.rows[si], sd, ww, wh);
            if let Some(i) = row_at(sd, so, at) {
                let row = &sd.rows[i];
                if row.kind == Kind::Item && !row.disabled {
                    *open = None;
                    return Outcome::Chose(format!("{} > {}", o.target, row.label));
                }
                return Outcome::Kept;
            }
        }
    }
    if let Some(i) = row_at(&e.dropdown, origin, at) {
        let row = &e.dropdown.rows[i];
        if row.kind == Kind::Item && !row.disabled {
            *open = None;
            return Outcome::Chose(format!("{} > {}", o.target, row.label));
        }
        return Outcome::Kept;
    }
    *open = None;
    Outcome::Closed
}

fn list(p: &P, d: &Dropdown, origin: (f32, f32), hover: Option<usize>) {
    let box_ = r(origin.0, origin.1, origin.0 + d.w, origin.1 + d.h);
    // The shadow, a black outline and the light edge.
    p.rect(
        r(
            box_.min.x,
            box_.min.y + 6.0,
            box_.max.x + 2.0,
            box_.max.y + 10.0,
        ),
        Color32::from_black_alpha(36),
    );
    p.rect(box_.expand(1.0), Color32::BLACK);
    p.rect(box_, MENU_BG);
    p.outline(box_, Color32::from_rgb(0xf5, 0xf6, 0xf8));
    for (i, row) in d.rows.iter().enumerate() {
        let rect = abs(origin, row);
        match row.kind {
            Kind::Sep => p.hline(
                rect.center().y,
                rect.min.x,
                rect.max.x,
                Color32::from_rgb(0xb4, 0xb7, 0xbf),
            ),
            Kind::Search => {
                let b = r(
                    rect.min.x + 4.0,
                    rect.min.y + 2.0,
                    rect.max.x - 4.0,
                    rect.max.y - 2.0,
                );
                p.rect(b, Color32::WHITE);
                p.outline(b, Color32::from_rgb(0x9a, 0x9d, 0xa6));
            }
            Kind::Item | Kind::Submenu => {
                let active = hover == Some(i) && !row.disabled;
                let (fg, dim) = if active {
                    (Color32::WHITE, Color32::from_rgb(0xdb, 0xe6, 0xfb))
                } else if row.disabled {
                    (MENU_FAINT, MENU_FAINT)
                } else {
                    (MENU_TEXT, MENU_DIM)
                };
                if active {
                    p.rect(rect, MENU_HOVER);
                }
                let cy = rect.center().y - 2.0;
                if !row.check.is_empty() {
                    p.text_center(rect.min.x + 10.0, cy, &row.check, FONT_SIZE, fg);
                }
                p.text(rect.min.x + 20.0, cy, &row.label, FONT_SIZE, fg);
                if row.kind == Kind::Submenu {
                    p.text_right(rect.max.x - 12.0, cy, "\u{25b8}", FONT_SIZE_SMALL, fg);
                } else if !row.shortcut.is_empty() {
                    p.text_right(rect.max.x - 12.0, cy, &row.shortcut, FONT_SIZE, dim);
                }
            }
        }
    }
}

/// Draws the open right-click menu (and its submenu) over the window.
pub(crate) fn draw(p: &P, o: &OpenContext, ww: f32, wh: f32) {
    let Some(e) = dump().get(&o.target) else {
        return;
    };
    let origin = placed(&e.dropdown, o.at, ww, wh);
    let hover_main = o.hover.and_then(|(s, i)| (!s).then_some(i));
    list(p, &e.dropdown, origin, hover_main.or(o.sub));
    if let Some(si) = o.sub {
        if let Some(sd) = e.subs.get(&si.to_string()) {
            let so = sub_origin(&e.dropdown, origin, &e.dropdown.rows[si], sd, ww, wh);
            // With the pointer still on the row that opened it, the submenu has its first row lit.
            let first = sd
                .rows
                .iter()
                .position(|r| r.kind == Kind::Item && !r.disabled);
            list(
                p,
                sd,
                so,
                o.hover.and_then(|(s, i)| s.then_some(i)).or(first),
            );
        }
    }
}
