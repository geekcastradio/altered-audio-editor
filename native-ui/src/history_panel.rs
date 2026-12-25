// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The History panel (`src/panels/history/HistoryPanel.svelte`): every step of the editor in front.
//! A press goes to that step, and the list keeps the step you are at in view.

use egui::{pos2, Color32, Pos2, Rect};

use crate::form::{Face, Form};
use crate::shell::{r, View};
use crate::theme::*;

pub const ID: &str = "history";
const ROWS: &str = "history:rows";
const ROW: f32 = 22.0;
const BAR: f32 = 22.0;

/// The arrow that turns back over a box: undo, and its mirror for redo.
fn turn(b: Rect, back: bool) -> [Vec<Pos2>; 2] {
    let c = b.center();
    let at = |x: f32, y: f32| {
        let x = if back { x - 8.0 } else { 8.0 - x };
        pos2(c.x + x * 0.8, c.y + (y - 9.0) * 0.8)
    };
    let head = vec![at(6.0, 3.0), at(2.0, 7.0), at(6.0, 11.0)];
    let mut line = vec![at(2.5, 7.0), at(10.0, 7.0)];
    for k in 1..=8 {
        let a = std::f32::consts::PI * k as f32 / 8.0;
        line.push(at(10.0 + 4.0 * a.sin(), 11.0 - 4.0 * a.cos()));
    }
    line.push(at(8.0, 15.0));
    [head, line]
}

impl View {
    pub(crate) fn history_form(&self, f: &mut Form) {
        let snap = self.history.snapshot();
        let (left, right) = (f.body.min.x - 8.0, f.body.max.x + 8.0);
        let bar = r(left, f.body.max.y - BAR, right, f.body.max.y);
        let list = r(left, f.body.min.y, right, bar.min.y.max(f.body.min.y));
        let scroll = self.small.scroll.get(ROWS).copied().unwrap_or(0.0);
        f.pane(ROWS, list, 0.0, scroll, |f| {
            f.gap(4.0);
            let steps = snap.entries.iter().map(|e| e.label.as_str());
            for (i, label) in std::iter::once(snap.base_label.as_str())
                .chain(steps)
                .enumerate()
            {
                let row = f.at(0.0, f.width(), ROW);
                let ink = match i.cmp(&snap.position) {
                    std::cmp::Ordering::Equal => {
                        f.fill(row, ACCENT_DIM);
                        Color32::WHITE
                    }
                    std::cmp::Ordering::Greater => TEXT_FAINT,
                    std::cmp::Ordering::Less => TEXT,
                };
                f.press(row, &format!("to:{i}"));
                let b = f.at(12.0, f.width() - 16.0, ROW);
                f.text(b, label, FONT_SIZE, ink, Face::Plain);
                f.gap(ROW);
            }
            f.gap(4.0);
        });
        f.fill(bar, SURFACE_2);
        f.fill(r(left, bar.min.y, right, bar.min.y + 1.0), BORDER);
        let n = snap.entries.len();
        let said = format!("{n} {}", if n == 1 { "Undo" } else { "Undos" });
        let b = r(left + 12.0, bar.min.y, right - 60.0, bar.max.y);
        f.text(b, &said, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        for (k, (back, on, act)) in [
            (true, snap.can_undo, "undo:"),
            (false, snap.can_redo, "redo:"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = right - 50.0 + k as f32 * 24.0;
            let b = r(x, bar.min.y + 1.0, x + 22.0, bar.max.y);
            let ink = if on { TEXT_DIM } else { BORDER_STRONG };
            for line in turn(b, back) {
                f.curve(b, line, ink);
            }
            if on {
                f.press(b, act);
            }
        }
    }

    pub(crate) fn history_act(&mut self, act: &str) {
        match act.split_once(':') {
            Some(("to", i)) => {
                if let Ok(i) = i.parse() {
                    self.jump_to(i);
                }
            }
            Some(("undo", _)) => {
                self.undo();
            }
            Some(("redo", _)) => {
                self.redo();
            }
            _ => {}
        }
    }

    /// Keeps the step the editor is at in view as the list grows and as steps are undone.
    pub(crate) fn history_follow(&mut self) {
        let snap = self.history.snapshot();
        let now = (snap.entries.len(), snap.position);
        if now == self.small.stepped {
            return;
        }
        self.small.stepped = now;
        let rect = self.dock.rect(self.size.0, self.size.1, ID);
        let high = rect.height() - 24.0 - BAR;
        let top = snap.position as f32 * ROW;
        let to = self.small.scroll.entry(ROWS.into()).or_default();
        let least = (top + ROW + 8.0 - high).clamp(0.0, top.max(0.0));
        *to = to.clamp(least, top.max(0.0));
    }
}
