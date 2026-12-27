// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A track's or bus's Voice Chain inside its header (the Effects view): the chain's power, then the
//! numbered slots, each with its power and name. A press on a name opens the effect, one on the
//! arrow or an empty slot opens a menu. An effect dragged to another slot moves there, and onto
//! another track's slots a copy of it goes there.

use egui::{pos2, Color32, Pos2, Rect};

use crate::chain_panel::{places, SLOTS};
use crate::multitrack::{Levels, Slot, BUS};
use crate::shell::{layout, r, Scene, View, P};
use crate::theme::*;

/// The height of a slot, and where the first one starts under the top of the box.
const SLOT: f32 = 18.0;
const TOP: f32 = 20.5;
const BAR: f32 = 7.0;
/// The green of a power button that is on.
const POWER: Color32 = Color32::from_rgb(0x5f, 0xd3, 0x8d);

/// What a press in the box is on. The number is the slot's, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The chain's own power.
    Power,
    /// The rest of the line at the top.
    Top,
    /// The power of the effect in a slot.
    On(usize),
    Name(usize),
    Arrow(usize),
    /// The scroll bar.
    Bar,
}

/// The box in a header `high` pixels tall at `(x0, y0)`.
pub fn box_in(x0: f32, y0: f32, high: f32) -> Rect {
    let right = x0 + 165.0 + crate::multitrack::wider();
    r(
        x0 + 20.5,
        y0 + 26.5,
        right - 0.5,
        (y0 + high - 7.5).max(y0 + 47.0),
    )
}

fn list_in(b: Rect) -> Rect {
    r(b.min.x, b.min.y + TOP, b.max.x, b.max.y)
}

/// How far the slots can be scrolled.
fn most(b: Rect) -> f32 {
    (SLOTS as f32 * SLOT - list_in(b).height()).max(0.0)
}

fn part(b: Rect, rolled: f32, at: Pos2) -> Option<Part> {
    if !b.contains(at) {
        return None;
    }
    if at.y < b.min.y + TOP {
        let on = (19.0..36.0).contains(&(at.x - b.min.x));
        return Some(if on { Part::Power } else { Part::Top });
    }
    let right = if most(b) > 0.0 {
        b.max.x - BAR
    } else {
        b.max.x
    };
    if at.x >= right {
        return Some(Part::Bar);
    }
    let n = ((at.y - b.min.y - TOP + rolled) / SLOT) as usize;
    let n = n.min(SLOTS - 1);
    Some(match at.x {
        x if x >= right - 16.0 => Part::Arrow(n),
        x if (19.0..36.0).contains(&(x - b.min.x)) => Part::On(n),
        _ => Part::Name(n),
    })
}

fn count(n: usize) -> String {
    match n {
        0 => "No effects".into(),
        1 => "1 effect".into(),
        n => format!("{n} effects"),
    }
}

/// The name of the effect in a slot, and whether it is a plug-in that is not here.
fn name_of(s: &Slot) -> String {
    #[cfg(all(feature = "media", not(test)))]
    if crate::plugins::is_plugin(&s.effect) && crate::plugins::find(&s.effect).is_none() {
        return "Missing plug-in".into();
    }
    crate::chain_panel::slot_label(&s.effect)
}

