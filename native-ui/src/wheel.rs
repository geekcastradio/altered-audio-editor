// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The mouse wheel over the two editors: what it zooms and scrolls, by where the pointer is and
//! which keys are held. The same rules as the web page. A turn comes in whole notches, however many
//! frames the system spreads it over.

use std::time::{Duration, Instant};

use egui::Pos2;

use crate::multitrack::{header_w, Hit};
use crate::rows::RowLook;
use crate::shell::{layout, Scene, View};

/// One notch makes a track this much taller or shorter.
const TALLER: f32 = 1.12;
/// The tracks scroll this far for a notch.
const FAR: f32 = 40.0;
/// Track heights become one step of the history when the wheel has been still this long.
const STILL: Duration = Duration::from_millis(300);

/// The wheel as it turns.
#[derive(Clone, Debug, Default)]
pub struct Turn {
    /// The part of a notch turned so far (a touchpad gives small ones).
    part: f32,
    /// The rows before their heights began to change, and when they last did.
    rows: Option<(Vec<RowLook>, Instant)>,
}

impl View {
    /// Adds `lines` of wheel to what was turned before, and gives the whole notches in it.
    pub fn notches(&mut self, lines: f32) -> i32 {
        let part = &mut self.turn.part;
        if lines * *part < 0.0 {
            *part = 0.0;
        }
        *part += lines;
        let whole = (*part + 0.001 * part.signum()).trunc();
        *part -= whole;
        whole as i32
    }

    /// The tracks follow the wheel by the pixel. False where something else takes it.
    pub fn scroll_lanes(&mut self, w: f32, h: f32, at: Pos2, pixels: f32) -> bool {
        let e = layout(w, h).editor;
        let over = self.scene == Scene::Multitrack
            && !(self.shift || self.alt || self.ctrl)
            && at.x >= e.min.x + header_w()
            && at.y >= e.min.y + 96.0
            && at.y < e.max.y - crate::transport_bar::high(e.width())
            && at.x < e.max.x - 14.0
            && self.nothing_open()
            && !self.large_video_covers(w, h, at);
        if over && pixels != 0.0 {
            self.scroll_down(w, h, -pixels);
        }
        over
    }

    fn scroll_down(&mut self, w: f32, h: f32, by: f32) {
        let head = self.timeline().head;
        let long = crate::rows::length(&self.tracks, &self.master.buses);
        let max = crate::multitrack::max_down(layout(w, h).editor, long, head);
        self.mt_view.down = (self.mt_view.down.min(max) + by).clamp(0.0, max);
    }

