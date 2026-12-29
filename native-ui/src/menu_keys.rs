// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The menu bar from the keyboard: Alt and a letter opens a menu, the arrows move in it, Enter
//! chooses, Escape goes back a step and a letter jumps to the next row that starts with it. The
//! Effects menu has a search box, so there the letters are searched for.

use std::time::{Duration, Instant};

use crate::context::Item;
use crate::keys::Press;
use crate::menus::{Kind, Menu, Open, Row};
use crate::shell::View;

/// Menus by the letter that opens them.
const LETTERS: [(&str, char); 11] = [
    ("File", 'F'),
    ("Edit", 'E'),
    ("Multitrack", 'M'),
    ("Clip", 'C'),
    ("Effects", 'T'),
    ("Analysis", 'A'),
    ("Favorites", 'O'),
    ("View", 'V'),
    ("Window", 'W'),
    ("Settings", 'S'),
    ("Help", 'H'),
];

/// How long a pause starts a new word.
const PAUSE: Duration = Duration::from_millis(800);
/// The most effects the search shows.
#[cfg(all(feature = "media", not(test)))]
const MOST: usize = 60;

/// The letter that opens a menu.
pub fn letter_of(menu: &str) -> Option<char> {
    LETTERS.iter().find(|l| l.0 == menu).map(|l| l.1)
}

#[derive(Clone, Debug, Default)]
pub struct MenuKeys {
    /// What is searched for, and in which menu.
    find: (usize, String),
    /// The letters typed to jump by, and when the last one was.
    jump: Option<(String, Instant)>,
    /// The letter that opened the menu, which also comes as text.
    opener: Option<String>,
}

/// The next row from `from` that is no line, `by` being 1 or -1. Before the first when none is lit.
fn step(rows: &[Row], from: Option<usize>, by: isize) -> Option<usize> {
    let n = rows.len() as isize;
    let from = from.map_or(if by > 0 { -1 } else { n }, |f| f as isize);
    (1..=n)
        .map(|i| (from + by * i).rem_euclid(n) as usize)
        .find(|i| !matches!(rows[*i].kind, Kind::Sep | Kind::Search))
}

/// The row to jump to for what was typed.
fn jumped(rows: &[Row], word: &str, now: Option<usize>) -> Option<usize> {
    let first = word.chars().next()?;
    // The same letter again goes on to the next row with it.
    let again = word.chars().count() > 1 && word.chars().all(|c| c == first);
    let want = if again {
        first.to_string()
    } else {
        word.to_string()
    };
    let from = match now {
        Some(i) if want.chars().count() > 1 => i,
        Some(i) => i + 1,
        None => 0,
    };
    (0..rows.len()).map(|i| (from + i) % rows.len()).find(|i| {
        let r = &rows[*i];
        let can = !matches!(r.kind, Kind::Sep | Kind::Search) && !r.disabled;
        can && r.label.trim().to_lowercase().starts_with(&want)
    })
}

impl View {
    /// What the open menu's search box holds; None for a menu without one.
    pub(crate) fn menu_query(&self) -> Option<&str> {
        let o = self.open.as_ref()?;
        (self.menu_keys.find.0 == o.menu && !self.menu_keys.find.1.is_empty())
            .then_some(self.menu_keys.find.1.as_str())
    }

    fn searching_menu(&self, menus: &[Menu]) -> bool {
        let at = self.open.as_ref().and_then(|o| menus.get(o.menu));
        at.is_some_and(|m| m.label == "Effects")
    }

    /// The effects the search finds: name, family and id.
    #[cfg(all(feature = "media", not(test)))]
    fn effects_found(&self, query: &str) -> Vec<(String, String, String)> {
        let q = query.trim().to_lowercase();
        let amp = self.beat.music || self.prefs.amp_always;
        let text = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
        let mut all: Vec<(String, String, String)> = crate::auto_rows::catalog()
            .iter()
            .filter(|e| amp || e["id"] != "altaudio.amp_model")
            .map(|e| (text(&e["name"]), text(&e["category"]), text(&e["id"])))
            .filter(|(name, family, _)| {
                let words = format!("{name} {family}").to_lowercase();
                q.split_whitespace().all(|w| words.contains(w))
            })
            .collect();
        all.sort_by_key(|(name, ..)| {
            let low = name.to_lowercase();
            (!low.starts_with(&q), low)
        });
        all.truncate(MOST);
        all
    }