fn one(p: &P, b: Rect, rolled: f32, (chain, on): (&[Slot], bool), over: Option<usize>) {
    p.p.rect_filled(b, 2.0, SURFACE_0);
    let mid = b.min.y + 10.0;
    let words = egui::TextFormat {
        font_id: egui::FontId::proportional(FONT_SIZE_SMALL),
        color: TEXT_DIM,
        italics: true,
        ..Default::default()
    };
    let words =
        p.p.layout_job(egui::text::LayoutJob::single_section("fx".into(), words));
    p.p.galley(
        pos2(b.min.x + 4.5, mid - words.size().y / 2.0),
        words,
        TEXT_DIM,
    );
    let power = |p: &P, y: f32, on: bool, dim: f32| {
        let ink = if on { POWER } else { TEXT_FAINT };
        let ink = ink.gamma_multiply(dim);
        crate::icons::draw(p, "vc8", b.min.x + 27.3, y, 12.0, ink);
    };
    power(p, mid, on, 1.0);
    let n = count(chain.len());
    p.text_right(b.max.x - 5.0, mid, &n, FONT_SIZE_SMALL, TEXT_FAINT);
    p.hline(b.min.y + 19.5, b.min.x + 1.0, b.max.x - 1.0, BORDER);
    let list = list_in(b);
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(list));
    let p2 = P { p: &inside };
    let dim = if on { 1.0 } else { 0.55 };
    let rolls = most(b) > 0.0;
    let right = b.max.x - if rolls { BAR } else { 0.0 };
    let at = places(chain);
    for row in 0..SLOTS {
        let y = list.min.y + row as f32 * SLOT - rolled;
        if y > list.max.y || y + SLOT < list.min.y {
            continue;
        }
        let mid = y + 0.5 * SLOT - 0.5;
        p2.hline(
            y + SLOT - 1.0,
            b.min.x,
            right,
            BORDER.gamma_multiply(0.5 * dim),
        );
        let faint = TEXT_FAINT.gamma_multiply(dim);
        let number = format!("{}", row + 1);
        p2.p.text(
            pos2(b.min.x + 17.0, mid),
            egui::Align2::RIGHT_CENTER,
            number,
            egui::FontId::monospace(FONT_SIZE_SMALL),
            faint,
        );
        if let Some(s) = at.iter().position(|p| *p == row).map(|n| &chain[n]) {
            power(&p2, mid, s.enabled, dim);
            let ink = if s.enabled { TEXT } else { TEXT_FAINT };
            let text = egui::TextFormat {
                font_id: egui::FontId::proportional(FONT_SIZE_SMALL),
                color: ink.gamma_multiply(dim),
                strikethrough: if s.enabled {
                    egui::Stroke::NONE
                } else {
                    egui::Stroke::new(1.0, ink)
                },
                ..Default::default()
            };
            let mut job = egui::text::LayoutJob::single_section(name_of(s), text);
            let room = (right - 17.0 - b.min.x - 37.0).max(8.0);
            job.wrap = egui::text::TextWrapping::truncate_at_width(room);
            let words = p2.p.layout_job(job);
            let to = pos2(b.min.x + 37.0, mid - words.size().y / 2.0);
            p2.p.galley(to, words, ink);
        }
        let ink = TEXT_DIM.gamma_multiply(dim);
        p2.p.text(
            pos2(right - 9.0, mid),
            egui::Align2::CENTER_CENTER,
            "\u{203a}",
            egui::FontId::proportional(18.0),
            ink,
        );
        if over == Some(row) {
            p2.rect(r(b.min.x, y, right, y + 2.0), ACCENT);
        }
    }
    if rolls {
        let (top, long) = thumb(b, rolled);
        let bar = r(b.max.x - BAR + 1.5, top, b.max.x - 1.5, top + long);
        p.p.rect_filled(bar, 2.0, BORDER_STRONG);
    }
    p.outline_round(b, BORDER, 2.0);
}

/// Where the scroll bar's handle starts, and how long it is.
fn thumb(b: Rect, rolled: f32) -> (f32, f32) {
    let list = list_in(b).shrink2(egui::vec2(0.0, 1.0));
    let long = (list.height() * list.height() / (SLOTS as f32 * SLOT)).max(8.0);
    let far = (list.height() - long).max(0.0);
    (list.min.y + far * rolled / most(b).max(1.0), long)
}

/// The Voice Chains in the headers, over the headers drawn without them.
pub(crate) fn draw(p: &P, w: f32, h: f32, view: &View) {
    if !view.corner.effects {
        return;
    }
    let editor = layout(w, h).editor;
    let clip = r(
        editor.min.x,
        editor.min.y + 96.0 + view.timeline().head,
        editor.min.x + crate::multitrack::header_w(),
        editor.max.y - crate::transport_bar::high(editor.width()),
    );
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(clip));
    let pointer = p.p.ctx().input(|i| i.pointer.hover_pos());
    let from = view.corner.slot.map(|s| s.2);
    let dragging = view.slot_drag.is_some()
        || from.is_some_and(|f| pointer.is_some_and(|o| f.distance(o) >= 4.0));
    for (i, b) in view.head_boxes(w, h) {
        let rolled = view.rolled(i, b);
        let over = pointer.filter(|_| dragging && !view.over_bar(b, pointer));
        let over = over.and_then(|o| part(b, rolled, o)).and_then(row_of);
        let on = view.own_levels(i).on;
        one(&P { p: &inside }, b, rolled, (view.own_chain(i), on), over);
    }
}

fn row_of(p: Part) -> Option<usize> {
    match p {
        Part::On(n) | Part::Name(n) | Part::Arrow(n) => Some(n),
        _ => None,
    }
}

