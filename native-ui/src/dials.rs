// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The volume and pan knobs in the track headers and on the master row. They work as the web
//! page's dials do: drag up or right to raise, Shift for fine steps, a double press resets, and a
//! press on the number lets a value be typed.

use crate::edits::Edit;
use crate::multitrack::{header_w, scrolled, volume_text, DemoBus, DemoTrack};
use crate::shell::{layout, Scene, View};
use crate::timeline::Timeline;
use egui::{Pos2, Rect};

pub const DIAL_PROMPT: &str = "prompt:dial";

/// What a knob sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Volume(usize),
    Pan(usize),
    BusVolume(usize),
    BusPan(usize),
    Master,
}

impl Dial {
    pub fn label(self) -> &'static str {
        match self {
            Dial::Volume(_) => "Track Volume",
            Dial::Pan(_) => "Track Pan",
            Dial::BusVolume(_) => "Bus Volume",
            Dial::BusPan(_) => "Bus Pan",
            Dial::Master => "Master Volume",
        }
    }

    /// Lowest, highest, and the change for one pixel of a drag.
    fn span(self) -> (f32, f32, f32) {
        match self {
            Dial::Pan(_) | Dial::BusPan(_) => (-100.0, 100.0, 1.0),
            _ => (-60.0, 12.0, 0.1),
        }
    }

    pub fn get(self, tracks: &[DemoTrack], master: &crate::multitrack::Master) -> Option<f32> {
        match self {
            Dial::Volume(i) => tracks.get(i).map(|t| t.volume_db),
            Dial::Pan(i) => tracks.get(i).map(|t| t.pan),
            Dial::BusVolume(b) => master.buses.get(b).map(|b| b.volume_db),
            Dial::BusPan(b) => master.buses.get(b).map(|b| b.pan),
            Dial::Master => Some(master.volume_db),
        }
    }

    pub fn set(self, tracks: &mut [DemoTrack], master: &mut crate::multitrack::Master, v: f32) {
        match self {
            Dial::Volume(i) => {
                if let Some(t) = tracks.get_mut(i) {
                    t.volume_db = v;
                }
            }
            Dial::Pan(i) => {
                if let Some(t) = tracks.get_mut(i) {
                    t.pan = v;
                }
            }
            Dial::BusVolume(b) => {
                if let Some(b) = master.buses.get_mut(b) {
                    b.volume_db = v;
                }
            }
            Dial::BusPan(b) => {
                if let Some(b) = master.buses.get_mut(b) {
                    b.pan = v;
                }
            }
            Dial::Master => master.volume_db = v,
        }
    }
}

/// "C", "L20" or "R35".
pub fn pan_text(p: f32) -> String {
    let v = p.round() as i32;
    match v {
        0 => "C".to_string(),
        v if v < 0 => format!("L{}", -v),
        v => format!("R{v}"),
    }
}

/// How far the knob's pointer is turned from straight up, in degrees.
pub fn angle(v: f32, lo: f32, hi: f32) -> f32 {
    let v = v.clamp(lo, hi);
    if v >= 0.0 {
        v / hi * 135.0
    } else {
        v / -lo * -135.0
    }
}

/// The knob, or the number beside one, at `at` in the Multitrack editor: which, and whether it is
/// the number.
pub fn at(
    rect: Rect,
    list: &[DemoTrack],
    buses: &[DemoBus],
    tl: Timeline,
    at: Pos2,
) -> Option<(Dial, bool)> {
    let x = at.x - rect.min.x;
    let top = rect.min.y + 96.0 + tl.head;
    if !(0.0..header_w()).contains(&x) || at.y < top || at.y >= rect.max.y - 32.0 {
        return None;
    }
    let end = crate::rows::length(list, buses);
    let y = at.y - top + scrolled(rect, end, tl);
    let (i, y_in) = match crate::rows::at(list, buses, y) {
        Some((p, y_in)) => match p.what {
            crate::rows::What::Track(i) if list[i].row.folded => return None,
            what => (Some(what), y_in),
        },
        None => (None, y - end),
    };
    if !(26.0..45.0).contains(&y_in) {
        return None;
    }
    let dial = |pan: bool| match (i, pan) {
        (None, false) => Some(Dial::Master),
        (None, true) => None,
        (Some(crate::rows::What::Track(i)), false) => Some(Dial::Volume(i)),
        (Some(crate::rows::What::Track(i)), true) => Some(Dial::Pan(i)),
        (Some(crate::rows::What::Bus(b)), false) => Some(Dial::BusVolume(b)),
        (Some(crate::rows::What::Bus(b)), true) => Some(Dial::BusPan(b)),
        (Some(crate::rows::What::Auto(..)), _) => None,
    };
    let (d, number) = match x {
        x if (13.0..48.0).contains(&x) => (dial(false), false),
        x if (48.0..88.0).contains(&x) => (dial(false), true),
        x if (90.0..124.0).contains(&x) => (dial(true), false),
        x if (124.0..160.0).contains(&x) => (dial(true), true),
        _ => (None, false),
    };
    d.map(|d| (d, number))
}

