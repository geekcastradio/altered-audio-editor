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

/// The meter and the light of row `k`.
fn boxes(rect: Rect, k: usize) -> (Rect, Rect) {
    let k = k as f32;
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
    for (k, ch) in ["L", "R"].iter().enumerate() {
        let (bar, light) = boxes(rect, k);
        let level = board.master[k];
        p.rect(bar, SURFACE_0);
        crate::meters::bar(p, bar, level, board.manner, stands, |v| place(v, range));
        if level.over {
            p.rect(light, DANGER);
        }
        p.outline(light, BORDER_STRONG);
        let said = reading(level);
        if stands {
            let x = bar.center().x;
            p.text_center(x, bar.max.y + 10.0, ch, FONT_SIZE_SMALL, TEXT_DIM);
            p.text_center(x, bar.max.y + 25.0, &said, FONT_SIZE_SMALL, VALUE);
        } else {
            let y = bar.center().y;
            p.text(rect.min.x + 10.0, y, ch, FONT_SIZE_SMALL, TEXT_DIM);
            p.text_right(rect.max.x - 12.0, y, &said, FONT_SIZE_SMALL, VALUE);
        }
    }
    let (bar, _) = boxes(rect, 1);
    for db in ticks(range) {
        let at = 1.0 + db / range;
        let said = format!("{db:.0}");
        if stands {
            let y = bar.max.y - at * bar.height();
            p.text(rect.max.x - 28.0, y, &said, 9.0, TEXT_FAINT);
        } else {
            let x = bar.min.x + at * bar.width();
            p.text_center(x, bar.max.y + 14.0, &said, 9.0, TEXT_FAINT);
        }
    }
}

impl View {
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
        if (0..2).any(|k| boxes(rect, k).1.expand(3.0).contains(at)) {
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
        if at.y < top || at.y >= rect.max.y - 32.0 {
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
