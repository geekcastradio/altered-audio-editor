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

use crate::context::ROUND;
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
    /// Submenus by the index of the row that opens them; a submenu's own submenus by both rows
    /// ("8/4").
    #[serde(default)]
    pub subs: HashMap<String, Dropdown>,
}

impl Menu {
    /// Where the submenu kept under `k` is: "Playback and Recording > Go To".
    pub fn sub_path(&self, k: &str) -> String {
        let mut rows = &self.dropdown.rows;
        let (mut path, mut key) = (String::new(), String::new());
        for part in k.split('/') {
            let Some(row) = part.parse::<usize>().ok().and_then(|i| rows.get(i)) else {
                break;
            };
            if !path.is_empty() {
                path.push_str(" > ");
                key.push('/');
            }
            path.push_str(&row.label);
            key.push_str(part);
            match self.subs.get(&key) {
                Some(d) => rows = &d.rows,
                None => break,
            }
        }
        path
    }

    /// The drop-downs that are open, from the menu's own out, each with its key.
    pub(crate) fn opened(&self, o: &Open) -> Vec<(String, &Dropdown)> {
        let mut out = vec![(String::new(), &self.dropdown)];
        let Some(si) = o.sub else { return out };
        let key = si.to_string();
        let Some(d) = self.subs.get(&key) else {
            return out;
        };
        out.push((key, d));
        if let Some(di) = o.deep {
            let key = format!("{si}/{di}");
            if let Some(d) = self.subs.get(&key) {
                out.push((key, d));
            }
        }
        out
    }
}

/// The rows that say what a press does next: the lasting name, and the one while it is on.
const TURNS: [(&str, &str); 7] = [
    ("Show Spectrum", "Hide Spectrum"),
    ("Show Pitch", "Hide Pitch"),
    ("Stack Left and Right Spectrum", "Show One Spectrum"),
    ("Show Average Level (RMS)", "Hide Average Level (RMS)"),
    (
        "Show Voice Chain in Waveform",
        "Hide Voice Chain in Waveform",
    ),
    ("Show HUD", "Hide HUD"),
    ("Record", "Stop Recording"),
];

/// The names the Delete row of the Edit menu has, by the panel in use.
const DELETES: [&str; 5] = [
    "Delete Clips",
    "Close Gap",
    "Remove from Session",
    "Remove from Library",
    "Remove from List",
];

/// The lasting name of a row that says what a press does next.
pub fn steady(label: &str) -> &str {
    if DELETES.contains(&label) {
        return "Delete";
    }
    let t = TURNS.iter().find(|t| t.1 == label);
    t.map_or(label, |t| t.0)
}

/// What a row says while it is on or off.
pub fn turned(label: &str, on: bool) -> Option<&'static str> {
    let t = TURNS.iter().find(|t| t.0 == steady(label))?;
    Some(if on { t.1 } else { t.0 })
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

/// Puts the Edit menu's Settings on the bar too, before Help.
pub fn with_settings(menus: &mut Vec<Menu>) {
    let edit = menus.iter().find(|m| m.label == "Edit");
    let own = edit.and_then(|m| {
        let i = m.dropdown.rows.iter().position(|r| r.label == "Settings")?;
        m.subs.get(&i.to_string()).cloned()
    });
    let (Some(mut dropdown), Some(at)) = (own, menus.iter().position(|m| m.label == "Help")) else {
        return;
    };
    let help = &mut menus[at];
    let (x, y, width) = (help.bar.x, help.dropdown.y, 60.0);
    help.bar.x += width;
    help.dropdown.x += width;
    help.subs.values_mut().for_each(|d| d.x += width);
    (dropdown.x, dropdown.y) = (x, y);
    let menu = Menu {
        label: "Settings".into(),
        bar: Bar { x, width },
        dropdown,
        subs: HashMap::new(),
    };
    menus.insert(at, menu);
}