impl View {
    /// The MONO button on the master row.
    fn on_master_mono(&self, w: f32, h: f32, p: Pos2) -> bool {
        let rect = layout(w, h).editor;
        let tl = self.timeline();
        let end = crate::rows::length(&self.tracks, &self.master.buses);
        let top = rect.min.y + 96.0 + tl.head;
        let y = p.y - top + scrolled(rect, end, tl) - end;
        p.y >= top
            && p.y < rect.max.y - 32.0
            && (27.0..42.0).contains(&y)
            && (90.0..120.0).contains(&(p.x - rect.min.x))
    }

    /// Whether the session is in 3D Space.
    pub(crate) fn in_3d(&self) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        return match self.master.base.as_ref() {
            Some(b) => b.space.is_some(),
            None => self.room_now().space.is_some(),
        };
        #[cfg(not(all(feature = "media", not(test))))]
        false
    }

    /// Whether a knob in a track's or bus's header is under `p`.
    pub(crate) fn dial_under(&self, w: f32, h: f32, p: Pos2) -> bool {
        let (rect, tl) = (layout(w, h).editor, self.timeline());
        let found = at(rect, &self.tracks, &self.master.buses, tl, p);
        found.is_some_and(|(_, number)| !number)
    }

    /// A press on a knob picks it up; on its number, a box asks for the value.
    pub(crate) fn dial_pressed(&mut self, w: f32, h: f32, p: Pos2) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        if self.on_master_mono(w, h, p) {
            self.press_master_mono();
            return true;
        }
        let Some((d, number)) = at(
            layout(w, h).editor,
            &self.tracks,
            &self.master.buses,
            self.timeline(),
            p,
        ) else {
            return false;
        };
        if let (Dial::Pan(i), true) = (d, self.in_3d()) {
            // The 3D button is where the knob would be.
            self.selected_track = Some(i);
            self.selected_bus = None;
            if !number {
                self.choose("Multitrack > 3D Space...", w, h);
            }
            return true;
        }
        let Some(now) = d.get(&self.tracks, &self.master) else {
            return false;
        };
        match d {
            Dial::Volume(i) | Dial::Pan(i) => {
                self.selected_track = Some(i);
                self.selected_bus = None;
            }
            Dial::BusVolume(b) | Dial::BusPan(b) => {
                self.selected_track = None;
                self.selected_clip = None;
                self.selected_bus = Some(b);
            }
            Dial::Master => {}
        }
        if number {
            self.dial_asked = Some(d);
            let (title, what, text) = match d {
                Dial::Pan(_) | Dial::BusPan(_) => ("Pan", "L100 to R100, or C", pan_text(now)),
                _ => ("Volume", "Volume in dB (-60 to +12)", volume_text(now)),
            };
            self.ask_text(DIAL_PROMPT, title, what, "Apply", text);
        } else {
            self.dial_drag = Some((d, p, now));
            #[cfg(all(feature = "media", not(test)))]
            self.auto_control(d, crate::auto_take::Phase::Grab);
        }
        true
    }

    pub(crate) fn dial_dragged(&mut self, to: Pos2, fine: bool) -> bool {
        let Some((d, from, start)) = self.dial_drag else {
            return false;
        };
        let (lo, hi, step) = d.span();
        let k = if step < 1.0 { 10.0 } else { 1.0 };
        let by = (to.x - from.x) - (to.y - from.y);
        let v = start + by * if fine { step / 5.0 } else { step };
        let v = ((v * k).round() / k).clamp(lo, hi);
        if d.get(&self.tracks, &self.master) != Some(v) {
            d.set(&mut self.tracks, &mut self.master, v);
            #[cfg(all(feature = "media", not(test)))]
            self.auto_control(d, crate::auto_take::Phase::Move);
            // Heard while it turns.
            if self.playing {
                self.sync_sound();
            }
        }
        true
    }

    /// Lets go of a knob: one undo step for the whole drag.
    pub(crate) fn dial_released(&mut self) {
        if let Some((d, _, from)) = self.dial_drag.take() {
            #[cfg(all(feature = "media", not(test)))]
            if self.auto_control(d, crate::auto_take::Phase::Release) {
                return;
            }
            if let Some(to) = d.get(&self.tracks, &self.master).filter(|v| *v != from) {
                self.record(Edit::Dial { dial: d, from, to });
            }
        }
    }

    pub(crate) fn dial_double(&mut self, w: f32, h: f32, p: Pos2) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        match at(
            layout(w, h).editor,
            &self.tracks,
            &self.master.buses,
            self.timeline(),
            p,
        ) {
            Some((Dial::Pan(_), _)) if self.in_3d() => true,
            Some((d, false)) => {
                self.dial_drag = None;
                self.set_dial(d, 0.0);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn set_dial(&mut self, d: Dial, v: f32) {
        let (lo, hi, _) = d.span();
        let to = v.clamp(lo, hi);
        if let Some(from) = d.get(&self.tracks, &self.master).filter(|f| *f != to) {
            self.edit(Edit::Dial { dial: d, from, to });
        }
    }

    /// The OK of the box a press on a knob's number opened. What is not a value changes nothing.
    pub(crate) fn dial_typed(&mut self, text: &str) {
        let Some(d) = self.dial_asked.take() else {
            return;
        };
        let v = match d {
            Dial::Pan(_) | Dial::BusPan(_) => crate::dial_input::parse_pan(text),
            _ => crate::dial_input::parse_number(text),
        };
        if let Some(v) = v {
            self.set_dial(d, v as f32);
        }
    }
}
