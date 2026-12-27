// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Levels panel: the master's meters while a session plays, or those of the open file or of a
//! preview. They lie down in a wide panel and stand up in a tall one, a press on a light clears it,
//! and a right press says how far down they reach.

use egui::{Pos2, Rect};

use crate::context::Item;
use crate::meters::Level;
use crate::shell::{r, tab_strip, View, P};
use crate::theme::*;

pub const ID: &str = "levels";
/// How far down the meters can reach, in dB.
pub const RANGES: [u32; 6] = [24, 48, 60, 72, 96, 120];
/// How much longer one side must be before the meters turn.
const TURN: f32 = 1.2;

/// Whether the meters stand up in a box. One close to square keeps them lying down.
pub fn upright(rect: Rect) -> bool {
    rect.height() - 24.0 > rect.width() * TURN
}

/// Where a level sits along a meter that reaches `range` dB down, 0 to 1.
pub fn place(linear: f32, range: f32) -> f32 {
    let db = 20.0 * linear.max(1e-9).log10();
    ((db + range) / range).clamp(0.0, 1.0)
}

/// The marks along a meter that reaches `range` dB down, as in `src/panels/levels/scale.ts`.
fn ticks(range: f32) -> &'static [f32] {
    match range as u32 {
        24 => &[-24.0, -18.0, -12.0, -9.0, -6.0, -3.0, 0.0],
        48 => &[-48.0, -36.0, -24.0, -18.0, -12.0, -6.0, -3.0, 0.0],
        72 => &[-72.0, -60.0, -48.0, -36.0, -24.0, -12.0, -6.0, 0.0],
        96 => &[-96.0, -84.0, -72.0, -60.0, -48.0, -36.0, -24.0, -12.0, 0.0],
        120 => &[-120.0, -96.0, -72.0, -48.0, -24.0, -12.0, 0.0],
        _ => &[
            -60.0, -48.0, -36.0, -24.0, -18.0, -12.0, -9.0, -6.0, -3.0, 0.0,
        ],
    }
}

/// The meter and the light of row `k` of `n`.
fn boxes(rect: Rect, k: usize, n: usize) -> (Rect, Rect) {
    let k = k as f32;
    if n > 2 {
        return many(rect, k, n as f32);
    }
    if upright(rect) {
        let wide = ((rect.width() - 24.0 - 24.0) / 2.0).max(26.0);
        let x = rect.min.x + 12.0 + k * wide + wide / 2.0;
        let top = rect.min.y + 48.0;
        (
            r(x - 7.0, top, x + 7.0, rect.max.y - 42.0),
            r(x - 7.0, top - 13.0, x + 7.0, top - 5.0),
        )
    } else {
        let y = rect.min.y + 55.5 + k * 21.0;
        (
            r(rect.min.x + 44.0, y - 5.0, rect.max.x - 80.0, y + 5.0),
            r(rect.max.x - 74.0, y - 5.0, rect.max.x - 63.0, y + 4.0),
        )
    }
}

/// A row for each speaker channel: they share the panel's height, so all of them fit.
fn many(rect: Rect, k: f32, n: f32) -> (Rect, Rect) {
    if upright(rect) {
        let wide = (rect.width() - 40.0) / n;
        let x = rect.min.x + 8.0 + k * wide + wide / 2.0;
        let half = (wide / 2.0 - 1.0).clamp(1.5, 7.0);
        let top = rect.min.y + 48.0;
        return (
            r(x - half, top, x + half, rect.max.y - 42.0),
            r(x - half, top - 13.0, x + half, top - 5.0),
        );
    }
    let step = (rect.height() - 24.0 - 6.0 - 14.0) / n;
    let y = rect.min.y + 27.0 + (k + 0.5) * step;
    let half = (step / 2.0 - 0.5).clamp(1.0, 4.5);
    (
        r(rect.min.x + 44.0, y - half, rect.max.x - 80.0, y + half),
        r(rect.max.x - 74.0, y - half, rect.max.x - 63.0, y + half),
    )
}

fn reading(l: Level) -> String {
    if l.peak <= 0.00001 {
        return "-inf".into();
    }
    let v = 20.0 * l.peak.log10();
    if v > 0.0 {
        format!("+{v:.1}")
    } else {
        format!("{v:.1}")
    }
}

