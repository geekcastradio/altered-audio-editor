// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Favorites: the commands a person pins with a right press on a menu row. The Favorites menu and
//! the Quick Actions bar (View > Quick Actions Bar) both show the one list, which is kept in the
//! app's settings with the web page's. Its rules are the app's own (`favorites.rs`).

use egui::{Pos2, Rect};

use crate::favorites::{is_pinnable, sanitize, short_label, toggle, MAX_FAVORITES};
use crate::menus::{Kind, Menu, Row};
use crate::shell::{r, View, P};
use crate::shortcuts::{commands, path_of, row_at};
use crate::theme::*;

pub const ID: &str = "favorites";
const APP: &str = "app.settings";
const CLEAR: &str = "Remove All Favorites";
pub(crate) const CLEAR_KEY: &str = "ask:favorites";
/// Where the bar starts on the tool strip, and what it leaves for the theme switch.
const LEFT: f32 = 546.0;
const RIGHT: f32 = 108.0;

#[derive(Clone, Debug, Default)]
pub struct Favs {
    pub list: Vec<String>,
    pub bar: bool,
}

/// One button of the bar.
pub struct Button {
    /// Where the command is in the menus, or nothing for the one that lists the rest.
    pub path: Option<String>,
    pub id: String,
    pub label: String,
    pub at: Rect,
    pub on: bool,
    pub lit: bool,
}

/// The pinned commands that are in the menus now, each with its row and how it is chosen.
fn pinned(list: &[String], menus: &mut [Menu]) -> Vec<(String, Row, String)> {
    list.iter()
        .filter_map(|id| {
            let (row, path) = row_at(menus, path_of(id))?;
            Some((id.clone(), row.clone(), path))
        })
        .collect()
}

/// View > Quick Actions Bar carries its check mark, then `fill`.
pub fn show(favs: &Favs, menus: &mut [Menu]) {
    if let Some((row, _)) = row_at(menus, path_of("view.quick-actions")) {
        row.check = if favs.bar { "\u{2713}" } else { "" }.into();
    }
    fill(&favs.list, menus);
}

/// Puts the pinned commands in the Favorites menu, as they stand in their own menus.
fn fill(list: &[String], menus: &mut [Menu]) {
    if list.is_empty() {
        return;
    }
    let all = pinned(list, menus);
    let Some(menu) = menus.iter_mut().find(|m| m.label == "Favorites") else {
        return;
    };
    let d = &mut menu.dropdown;
    let Some(clear) = d.rows.iter().position(|r| r.label == CLEAR) else {
        return;
    };
    let template = d.rows[clear].clone();
    let sep = d.rows.iter().find(|r| r.kind == Kind::Sep).cloned();
    let longest = all.iter().map(|a| a.1.label.chars().count()).max();
    let wide = (longest.unwrap_or(0) as f32 * 7.0 + 120.0).max(d.w);
    let mut rows = Vec::new();
    let mut y = 5.0;
    for (_, row, _) in all {
        rows.push(Row {
            x: template.x,
            y,
            w: wide - 2.0,
            h: template.h,
            ..row
        });
        y += template.h;
    }
    if let Some(s) = sep {
        rows.push(Row {
            y: y + 4.0,
            w: wide - 2.0,
            ..s
        });
        y += 9.0;
    }
    rows.push(Row {
        y,
        w: wide - 2.0,
        disabled: false,
        ..template.clone()
    });
    d.h = y + template.h + 5.0;
    d.w = wide;
    d.rows = rows;
}

/// The bar's buttons on a window `w` wide.
pub fn buttons(favs: &Favs, menus: &[Menu], w: f32) -> Vec<Button> {
    if !favs.bar {
        return Vec::new();
    }
    let end = w - RIGHT;
    let mut out: Vec<Button> = Vec::new();
    let mut x = LEFT;
    let all = pinned(&favs.list, &mut menus.to_vec());
    let n = all.len();
    for (k, (id, row, path)) in all.into_iter().enumerate() {
        let label = short_label(&row.label);
        let wide = crate::form::measure(&label, FONT_SIZE_SMALL, false) + 16.0;
        // The last one needs no room for the button that lists the rest.
        let room = if k + 1 == n { end } else { end - 28.0 };
        if x + wide > room {
            out.push(Button {
                path: None,
                id: String::new(),
                label: "\u{bb}".into(),
                at: r(x, 28.0, x + 24.0, 50.0),
                on: true,
                lit: false,
            });
            break;
        }
        out.push(Button {
            path: Some(path),
            id,
            label,
            at: r(x, 28.0, x + wide, 50.0),
            on: !row.disabled,
            lit: !row.check.is_empty(),
        });
        x += wide + 2.0;
    }
    out
}

pub(crate) fn draw(p: &P, view: &View, menus: &[Menu], w: f32) {
    if !view.favs.bar {
        return;
    }
    p.vline(LEFT - 7.0, 31.0, 48.0, BORDER);
    let all = buttons(&view.favs, menus, w);
    if all.is_empty() {
        let hint = "Right-click a menu command and pick Add to Favorites.";
        p.text(LEFT + 4.0, 39.0, hint, FONT_SIZE_SMALL, TEXT_FAINT);
    }
    for b in all {
        if b.lit {
            p.rect(b.at, egui::Color32::from_rgb(0x2c, 0x3f, 0x51));
            p.outline_round(b.at, ACCENT, 3.0);
        }
        let ink = match (b.on, b.lit) {
            (false, _) => TEXT_FAINT,
            (_, true) => TEXT,
            _ => TEXT_DIM,
        };
        p.text_center(b.at.center().x, 39.0, &b.label, FONT_SIZE_SMALL, ink);
    }
}