impl View {
    /// Each header that shows its chain: the track or bus, and where the box is.
    pub fn head_boxes(&self, w: f32, h: f32) -> Vec<(usize, Rect)> {
        use crate::rows::What;
        if !self.corner.effects || self.scene != Scene::Multitrack {
            return Vec::new();
        }
        let editor = layout(w, h).editor;
        let tl = self.timeline();
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let end = crate::rows::length(tracks, buses);
        let top = editor.min.y + 96.0 + tl.head - crate::multitrack::scrolled(editor, end, tl);
        let one = |p: crate::rows::Place| {
            let who = match p.what {
                What::Track(i) if !tracks[i].row.folded => i,
                What::Bus(b) => BUS + b,
                _ => return None,
            };
            let high = p.high - crate::rows::GAP;
            Some((who, box_in(editor.min.x, top + p.top, high)))
        };
        crate::rows::places(tracks, buses)
            .into_iter()
            .filter_map(one)
            .collect()
    }

    fn rolled(&self, i: usize, b: Rect) -> f32 {
        let at = self.corner.rolled.get(&i).copied().unwrap_or(0.0);
        at.clamp(0.0, most(b))
    }

    fn over_bar(&self, b: Rect, at: Option<Pos2>) -> bool {
        at.is_some_and(|a| part(b, 0.0, a) == Some(Part::Bar))
    }

    fn own_levels(&self, track: usize) -> Levels {
        match track.checked_sub(BUS) {
            Some(b) => self.master.buses.get(b).map(|b| b.levels),
            None => self.tracks.get(track).map(|t| t.levels),
        }
        .unwrap_or_default()
    }

    /// The part of a header's chain under `at`, and whose it is.
    fn head_fx_at(&self, w: f32, h: f32, at: Pos2) -> Option<(usize, Part)> {
        let (on, _, _) = self.row_spot(w, h, at)?;
        let all = self.head_boxes(w, h);
        let (i, b) = all.into_iter().find(|(i, _)| *i == on)?;
        Some((i, part(b, self.rolled(i, b), at)?))
    }

    /// The effect in numbered slot `row`: its place in the chain.
    fn head_effect(&self, i: usize, row: usize) -> Option<usize> {
        places(self.own_chain(i)).iter().position(|p| *p == row)
    }

