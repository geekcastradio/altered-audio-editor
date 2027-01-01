// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The search box of the Settings dialog: the list keeps the pages that have every word typed, and
//! the words are marked on the page that shows. The steps of a dialog keep their places, because
//! what is typed and ticked is kept by them, so a page that is out of the list moves out of sight.

use crate::dialogs::{dialog_for, Op, Pane, Snapshot};
use crate::lang::tr;
use crate::settings_pages::page_of;
use crate::shell::{r, View, P};
use crate::theme::*;
use egui::Rect;

const FIND: &str = "Search settings";
const AWAY: f32 = 100_000.0;

/// The place of the search box in the dialog's steps.
fn find_box(d: &Snapshot) -> Option<usize> {
    let is = |o: &Op| matches!(o, Op::Text { input: true, text, .. } if text == FIND);
    d.ops.iter().position(is)
}

/// The words of what was typed, in small letters.
fn words(typed: &str) -> Vec<String> {
    let low = typed.to_lowercase();
    low.split_whitespace().map(String::from).collect()
}

fn key_of(page: &str) -> String {
    format!("Edit > Settings > {page}")
}

/// The row a button of the list of pages stands in: the page, and its top and height.
fn page_rows(d: &Snapshot, find: usize) -> Vec<(String, f32, f32)> {
    let Op::Text { boxx, y, .. } = d.ops[find] else {
        return Vec::new();
    };
    let row = |o: &Op| match o {
        Op::Button {
            x,
            y: top,
            h,
            label,
            ..
        } if *x < boxx && *top > y => Some((label.clone(), *top, *h)),
        _ => None,
    };
    d.ops.iter().filter_map(row).collect()
}

impl View {
    /// The words searched for in the Settings dialog.
    fn sought(&self) -> Vec<String> {
        let on = self.dialog.as_deref().and_then(page_of).is_some();
        if on {
            words(&self.settings_find)
        } else {
            Vec::new()
        }
    }

    /// Everything a page says, in English and as it is shown.
    fn page_says(&self, page: &str) -> String {
        let mut all = vec![page.to_string()];
        let key = key_of(page);
        #[cfg(all(feature = "media", not(test)))]
        let drawn = self.live_words(&key);
        #[cfg(not(all(feature = "media", not(test))))]
        let drawn: Option<Vec<String>> = None;
        match drawn {
            Some(w) => all.extend(w),
            None => {
                let d = dialog_for(self.scene, &key);
                let find = d.and_then(find_box);
                let list = find.map_or(Vec::new(), |i| page_rows(d.expect("found in it"), i));
                // The list of pages is on every page.
                let side = |t: &str| list.iter().any(|l| l.0 == t);
                for o in d.map_or(&[][..], |d| &d.ops) {
                    match o {
                        Op::Text {
                            text, input: false, ..
                        } if !side(text) => all.push(text.clone()),
                        Op::Arrow { options, .. } => all.extend(options.iter().cloned()),
                        _ => {}
                    }
                }
            }
        }
        let mut says = String::new();
        for t in all {
            says += &t.to_lowercase();
            says.push(' ');
            says += &tr(&t).to_lowercase();
            says.push(' ');
        }
        says
    }

    /// The pages that have every word, read once for what is typed.
    fn pages_found(&self, d: &Snapshot, find: usize) -> Vec<String> {
        let mut kept = self.settings_found.borrow_mut();
        if kept.0 != self.settings_find {
            let w = words(&self.settings_find);
            let pages = page_rows(d, find).into_iter().map(|p| p.0);
            let has = |p: &String| {
                let says = self.page_says(p);
                w.iter().all(|w| says.contains(w))
            };
            *kept = (self.settings_find.clone(), pages.filter(has).collect());
        }
        kept.1.clone()
    }

    /// Leaves the pages that were found in the list, one under the other.
    pub(crate) fn search_pages(&self, d: &mut Snapshot) {
        let Some(find) = find_box(d).filter(|_| !self.sought().is_empty()) else {
            return;
        };
        let found = self.pages_found(d, find);
        let rows = page_rows(d, find);
        let Op::Text { boxx, .. } = d.ops[find] else {
            return;
        };
        let (left, wide) = (boxx - 9.0, 171.0);
        let first = rows.first().map_or(0.0, |r| r.1);
        let mut place = first;
        let moves: Vec<(f32, f32, f32)> = rows
            .iter()
            .map(|(page, top, high)| {
                if !found.contains(page) {
                    return (*top, *high, AWAY);
                }
                let by = place - top;
                place += high;
                (*top, *high, by)
            })
            .collect();
        for o in &mut d.ops {
            let (x, y, h) = o.spot();
            if x < left || x > left + wide {
                continue;
            }
            let of = moves
                .iter()
                .find(|(top, high, _)| y >= top - 1.0 && y + h <= top + high + 1.0);
            if let Some((_, _, by)) = of {
                o.shift(0.0, *by);
            }
        }
        if found.is_empty() {
            d.ops.push(Op::Text {
                text: "No setting found".into(),
                x: boxx + 7.0,
                y: first + 4.0,
                w: 140.0,
                h: 17.0,
                s: 12.0,
                wt: 400.0,
                mono: false,
                c: [166, 166, 174, 255],
                input: false,
                boxx: 0.0,
                boxw: 0.0,
                empty: false,
            });
        }
    }

