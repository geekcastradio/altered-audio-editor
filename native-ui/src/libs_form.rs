// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! How the Libraries panel looks and what its buttons, rows, fields and menus do. The libraries
//! themselves are in `libs.rs`.

use std::path::PathBuf;

use egui::{pos2, vec2, Color32, Pos2, Rect};
use serde_json::Value;

use crate::context::Item;
use crate::form::{Face, Form};
use crate::libs::{item_path, list, text, Drag, Want, ASK, ID, PROMPT};
use crate::model::{parse_hex, CLIP_TOKENS};
use crate::panel_nav::{click_selection, step_selection};
use crate::shell::{layout, r, Scene, View};
use crate::theme::*;

/// The box of the details, which scrolls by itself.
const DETAILS: &str = "libraries-details";
const HEAD: f32 = 23.0;
/// The waveforms' blue, a little see-through.
const WAVE: Color32 = Color32::from_rgb(0x3b, 0x67, 0xa3);
const TOOL: f32 = 22.0;
/// How high an item is with nothing under its name, and with its bins and tags there.
const ONE: f32 = 31.0;
const TWO: f32 = 30.0;
/// How far a press goes before it drags.
const FAR: f32 = 4.0;
pub(crate) const NO_NETWORK: &str =
    "No Network Library folder is connected yet. Connect one in Settings > Network Library.";

const FILTERS: [(&str, &str); 3] = [
    ("all", "All Items"),
    ("audio", "Audio Only"),
    ("image", "Pictures Only"),
];
const GROUPS: [(&str, &str); 3] = [("bin", "Bin"), ("type", "Type"), ("none", "None")];
const SORTS: [(&str, &str); 3] = [
    ("custom", "Manual"),
    ("name", "Name"),
    ("date", "Date Added"),
];

/// A color as a library keeps it: one of the palette's, or #rrggbb.
fn paint(color: &str) -> Option<Color32> {
    let own = CLIP_TOKENS.iter().find(|c| c.0 == color);
    own.map(|c| c.1).or_else(|| parse_hex(color))
}

fn color_of(v: &Value) -> Option<Color32> {
    paint(v["color"].as_str()?)
}

fn is_picture(i: &Value) -> bool {
    text(i, "kind") == "image"
}

fn how_long(i: &Value) -> String {
    let rate = i["sample_rate"].as_f64().unwrap_or(0.0);
    let secs = match rate > 0.0 {
        true => i["length"].as_f64().unwrap_or(0.0) / rate,
        false => 0.0,
    };
    let secs = secs as u64;
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn plural(n: usize, one: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    }
}

/// The library's picture, at the top of the panel.
pub(crate) const ART: &str = "lib:art";

impl View {
    /// What the search box holds, also while it is typed.
    fn library_query(&self) -> &str {
        match &self.small.typing {
            Some((ID, what, now, _)) if what == "number:query" => now,
            _ => &self.libs.query,
        }
    }

    pub(crate) fn library_form(&self, f: &mut Form) {
        let l = &self.libs;
        let w = f.width();
        let Some(o) = l.shown() else {
            f.y += 6.0;
            let words = "Keep intros, beds, promos and legal reads in a library and reuse them in every episode.";
            for l in crate::form::lines(words, w - 4.0) {
                let wide = crate::form::measure(&l, FONT_SIZE_SMALL, false);
                let b = f.at((w - wide) / 2.0, wide + 8.0, 17.0);
                f.text(b, &l, FONT_SIZE_SMALL, TEXT_DIM, crate::form::Face::Plain);
                f.gap(17.0);
            }
            f.gap(13.0);
            let mut rows = vec![
                ("New Library...".to_string(), "lib:new".to_string()),
                ("Open Library...".into(), "lib:open".into()),
                ("Find Libraries...".into(), "lib:find".into()),
                ("Import Library List...".into(), "lib:import-list".into()),
            ];
            for (n, k) in l.closed().iter().enumerate() {
                rows.push((format!("Reopen {}", k.name), format!("lib:known:{n}")));
            }
            for (label, act) in rows {
                let b = f.at(2.0, w - 4.0, 22.0);
                f.button(b, &label, true, &act);
                f.gap(30.0);
            }
            return;
        };
        f.y = f.body.min.y + 4.0;
        self.library_head(f, o);
        let query = self.library_query().to_string();
        // In line with the picture above it.
        let b = f.at(0.0, (w - 5.0 * (TOOL + 3.0) + 2.0).max(30.0), 20.0);
        f.search(b, &l.query, "Search name, tag, note", "number:query");
        let grid = l.view.view == "grid";
        let tools = [
            ("lib-filter", l.view.filter != "all", "lib:filter-menu"),
            ("lib-group", false, "lib:group-menu"),
            ("lib-sort", false, "lib:sort-menu"),
            (
                if grid { "lib-rows" } else { "lib-tiles" },
                false,
                "lib:tiles",
            ),
            ("lib-add", false, "lib:bin-new"),
        ];
        for (n, (icon, on, act)) in tools.into_iter().enumerate() {
            let b = f.at(w + 7.0 - (5 - n) as f32 * (TOOL + 3.0), TOOL, 20.0);
            f.icon(b, icon, if on { ACCENT } else { TEXT_DIM }, act);
        }
        f.gap(24.0);
        let line = f.at(-8.0, w + 16.0, 1.0);
        f.fill(line, BORDER);
        f.gap(1.0);

        let foot = f.body.max.y - self.library_foot(w).0;
        let area = r(
            f.body.min.x - 8.0,
            f.y,
            f.body.max.x + 8.0,
            foot.max(f.y + 30.0),
        );
        let scroll = self.small.scroll.get(ID).copied().unwrap_or(0.0);
        f.pane(ID, area, 0.0, scroll, |f| {
            self.library_list(f, o, &query, area.min.y + scroll, area.height());
        });
        // The bin that what is dragged would go in.
        if let Some(d) = l.drag.as_ref().filter(|d| d.moved) {
            let act = f.hit(d.at).unwrap_or_default();
            let bin = act.strip_prefix("lib:fold:").and_then(|b| l.bin(b));
            let art = act == ART && l.one_picture().is_some();
            if let Some(b) = f.under(d.at).filter(|_| bin.is_some() || art) {
                f.edge(b, ACCENT);
            }
        }
        f.y = area.max.y;
        self.library_details(f, o);
    }