    #[cfg(not(all(feature = "media", not(test))))]
    fn effects_found(&self, _: &str) -> Vec<(String, String, String)> {
        Vec::new()
    }

    /// While something is searched for, the menu shows what was found instead of its rows.
    pub(crate) fn menu_found(&self, menus: &mut [Menu]) {
        let Some(query) = self.menu_query().map(str::to_string) else {
            return;
        };
        let at = self.open.as_ref().map(|o| o.menu);
        let Some(m) = at.and_then(|i| menus.get_mut(i)) else {
            return;
        };
        let Some(mut head) = m
            .dropdown
            .rows
            .iter()
            .find(|r| r.kind == Kind::Search)
            .cloned()
        else {
            return;
        };
        head.label.clone_from(&query);
        let room = ((self.size.1 - m.dropdown.y - head.y - head.h - 12.0) / 22.0) as usize;
        #[cfg(all(feature = "media", not(test)))]
        let can = self.chain_target().is_some();
        #[cfg(not(all(feature = "media", not(test))))]
        let can = true;
        let row = |i: usize, label: &str, shortcut: &str, off: bool| Row {
            kind: Kind::Item,
            label: label.into(),
            shortcut: shortcut.into(),
            check: String::new(),
            disabled: off,
            placeholder: String::new(),
            x: head.x,
            y: head.y + head.h + i as f32 * 22.0,
            w: head.w,
            h: 22.0,
        };
        let found = self.effects_found(&query);
        let mut rows: Vec<Row> = found
            .iter()
            .take(room)
            .enumerate()
            .map(|(i, (name, family, _))| row(i, name, family, !can))
            .collect();
        if rows.is_empty() {
            rows.push(row(0, "No matches", "", true));
        }
        let long = |r: &Row| {
            let at = |s: &str, size: f32| crate::form::measure(s, size, false);
            24.0 + at(&r.label, crate::theme::FONT_SIZE)
                + 24.0
                + at(&r.shortcut, crate::theme::FONT_SIZE_SMALL)
                + 26.0
        };
        let wide = rows.iter().map(long).fold(head.w, f32::max).ceil();
        m.dropdown.w += wide - head.w;
        head.w = wide;
        rows.iter_mut().for_each(|r| r.w = wide);
        m.dropdown.h = head.y + head.h + rows.len() as f32 * 22.0 + 5.0;
        rows.insert(0, head);
        m.dropdown.rows = rows;
        m.subs.clear();
    }

    /// The effect a row that was found stands for.
    pub(crate) fn menu_found_id(&self, path: &str) -> Option<String> {
        let query = self.menu_query()?.to_string();
        let name = path.strip_prefix("Effects > ")?;
        let found = self.effects_found(&query);
        found.into_iter().find(|f| f.0 == name).map(|f| f.2)
    }

    fn open_menu(&mut self, menu: usize, menus: &[Menu]) {
        let first = step(&menus[menu].dropdown.rows, None, 1);
        self.menu_keys = MenuKeys::default();
        self.open = Some(Open {
            menu,
            hover: first.map(|i| (0, i)),
            ..Open::default()
        });
    }

    /// What a right-click menu's search finds, each doing what the menu's effects do.
    fn context_find(&mut self, text: String) {
        let (w, h) = self.size;
        let Some(mut c) = self.context.take() else {
            return;
        };
        #[cfg(all(feature = "media", not(test)))]
        if c.target == crate::recent::SEARCH {
            c.search(text, w, h, |q| self.recent_found(q));
            self.context = Some(c);
            return;
        }
        let act = match c.target.as_str() {
            "head-slot" => "head:use:",
            _ => "slot:use:",
        };
        c.search(text, w, h, |q| {
            let row = |(name, family, id): (String, String, String)| Item {
                shortcut: family,
                ..Item::new(&name, &format!("{act}{id}"))
            };
            self.effects_found(q).into_iter().map(row).collect()
        });
        self.context = Some(c);
    }