    /// The track or bus, and the numbered slot of its effects, under `at`.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn header_slot_at(&self, w: f32, h: f32, at: Pos2) -> Option<(usize, usize)> {
        let (i, p) = self.head_fx_at(w, h, at)?;
        Some((i, row_of(p)?))
    }

    /// Does something to the chain of `i`, and leaves what is picked as it was.
    pub(crate) fn with_owner(&mut self, i: usize, act: impl FnOnce(&mut Self)) {
        let was = (
            self.selected_bus,
            self.selected_track,
            self.selected_clip,
            self.clip_scope,
            self.chain_slot,
            self.scene,
        );
        self.pick_owner(i);
        act(self);
        if self.scene == was.5 {
            (
                self.selected_bus,
                self.selected_track,
                self.selected_clip,
                self.clip_scope,
                self.chain_slot,
                _,
            ) = was;
        }
    }

    pub(crate) fn head_fx_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let editor = layout(w, h).editor;
        if !self.corner.effects || at.x >= editor.min.x + 190.0 + crate::multitrack::wider() {
            return false;
        }
        let Some((i, p)) = self.head_fx_at(w, h, at) else {
            // The dials and lists of the mix view are not there now.
            let on = self.row_spot(w, h, at);
            let folded = |i: usize| self.tracks.get(i).is_some_and(|t| t.row.folded);
            return on.is_some_and(|(i, y, high)| !folded(i) && y > 24.0 && y < high - 9.0);
        };
        match p {
            Part::Top => {}
            Part::Bar => {
                self.corner.rolling = Some(i);
                self.heads_rolled(w, h, at);
            }
            Part::Power => {
                let mut l = self.own_levels(i);
                l.on = !l.on;
                self.with_owner(i, |v| {
                    if let Some(t) = v.chain_target() {
                        v.set_levels(t, l);
                    }
                });
            }
            Part::On(row) if self.head_effect(i, row).is_some() => {
                self.head_onoff(i, row);
            }
            Part::Name(row) => match self.head_effect(i, row) {
                Some(n) => self.corner.slot = Some((i, n, at)),
                None => self.head_slot_menu(i, row, at),
            },
            Part::On(row) | Part::Arrow(row) => self.head_slot_menu(i, row, at),
        }
        true
    }

    fn head_onoff(&mut self, i: usize, row: usize) {
        let mut chain = self.own_chain(i).to_vec();
        let Some(s) = self.head_effect(i, row).and_then(|n| chain.get_mut(n)) else {
            return;
        };
        s.enabled = !s.enabled;
        let label = if s.enabled {
            "Turn On Effect"
        } else {
            "Bypass Effect"
        };
        self.set_track_chain(i, chain, label);
    }

    fn head_slot_menu(&mut self, i: usize, row: usize, at: Pos2) {
        self.corner.menu = Some((i, row));
        self.open_context("head-slot", at);
    }

    /// A right press on a slot in a header: its menu.
    pub(crate) fn head_fx_menu(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let found = self.head_fx_at(w, h, at);
        let Some((i, row)) = found.and_then(|(i, p)| Some((i, row_of(p)?))) else {
            return false;
        };
        self.head_slot_menu(i, row, at);
        true
    }

    /// The effect in the slot the open menu is for.
    pub(crate) fn head_menu_slot(&self) -> Option<&Slot> {
        let (i, row) = self.corner.menu?;
        self.own_chain(i).get(self.head_effect(i, row)?)
    }

    pub(crate) fn head_fx_act(&mut self, act: &str) {
        let Some((i, row)) = self.corner.menu.take() else {
            return;
        };
        let n = self.head_effect(i, row);
        match (act, n) {
            _ if act.starts_with("use:") => self.with_owner(i, |v| {
                v.chain_slot = n;
                v.chain_free = Some(row);
                v.slot_act(act);
                // Here an effect goes in without its window opening.
                #[cfg(all(feature = "media", not(test)))]
                v.close_fx();
            }),
            #[cfg(all(feature = "media", not(test)))]
            ("open", Some(n)) => self.open_slot_settings(i, n),
            ("onoff", _) => self.head_onoff(i, row),
            ("remove", Some(n)) => {
                let mut chain = self.own_chain(i).to_vec();
                chain.remove(n);
                self.set_track_chain(i, chain, "Remove Effect");
            }
            _ => {}
        }
    }

    /// The held scroll bar of a header follows the pointer.
    pub(crate) fn heads_rolled(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(i) = self.corner.rolling else {
            return false;
        };
        let all = self.head_boxes(w, h);
        if let Some((_, b)) = all.into_iter().find(|(k, _)| *k == i) {
            let (_, long) = thumb(b, 0.0);
            let list = list_in(b);
            let far = (list.height() - long).max(1.0);
            let to = (at.y - list.min.y - 0.5 * long) / far * most(b);
            self.corner.rolled.insert(i, to.clamp(0.0, most(b)));
        }
        true
    }

    /// An effect is let go: on its own slot it opens, on another it goes there, and on another
    /// track a copy goes there with its settings.
    pub(crate) fn corner_released(&mut self, w: f32, h: f32, at: Pos2) {
        self.corner.stretch = false;
        self.corner.rolling = None;
        let Some((i, n, from)) = self.corner.slot.take() else {
            return;
        };
        // Without the effects there is nothing to open or move.
        #[cfg(not(all(feature = "media", not(test))))]
        let _ = (i, n);
        if from.distance(at) < 4.0 {
            #[cfg(all(feature = "media", not(test)))]
            self.open_slot_settings(i, n);
            return;
        }
        let found = self.head_fx_at(w, h, at);
        let Some((_k, _row)) = found.and_then(|(k, p)| Some((k, row_of(p)?))) else {
            return;
        };
        #[cfg(all(feature = "media", not(test)))]
        if _k == i {
            if places(self.own_chain(i)).get(n) != Some(&_row) {
                self.with_owner(i, |v| v.move_effect(i, n, _row));
            }
        } else if let Some(mut slot) = self.own_chain(i).get(n).cloned() {
            (slot.id, slot.at) = (Default::default(), None);
            self.with_owner(_k, |v| {
                v.put_effect(slot, Some(_row));
            });
        }
    }

    /// What the part of a header's chain under the pointer is for.
    pub(crate) fn head_fx_hint(&self, w: f32, h: f32, at: Pos2) -> Option<String> {
        let (i, p) = self.head_fx_at(w, h, at)?;
        let slot = |row| {
            let n = self.head_effect(i, row)?;
            self.own_chain(i).get(n)
        };
        Some(match p {
            Part::Top | Part::Bar => return None,
            Part::Power if self.own_levels(i).on => {
                "Effects on: click to bypass the whole chain".into()
            }
            Part::Power => "Effects bypassed: click to turn them on".into(),
            Part::Arrow(row) if slot(row).is_some() => "Replace, bypass or remove".into(),
            Part::Arrow(_) => "Add an effect here".into(),
            Part::On(row) | Part::Name(row) => match (slot(row), p) {
                (Some(s), Part::On(_)) if s.enabled => "On: click to bypass".into(),
                (Some(_), Part::On(_)) => "Off: click to turn on".into(),
                (Some(s), _) => format!(
                    "{}. Click to open; drag to move, or onto another track to copy.",
                    name_of(s)
                ),
                (None, _) => format!("Slot {}: click to add an effect", row + 1),
            },
        })
    }
}