    /// Where the words stand on the page that shows.
    fn places_found(&self, d: &Snapshot, w: f32, h: f32) -> Vec<Rect> {
        let sought = self.sought();
        let Some(find) = find_box(d).filter(|_| !sought.is_empty()) else {
            return Vec::new();
        };
        let has = |t: &str| {
            let (a, b) = (t.to_lowercase(), tr(t).to_lowercase());
            sought.iter().any(|w| a.contains(w) || b.contains(w))
        };
        #[cfg(all(feature = "media", not(test)))]
        if let Some((form, _)) = self.live_page(w, h) {
            let all = form.placed_words().into_iter();
            return all.filter(|t| has(&t.0)).map(|t| t.1).collect();
        }
        let _ = (w, h);
        let Op::Text { boxx, boxw, .. } = d.ops[find] else {
            return Vec::new();
        };
        let place = |o: &Op| match o {
            Op::Text {
                text,
                x,
                y,
                w,
                h,
                input: false,
                ..
            } if *x > boxx + boxw + 8.0 && has(text) => Some(r(*x, *y, x + w, y + h)),
            _ => None,
        };
        d.ops.iter().filter_map(place).collect()
    }

    /// Marks the words on the page.
    pub(crate) fn mark_found(&self, p: &P, d: &Snapshot, pane: Option<&Pane>, w: f32, h: f32) {
        #[cfg(all(feature = "media", not(test)))]
        let live = self.live_page(w, h).map(|l| l.1);
        #[cfg(not(all(feature = "media", not(test))))]
        let live: Option<Rect> = None;
        let Some(inside) = pane.map(|p| p.at).or(live) else {
            return;
        };
        for b in self.places_found(d, w, h) {
            let b = b.expand2(egui::vec2(3.0, 0.0)).intersect(inside);
            if b.is_positive() {
                p.p.rect_filled(b, 2.0, ACCENT.gamma_multiply(0.22));
                p.outline(b, ACCENT.gamma_multiply(0.7));
            }
        }
    }

    /// The text of the search box changed: the first place found on the page comes into view.
    pub(crate) fn settings_sought(&mut self, field: usize, text: &str) {
        let Some(key) = self.dialog.clone().filter(|k| page_of(k).is_some()) else {
            return;
        };
        if dialog_for(self.scene, &key).and_then(find_box) != Some(field) {
            return;
        }
        self.settings_find = text.to_string();
        self.show_found();
    }

    /// Scrolls the page to the first of the words on it.
    pub(crate) fn show_found(&mut self) {
        let (w, h) = self.size;
        let Some((d, pane)) = self.dialog_shown(w, h) else {
            return;
        };
        let first = self.places_found(&d, w, h).into_iter();
        let Some(top) = first.map(|b| b.min.y).reduce(f32::min) else {
            return;
        };
        if let (Some(p), Some(key)) = (&pane, self.dialog.clone()) {
            let down = p.now + top - p.at.min.y - 40.0;
            self.dialog_scroll = (key, down.clamp(0.0, p.most));
        }
        #[cfg(all(feature = "media", not(test)))]
        if let Some((form, a)) = self.live_page(w, h).filter(|_| pane.is_none()) {
            let id = crate::live_pages::ID;
            let now = self.small.scroll.get(id).copied().unwrap_or(0.0);
            let down = now + top - a.min.y - 40.0;
            self.small
                .scroll
                .insert(id.to_string(), down.clamp(0.0, form.most()));
        }
    }

    /// Puts what was searched for back in the box, on a page just opened.
    pub(crate) fn keep_sought(&mut self, key: &str) {
        let find = dialog_for(self.scene, key).and_then(find_box);
        if let Some(i) = find.filter(|_| !self.settings_find.is_empty()) {
            self.dialog_texts.insert(i, self.settings_find.clone());
        }
    }

    /// Escape empties the search box first. True when there was something in it.
    pub fn clear_sought(&mut self) -> bool {
        if self.sought().is_empty() {
            return false;
        }
        let key = self.dialog.clone().unwrap_or_default();
        self.settings_find.clear();
        if let Some(i) = dialog_for(self.scene, &key).and_then(find_box) {
            self.dialog_texts.remove(&i);
        }
        true
    }
}