    /// A key while a right-click menu is open: it has them all.
    fn context_key(&mut self, press: &Press, w: f32, h: f32) {
        let Some(c) = self.context.as_mut() else {
            return;
        };
        let typed = c.find.clone();
        match press.key.as_str() {
            "Escape" if !typed.is_empty() => self.context_find(String::new()),
            "Escape" if !c.path.is_empty() => {
                let level = c.path.len();
                c.hover = c.path.pop().map(|i| (level - 1, i));
            }
            "Escape" => self.context = None,
            "Backspace" if !typed.is_empty() => {
                let mut t = typed;
                t.pop();
                self.context_find(t);
            }
            // A space is a letter of what is searched for.
            "Space" if c.searches() && c.hover.is_none() => {}
            key => {
                if let Some(act) = c.key(key) {
                    self.context = None;
                    self.context_act(&act, w, h);
                }
            }
        }
    }

    /// Letters typed while a menu is open. True when the menu had them.
    pub fn menu_text(&mut self, text: &str) -> bool {
        if let Some(c) = self.context.as_mut() {
            if c.searches() && c.path.is_empty() {
                let t = c.find.clone() + text;
                self.context_find(t.trim_start().to_string());
            } else if !text.trim().is_empty() {
                c.jump(text);
            }
            return true;
        }
        let Some(o) = self.open else { return false };
        let opener = self.menu_keys.opener.take();
        if self.alt || opener.is_some_and(|l| l.eq_ignore_ascii_case(text)) {
            return true;
        }
        let menus = self.live_menus().into_owned();
        if self.searching_menu(&menus) && o.sub.is_none() {
            if self.menu_keys.find.0 != o.menu {
                self.menu_keys.find = (o.menu, String::new());
            }
            if self.menu_keys.find.1.is_empty() && text.trim().is_empty() {
                return true;
            }
            self.menu_keys.find.1.push_str(text);
            self.open = Some(Open {
                menu: o.menu,
                ..Open::default()
            });
            return true;
        }
        let low = text.to_lowercase();
        if low.trim().is_empty() {
            return true;
        }
        let word = match self.menu_keys.jump.take() {
            Some((word, at)) if at.elapsed() <= PAUSE => word + &low,
            _ => low,
        };
        let level = usize::from(o.sub.is_some()) + usize::from(o.deep.is_some());
        let shown = menus[o.menu].opened(&o);
        if let Some((_, d)) = shown.get(level) {
            let now = o.hover.filter(|h| h.0 == level).map(|h| h.1);
            if let Some(i) = jumped(&d.rows, &word, now) {
                self.open = Some(Open {
                    hover: Some((level, i)),
                    ..o
                });
            }
        }
        self.menu_keys.jump = Some((word, Instant::now()));
        true
    }

