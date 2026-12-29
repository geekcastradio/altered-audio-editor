// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The scroll bars of the panels and the dialogs: one shows wherever there is more than fits, can be
//! dragged, and a press beside its thumb goes there. The wheel moves the same places.

use crate::form::Form;
use crate::shell::{layout, r, Scene, View, P};
use egui::{Color32, Pos2, Rect};

/// As the browser draws them on Windows (measured on a screenshot, 2026-12-29): a lane with the
/// thumb in its middle and an arrow at each end.
const STRIP: f32 = 15.0;
const THUMB: f32 = 9.0;
/// What an arrow takes at an end of the lane.
const ARROW: f32 = 18.0;
/// How far a press on an arrow goes.
const STEP: f32 = 40.0;
const LANE: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2c);
const LIT: Color32 = Color32::from_rgb(0x9f, 0x9f, 0x9f);
const HELD: Color32 = Color32::from_rgb(0xd1, 0xd1, 0xd1);
/// What a list that scrolls leaves free for its bar.
pub(crate) const ROOM: f32 = STRIP;
const SHORTEST: f32 = 24.0;
pub(crate) const FILES: &str = "files";
const DIALOG: &str = "dialog";

/// A place that scrolls: its name, the box what scrolls is seen through, how far it can go and is.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub id: String,
    pub rect: Rect,
    pub most: f32,
    pub now: f32,
    /// It lies along the bottom and scrolls sideways.
    pub flat: bool,
}

impl Bar {
    /// The room an arrow takes; none where the bar is too short for them.
    fn arrow(&self) -> f32 {
        let all = match self.flat {
            true => self.rect.width(),
            false => self.rect.height(),
        };
        match all >= 2.0 * ARROW + SHORTEST {
            true => ARROW,
            false => 0.0,
        }
    }

    /// The two ends between the arrows, along the way it scrolls, and how long the thumb is.
    fn along(&self) -> (f32, f32, f32) {
        let (from, to) = match self.flat {
            true => (self.rect.min.x, self.rect.max.x),
            false => (self.rect.min.y, self.rect.max.y),
        };
        let seen = to - from;
        let (from, to) = (from + self.arrow(), to - self.arrow());
        let lane = to - from;
        let long = (lane * seen / (seen + self.most)).max(SHORTEST).min(lane);
        (from, to, long)
    }

    /// Which arrow `at` is on: -1 back, 1 on.
    fn arrow_at(&self, at: Pos2) -> Option<f32> {
        let (from, to, _) = self.along();
        match self.spot(at) {
            s if s < from => Some(-1.0),
            s if s > to => Some(1.0),
            _ => None,
        }
    }

    /// Where on that way a point is.
    fn spot(&self, at: Pos2) -> f32 {
        if self.flat {
            at.x
        } else {
            at.y
        }
    }

    pub fn strip(&self) -> Rect {
        let b = self.rect;
        match self.flat {
            true => r(b.min.x, b.max.y - STRIP, b.max.x, b.max.y),
            false => r(b.max.x - STRIP, b.min.y, b.max.x, b.max.y),
        }
    }

    pub fn thumb(&self) -> Rect {
        let (from, to, long) = self.along();
        let at = from + (to - from - long) * (self.now / self.most).clamp(0.0, 1.0);
        let side = self.rect.max - egui::vec2(3.0, 3.0);
        match self.flat {
            true => r(at, side.y - THUMB, at + long, side.y),
            false => r(side.x - THUMB, at, side.x, at + long),
        }
    }

    /// How far it is scrolled when the thumb begins at `spot`.
    fn when(&self, spot: f32) -> f32 {
        let (from, to, long) = self.along();
        ((spot - from) / (to - from - long).max(1.0)).clamp(0.0, 1.0) * self.most
    }