pub(crate) fn draw(p: &P, rect: Rect, view: &View) {
    p.rect(rect, SURFACE_1);
    tab_strip(p, rect, &["Levels"], false);
    let board = &view.board;
    let range = board.manner.range;
    let stands = upright(rect);
    let rows = view.level_bars();
    let n = rows.len();
    let (small, tiny) = match n > 2 {
        // As tall as a row, so names do not run into each other.
        true => {
            let step = match stands {
                true => 9.0,
                false => (rect.height() - 44.0) / n as f32,
            };
            (step.clamp(6.0, 9.0), 8.0)
        }
        false => (FONT_SIZE_SMALL, FONT_SIZE_SMALL),
    };
    // Side by side, a number under every one needs room.
    let wide = |rect: Rect| (rect.width() - 40.0) / n as f32;
    let numbers = !stands || n <= 2 || wide(rect) >= 26.0;
    for (k, (ch, level)) in rows.into_iter().enumerate() {
        let (bar, light) = boxes(rect, k, n);
        p.rect(bar, SURFACE_0);
        crate::meters::bar(p, bar, level, board.manner, stands, |v| place(v, range));
        if level.over {
            p.rect(light, DANGER);
        }
        p.outline(light, BORDER_STRONG);
        let said = reading(level);
        if stands {
            let x = bar.center().x;
            p.text_center(x, bar.max.y + 10.0, ch, small, TEXT_DIM);
            if numbers {
                p.text_center(x, bar.max.y + 25.0, &said, tiny, VALUE);
            }
        } else {
            let y = bar.center().y;
            p.text(rect.min.x + 10.0, y, ch, small, TEXT_DIM);
            p.text_right(rect.max.x - 12.0, y, &said, small, VALUE);
        }
    }
    let (bar, _) = boxes(rect, n - 1, n);
    for db in ticks(range) {
        let at = 1.0 + db / range;
        let said = format!("{db:.0}");
        if stands {
            let y = bar.max.y - at * bar.height();
            p.text(rect.max.x - 28.0, y, &said, 9.0, TEXT_FAINT);
        } else {
            let x = bar.min.x + at * bar.width();
            let under = if n > 2 { 8.0 } else { 14.0 };
            p.text_center(x, bar.max.y + under, &said, 9.0, TEXT_FAINT);
        }
    }
}

impl View {
    /// What the panel shows: the speaker channels of a 3D Space session, else left and right.
    fn level_bars(&self) -> Vec<(&'static str, Level)> {
        let board = &self.board;
        let wave = self.scene == crate::shell::Scene::Waveform;
        if board.speakers.is_empty() || wave {
            return vec![("L", board.master[0]), ("R", board.master[1])];
        }
        let level = |k: usize| board.bed.get(k).copied().unwrap_or_default();
        let names = board.speakers.iter().enumerate();
        names.map(|(k, name)| (*name, level(k))).collect()
    }

    pub(crate) fn levels_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        let on = rect.contains(at) && at.y > rect.min.y + 24.0;
        if on {
            self.open_context("levels", at);
        }
        on
    }

    pub(crate) fn level_rows(&self) -> Vec<Item> {
        let one = |r: &u32| {
            let on = (self.board.manner.range - *r as f32).abs() < 0.5;
            Item::new(&format!("-{r} dB"), &format!("levels:{r}")).check(on)
        };
        RANGES.iter().map(one).collect()
    }

    /// How far down the meters reach, kept with the settings.
    pub(crate) fn set_meter_range(&mut self, range: &str) {
        let Some(range) = range.parse().ok().filter(|r| RANGES.contains(r)) else {
            return;
        };
        self.board.manner.range = range as f32;
        #[cfg(all(feature = "media", not(test)))]
        if let Some(dir) = self.settings_dir.clone() {
            let mut all = crate::session::preferences::load_preferences(&dir);
            let app = all
                .entry("app.settings".into())
                .or_insert_with(|| serde_json::json!({}));
            app["meterRangeDb"] = range.into();
            if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                self.chosen = Some(format!("The setting was not saved: {e}"));
            }
        }
    }

    /// A press on a light in the panel clears every one of them.
    pub(crate) fn levels_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) || at.y < rect.min.y + 24.0 {
            return false;
        }
        let n = self.level_bars().len();
        if (0..n).any(|k| boxes(rect, k, n).1.expand(3.0).contains(at)) {
            self.board.clear_over();
        }
        true
    }

    /// A press on the lights over a header's meter clears that row's (the master's clears all).
    pub(crate) fn header_light(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        use crate::rows::What;
        let rect = crate::shell::layout(w, h).editor;
        let x = rect.min.x + 190.0 + crate::multitrack::wider();
        if self.scene != crate::shell::Scene::Multitrack || !(x..x + 18.0).contains(&at.x) {
            return false;
        }
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let tl = self.timeline();
        let end = crate::rows::length(tracks, buses);
        let top = rect.min.y + 96.0 + tl.head;
        if at.y < top || at.y >= rect.max.y - crate::transport_bar::high(rect.width()) {
            return false;
        }
        let y = at.y - top + crate::multitrack::scrolled(rect, end, tl);
        match crate::rows::at(tracks, buses, y) {
            Some((p, y)) if (3.0..13.0).contains(&y) => match p.what {
                What::Track(i) if !tracks[i].row.folded => self.board.clear_track(i),
                What::Bus(b) => self.board.clear_bus(b),
                _ => return false,
            },
            None if (13.0..23.0).contains(&(y - end)) => self.board.clear_over(),
            _ => return false,
        }
        true
    }
}
