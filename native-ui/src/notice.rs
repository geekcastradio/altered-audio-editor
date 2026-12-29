// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A message in the middle of the window for a result that should not be missed, such as a
//! finished export. It blocks nothing: a press closes it, or it goes by itself.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{Pos2, Rect};

use crate::form::wrap;
use crate::shell::{r, View, P};
use crate::theme::*;

const LINE: f32 = 20.0;
/// The strip with the title, and the room of the mark beside the words.
const HEAD: f32 = 41.0;
const MARK: f32 = 62.0;
const GREEN: egui::Color32 = egui::Color32::from_rgb(0x3d, 0x8f, 0x6a);

#[derive(Clone, Debug)]
pub struct Notice {
    pub text: String,
    /// A file to show in the system's file browser.
    pub reveal: Option<PathBuf>,
    /// Something went wrong.
    pub bad: bool,
    /// None stays until it is closed.
    until: Option<Instant>,
}

struct Placed {
    card: Rect,
    lines: Vec<String>,
    /// Where the file is, under the words.
    place: Option<String>,
    ok: Rect,
    button: Option<Rect>,
}

impl View {
    /// Shows a result in the middle of the window, and in the status line. One with a file to show
    /// stays until it is closed.
    pub fn say_center(&mut self, text: String, reveal: Option<&Path>) {
        self.chosen = Some(text.clone());
        // Settings > Effects: somebody who wants no box after an export has the status line.
        let on = self.saved_value("app.settings")["revealAfterExport"] != false;
        if reveal.is_some() && !on {
            return;
        }
        let reveal = reveal.map(Path::to_path_buf);
        let stays = reveal.is_none().then(|| Duration::from_secs(12));
        self.notice = Some(Notice {
            text,
            reveal,
            bad: false,
            until: stays.map(|s| Instant::now() + s),
        });
    }

    /// Something did not open or was not saved: said in the middle of the window, where it cannot
    /// be missed, and kept for the bug report.
    pub fn say_wrong(&mut self, text: String) {
        self.went_wrong(&text);
        self.say_center(text, None);
        if let Some(n) = &mut self.notice {
            (n.bad, n.until) = (true, None);
        }
    }

    /// Once a frame. True while one is shown that goes by itself.
    pub fn notice_tick(&mut self) -> bool {
        let until = self.notice.as_ref().and_then(|n| n.until);
        if until.is_some_and(|u| Instant::now() > u) {
            self.notice = None;
        }
        self.notice.as_ref().is_some_and(|n| n.until.is_some())
    }

    fn notice_placed(&self, w: f32, h: f32) -> Option<Placed> {
        let n = self.notice.as_ref()?;
        let long = |t: &str| crate::form::measure(&crate::lang::tr(t), FONT_SIZE, false);
        // One with a file follows an export, and is as wide as the box that was there before it.
        let wide = match n.reveal {
            Some(_) => crate::export_box::WIDTH,
            None => 520.0,
        };
        let wide = wide.min(w - 32.0);
        let said = crate::lang::tr(&n.text);
        let lines = wrap(&said, FONT_SIZE, false, wide - MARK - 20.0);
        let place = n.reveal.as_ref().and_then(|p| p.parent()).map(|p| {
            let room = wide - MARK - 20.0;
            crate::menus::shorten(&p.to_string_lossy(), FONT_SIZE_SMALL, room)
        });
        let rows = lines.len() + usize::from(place.is_some());
        let high = HEAD + 18.0 + rows.max(2) as f32 * LINE + 14.0 + 28.0 + 16.0;
        let (x, y) = (((w - wide) / 2.0).round(), ((h - high) / 2.0).round());
        let card = r(x, y, x + wide, y + high);
        let (right, low) = (card.max.x - 16.0, card.max.y - 16.0);
        let ok = r(right - 88.0, low - 28.0, right, low);
        let label = long(crate::drive_panel::REVEAL).ceil() + 30.0;
        let button = r(ok.min.x - 8.0 - label, ok.min.y, ok.min.x - 8.0, low);
        Some(Placed {
            card,
            lines,
            place,
            ok,
            button: n.reveal.as_ref().map(|_| button),
        })
    }

    /// A press on the notice. False when it is not on it.
    pub(crate) fn notice_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(p) = self.notice_placed(w, h).filter(|p| p.card.contains(at)) else {
            return false;
        };
        let show = p.button.is_some_and(|b| b.contains(at));
        if !show && !p.ok.contains(at) {
            return true;
        }
        let was = self.notice.take();
        if let Some(path) = was.and_then(|n| n.reveal).filter(|_| show) {
            if let Err(e) = crate::file_rows::reveal(&path) {
                self.went_wrong(&e);
            }
        }
        true
    }

    /// In the look of the program's other boxes: a title, a mark, the words and buttons.
    pub(crate) fn draw_notice(&self, p: &P, w: f32, h: f32) {
        let (Some(n), Some(of)) = (self.notice_placed(w, h), self.notice.as_ref()) else {
            return;
        };
        let c = n.card;
        for (k, a) in [(14.0, 30u8), (8.0, 46), (4.0, 66)] {
            let shade = egui::Color32::from_black_alpha(a);
            p.p.rect_filled(c.expand(k), 5.0 + k, shade);
        }
        p.p.rect_filled(c, 5.0, SURFACE_2);
        let head = r(c.min.x + 1.0, c.min.y + 1.0, c.max.x - 1.0, c.min.y + HEAD);
        p.p.rect_filled(head, 4.0, TITLE_BAR);
        p.outline_round(c, BORDER_STRONG, 5.0);
        let title = if of.bad {
            "Something went wrong"
        } else {
            "Done"
        };
        p.strong(c.min.x + 16.0, head.center().y, title, 14.0, TITLE_INK);
        let mark = egui::pos2(c.min.x + 34.0, head.max.y + 34.0);
        if of.bad {
            crate::dialogs::warning(p, mark.x - 16.0, mark.y - 15.0, 30.0);
        } else {
            p.p.circle_filled(mark, 15.0, GREEN);
            let pen = egui::Stroke::new(2.6, egui::Color32::WHITE);
            let at = |x: f32, y: f32| egui::pos2(mark.x + x, mark.y + y);
            let tick = vec![at(-6.5, 0.5), at(-2.0, 5.0), at(7.0, -5.0)];
            p.p.add(egui::Shape::line(tick, pen));
        }
        let x = c.min.x + MARK;
        let single = n.lines.len() + usize::from(n.place.is_some()) < 2;
        let mut y = head.max.y + 18.0 + LINE / 2.0 + if single { 6.0 } else { 0.0 };
        for l in &n.lines {
            p.own_text(x, y, l, FONT_SIZE, TEXT);
            y += LINE;
        }
        if let Some(place) = &n.place {
            p.own_text(x, y, place, FONT_SIZE_SMALL, TEXT_DIM);
        }
        let button = |b: Rect, label: &str, main: bool| {
            let (fill, edge, ink) = match main {
                true => (ACCENT, ACCENT, egui::Color32::WHITE),
                false => (SURFACE_3, BORDER_STRONG, TEXT),
            };
            p.p.rect_filled(b, 4.0, fill);
            p.outline_round(b, edge, 4.0);
            p.text_center(b.center().x, b.center().y - 0.5, label, FONT_SIZE, ink);
        };
        button(n.ok, "OK", true);
        if let Some(b) = n.button {
            button(b, crate::drive_panel::REVEAL, false);
        }
    }
}