    fn library_head(&self, f: &mut Form, o: &crate::libs::Open) {
        let (lib, w) = (&*o.lib, f.width());
        let name = text(lib, "name");
        let own = color_of(lib);
        let own = own.or_else(|| paint(crate::pads_bins::default_color(name)));
        let cover = lib["cover"].as_str().and_then(|c| self.libs.item(c));
        let cover = cover.filter(|c| is_picture(c));
        let side = if cover.is_some() { 40.0 } else { 30.0 };
        f.gap(4.0);
        let badge = f.at(0.0, side, side);
        f.round(badge, 6.0, own.unwrap_or(ACCENT));
        match cover {
            Some(c) => f.picture(badge, item_path(&o.dir, c)),
            None => {
                let two = crate::pads_bins::initials(name);
                let wide = crate::form::measure(&two, 12.0, true);
                let x = badge.center().x - wide / 2.0;
                let b = r(x, badge.min.y, badge.max.x + 4.0, badge.max.y);
                f.text(
                    b,
                    &two,
                    12.0,
                    Color32::from_rgb(0x10, 0x10, 0x12),
                    Face::Strong,
                );
            }
        }
        f.press(badge, ART);
        // The name and what is in it, one above the other in the middle of the badge.
        let x = side + 12.0;
        let top = (side - 30.0) / 2.0;
        let b = f.at(x, w - x - 2.0 * TOOL, 16.0).translate(vec2(0.0, top));
        let shown = crate::form::short(name, FONT_SIZE, true, b.width());
        f.text(b, &shown, FONT_SIZE, TEXT, Face::Strong);
        let (items, bins) = (list(lib, "items").len(), list(lib, "collections").len());
        let mut sub = format!("{} · {}", plural(items, "item"), plural(bins, "bin"));
        if o.network {
            sub += " · read only";
        }
        let under = b.translate(vec2(0.0, 15.0));
        f.text(under, &sub, 10.0, TEXT_FAINT, Face::Plain);
        let b = f.at(side + 8.0, w - side - 8.0 - TOOL, side);
        f.press(b, "lib:libraries");
        let b = f.at(w - 2.0 * TOOL - 6.0, TOOL, side);
        f.icon(b, "lib-down", TEXT_DIM, "lib:libraries");
        let b = f.at(w - TOOL, TOOL, side);
        f.icon(b, "lib-more", TEXT_DIM, "lib:menu");
        f.gap(side + 9.0);
    }