/// Puts the names on the bar side by side again, as wide as they are in the language chosen.
pub(crate) fn spread(menus: &mut [Menu]) {
    if !crate::lang::is_on() {
        return;
    }
    let mut x = menus.first().map_or(0.0, |m| m.bar.x);
    for m in menus {
        let name = crate::lang::tr(&m.label);
        let wide = crate::form::measure(&name, FONT_SIZE, false).ceil() + 19.0;
        let by = x - m.bar.x;
        (m.bar.x, m.bar.width) = (x, wide);
        m.dropdown.x += by;
        m.subs.values_mut().for_each(|d| d.x += by);
        x += wide;
    }
}

/// How near the edge of the window a menu may come.
const MARGIN: f32 = 8.0;
/// What stands beside a row's words: the tick before them, the arrow after them, the menu's edge.
const BESIDE: f32 = 24.0 + 24.0 + 2.0;

/// What a row says on the screen: the file manager by its name on this system, in the language
/// chosen.
fn said(row: &Row) -> std::borrow::Cow<'_, str> {
    crate::lang::tr(match row.label.as_str() {
        "Show in File Manager" => crate::drive_panel::REVEAL,
        l => l,
    })
}

/// How wide a menu has to be for its rows.
fn needed(d: &Dropdown) -> f32 {
    let of = |row: &Row| {
        let wide = |s: &str, size: f32| crate::form::measure(&crate::lang::tr(s), size, false);
        let keys = match row.shortcut.is_empty() {
            true => 0.0,
            false => 24.0 + wide(&row.shortcut, FONT_SIZE_SMALL),
        };
        match row.kind {
            Kind::Item | Kind::Submenu => {
                BESIDE + crate::form::measure(&said(row), FONT_SIZE, false) + keys
            }
            _ => 0.0,
        }
    };
    d.rows.iter().map(of).fold(0.0, f32::max).ceil()
}

/// Makes the menu and what opens from it as wide as their words need, and keeps all of it in the
/// window (`room`): one that is too low goes up, one with no room on the right opens on the left,
/// and one taller than the window has its rows closer together.
pub(crate) fn fit(m: &mut Menu, room: (f32, f32)) {
    let (ww, wh) = room;
    if ww < 100.0 || wh < 100.0 {
        return;
    }
    let size = |d: &mut Dropdown, top: f32| {
        d.w = d.w.max(needed(d)).min(ww - 2.0 * MARGIN);
        let most = wh - MARGIN - top;
        let rows: f32 = d.rows.iter().filter(|r| r.h > 12.0).map(|r| r.h).sum();
        let less = match d.h > most && rows > 0.0 {
            true => (1.0 - (d.h - most) / rows).clamp(12.0 / 22.0, 1.0),
            false => 1.0,
        };
        let mut up = 0.0;
        for row in &mut d.rows {
            row.w = d.w - 2.0;
            row.y -= up;
            if row.h > 12.0 {
                up += row.h * (1.0 - less);
                row.h *= less;
            }
        }
        d.h -= up;
    };
    let top = m.dropdown.y;
    size(&mut m.dropdown, top);
    m.dropdown.x = m.dropdown.x.min(ww - MARGIN - m.dropdown.w).max(0.0);
    let mut keys: Vec<String> = m.subs.keys().cloned().collect();
    // The ones that open from the menu itself first: the others hang from those.
    keys.sort_by_key(|k| k.matches('/').count());
    for k in keys {
        let (above, row) = k.rsplit_once('/').unwrap_or(("", &k));
        let from = match above {
            "" => Some(&m.dropdown),
            a => m.subs.get(a),
        };
        let place = from.and_then(|d| {
            let row = d.rows.get(row.parse::<usize>().ok()?)?;
            Some((d.x, d.x + d.w - 1.0, d.y + row.y))
        });
        let (Some((left, right, y)), Some(d)) = (place, m.subs.get_mut(&k)) else {
            continue;
        };
        size(d, MARGIN);
        d.x = match right + d.w <= ww - MARGIN {
            true => right,
            false if left + 1.0 - d.w >= MARGIN => left + 1.0 - d.w,
            false => ww - MARGIN - d.w,
        };
        d.y = (y - 5.0).min(wh - MARGIN - d.h).max(MARGIN);
    }
}