    /// The wheel over the Multitrack or the Waveform editor. `lines` above 0 is up, away from you.
    pub(crate) fn editor_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) {
        let up = lines > 0.0;
        match self.scene {
            Scene::Multitrack => self.lanes_wheel(w, h, at, lines, up),
            Scene::Waveform => self.wave_wheel(w, h, at, lines, up),
            _ => {}
        }
    }

    fn lanes_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32, up: bool) {
        let e = layout(w, h).editor;
        if !e.contains(at) {
            return;
        }
        let ruler = at.y < e.min.y + 96.0;
        let bar = at.x >= e.max.x - 14.0;
        let headers = !ruler && at.x < e.min.x + header_w();
        if headers && self.corner.effects && !self.alt {
            self.scroll_down(w, h, -lines * FAR);
        } else if !ruler && self.alt && !(self.shift && !headers) {
            self.wheel_rows(w, h, at, up, !self.shift);
        } else if self.alt && self.shift {
            self.zoom_amp(up);
        } else if self.shift {
            // The sideways wheel does this one.
        } else if headers || (bar && !ruler) {
            self.wheel_rows(w, h, at, up, false);
        } else if ruler || self.ctrl {
            let step = 1.0 + self.zoom_step.clamp(1.0, 100.0) / 100.0;
            let factor = if up { step } else { 1.0 / step };
            let left = e.min.x + header_w();
            let width = crate::multitrack::lane_width(e);
            let head = (self.playhead - self.mt_view.start) * self.mt_view.pps;
            let x = self.wheel_x((at.x - left).max(0.0), width, head, ruler);
            self.zoom_wheel(w, h, egui::pos2(left + x, at.y), factor);
        } else {
            self.scroll_down(w, h, -lines * FAR);
        }
    }

    fn wave_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32, up: bool) {
        let (x0, width, top, bottom) = self.wave_box(w, h);
        if at.x < x0 || at.x >= x0 + width as f32 || at.y < top - 22.0 || at.y >= bottom {
            return;
        }
        let ruler = at.y < top;
        if self.alt {
            self.zoom_amp(up);
        } else if ruler || self.ctrl || (self.wheel_zooms && !self.shift) {
            let step = 1.0 + f64::from(self.zoom_step.clamp(1.0, 100.0)) / 100.0;
            let factor = if up { 1.0 / step } else { step };
            let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
            let head = f64::from(self.playhead) * f64::from(self.wave.rate);
            let head = ((head - scroll) / spp) as f32;
            let x = self.wheel_x(at.x - x0, width as f32, head, ruler);
            let v = self.wave_view();
            self.zoom = v.zoomed(&self.wave, width, factor, f64::from(x)).zoom;
        } else if !self.shift {
            self.slide_wave(w, h, -lines * FAR);
        }
    }

    /// Slides the open file by this many pixels.
    pub(crate) fn slide_wave(&mut self, w: f32, h: f32, pixels: f32) {
        let (_, width, _, _) = self.wave_box(w, h);
        let v = self.wave_view();
        self.zoom = v.scrolled(&self.wave, width, f64::from(pixels)).zoom;
    }

    /// What a zoom goes toward, in pixels from the left: the pointer, or what the setting says.
    fn wheel_x(&self, mouse: f32, width: f32, head: f32, exact: bool) -> f32 {
        let [mouse, width, head] = [mouse, width, head].map(f64::from);
        crate::open_rules::wheel_anchor_x(&self.wheel_anchor, mouse, width, head, exact) as f32
    }

    /// The tracks get taller or shorter: the one under the pointer, or every open one.
    fn wheel_rows(&mut self, w: f32, h: f32, at: Pos2, up: bool, one: bool) {
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let under = crate::multitrack::hit(layout(w, h).editor, tracks, buses, self.timeline(), at);
        let only = match under {
            Hit::Header(i)
            | Hit::Lanes(i)
            | Hit::Auto(i, _)
            | Hit::Clip(i, _)
            | Hit::Lane(i)
            | Hit::Button(i, _)
            | Hit::Fold(i)
            | Hit::Edge(i)
            | Hit::Pick(i, _) => Some(i),
            _ => None,
        };
        if one && only.is_none() {
            return;
        }
        let before = self.rows_now();
        let by = if up { TALLER } else { 1.0 / TALLER };
        let open = |r: &RowLook| !r.hidden && !r.folded;
        // Every open track gets the height of the first.
        let first = before.iter().find(|r| open(r)).map(|r| r.height);
        for (i, t) in self.tracks.iter_mut().enumerate() {
            let from = if one {
                (only == Some(i)).then_some(t.row.height)
            } else {
                first.filter(|_| open(&t.row))
            };
            if let Some(from) = from {
                let to = (from * by).round();
                t.row.height = to.clamp(crate::rows::SHORTEST, crate::rows::TALLEST);
                t.row.folded &= !one;
            }
        }
        let kept = self.turn.rows.take().map_or(before, |r| r.0);
        self.turn.rows = Some((kept, Instant::now()));
    }

    /// The wheel has been still for a moment (or `now` is true): the new heights are one step.
    pub(crate) fn rows_settle(&mut self, now: bool) {
        let still = |r: &(Vec<RowLook>, Instant)| now || r.1.elapsed() >= STILL;
        if !self.turn.rows.as_ref().is_some_and(still) {
            return;
        }
        let Some((before, _)) = self.turn.rows.take() else {
            return;
        };
        let after = self.rows_now();
        if before.len() != after.len() || before == after {
            return;
        }
        self.record(crate::edits::Edit::Rows {
            before,
            after,
            label: "Track Height",
        });
    }

    /// Whether heights wait to become a step, so the window has to come back.
    pub fn rows_waiting(&self) -> bool {
        self.turn.rows.is_some()
    }
}
