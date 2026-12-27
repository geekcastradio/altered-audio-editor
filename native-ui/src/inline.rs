// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Names and numbers typed where they stand, as in the web interface: a track's or bus's name and
//! the number beside a knob. Enter or a press elsewhere keeps what is typed, Escape does not.

use egui::{pos2, FontFamily, FontId, Rect};

use crate::dials::Dial;
use crate::rows::What;
use crate::shell::{layout, r, Scene, View, P};
use crate::theme::*;

pub(crate) const ID: &str = "inline";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ask {
    Dial(Dial),
    Track(usize),
    Bus(usize),
}

impl View {
    pub(crate) fn ask_inline(&mut self, b: Rect, what: Ask, now: String) {
        self.inline = Some((b, what));
        self.small.typing = Some((ID, "number:inline".into(), now, true));
    }

    /// A double press on a track's or bus's name in its header opens it for typing.
    pub(crate) fn name_double(&mut self, w: f32, h: f32, at: egui::Pos2) -> bool {
        let editor = layout(w, h).editor;
        let x = at.x - editor.min.x;
        let end = crate::multitrack::header_w() - 214.0;
        if !editor.contains(at) || at.y < editor.min.y + 96.0 {
            return false;
        }
        let y = at.y - self.rows_top(w, h);
        let place = crate::rows::places(&self.tracks, &self.master.buses)
            .into_iter()
            .find(|p| (3.0..22.0).contains(&(y - p.top)));
        let Some(p) = place else { return false };
        let over = match p.what {
            What::Track(_) => (31.0..73.0 + end).contains(&x),
            What::Bus(_) => (38.0..141.0 + end).contains(&x),
            What::Auto(..) => false,
        };
        over && self.ask_row_name(p.what)
    }

    /// The name of a track (or bus) opens for typing in its header, or in a box of its own when
    /// the header is not in view.
    pub(crate) fn ask_row_name(&mut self, what: What) -> bool {
        let (w, h) = self.size;
        let editor = layout(w, h).editor;
        let (ask, name) = match what {
            What::Track(i) => (Ask::Track(i), self.tracks.get(i).map(|t| t.name.clone())),
            What::Bus(b) => (
                Ask::Bus(b),
                self.master.buses.get(b).map(|b| b.name.clone()),
            ),
            What::Auto(..) => return false,
        };
        let (Some(name), Scene::Multitrack) = (name, self.scene) else {
            return false;
        };
        let top = self.rows_top(w, h);
        let place = crate::rows::places(&self.tracks, &self.master.buses)
            .into_iter()
            .find(|p| p.what == what);
        let Some(y) = place.map(|p| top + p.top) else {
            return false;
        };
        if y < editor.min.y + 96.0
            || y + 22.0 > editor.max.y - crate::transport_bar::high(editor.width())
        {
            return false;
        }
        let x = editor.min.x;
        let end = crate::multitrack::header_w() - 214.0;
        let b = r(x + 28.0, y + 3.0, x + 74.0 + end, y + 21.0);
        self.ask_inline(b, ask, name);
        true
    }

    pub(crate) fn inline_done(&mut self, text: &str) {
        match self.inline.take() {
            Some((_, Ask::Dial(d))) => {
                self.dial_asked = Some(d);
                self.dial_typed(text);
            }
            Some((_, Ask::Track(i))) => {
                let was = self.selected_track.replace(i);
                self.clip_prompt(crate::clipops::NAME_PROMPT, text);
                self.selected_track = was;
            }
            Some((_, Ask::Bus(b))) => {
                self.mixer.naming = Some(b);
                self.bus_named(text);
            }
            None => {}
        }
    }

    pub(crate) fn draw_inline(&self, p: &P) {
        let (Some((b, what)), Some((ID, _, text, _))) = (&self.inline, &self.small.typing) else {
            return;
        };
        p.rect(*b, SURFACE_0);
        p.outline(*b, ACCENT);
        let number = matches!(what, Ask::Dial(_));
        let (size, family, ink) = match number {
            true => (FONT_SIZE_SMALL, FontFamily::Monospace, VALUE),
            false => (FONT_SIZE, FontFamily::Proportional, TEXT),
        };
        let at = pos2(b.min.x + if number { 3.0 } else { 5.0 }, b.center().y);
        crate::typing::line(p, *b, at.x, at.y, text, FontId::new(size, family), ink);
    }
}