/// `s` with its middle left out where it is wider than `room`: a path keeps its drive and its name.
pub(crate) fn shorten(s: &str, size: f32, room: f32) -> String {
    let wide = |t: &str| crate::form::measure(t, size, false);
    if wide(s) <= room {
        return s.to_string();
    }
    let all: Vec<char> = s.chars().collect();
    let cut = |keep: usize| {
        let first = keep / 3;
        let last = all.len() - (keep - first);
        let (a, b): (String, String) =
            (all[..first].iter().collect(), all[last..].iter().collect());
        format!("{a}\u{2026}{b}")
    };
    // The most letters that fit.
    let (mut fits, mut over) = (0, all.len());
    while over - fits > 1 {
        let half = (fits + over) / 2;
        match wide(&cut(half)) <= room {
            true => fits = half,
            false => over = half,
        }
    }
    cut(fits)
}

/// Which menu is open, which row of it is under the pointer, and which submenu is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Open {
    pub menu: usize,
    /// The row of the menu that has its submenu open.
    pub sub: Option<usize>,
    /// The row of that submenu that has its own submenu open.
    pub deep: Option<usize>,
    /// The row under the pointer: (0 in the menu, 1 in the submenu, 2 in its submenu; row index).
    pub hover: Option<(usize, usize)>,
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
    // The furthest submenu is on top.
    let shown = m.opened(o);
    for (level, (_, d)) in shown.iter().enumerate().rev() {
        if !inside(d, at) {
            continue;
        }
        let hit = row_at(d, at);
        o.hover = hit.map(|i| (level, i));
        let Some(i) = hit else { return };
        let more = (d.rows[i].kind == Kind::Submenu).then_some(i);
        match level {
            0 => {
                if o.sub != more {
                    o.deep = None;
                }
                o.sub = more;
            }
            1 => o.deep = more,
            _ => {}
        }
        return;
    }
    o.hover = None;
}

/// The command row of an open menu under `at`, by its path, whether it can be used now or not.
pub fn row_under(menus: &[Menu], o: &Open, at: Pos2) -> Option<String> {
    let m = &menus[o.menu];
    let (key, d) = m.opened(o).into_iter().rev().find(|(_, d)| inside(d, at))?;
    let row = &d.rows[row_at(d, at)?];
    (row.kind == Kind::Item).then(|| match key.as_str() {
        "" => format!("{} > {}", m.label, row.label),
        _ => format!("{} > {} > {}", m.label, m.sub_path(&key), row.label),
    })
}

/// The command of a greyed row under `at`.
pub fn off_under(menus: &[Menu], o: &Open, at: Pos2) -> Option<String> {
    let m = &menus[o.menu];
    let (_, d) = m.opened(o).into_iter().rev().find(|(_, d)| inside(d, at))?;
    let row = &d.rows[row_at(d, at)?];
    row.disabled.then(|| row_under(menus, o, at)).flatten()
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
    for (key, d) in m.opened(&o).into_iter().rev() {
        if !inside(d, at) {
            continue;
        }
        let Some(row) = row_at(d, at).map(|i| &d.rows[i]) else {
            *open = None;
            return Outcome::Handled;
        };
        if row.kind == Kind::Item && !row.disabled {
            *open = None;
            return Outcome::Chose(if key.is_empty() {
                format!("{} > {}", m.label, row.label)
            } else {
                format!("{} > {} > {}", m.label, m.sub_path(&key), row.label)
            });
        }
        return Outcome::Handled;
    }
    // Anywhere else closes the menu and the press is not used.
    *open = None;
    Outcome::Ignored
}

/// A small filled arrow, to the right or down; `size` is 1 for one five pixels long.
pub(crate) fn wedge(p: &P, c: egui::Pos2, down: bool, size: f32, ink: Color32) {
    let at = |x: f32, y: f32| match down {
        true => pos2(c.x - y * size, c.y + x * size),
        false => pos2(c.x + x * size, c.y + y * size),
    };
    p.p.add(egui::Shape::convex_polygon(
        vec![at(-2.0, -2.5), at(2.5, 0.0), at(-2.0, 2.5)],
        ink,
        Stroke::NONE,
    ));
}

