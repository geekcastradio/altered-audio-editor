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

const SIZE: f32 = 14.0;
const LINE: f32 = 20.0;

#[derive(Clone, Debug)]
pub struct Notice {
    pub text: String,
    /// A file to show in the system's file browser.
    pub reveal: Option<PathBuf>,
    until: Instant,
}

struct Placed {
    card: Rect,
    lines: Vec<String>,
    button: Option<Rect>,
}

impl View {
    /// Shows a result in the middle of the window, and in the status line.
    pub fn say_center(&mut self, text: String, reveal: Option<&Path>) {
        let on = self.saved_value("app.settings")["revealAfterExport"] != false;
        let reveal = reveal.filter(|_| on).map(Path::to_path_buf);
        let stays = Duration::from_secs(if reveal.is_some() { 20 } else { 12 });
        self.chosen = Some(text.clone());
        self.notice = Some(Notice {
            text,
            reveal,
            until: Instant::now() + stays,
        });
    }

    /// Something did not open or was not saved: said in the middle of the window, where it cannot
    /// be missed, and kept for the bug report.
    pub fn say_wrong(&mut self, text: String) {
        self.went_wrong(&text);
        self.say_center(text, None);
    }

    /// Once a frame. True while one is shown.
    pub fn notice_tick(&mut self) -> bool {
        if self
            .notice
            .as_ref()
            .is_some_and(|n| Instant::now() > n.until)
        {
            self.notice = None;
        }
        self.notice.is_some()
    }

    fn notice_placed(&self, w: f32, h: f32) -> Option<Placed> {
        let n = self.notice.as_ref()?;
        let most = (w * 0.8).min(520.0) - 44.0;
        let lines = wrap(&n.text, SIZE, false, most);
        let label = crate::form::measure(crate::drive_panel::REVEAL, SIZE, false) + 26.0;
        let widest = lines.iter().map(|l| crate::form::measure(l, SIZE, false));
        let wide = widest.fold(if n.reveal.is_some() { label } else { 90.0 }, f32::max);
        let mut high = 16.0 + lines.len() as f32 * LINE + 8.0 + 15.0 + 16.0;
        if n.reveal.is_some() {
            high += 36.0;
        }
        let wide = wide.min(most) + 44.0;
        let (x, y) = (((w - wide) / 2.0).round(), ((h - high) / 2.0).round());
        let card = r(x, y, x + wide, y + high);
        let b = r(
            x + 22.0,
            card.max.y - 44.0,
            x + 22.0 + label,
            card.max.y - 16.0,
        );
        Some(Placed {
            card,
            lines,
            button: n.reveal.as_ref().map(|_| b),
        })
    }

    /// A press on the notice. False when it is not on it.
    pub(crate) fn notice_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(p) = self.notice_placed(w, h).filter(|p| p.card.contains(at)) else {
            return false;
        };
        let was = self.notice.take();
        if p.button.is_some_and(|b| b.contains(at)) {
            if let Some(path) = was.and_then(|n| n.reveal) {
                if let Err(e) = crate::file_rows::reveal(&path) {
                    self.went_wrong(&e);
                }
            }
        }
        true
    }

    pub(crate) fn draw_notice(&self, p: &P, w: f32, h: f32) {
        let Some(n) = self.notice_placed(w, h) else {
            return;
        };
        p.p.rect_filled(
            n.card.expand(6.0),
            12.0,
            egui::Color32::from_black_alpha(60),
        );
        p.p.rect_filled(n.card, 8.0, SURFACE_3);
        p.outline_round(n.card, ACCENT, 8.0);
        let x = n.card.min.x + 22.0;
        let mut y = n.card.min.y + 16.0 + LINE / 2.0;
        for l in &n.lines {
            p.text(x, y, l, SIZE, TEXT);
            y += LINE;
        }
        p.text(x, y + 6.0, "Click to close", 11.0, TEXT.gamma_multiply(0.6));
        if let Some(b) = n.button {
            p.p.rect_filled(b, 3.0, SURFACE_1);
            p.outline_round(b, BORDER_STRONG, 3.0);
            p.text(
                b.min.x + 13.0,
                b.center().y,
                crate::drive_panel::REVEAL,
                SIZE,
                TEXT,
            );
        }
    }
}