impl View {
    pub(crate) fn load_favs(&mut self, app: Option<&serde_json::Value>) {
        let Some(app) = app else { return };
        self.favs = Favs {
            list: sanitize(&app["favorites"]),
            bar: app["quickActionsBar"] == true,
        };
    }

    fn save_favs(&mut self) {
        let f = self.favs.clone();
        self.save_preference(APP, |v| {
            v["favorites"] = f.list.into();
            v["quickActionsBar"] = f.bar.into();
        });
    }

    /// Runs what is chosen from the Favorites menu, and the bar's own switch. False when `path`
    /// is neither.
    pub(crate) fn fav_command(&mut self, path: &str, w: f32, h: f32) -> bool {
        if path == "View > Quick Actions Bar" {
            self.favs.bar = !self.favs.bar;
            self.save_favs();
            return true;
        }
        let Some(label) = path.strip_prefix("Favorites > ") else {
            return false;
        };
        if label == CLEAR {
            let n = self.favs.list.len();
            if n > 0 {
                let what = match n {
                    1 => "the one command".to_string(),
                    _ => format!("all {n} commands"),
                };
                crate::dialogs::ask(
                    CLEAR_KEY,
                    "Remove all favorites?",
                    &format!("This unpins {what}. The commands themselves stay in their menus."),
                    &["Cancel", "Remove All"],
                );
                self.open_prompt(CLEAR_KEY);
            }
            return true;
        }
        let mut menus = self.live_menus().to_vec();
        let found = pinned(&self.favs.list, &mut menus)
            .into_iter()
            .find(|(_, row, _)| row.label == label);
        if let Some((_, _, path)) = found {
            self.choose(&path, w, h);
        }
        true
    }

    /// Remove All was pressed in the question.
    pub(crate) fn clear_favs(&mut self) {
        self.favs.list.clear();
        self.save_favs();
    }

    /// The whole name of a button of the bar, which shows a short one, and its keys.
    pub(crate) fn favs_hint(&self, w: f32, at: Pos2) -> Option<String> {
        let menus = self.live_menus();
        let all = buttons(&self.favs, &menus, w);
        let b = all.iter().find(|b| b.at.contains(at))?;
        let Some(path) = &b.path else {
            return Some("More quick actions".into());
        };
        let row = path.rsplit(" > ").next().unwrap_or(path);
        let name = self.keyed(row.trim_end_matches("..."), row);
        Some(format!("{name}. Right-click to take it off the bar."))
    }

    /// A press on the bar. False when it is not on it.
    pub(crate) fn favs_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let menus = self.live_menus();
        let all = buttons(&self.favs, &menus, w);
        let Some(b) = all.iter().find(|b| b.at.contains(at)) else {
            return false;
        };
        match &b.path {
            Some(path) if b.on => self.choose(&path.clone(), w, h),
            Some(_) => {}
            None => {
                let shown = all.len() - 1;
                let rest = pinned(&self.favs.list, &mut menus.to_vec());
                let rows = rest
                    .into_iter()
                    .skip(shown)
                    .filter(|(_, row, _)| !row.disabled)
                    .map(|(_, row, path)| (short_label(&row.label), format!("run:{path}")))
                    .collect();
                self.small.list = Some((ID, b.at, rows));
            }
        }
        true
    }

    /// A right press: a button of the bar can be unpinned, a row of an open menu pinned, and an
    /// entry of Open Recent taken off the list.
    pub(crate) fn favs_right(&mut self, w: f32, at: Pos2) -> bool {
        let menus = self.live_menus();
        let row = |o| crate::menus::row_under(&menus, o, at);
        if let Some(path) = self.open.as_ref().and_then(row) {
            if let Some(file) = self.recent_entry(&path) {
                let from = r(at.x, at.y, at.x + 160.0, at.y);
                let row = ("Remove from Recent Files".into(), format!("forget:{file}"));
                self.small.list = Some((ID, from, vec![row]));
                self.open = None;
                return true;
            }
        }
        let on_bar = buttons(&self.favs, &menus, w)
            .into_iter()
            .find(|b| b.path.is_some() && b.at.contains(at))
            .map(|b| b.id);
        let id = on_bar.or_else(|| {
            let path = crate::menus::row_under(&menus, self.open.as_ref()?, at)?;
            let mut all = menus.to_vec();
            if path.starts_with("Favorites > ") {
                return pinned(&self.favs.list, &mut all)
                    .into_iter()
                    .find(|(_, row, _)| path.ends_with(&format!("> {}", row.label)))
                    .map(|p| p.0);
            }
            commands()
                .iter()
                .find(|c| row_at(&mut all, &c.path).is_some_and(|(_, p)| p == path))
                .map(|c| c.id.clone())
        });
        let Some(id) = id.filter(|id| is_pinnable(id)) else {
            return false;
        };
        let has = self.favs.list.contains(&id);
        let row = match has {
            true => "Remove from Favorites",
            false if self.favs.list.len() >= MAX_FAVORITES => {
                "Favorites is full. Remove one first."
            }
            false => "Add to Favorites",
        };
        let from = r(at.x, at.y, at.x + 160.0, at.y);
        self.small.list = Some((ID, from, vec![(row.into(), format!("pin:{id}"))]));
        self.open = None;
        true
    }

    /// A row of one of the lists above was picked.
    pub(crate) fn favs_act(&mut self, act: &str, w: f32, h: f32) {
        if let Some(path) = act.strip_prefix("run:") {
            self.choose(path, w, h);
        }
        if let Some(id) = act.strip_prefix("pin:") {
            self.favs.list = toggle(&self.favs.list, id);
            self.save_favs();
        }
        if let Some(path) = act.strip_prefix("forget:") {
            self.forget_recent(path);
        }
    }
}