fn arrow(p: &P, cx: f32, cy: f32, c: Color32) {
    let s = Stroke::new(1.4, c);
    p.p.line_segment([pos2(cx - 2.0, cy - 3.0), pos2(cx + 2.0, cy)], s);
    p.p.line_segment([pos2(cx + 2.0, cy), pos2(cx - 2.0, cy + 3.0)], s);
}

fn dropdown(p: &P, d: &Dropdown, hover: Option<usize>) {
    // The shadow, a few soft steps.
    for (k, a) in [(10.0, 10u8), (6.0, 16), (3.0, 26)] {
        p.p.rect_filled(
            r(d.x - k * 0.4, d.y + 2.0, d.x + d.w + k * 0.4, d.y + d.h + k),
            ROUND + k * 0.4,
            Color32::from_black_alpha(a),
        );
    }
    let box_ = r(d.x, d.y, d.x + d.w, d.y + d.h);
    p.p.rect_filled(box_, ROUND, SURFACE_2);
    p.outline_round(box_, BORDER_STRONG, ROUND);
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
                // The box has the keyboard focus when the menu opens, so it shows its focus ring.
                p.outline(b, ACCENT);
                p.outline(b.expand(1.0), ACCENT.gamma_multiply(0.7));
                let y = b.center().y - 1.0;
                if row.label.is_empty() {
                    p.text(b.min.x + 6.0, y, &row.placeholder, FONT_SIZE, TEXT_FAINT);
                } else {
                    let end = p.text(b.min.x + 6.0, y, &row.label, FONT_SIZE, TEXT);
                    let x = b.min.x + 7.0 + end;
                    p.rect(r(x, y - 7.0, x + 1.0, y + 8.0), TEXT);
                }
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
                let right = rect.max.x - 6.0 - 18.0;
                let keys = match row.shortcut.is_empty() {
                    true => 0.0,
                    false => 12.0 + p.width(&row.shortcut, FONT_SIZE_SMALL),
                };
                let x = rect.min.x + 24.0;
                let words = shorten(&said(row), FONT_SIZE, right - keys - x);
                p.own_text(x, cy, &words, FONT_SIZE, fg);
                if !row.shortcut.is_empty() {
                    p.text_right(right, cy, &row.shortcut, FONT_SIZE_SMALL, dim);
                }
                if row.kind == Kind::Submenu || row.label == "Find Recent File..." {
                    arrow(p, rect.max.x - 6.0 - 9.0, cy, fg);
                }
            }
        }
    }
}

/// Draws the open menu (and its submenu) over the window.
/// A menu's name on the bar, with the letter that opens it underlined while Alt is held or a menu
/// is open.
pub(crate) fn bar_name(p: &P, m: &Menu, letters: bool) {
    let x = m.bar.x + 9.5;
    p.text(x, 11.0, &m.label, FONT_SIZE, TEXT);
    let letter = crate::menu_keys::letter_of(&m.label).filter(|_| letters);
    // The letters are those of the English names.
    let letter = letter.filter(|_| !crate::lang::is_on());
    let Some(at) = letter.and_then(|l| {
        let low = l.to_ascii_lowercase();
        m.label.find([l, low])
    }) else {
        return;
    };
    let from = x + p.width(&m.label[..at], FONT_SIZE);
    let to = x + p.width(&m.label[..=at], FONT_SIZE);
    p.rect(r(from, 18.0, to, 19.0), TEXT);
}

/// Draws the open menu over the window.
pub(crate) fn draw(p: &P, menus: &[Menu], open: &Open) {
    let m = &menus[open.menu];
    // The label of the open menu is lit.
    let lit = r(m.bar.x, 0.0, m.bar.x + m.bar.width, 24.0);
    p.rect(lit, SURFACE_3);
    bar_name(p, m, true);
    let opened = [open.sub, open.deep, None];
    for (level, (_, d)) in m.opened(open).into_iter().enumerate() {
        let over = open.hover.and_then(|(l, i)| (l == level).then_some(i));
        dropdown(p, d, over.or(opened[level]));
    }
}