    /// The sections and their items. Only what shows between `top` and `high` under it is described.
    fn library_list(&self, f: &mut Form, o: &crate::libs::Open, query: &str, top: f32, high: f32) {
        let l = &self.libs;
        let (sections, folded) = l.sections(query);
        let w = f.width();
        let seen = |y: f32, h: f32| y + h >= top - 4.0 && y <= top + high + 4.0;
        let bins = list(&o.lib, "collections");
        let shown: usize = sections.iter().map(|s| s.items.len()).sum();
        for s in &sections {
            let shut = folded.contains(&s.id);
            if seen(f.y, HEAD) {
                let b = f.at(0.0, w, HEAD - 1.0);
                f.fill(b, SURFACE_2);
                f.press(b, &format!("lib:fold:{}", s.id));
                let icon = if shut { "lib-right" } else { "lib-down" };
                let edge = r(b.min.x, b.max.y, b.max.x, b.max.y + 1.0);
                f.fill(edge, BORDER);
                let b = f.at(3.0, 16.0, HEAD - 1.0);
                f.icon(b, icon, TEXT_DIM, "");
                let dot = f.at(22.0, 8.0, HEAD - 1.0).center();
                let color = s.color.as_deref().and_then(paint).unwrap_or(TEXT_FAINT);
                f.dot(dot, 8.0, color);
                let b = f.at(36.0, w - 72.0, HEAD - 1.0);
                let shown = crate::form::short(&s.name, FONT_SIZE, true, b.width());
                f.text(b, &shown, FONT_SIZE, TEXT, Face::Strong);
                let b = f.at(0.0, w - 6.0, HEAD - 1.0);
                let n = s.items.len().to_string();
                f.text_right(b, &n, FONT_SIZE, TEXT_DIM, Face::Plain);
            }
            f.gap(HEAD);
            if shut {
                continue;
            }
            if s.items.is_empty() {
                let b = f.at(38.0, w - 40.0, 20.0);
                let said = match s.bin {
                    Some(_) => "Empty. Drag items onto this bin's name.",
                    None => "Nothing here.",
                };
                f.text(b, said, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
                f.gap(22.0);
                continue;
            }
            let of = |id: &str| -> Vec<&Value> {
                let has = |c: &&Value| list(c, "items").iter().any(|i| i.as_str() == Some(id));
                bins.iter().filter(has).collect()
            };
            if l.view.view == "grid" {
                let (cols, wide) = tiles(w);
                let high = tile_high(wide);
                for (n, i) in s.items.iter().enumerate() {
                    if n > 0 && n % cols == 0 {
                        f.gap(high + 6.0);
                    }
                    if let Some(i) = l.item(&i.id).filter(|_| seen(f.y, high)) {
                        let x = 6.0 + (n % cols) as f32 * (wide + 6.0);
                        let b = f.at(x, wide, high).translate(vec2(0.0, 6.0));
                        self.library_tile(f, o, i, &of(text(i, "id")), b);
                    }
                }
                f.gap(high + 12.0);
            } else {
                for i in &s.items {
                    let Some(i) = l.item(&i.id) else { continue };
                    let bins = of(text(i, "id"));
                    let two = !bins.is_empty() || !list(i, "tags").is_empty();
                    let high = if two { TWO } else { ONE };
                    if seen(f.y, high) {
                        self.library_row(f, o, i, &bins, high);
                    }
                    f.gap(high);
                }
            }
        }
        if shown == 0 {
            f.gap(6.0);
            f.empty_small(match query.trim().is_empty() {
                false => "Nothing matches.",
                true => "Drop audio files or pictures here to copy them in.",
            });
            f.gap(4.0);
        }
        if bins.is_empty() && !o.network {
            f.gap(6.0);
            let b = f.at(8.0, w - 16.0, 22.0);
            f.button(b, "Add starter bins", true, "lib:starter");
            f.gap(26.0);
        }
    }

    fn library_on(&self, i: &Value) -> bool {
        self.libs.selected.iter().any(|s| s == text(i, "id"))
    }

    fn library_plays(&self, path: &std::path::Path) -> bool {
        self.drive.playing.as_deref() == Some(path)
    }

    fn library_row(&self, f: &mut Form, o: &crate::libs::Open, i: &Value, bins: &[&Value], h: f32) {
        let (w, id) = (f.width(), text(i, "id"));
        let path = item_path(&o.dir, i);
        let plays = self.library_plays(&path);
        let b = f.at(0.0, w, h);
        let on = self.library_on(i);
        let over = self.small.over.is_some_and(|o| {
            let seen = b.translate(vec2(0.0, -self.library_shift()));
            seen.contains(o) && o.y < seen.max.y && self.context.is_none()
        });
        if on {
            f.fill(b, ACCENT_DIM);
        } else if over {
            f.fill(b, SURFACE_2);
        }
        f.press(b, &format!("lib:row:{id}"));
        f.fill(r(b.min.x, b.max.y - 1.0, b.max.x, b.max.y), SURFACE_0);
        let stripe = color_of(i).or_else(|| bins.iter().find_map(|b| color_of(b)));
        if let Some(c) = stripe {
            let b = f.at(0.0, 3.0, h - 1.0);
            f.fill(b, c);
        }
        let quiet = if on {
            Color32::from_rgb(0xe6, 0xf2, 0xfc)
        } else {
            TEXT_DIM
        };
        let said = match is_picture(i) {
            true => format!("{} × {}", i["width"], i["height"]),
            false => how_long(i),
        };
        let long = crate::form::measure(&said, 12.0, false).max(28.0);
        let mid =
            |b: Rect, wide: f32, high: f32| Rect::from_center_size(b.center(), vec2(wide, high));
        let art = f.at(w - 8.0 - long - 6.0 - 56.0, 56.0, h - 1.0);
        if is_picture(i) {
            f.picture(mid(art, 22.0, 22.0), path);
        } else {
            // The button shows on the row under the pointer and while it plays.
            if over || on || plays {
                let b = f.at(9.0, 18.0, h - 1.0);
                let lit = plays || self.small.over.is_some_and(|o| b.contains(o));
                f.round(
                    mid(b, 18.0, 18.0),
                    9.0,
                    if lit { ACCENT } else { SURFACE_3 },
                );
                let icon = if plays { "lib-stop" } else { "lib-play" };
                let ink = if lit { Color32::WHITE } else { TEXT_DIM };
                f.mark(
                    mid(b, 18.0, 18.0),
                    icon,
                    9.0,
                    ink,
                    &format!("lib:play:{id}"),
                );
            }
            let ink = if on {
                Color32::from_rgb(0xcf, 0xe6, 0xfb)
            } else {
                WAVE
            };
            f.wave(mid(art, 56.0, 16.0), path, ink);
        }
        let two = h > ONE;
        let name = f.at(
            33.0,
            (art.min.x - b.min.x - 39.0).max(30.0),
            if two { 18.0 } else { h - 1.0 },
        );
        let c = match (plays, on) {
            (true, _) => PLAYHEAD,
            (_, true) => Color32::WHITE,
            _ => TEXT,
        };
        f.line(name, text(i, "name"), FONT_SIZE, c);
        if two {
            let line = r(name.min.x, name.max.y, name.max.x, name.max.y + 11.0);
            for (n, bin) in bins.iter().enumerate() {
                let at = pos2(line.min.x + 3.0 + n as f32 * 9.0, line.center().y);
                f.dot(at, 6.0, color_of(bin).unwrap_or(TEXT_FAINT));
            }
            let tags = list(i, "tags").iter().filter_map(Value::as_str).take(2);
            let tags = tags.collect::<Vec<_>>().join(" · ");
            let x = line.min.x + bins.len() as f32 * 9.0;
            f.line(r(x, line.min.y, line.max.x, line.max.y), &tags, 10.0, quiet);
        }
        let b = f.at(0.0, w - 8.0, h - 1.0);
        f.text_right(b, &said, 12.0, quiet, Face::Number);
    }

    /// How far the list is scrolled.
    fn library_shift(&self) -> f32 {
        self.small.scroll.get(ID).copied().unwrap_or(0.0)
    }

    fn library_tile(
        &self,
        f: &mut Form,
        o: &crate::libs::Open,
        i: &Value,
        bins: &[&Value],
        b: Rect,
    ) {
        let id = text(i, "id");
        let path = item_path(&o.dir, i);
        let plays = self.library_plays(&path);
        let on = self.library_on(i);
        let under = |b: Rect| {
            let seen = b.translate(vec2(0.0, -self.library_shift()));
            self.small.over.is_some_and(|o| seen.contains(o)) && self.context.is_none()
        };
        if on {
            f.round(b, 3.0, SURFACE_3);
            f.ring(b, 3.0, ACCENT);
        } else if under(b) {
            f.round(b, 3.0, SURFACE_2);
        }
        let side = b.width() - 8.0;
        let art = Rect::from_min_size(b.min + vec2(4.0, 4.0), vec2(side, side));
        f.press(b, &format!("lib:row:{id}"));
        f.round(art, 2.0, SURFACE_1);
        if is_picture(i) {
            f.picture(art, path);
        } else {
            f.wave(art, path, WAVE);
            // As in the list, the button shows under the pointer and while it plays.
            if under(b) || on || plays {
                let b = Rect::from_center_size(art.center(), vec2(18.0, 18.0));
                let lit = plays || under(b);
                f.round(b, 9.0, if lit { ACCENT } else { SURFACE_3 });
                let icon = if plays { "lib-stop" } else { "lib-play" };
                let ink = if lit { Color32::WHITE } else { TEXT_DIM };
                f.mark(b, icon, 9.0, ink, &format!("lib:play:{id}"));
            }
        }
        let stripe = color_of(i).or_else(|| bins.iter().find_map(|b| color_of(b)));
        if let Some(c) = stripe {
            f.fill(r(b.min.x, b.min.y, b.min.x + 3.0, b.max.y), c);
        }
        let c = if plays { PLAYHEAD } else { TEXT };
        let cap = r(art.min.x, art.max.y + 2.0, art.max.x, b.max.y - 3.0);
        f.line(cap, text(i, "name"), 11.0, c);
    }

    /// How high the details under the list are, and how high all that is in them: they take less
    /// than half of the panel, and scroll.
    fn library_foot(&self, w: f32) -> (f32, f32) {
        let all = match (self.libs.picked().len(), self.libs.details) {
            (0, _) => return (0.0, 0.0),
            (_, false) => 0.0,
            (1, _) => {
                let bins = self.library_chips(w).last().map_or(0.0, |c| c.1.max.y);
                4.0 * 25.0 + bins + 24.0
            }
            _ => 20.0 + 2.0 * 25.0,
        };
        let panel = self.dock.rect(self.size.0, self.size.1, ID).height();
        (20.0 + all.min((panel * 0.45).round()), all)
    }

    /// Where each bin's button is under the item's colors, from the corner of the first.
    fn library_chips(&self, w: f32) -> Vec<(String, Rect)> {
        let Some(o) = self.libs.shown() else {
            return Vec::new();
        };
        let (mut x, mut y) = (0.0, 0.0);
        let mut out = Vec::new();
        for c in list(&o.lib, "collections") {
            let wide = crate::form::measure(text(c, "name"), 10.0, false) + 26.0;
            let wide = wide.min(w);
            if x > 0.0 && x + wide > w {
                x = 0.0;
                y += 24.0;
            }
            out.push((text(c, "id").into(), r(x, y, x + wide, y + 20.0)));
            x += wide + 4.0;
        }
        out
    }

    fn library_details(&self, f: &mut Form, o: &crate::libs::Open) {
        let picked = self.libs.picked();
        if picked.is_empty() {
            return;
        }
        let w = f.width();
        let open = self.libs.details;
        let line = r(f.body.min.x - 8.0, f.y, f.body.max.x + 8.0, f.y + 1.0);
        f.fill(line, BORDER);
        let b = f.at(0.0, w, 20.0);
        f.press(b, "lib:details");
        let icon = f.at(-4.0, 16.0, 20.0);
        f.icon(
            icon,
            if open { "lib-down" } else { "lib-right" },
            TEXT_DIM,
            "",
        );
        let b = f.at(14.0, w - 14.0, 20.0);
        f.text(b, "Details", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        f.gap(20.0);
        if !open {
            return;
        }
        let area = r(line.min.x, f.y, line.max.x, f.body.max.y);
        let scroll = self.small.scroll.get(DETAILS).copied().unwrap_or(0.0);
        f.pane(DETAILS, area, 0.0, scroll, |f| {
            f.body = r(
                area.min.x + 8.0,
                f.body.min.y,
                area.max.x - 8.0,
                f.body.max.y,
            );
            self.library_fields(f, o, &picked);
        });
    }

    fn library_fields(&self, f: &mut Form, o: &crate::libs::Open, picked: &[&Value]) {
        let w = f.width();
        let [i] = picked[..] else {
            let b = f.at(0.0, w, 16.0);
            let said = format!("{} items selected", picked.len());
            f.text(b, &said, FONT_SIZE_SMALL, TEXT, Face::Plain);
            f.gap(20.0);
            for (hint, act) in [
                ("Add tags to all, comma separated", "number:tags-add"),
                (
                    "Remove tags from all, comma separated",
                    "number:tags-remove",
                ),
            ] {
                let b = f.at(0.0, w, 20.0);
                f.search(b, "", hint, act);
                f.gap(25.0);
            }
            return;
        };
        let tags: Vec<&str> = list(i, "tags").iter().filter_map(Value::as_str).collect();
        for (now, hint, act) in [
            (text(i, "name").to_string(), "Name", "number:name"),
            (tags.join(", "), "Tags, comma separated", "number:tags"),
            (text(i, "notes").to_string(), "Notes", "number:notes"),
        ] {
            let b = f.at(0.0, w, 20.0);
            f.search(b, &now, hint, act);
            f.gap(25.0);
        }
        let own = i["color"].as_str().unwrap_or_default();
        let swatch = |f: &mut Form, n: usize, token: &str, c: Color32| {
            let b = f.at(n as f32 * 18.0, 14.0, 14.0).translate(vec2(0.0, 2.0));
            f.fill(b, c);
            if token.is_empty() {
                // No color: a line across.
                f.curve(b, vec![b.left_bottom(), b.right_top()], DANGER);
            }
            f.edge(b, if own == token { TEXT } else { BORDER_STRONG });
            f.press(b, &format!("lib:color:{token}"));
        };
        swatch(f, 0, "", SURFACE_0);
        for (n, (token, c)) in CLIP_TOKENS.iter().enumerate() {
            swatch(f, n + 1, token, *c);
        }
        f.gap(25.0);
        let from = f.at(0.0, 0.0, 0.0).min.to_vec2();
        let bins = list(&o.lib, "collections");
        for (c, (id, b)) in bins.iter().zip(self.library_chips(w)) {
            let b = b.translate(from);
            let on = list(c, "items").iter().any(|x| x == &i["id"]);
            if on {
                f.round(b, 10.0, SURFACE_3);
            }
            f.ring(b, 10.0, if on { BORDER_STRONG } else { BORDER });
            let c_own = color_of(c).unwrap_or(TEXT_FAINT);
            let own = if on { c_own } else { c_own.gamma_multiply(0.5) };
            f.dot(pos2(b.min.x + 11.0, b.center().y), 6.0, own);
            let words = r(b.min.x + 18.0, b.min.y, b.max.x - 2.0, b.max.y);
            let ink = if on { TEXT } else { TEXT_FAINT };
            f.text(words, text(c, "name"), 10.0, ink, Face::Plain);
            f.press(b, &format!("lib:in-bin:{id}"));
        }
        f.gap(self.library_foot(w).1 - 4.0 * 25.0 - 18.0);
        let linked = if i["copied"] == false { ", linked" } else { "" };
        let said = match is_picture(i) {
            true => format!("{} × {} px{linked}", i["width"], i["height"]),
            false => {
                let rate = i["sample_rate"].as_u64().unwrap_or(0);
                let kind = match i["channels"].as_u64().unwrap_or(0) {
                    1 => "Mono".to_string(),
                    2 => "Stereo".into(),
                    n => format!("{n} ch"),
                };
                let (big, small) = (rate / 1000, rate % 1000);
                format!("{big},{small:03} Hz, {kind}{linked}")
            }
        };
        let b = f.at(0.0, w, 16.0);
        f.text(b, &said, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
        f.gap(18.0);
    }

    /// The bin whose name is under a point.
    pub(crate) fn library_bin_at(&self, at: Pos2) -> Option<String> {
        let rect = self.dock.rect(self.size.0, self.size.1, ID);
        if !rect.contains(at) {
            return None;
        }
        let act = self.small_form(ID, rect).hit(at)?;
        let bin = act.strip_prefix("lib:fold:")?;
        self.libs.bin(bin)?;
        Some(bin.to_string())
    }

    /// Whether a point is on the library's own picture.
    pub(crate) fn library_art_at(&self, at: Pos2) -> bool {
        self.library_art_box(at).is_some()
    }

    /// The box of the library's own picture, when a point is on it.
    pub(crate) fn library_art_box(&self, at: Pos2) -> Option<Rect> {
        let rect = self.dock.rect(self.size.0, self.size.1, ID);
        if !rect.contains(at) || self.libs.shown().is_none_or(|o| o.network) {
            return None;
        }
        let form = self.small_form(ID, rect);
        (form.hit(at)? == ART).then(|| form.under(at))?
    }

    fn library_section_high(&self, s: &crate::library_view::Section, w: f32) -> f32 {
        if s.items.is_empty() {
            return 22.0;
        }
        if self.libs.view.view == "grid" {
            let (cols, wide) = tiles(w);
            let rows = s.items.len().div_ceil(cols) as f32;
            return rows * (tile_high(wide) + 6.0) + 6.0;
        }
        let binned = |id: &str| {
            let o = self.libs.shown();
            o.is_some_and(|o| {
                let has = |c: &Value| list(c, "items").iter().any(|i| i.as_str() == Some(id));
                list(&o.lib, "collections").iter().any(has)
            })
        };
        let high = |i: &crate::library_view::Item| {
            let tagged = |i: &Value| !list(i, "tags").is_empty();
            let two = self.libs.item(&i.id).is_some_and(tagged) || binned(&i.id);
            if two {
                TWO
            } else {
                ONE
            }
        };
        s.items.iter().map(high).sum()
    }

    /// A press on an item: picks it, and holds what is picked. Twice puts it in the Files panel.
    fn library_row_pressed(&mut self, id: &str, at: Pos2) {
        self.libs.focus = true;
        let on = self.libs.selected.iter().any(|s| s == id);
        let mut only = None;
        if on && !self.ctrl && !self.shift {
            only = Some(id.to_string());
        } else {
            self.library_click(id);
        }
        self.libs.drag = Some(Drag {
            from: at,
            at,
            moved: false,
            only,
        });
    }

    pub(crate) fn library_ids(&self) -> Vec<String> {
        let (sections, folded) = self.libs.sections(self.library_query());
        crate::library_view::flat_ids(&sections, &folded)
    }

    fn library_click(&mut self, id: &str) {
        let shown = self.library_ids();
        let (now, anchor) = click_selection(
            &self.libs.selected,
            self.libs.anchor.as_deref(),
            id,
            &shown,
            self.ctrl,
            self.shift,
        );
        self.libs.selected = now;
        self.libs.anchor = Some(anchor);
    }

    pub(crate) fn library_dragged(&mut self, at: Pos2) -> bool {
        let Some(d) = &mut self.libs.drag else {
            return false;
        };
        d.moved |= (at - d.from).length() >= FAR;
        d.at = at;
        true
    }

    pub(crate) fn library_released(&mut self) {
        let Some(d) = self.libs.drag.take() else {
            return;
        };
        if !d.moved {
            if let Some(id) = d.only {
                self.libs.selected = vec![id.clone()];
                self.libs.anchor = Some(id);
            }
            return;
        }
        let (w, h) = self.size;
        let l = layout(w, h);
        let paths = self.libs.picked_paths();
        if self.dock.rect(w, h, ID).contains(d.at) {
            if let Some(bin) = self.library_bin_at(d.at) {
                self.file_in_bin(&bin);
            } else if self.library_art_at(d.at) && self.libs.one_picture().is_some() {
                self.library_act("lib:cover");
            }
        } else if l.files.contains(d.at) {
            self.drive.import.extend(paths);
        } else if l.batch.contains(d.at) {
            self.batch.add(paths);
        } else if l.editor.contains(d.at) {
            self.libs.want = Some(Want::Drop(paths, d.at));
        }
    }

    /// Files dropped from outside on the panel. True when they were let go on it.
    pub fn library_drop(&mut self, files: &[PathBuf], at: Pos2) -> bool {
        let (w, h) = self.size;
        if !self.dock.rect(w, h, ID).contains(at) {
            return false;
        }
        if self.library_art_at(at) {
            self.set_library_art(files);
            return true;
        }
        let bin = self.library_bin_at(at);
        self.add_to_library(files, bin.as_deref());
        true
    }

    /// The list has the keyboard: the arrows step, Space plays, Enter adds and Delete removes.
    pub(crate) fn library_key(&mut self, press: &crate::keys::Press) -> bool {
        if !self.libs.focus || press.ctrl || press.alt || press.shift {
            return false;
        }
        match press.key.as_str() {
            "ArrowDown" | "ArrowUp" => {
                let by = if press.key == "ArrowDown" { 1 } else { -1 };
                let shown = self.library_ids();
                if let Some(id) = step_selection(&shown, self.libs.anchor.as_deref(), by) {
                    self.libs.selected = vec![id.clone()];
                    self.libs.anchor = Some(id.clone());
                    self.library_reveal(&id);
                }
            }
            "Space" => self.library_preview(None),
            "Enter" => self.drive.import.extend(self.libs.picked_paths()),
            "Delete" | "Backspace" => self.remove_library_items(),
            _ => return false,
        }
        true
    }

    /// Scrolls the list so an item shows.
    fn library_reveal(&mut self, id: &str) {
        let (w, h) = self.size;
        let rect = self.dock.rect(w, h, ID);
        let form = self.small_form(ID, rect);
        let Some(pane) = form.panes.first() else {
            return;
        };
        let (sections, folded) = self.libs.sections(self.library_query());
        let mut y = 0.0;
        for s in &sections {
            y += HEAD;
            if folded.contains(&s.id) {
                continue;
            }
            if let Some(n) = s.items.iter().position(|i| i.id == id) {
                let upto = |n: usize| {
                    let part = crate::library_view::Section {
                        items: s.items[..n].to_vec(),
                        ..s.clone()
                    };
                    if n == 0 {
                        0.0
                    } else {
                        self.library_section_high(&part, rect.width())
                    }
                };
                let (a, b) = (y + upto(n), y + upto(n + 1));
                let now = self.small.scroll.get(ID).copied().unwrap_or(0.0);
                let to = now.min(a).max(b - pane.rect.height()).clamp(0.0, pane.most);
                self.small.scroll.insert(ID.into(), to);
                return;
            }
            y += self.library_section_high(s, rect.width());
        }
    }

    /// Plays an item (or the picked one); what plays already stops.
    fn library_preview(&mut self, id: Option<&str>) {
        if let Some(id) = id {
            self.libs.selected = vec![id.to_string()];
            self.libs.anchor = Some(id.to_string());
        }
        let picked = self.libs.picked_paths();
        let one = picked.first().filter(|_| picked.len() == 1);
        let same = one.is_some_and(|p| self.library_plays(p));
        self.drive.want_preview = match one {
            Some(p) if !same => Some(Some((p.clone(), 0.0))),
            _ => Some(None),
        };
    }

    /// What was typed in one of the panel's fields.
    pub(crate) fn library_field(&mut self, what: &str, now: &str) {
        if what == "query" {
            self.libs.query = now.to_string();
            self.small.scroll.remove(ID);
            return;
        }
        if let "tags-add" | "tags-remove" = what {
            return self.retag(now, what == "tags-add");
        }
        let picked = self.libs.picked();
        let [i] = picked[..] else { return };
        let id = text(i, "id").to_string();
        match what {
            "name" if !now.trim().is_empty() => self.change_item(&id, "name", now.trim().into()),
            "tags" => {
                let tags: Vec<&str> = now.split(',').map(str::trim).collect();
                let tags: Vec<&str> = tags.into_iter().filter(|t| !t.is_empty()).collect();
                self.change_item(&id, "tags", tags.into());
            }
            "notes" => self.change_item(&id, "notes", now.into()),
            _ => {}
        }
    }

    fn library_ask(&mut self, what: &str, title: &str, label: &str, ok: &str, now: &str) {
        self.ask_text(
            &format!("{PROMPT}{what}"),
            title,
            label,
            ok,
            now.to_string(),
        );
    }

    /// A menu of the panel, at the last press.
    fn library_menu(&mut self, target: &str) {
        let at = self.last_at.unwrap_or_default();
        self.open_context(target, at);
    }

    /// The rows of the panel's menus.
    pub(crate) fn library_rows(&self, target: &str) -> Vec<Item> {
        let l = &self.libs;
        let choice = |all: &[(&str, &str)], now: &str, act: &str| {
            let one = |(v, label): &(&str, &str)| {
                Item::new(label, &format!("lib:{act}:{v}")).check(*v == now)
            };
            all.iter().map(one).collect()
        };
        match target {
            "library-filter" => choice(&FILTERS, &l.view.filter, "filter"),
            "library-group" => choice(&GROUPS, &l.view.group_by, "group"),
            "library-sort" => choice(&SORTS, &l.view.sort_by, "sort"),
            "library-list" => self.library_list_rows(),
            "library-art" => self.library_art_rows(),
            "library-bin" => self.library_bin_rows(),
            _ => self.library_menu_rows(),
        }
    }

    /// What a press on the library's picture offers.
    fn library_art_rows(&self) -> Vec<Item> {
        let Some(o) = self.libs.shown() else {
            return Vec::new();
        };
        let mine = !o.network;
        vec![
            Item::new("Choose Picture...", "lib:art-pick").on(mine),
            Item::new("Use Selected Picture", "lib:cover")
                .on(mine && self.libs.one_picture().is_some()),
            Item::new("Remove Picture", "lib:no-cover").on(mine && o.lib["cover"].is_string()),
            Item::sep(),
            Item::new("Show Color...", "lib:show-color").on(mine),
        ]
    }

    fn library_list_rows(&self) -> Vec<Item> {
        let l = &self.libs;
        let mut out: Vec<Item> = Vec::new();
        for (n, o) in l.open.iter().enumerate() {
            let on = l.active.as_ref() == Some(&o.dir);
            out.push(Item::new(text(&o.lib, "name"), &format!("lib:show:{n}")).check(on));
        }
        let closed = l.closed();
        if !closed.is_empty() {
            out.push(Item::sep());
        }
        for (n, k) in closed.iter().enumerate() {
            let there = std::path::Path::new(&k.dir).join("library.json").is_file();
            let name = match there {
                true => k.name.clone(),
                false => format!("{}  (folder not found)", k.name),
            };
            out.push(Item::new(&name, &format!("lib:known:{n}")));
        }
        let net = l.network.is_some();
        out.extend([
            Item::sep(),
            Item::new("New Show Library...", "lib:new"),
            Item::new("Open Library...", "lib:open"),
            Item::new("Open Network Library", "lib:network"),
            Item::new("Export Network Library...", "lib:export-network").on(net),
            Item::new("Show Network Library Folder", "lib:show-network").on(net),
            Item::new("Download Network Library Files", "lib:download-network").on(net),
            Item::new("Find Libraries in Folder...", "lib:find"),
            Item::sep(),
            Item::new("Export Library List...", "lib:export-list").on(!l.known.is_empty()),
            Item::new("Import Library List...", "lib:import-list"),
        ]);
        out
    }

    fn library_bin_rows(&self) -> Vec<Item> {
        let l = &self.libs;
        let bins = l.shown().map_or(&[][..], |o| list(&o.lib, "collections"));
        let here = |c: &Value| Some(text(c, "id")) == l.about.as_deref();
        let Some(n) = bins.iter().position(here) else {
            return Vec::new();
        };
        vec![
            Item::new("Rename Bin...", "lib:bin-rename"),
            Item::new("Bin Color...", "lib:bin-color"),
            Item::new("Move Up", "lib:bin-move:up").on(n > 0),
            Item::new("Move Down", "lib:bin-move:down").on(n + 1 < bins.len()),
            Item::sep(),
            Item::new("Delete Bin", "lib:bin-delete"),
        ]
    }

    fn library_menu_rows(&self) -> Vec<Item> {
        let l = &self.libs;
        let mut out = Vec::new();
        let Some(o) = l.shown() else {
            return vec![
                Item::new("New Show Library...", "lib:new"),
                Item::new("Open Library...", "lib:open"),
            ];
        };
        let picked = l.picked();
        let (any, one) = (!picked.is_empty(), picked.len() == 1);
        let mine = !o.network;
        let plays = self.drive.playing.is_some();
        let key = |mut i: Item, k: &str| {
            i.shortcut = k.into();
            i
        };
        let label = if plays { "Stop Preview" } else { "Preview" };
        out.push(key(
            Item::new(label, "lib:preview").on(plays || one),
            "Space",
        ));
        out.push(key(
            Item::new("Add to Session", "lib:add-session").on(any),
            "Enter",
        ));
        out.push(Item::sep());
        let bins = list(&o.lib, "collections").iter().map(|c| {
            let act = format!("lib:bin-add:{}", text(c, "id"));
            Item::new(text(c, "name"), &act)
        });
        let mut bins = Item::sub("Add to Bin", bins.collect());
        bins.off |= !any || !mine;
        out.push(bins);
        out.push(Item::new("New Bin from Selection...", "lib:bin-with").on(any && mine));
        let gone = Item::new("Remove from Library", "lib:remove").on(any && mine);
        out.push(key(gone, "Delete"));
        let net = l.network.is_some();
        if mine {
            let can = any && net && !l.network_read_only;
            out.push(Item::new("Add to Network Library", "lib:share").on(can));
            out.push(Item::new("Pull from Network Library...", "lib:pull").on(net));
            out.push(Item::new("Update from Network Library...", "lib:update").on(net));
        } else {
            for (n, to) in l.open.iter().enumerate().filter(|(_, o)| !o.network) {
                let label = format!("Copy to {}", text(&to.lib, "name"));
                out.push(Item::new(&label, &format!("lib:copy:{n}")).on(any));
            }
        }
        out.push(Item::new(crate::drive_panel::REVEAL, "lib:reveal").on(one));
        out.extend([
            Item::sep(),
            Item::new("Add Files to Library...", "lib:add-files").on(mine),
            Item::new("Add Pictures...", "lib:add-pictures").on(mine),
            Item::new("New Bin...", "lib:bin-new").on(mine),
            Item::sep(),
            Item::new("New Show Library...", "lib:new"),
            Item::new("Open Library...", "lib:open"),
            Item::new("Rename Library...", "lib:rename").on(mine),
            Item::new("Show Color...", "lib:show-color").on(mine),
            Item::new("Use Selected Picture as Library Cover", "lib:cover")
                .on(mine && one && is_picture(picked[0])),
            Item::new("Remove Library Cover", "lib:no-cover")
                .on(mine && o.lib["cover"].is_string()),
            Item::new("Add Starter Bins", "lib:starter")
                .on(mine && !self.starter_bins().is_empty()),
            Item::new("Clean Up Library Folder", "lib:clean").on(mine),
            Item::new("Close Library", "lib:close"),
            Item::new("Remove Library from List...", "lib:forget").on(mine),
        ]);
        out
    }

    /// A press or a chosen menu row.
    pub(crate) fn library_act(&mut self, act: &str) {
        let act = act.strip_prefix("lib:").unwrap_or(act);
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let n = rest.parse::<usize>().unwrap_or(usize::MAX);
        match what {
            "new" => self.library_ask("new", "New Show Library", "Show name", "Create", ""),
            "open" => self.libs.want = Some(Want::Open),
            "find" => self.libs.want = Some(Want::Find),
            "import-list" => self.libs.want = Some(Want::ImportList),
            "export-list" => self.libs.want = Some(Want::ExportList),
            "add-files" => self.libs.want = Some(Want::AddFiles),
            "add-pictures" => self.libs.want = Some(Want::AddPictures),
            "libraries" => self.library_menu("library-list"),
            "menu" => self.library_menu("library"),
            "filter-menu" => self.library_menu("library-filter"),
            "group-menu" => self.library_menu("library-group"),
            "sort-menu" => self.library_menu("library-sort"),
            "filter" => self.libs.set_view(|v| v.filter = rest.into()),
            "group" => self.libs.set_view(|v| v.group_by = rest.into()),
            "sort" => self.libs.set_view(|v| v.sort_by = rest.into()),
            "tiles" => {
                // With every bin shut there would be nothing to see of it: those with something in
                // them open.
                let (sections, folded) = self.libs.sections(self.library_query());
                let full = sections.iter().filter(|s| !s.items.is_empty());
                let full: Vec<String> = full.map(|s| s.id.clone()).collect();
                let shut = full.iter().all(|id| folded.contains(id));
                self.libs.set_view(|v| {
                    v.view = if v.view == "grid" { "list" } else { "grid" }.into();
                    for id in full.iter().filter(|_| shut) {
                        *v = crate::library_view::toggle_section(v, id, true);
                    }
                });
            }
            "art" => self.library_menu("library-art"),
            "art-pick" => self.libs.want = Some(Want::Art),
            "details" => self.libs.toggle_details(),
            "fold" => {
                let (_, folded) = self.libs.sections(self.library_query());
                let shut = folded.iter().any(|f| f == rest);
                // The details are for a file that was pressed, not for one put out of sight.
                self.libs.selected.clear();
                self.libs
                    .set_view(|v| *v = crate::library_view::toggle_section(v, rest, shut));
            }
            "show" => {
                if let Some(dir) = self.libs.open.get(n).map(|o| o.dir.clone()) {
                    self.libs.show(&dir);
                }
            }
            "known" => {
                if let Some(dir) = self.libs.closed().get(n).map(|k| k.dir.clone()) {
                    self.open_known(&dir);
                }
            }
            "play" => self.library_preview(Some(rest)),
            "preview" => self.library_preview(None),
            "add-session" => self.drive.import.extend(self.libs.picked_paths()),
            "bin-new" => self.library_ask("bin", "New Bin", "Bin name", "Create", ""),
            "bin-with" => self.library_ask("bin-with", "New Bin", "Bin name", "Create", ""),
            "bin-add" => self.file_in_bin(rest),
            "in-bin" => self.library_in_bin(rest),
            "bin-rename" => {
                let about = self.libs.about.clone().unwrap_or_default();
                if let Some(now) = self.libs.bin(&about).map(|b| text(b, "name").to_string()) {
                    self.library_ask("bin-name", "Rename Bin", "Bin name", "Rename", &now);
                }
            }
            "bin-move" => {
                if let Some(id) = self.libs.about.take() {
                    self.change_bin(&id, "Move Bin", |all, n| {
                        let to = if rest == "up" { n.max(1) - 1 } else { n + 1 };
                        if to < all.len() {
                            all.swap(n, to);
                        }
                    });
                }
            }
            "bin-delete" => {
                if let Some(id) = self.libs.about.take() {
                    self.change_bin(&id, "Delete Bin", |all, n| {
                        all.remove(n);
                    });
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            "bin-color" => {
                if let Some(id) = self.libs.about.take() {
                    self.open_library_color(format!("bin:{id}"));
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            "show-color" if self.libs.shown().is_some_and(|o| !o.network) => self.open_library_color("show".into()),
            "color" => {
                let id = self.libs.picked().first().map(|i| text(i, "id").to_string());
                if let Some(id) = id {
                    self.color_library(&format!("item:{id}"), rest);
                }
            }
            "remove" => self.remove_library_items(),
            "rename" => {
                let now = self.libs.shown().map(|o| text(&o.lib, "name").to_string());
                let now = now.unwrap_or_default();
                self.library_ask("rename", "Rename Library", "Library name", "Rename", &now);
            }
            "cover" => {
                let id = self.libs.picked().first().map(|i| i["id"].clone());
                if let Some(id) = id {
                    self.change_library("Set Library Cover", |lib| lib["cover"] = id);
                }
            }
            "no-cover" => {
                self.change_library("Remove Library Cover", |lib| lib["cover"] = Value::Null);
            }
            "starter" => self.add_starter_bins(),
            "clean" => self.clean_library(false),
            "close" => {
                if let Some(dir) = self.libs.active.clone() {
                    self.libs.close(&dir);
                }
            }
            "forget" => self.ask_library(
                "forget",
                "Remove Library from List",
                "The library closes and leaves your list. Its folder and files stay where they are.",
                "Remove",
            ),
            "network" => self.open_network(),
            "share" => self.share_items(),
            "copy" => {
                if let Some(dir) = self.libs.open.get(n).map(|o| o.dir.clone()) {
                    self.copy_from_network(&dir);
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            "update" => self.update_from_network(&[]),
            #[cfg(all(feature = "media", not(test)))]
            "pull" if self.libs.shown().is_some_and(|o| !o.network) => self.pull_from_network(),
            "export-network" if self.libs.network.is_some() => {
                self.libs.want = Some(Want::ExportNetwork);
            }
            #[cfg(all(feature = "media", not(test)))]
            "download-network" => self.download_network(),
            #[cfg(all(feature = "media", not(test)))]
            "show-network" | "reveal" => {
                let path = match what {
                    "reveal" => self.libs.picked_paths().into_iter().next(),
                    _ => self
                        .libs
                        .network
                        .as_ref()
                        .map(|d| d.join("network-library.json")),
                };
                match path.map(|p| crate::file_rows::reveal(&p)) {
                    Some(Err(e)) => self.chosen = Some(e),
                    None => self.chosen = Some(NO_NETWORK.into()),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Puts the picked item in a bin, or takes it out.
    fn library_in_bin(&mut self, bin: &str) {
        let Some(id) = self.libs.picked().first().map(|i| i["id"].clone()) else {
            return;
        };
        let has = |b: &Value| list(b, "items").contains(&id);
        let on = self.libs.bin(bin).is_some_and(has);
        let label = if on { "Remove from Bin" } else { "Add to Bin" };
        self.change_bin(bin, label, |all, n| {
            if let Some(items) = all[n]["items"].as_array_mut() {
                match on {
                    true => items.retain(|i| *i != id),
                    false => items.push(id),
                }
            }
        });
    }

    /// A press in the panel that is more than a button's. True when it was one.
    pub(crate) fn library_pressed(&mut self, act: &str, at: Pos2) -> bool {
        self.libs.focus = true;
        let Some(id) = act.strip_prefix("lib:row:") else {
            return false;
        };
        self.library_row_pressed(id, at);
        true
    }

    /// Two quick presses on an item add it to the Files panel.
    pub(crate) fn library_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) {
            return false;
        }
        let act = self.small_form(ID, rect).hit(at).unwrap_or_default();
        if act.starts_with("lib:row:") {
            self.libs.drag = None;
            self.drive.import.extend(self.libs.picked_paths());
        }
        true
    }

    /// A right press in the panel.
    pub(crate) fn library_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) || at.y < rect.min.y + 24.0 {
            return false;
        }
        self.libs.focus = true;
        let act = self.small_form(ID, rect).hit(at).unwrap_or_default();
        if let Some(id) = act.strip_prefix("lib:row:") {
            if !self.libs.selected.iter().any(|s| s == id) {
                self.libs.selected = vec![id.to_string()];
                self.libs.anchor = Some(id.to_string());
            }
        }
        let bin = act
            .strip_prefix("lib:fold:")
            .filter(|b| self.libs.bin(b).is_some());
        if let Some(bin) = bin {
            self.libs.about = Some(bin.to_string());
            self.open_context("library-bin", at);
        } else {
            self.open_context("library", at);
        }
        true
    }

    /// The answer to a prompt or a question of the panel. True when it was one of its own.
    pub(crate) fn library_dialog(&mut self, key: &str, label: &str, typed: Option<String>) -> bool {
        if key.starts_with(ASK) {
            self.library_answer(key, label != "Cancel");
            return true;
        }
        if !key.starts_with(PROMPT) {
            return false;
        }
        self.dialog = None;
        self.text_focus = None;
        if label != "Cancel" {
            self.library_typed(key, &typed.unwrap_or_default());
        }
        true
    }

    /// Whether a file let go on the editor lands on a track.
    pub fn on_tracks(&self) -> bool {
        self.scene == Scene::Multitrack && self.session_source.is_some()
    }
}

/// How many tiles are in a row, and how wide each is.
fn tiles(w: f32) -> (usize, f32) {
    let cols = ((w - 6.0) / 90.0).floor().max(1.0);
    (cols as usize, (w - 12.0 - (cols - 1.0) * 6.0) / cols)
}

/// A square picture with the name under it.
fn tile_high(wide: f32) -> f32 {
    wide + 15.0
}
