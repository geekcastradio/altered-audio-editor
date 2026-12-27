// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What a press and a drag do in the Waveform editor: selecting, moving a border of the selection,
//! sliding the view by its scroll bar, by the top of the ruler and with the middle button, and the
//! pointer's shape. The same rules as the web page.

use egui::{CursorIcon, Pos2, Rect};

use crate::shell::{layout, r, Scene, View};

/// How near a border of the selection picks it up, in pixels.
const GRAB: f64 = 5.0;
/// How far a drag goes before it is one.
const FAR: f32 = 3.0;
/// The top of the ruler slides the view.
pub(crate) const HAND: f32 = 6.0;
/// A click or an edge lands on a marker this near.
const NEAR: f64 = 8.0;

/// What is held in the Waveform editor.
#[derive(Clone, Copy, Debug)]
pub enum Hold {
    /// The selection, from `anchor`. A border that was picked up is `grabbed`.
    Select {
        anchor: f64,
        grabbed: bool,
        from: Pos2,
        moved: bool,
    },
    /// The view: where it was taken, and its left edge and frames per pixel then.
    View(Pos2, f64, f64),
    /// The scroll bar's thumb: where it was taken, and the left edge then.
    Thumb(f32, f64),
}

impl View {
    /// The scroll bar's row, and its thumb.
    fn wave_bar(&self, w: f32, h: f32) -> (Rect, Rect) {
        let (x0, width, _, _) = self.wave_box(w, h);
        let e = layout(w, h).editor;
        let y = e.max.y - 14.0 - crate::transport_bar::high(e.width());
        let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
        let whole = self.wave.length.max(1) as f64;
        let at = |frame: f64| x0 + (frame / whole * width as f64) as f32;
        let thumb = r(at(scroll), y, at(scroll + width as f64 * spp), y + 14.0);
        (r(x0, y, x0 + width as f32, y + 14.0), thumb)
    }

    /// The frame under `x`, on a marker when one is near and snapping to markers is on.
    fn wave_spot(&self, w: f32, h: f32, x: f32) -> f64 {
        let f = self.wave_frame(w, h, x).round();
        if !(self.choices.snap && self.choices.to_markers) {
            return f;
        }
        let (_, width, _, _) = self.wave_box(w, h);
        let (_, spp) = self.wave_view().resolved(self.wave.length, width);
        let cues = self.wave_doc.as_ref().map(|d| d.cues()).unwrap_or_default();
        let ends = cues.iter().flat_map(|c| [c.0, c.0 + c.1]);
        let off = |m: &f64| (m - f).abs();
        ends.map(|m| m as f64)
            .filter(|m| off(m) <= NEAR * spp)
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .unwrap_or(f)
    }

    /// The end of the selection that stays when the border under `x` is picked up.
    fn wave_border(&self, w: f32, h: f32, x: f32) -> Option<f64> {
        let (a, b) = self.selection.filter(|(a, b)| b > a)?;
        let (_, width, _, _) = self.wave_box(w, h);
        let (_, spp) = self.wave_view().resolved(self.wave.length, width);
        let f = self.wave_frame(w, h, x);
        let (to_a, to_b) = ((f - a).abs() / spp, (f - b).abs() / spp);
        (to_a.min(to_b) <= GRAB).then_some(if to_a <= to_b { b } else { a })
    }