    fn draw(&self, p: &P, held: bool, over: bool) {
        let ink = if held || over { HELD } else { LIT };
        let lane = self.strip();
        p.rect(lane, LANE);
        p.p.rect_filled(self.thumb(), THUMB / 2.0, ink);
        if self.arrow() == 0.0 {
            return;
        }
        // A triangle 9 wide and 7 high, 5 from the end of the lane.
        for way in [-1.0f32, 1.0] {
            let at = |along: f32, across: f32| {
                let c = lane.center();
                match (self.flat, way < 0.0) {
                    (true, true) => egui::pos2(lane.min.x + along, c.y + across),
                    (true, false) => egui::pos2(lane.max.x - along, c.y + across),
                    (false, true) => egui::pos2(c.x + across, lane.min.y + along),
                    (false, false) => egui::pos2(c.x + across, lane.max.y - along),
                }
            };
            let points = vec![at(5.0, 0.0), at(11.0, 4.0), at(11.0, -4.0)];
            let round = egui::Stroke::new(1.0, LIT);
            p.p.add(egui::Shape::convex_polygon(points, LIT, round));
        }
    }
}

impl View {
    /// The bars of a described panel or dialog page `id`, whose body shows in `inside`.
    fn form_bars(&self, id: &str, form: &Form, inside: Rect, most: f32) -> Vec<Bar> {
        let now = |id: &str| self.small.scroll.get(id).copied().unwrap_or(0.0);
        let mut out: Vec<Bar> = form
            .panes
            .iter()
            .map(|p| Bar {
                id: p.id.clone(),
                // The Voice Chain's list has a line around it, which the bar leaves free.
                rect: match p.id.as_str() {
                    "vc:rows" => p.rect.shrink(1.0),
                    _ => p.rect,
                },
                most: p.most,
                now: now(&p.id),
                flat: false,
            })
            .collect();
        // A panel whose list scrolls by itself keeps the rest of it still. One with a list that
        // reaches down to its edge counts the 8 pixels under it, which are not worth a bar.
        let whole = form.panes.is_empty() || most > 8.5;
        if whole && form.panes.iter().all(|p| p.most <= 0.0) {
            out.push(Bar {
                id: id.to_string(),
                rect: inside,
                most,
                now: now(id),
                flat: false,
            });
        }
        out.retain(|b| b.most > 0.5 && b.rect.height() > SHORTEST);
        out
    }

    pub(crate) fn panel_bars(&self, id: &str, form: &Form, rect: Rect) -> Vec<Bar> {
        let inside = r(rect.min.x, rect.min.y + 24.0, rect.max.x, rect.max.y);
        self.form_bars(id, form, inside, form.most())
    }

    /// The Files list, under its headings and over its preview strip.
    pub(crate) fn files_box(rect: Rect) -> Rect {
        let top = rect.min.y + 72.0;
        r(rect.min.x, top, rect.max.x, (rect.max.y - 46.0).max(top))
    }

    pub(crate) fn files_most(&self, rect: Rect) -> f32 {
        let rows = self.rows_before() + self.shown_files().len();
        (rows as f32 * 20.0 - Self::files_box(rect).height()).max(0.0)
    }

    pub(crate) fn files_bar(&self, files: Rect) -> Vec<Bar> {
        let most = self.files_most(files);
        let shown = files != crate::dock::HIDDEN && most > 0.0;
        let bar = || Bar {
            id: FILES.into(),
            rect: Self::files_box(files),
            most,
            now: self.quick.down,
            flat: false,
        };
        shown.then(bar).into_iter().collect()
    }