    /// A key for the menu bar. True when it was one.
    pub fn menu_key(&mut self, press: &Press, w: f32, h: f32) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            return false;
        }
        if self.dialog.is_some() {
            return false;
        }
        if self.context.is_some() {
            self.context_key(press, w, h);
            return true;
        }
        if press.alt && !press.ctrl && press.key.chars().count() == 1 {
            let menus = self.live_menus().into_owned();
            let at = menus.iter().position(|m| {
                letter_of(&m.label).is_some_and(|l| press.key.eq_ignore_ascii_case(&l.to_string()))
            });
            if let Some(i) = at {
                self.open_menu(i, &menus);
                self.menu_keys.opener = Some(press.key.clone());
                return true;
            }
        }
        let Some(o) = self.open else { return false };
        self.menu_keys.opener = None;
        let menus = self.live_menus().into_owned();
        let level = usize::from(o.sub.is_some()) + usize::from(o.deep.is_some());
        let shown = menus[o.menu].opened(&o);
        let Some((key, d)) = shown.get(level) else {
            return false;
        };
        let now = o.hover.filter(|x| x.0 == level).map(|x| x.1);
        let query = self.menu_query().is_some();
        // Into the submenu of the lit row.
        let into = |i: usize| -> Option<Open> {
            let under = match key.as_str() {
                "" => i.to_string(),
                k => format!("{k}/{i}"),
            };
            let sub = menus[o.menu].subs.get(&under)?;
            let first = step(&sub.rows, None, 1).map(|n| (level + 1, n));
            Some(match level {
                0 => Open {
                    sub: Some(i),
                    deep: None,
                    hover: first,
                    ..o
                },
                _ => Open {
                    deep: Some(i),
                    hover: first,
                    ..o
                },
            })
        };
        let opens = |i: usize| d.rows[i].kind == Kind::Submenu;
        let count = menus.len();
        match press.key.as_str() {
            "Escape" | "ArrowLeft" if o.deep.is_some() => {
                self.open = Some(Open {
                    deep: None,
                    hover: o.deep.map(|i| (1, i)),
                    ..o
                });
            }
            "Escape" | "ArrowLeft" if o.sub.is_some() => {
                self.open = Some(Open {
                    sub: None,
                    hover: o.sub.map(|i| (0, i)),
                    ..o
                });
            }
            "Escape" if query => self.menu_keys = MenuKeys::default(),
            "Escape" => self.open = None,
            "Backspace" if query => {
                self.menu_keys.find.1.pop();
                self.open = Some(Open {
                    menu: o.menu,
                    ..Open::default()
                });
            }
            "ArrowDown" | "ArrowUp" => {
                let by = if press.key == "ArrowDown" { 1 } else { -1 };
                let to = step(&d.rows, now, by).map(|i| (level, i));
                self.open = Some(Open { hover: to, ..o });
            }
            "ArrowLeft" | "ArrowRight" if query => {}
            "ArrowRight" if now.is_some_and(|i| opens(i) && level < 2) => {
                if let Some(to) = now.and_then(into) {
                    self.open = Some(to);
                }
            }
            "ArrowRight" => self.open_menu((o.menu + 1) % count, &menus),
            "ArrowLeft" => self.open_menu((o.menu + count - 1) % count, &menus),
            "Enter" | "Space" if query && press.key == "Space" => return false,
            "Enter" | "Space" => {
                // Enter in the search takes the first one found.
                let Some(i) = now.or(query.then_some(1)) else {
                    return true;
                };
                if opens(i) {
                    if let Some(to) = into(i) {
                        self.open = Some(to);
                    }
                    return true;
                }
                let row = &d.rows[i];
                let path = match key.as_str() {
                    "" => format!("{} > {}", menus[o.menu].label, row.label),
                    k => {
                        let m = &menus[o.menu];
                        format!("{} > {} > {}", m.label, m.sub_path(k), row.label)
                    }
                };
                let off = row.disabled;
                self.menu_chose(&path, off, w, h);
            }
            // Letters come as text; nothing else is a shortcut while a menu is open.
            _ => return !press.ctrl && !press.alt,
        }
        true
    }

    /// A row of a menu was chosen by the pointer or a key.
    pub(crate) fn menu_chose(&mut self, path: &str, off: bool, w: f32, h: f32) {
        let found = self.menu_found_id(path);
        self.open = None;
        self.menu_keys = MenuKeys::default();
        if off {
            self.chosen = Some(self.why_off(path));
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if let Some(id) = found {
            self.aim_effect();
            return self.add_effect(&id);
        }
        let _ = found;
        self.choose(path, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(names: &[&str]) -> Vec<Row> {
        let row = |n: &&str| Row {
            kind: if n.is_empty() { Kind::Sep } else { Kind::Item },
            label: n.to_string(),
            shortcut: String::new(),
            check: String::new(),
            disabled: n.starts_with('x'),
            placeholder: String::new(),
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        };
        names.iter().map(row).collect()
    }

    #[test]
    fn the_arrows_pass_lines_and_come_round() {
        let r = rows(&["New", "", "Open", "Save"]);
        assert_eq!(step(&r, None, 1), Some(0));
        assert_eq!(step(&r, Some(0), 1), Some(2));
        assert_eq!(step(&r, Some(3), 1), Some(0));
        assert_eq!(step(&r, None, -1), Some(3));
        assert_eq!(step(&r, Some(2), -1), Some(0));
    }

    #[test]
    fn letters_jump_to_the_row_they_start() {
        let r = rows(&["Razor", "", "Reverb", "xRed", "Rate"]);
        assert_eq!(jumped(&r, "r", None), Some(0));
        assert_eq!(jumped(&r, "rr", Some(0)), Some(2));
        assert_eq!(jumped(&r, "re", Some(0)), Some(2));
        assert_eq!(jumped(&r, "z", None), None);
    }
}