    /// The button went down in the Waveform editor.
    pub(crate) fn wave_pressed(&mut self, w: f32, h: f32, at: Pos2) {
        let (x0, width, top, bottom) = self.wave_box(w, h);
        let (bar, thumb) = self.wave_bar(w, h);
        let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
        if bar.contains(at) {
            if !thumb.contains(at) {
                // Beside the thumb: it goes there.
                let share = f64::from(at.x - x0) / width.max(1) as f64;
                let middle = share * self.wave.length as f64 - width as f64 * spp / 2.0;
                self.slide_wave(w, h, ((middle - scroll) / spp) as f32);
            }
            let (scroll, _) = self.wave_view().resolved(self.wave.length, width);
            self.wave_hold = Some(Hold::Thumb(at.x, scroll));
            return;
        }
        if at.x < x0 || at.x >= x0 + width as f32 || at.y >= bottom || at.y < top - 22.0 {
            return;
        }
        if at.y < top - 22.0 + HAND {
            self.wave_hold = Some(Hold::View(at, scroll, spp));
            return;
        }
        let rate = f64::from(self.wave.rate.max(1));
        if at.y < top {
            // A marker's flag leaves no old selection behind, so playing starts from the marker.
            let mut f = self.wave_frame(w, h, at.x);
            if let Some(n) = self.cue_at(w, h, at.x) {
                let cues = self.wave_doc.as_ref().map(|d| d.cues()).unwrap_or_default();
                f = cues.get(n).map_or(f, |c| c.0 as f64);
                self.selection = None;
            }
            self.scrub_begin((f / rate) as f32);
            return;
        }
        let border = self.wave_border(w, h, at.x).filter(|_| !self.shift);
        let f = self.wave_spot(w, h, at.x);
        // With Shift the nearer end of the selection comes here.
        let longer = self.selection.filter(|_| self.shift).map(|(a, b)| {
            if (f - a).abs() < (f - b).abs() {
                b
            } else {
                a
            }
        });
        self.wave_hold = Some(Hold::Select {
            anchor: border.or(longer).unwrap_or(f),
            grabbed: border.is_some(),
            from: at,
            moved: longer.is_some(),
        });
        if longer.is_some() {
            self.wave_dragged(w, h, at);
        }
    }

    /// The pointer moved with something held there. True when it was.
    pub(crate) fn wave_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let (_, width, _, _) = self.wave_box(w, h);
        match self.wave_hold {
            None => return false,
            Some(Hold::View(from, scroll, spp)) => {
                let (now, _) = self.wave_view().resolved(self.wave.length, width);
                let to = scroll - f64::from(at.x - from.x) * spp;
                self.slide_wave(w, h, ((to - now) / spp) as f32);
            }
            Some(Hold::Thumb(from, scroll)) => {
                let (now, spp) = self.wave_view().resolved(self.wave.length, width);
                let per = self.wave.length as f64 / width.max(1) as f64;
                let to = scroll + f64::from(at.x - from) * per;
                self.slide_wave(w, h, ((to - now) / spp) as f32);
            }
            Some(Hold::Select {
                anchor,
                grabbed,
                from,
                moved,
            }) => {
                let moved = moved || (at.x - from.x).abs() >= FAR;
                if moved {
                    let f = self.wave_spot(w, h, at.x);
                    self.selection = Some((anchor.min(f), anchor.max(f)));
                    self.anchor = Some(anchor);
                }
                self.wave_hold = Some(Hold::Select {
                    anchor,
                    grabbed,
                    from,
                    moved,
                });
            }
        }
        true
    }

    /// The button came up there.
    pub(crate) fn wave_released(&mut self) {
        let Some(Hold::Select {
            anchor,
            grabbed,
            moved,
            ..
        }) = self.wave_hold.take()
        else {
            return;
        };
        if grabbed && !moved {
            return;
        }
        // A click clears the selection and puts the playhead there; after a drag it goes to where
        // the selection starts.
        if !moved {
            self.selection = None;
        }
        let to = self.selection.map_or(anchor, |s| s.0);
        self.seek_sound((to / f64::from(self.wave.rate.max(1))) as f32);
    }

    /// The middle button slides the open file. False when it is not over it.
    pub(crate) fn wave_middle(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let (x0, width, top, bottom) = self.wave_box(w, h);
        let over = r(x0, top - 22.0, x0 + width as f32, bottom).contains(at);
        if self.scene != Scene::Waveform || !over {
            return false;
        }
        let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
        self.wave_hold = Some(Hold::View(at, scroll, spp));
        true
    }

    pub(crate) fn wave_cursor(&self, w: f32, h: f32, at: Pos2) -> Option<CursorIcon> {
        use CursorIcon as C;
        if self.scene != Scene::Waveform || !self.nothing_open() {
            return None;
        }
        if let Some(Hold::View(..)) = self.wave_hold {
            return Some(C::Grabbing);
        }
        let (x0, width, top, bottom) = self.wave_box(w, h);
        if !r(x0, top - 22.0, x0 + width as f32, bottom).contains(at) {
            return None;
        }
        Some(if at.y < top - 22.0 + HAND {
            C::Grab
        } else if at.y < top {
            C::Text
        } else if self.over_hud(w, h, at) || self.wave_border(w, h, at.x).is_some() {
            C::ResizeHorizontal
        } else {
            C::Text
        })
    }
}