    /// Everything that scrolls and can be reached now: a dialog's, or else the panels'.
    pub fn scroll_bars(&self, w: f32, h: f32) -> Vec<Bar> {
        #[cfg(all(feature = "media", not(test)))]
        if let Some(p) = self.modal_placed(w, h) {
            if let Some(crate::modal::Kind::Roll(d)) = self.modal.as_ref().map(|m| &m.kind) {
                let bar = d.keys_bar(p.inside);
                return (bar.most > 0.0).then_some(bar).into_iter().collect();
            }
            let most = (p.body.most() - 8.0).max(0.0);
            let i = p.inside;
            let side = r(i.min.x, i.min.y, i.max.x + 12.0, i.max.y);
            return self.form_bars(crate::modal::ID, &p.body, side, most);
        }
        if self.dialog.is_some() {
            #[cfg(all(feature = "media", not(test)))]
            if let Some((form, a)) = self.live_page(w, h) {
                return self.form_bars(crate::live_pages::ID, &form, a, form.most());
            }
            let pane = self.dialog_shown(w, h).and_then(|d| d.1);
            return pane
                .filter(|p| p.most > 0.0)
                .map(|p| Bar {
                    id: DIALOG.into(),
                    rect: p.at,
                    most: p.most,
                    now: p.now,
                    flat: false,
                })
                .into_iter()
                .collect();
        }
        let mut out = Vec::new();
        let l = layout(w, h);
        out.extend(self.files_bar(l.files));
        if self.scene == Scene::Mixer {
            out.extend(self.mixer_bar(l.editor));
        }
        for id in crate::small_panels::BUILT {
            let rect = self.dock.rect(w, h, id);
            if rect != crate::dock::HIDDEN {
                out.extend(self.panel_bars(id, &self.small_form(id, rect), rect));
            }
        }
        out
    }

    fn scroll_to(&mut self, id: &str, to: f32) {
        match id {
            FILES => self.quick.down = to,
            #[cfg(all(feature = "media", not(test)))]
            crate::piano_roll::BAR_ID => self.roll_top(to),
            crate::mixer::BAR => self.mixer.scroll = to,
            DIALOG => {
                if let Some(key) = self.dialog.clone() {
                    self.select_open = None;
                    self.dialog_scroll = (key, to);
                }
            }
            _ => {
                self.small.scroll.insert(id.to_string(), to);
            }
        }
    }

    /// A press on a scroll bar takes its thumb; beside the thumb it goes there first.
    pub(crate) fn scroll_bar_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let shut = self.small.list.is_none() && self.context.is_none() && self.open.is_none();
        if !shut || self.select_open.is_some() {
            return false;
        }
        let bars = self.scroll_bars(w, h);
        let Some(b) = bars.into_iter().find(|b| b.strip().contains(at)) else {
            return false;
        };
        if let Some(way) = b.arrow_at(at) {
            self.scroll_to(&b.id, (b.now + way * STEP).clamp(0.0, b.most));
            return true;
        }
        let (t, spot) = (b.thumb(), b.spot(at));
        let (from, to) = (b.spot(t.min), b.spot(t.max));
        let grab = match (from..to).contains(&spot) {
            true => spot - from,
            false => (to - from) / 2.0,
        };
        self.scroll_to(&b.id, b.when(spot - grab));
        self.bar_held = Some((b, grab));
        true
    }

    pub(crate) fn bar_dragged(&mut self, at: Pos2) -> bool {
        let Some((b, grab)) = self.bar_held.clone() else {
            return false;
        };
        self.scroll_to(&b.id, b.when(b.spot(at) - grab));
        true
    }

    pub(crate) fn draw_bars(&self, p: &P, bars: &[Bar]) {
        for b in bars {
            let held = self.bar_held.as_ref().is_some_and(|h| h.0.id == b.id);
            let over = self.last_at.is_some_and(|at| b.strip().contains(at));
            b.draw(p, held, over);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_and_the_place_agree() {
        let mut b = Bar {
            id: "x".into(),
            rect: r(0.0, 100.0, 200.0, 300.0),
            most: 600.0,
            now: 0.0,
            flat: false,
        };
        assert_eq!(b.thumb().min.y, 118.0);
        assert_eq!(b.thumb().height(), 164.0 / 4.0);
        assert_eq!(b.arrow_at(egui::pos2(195.0, 105.0)), Some(-1.0));
        assert_eq!(b.arrow_at(egui::pos2(195.0, 200.0)), None);
        assert_eq!(b.arrow_at(egui::pos2(195.0, 295.0)), Some(1.0));
        for now in [0.0, 150.0, 600.0] {
            b.now = now;
            assert!((b.when(b.thumb().min.y) - now).abs() < 0.01);
        }
        assert_eq!(b.when(5000.0), 600.0);
    }
}
