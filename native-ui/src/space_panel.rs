// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The 3D Space panel: the room seen from above, front at the top, with the layout's speakers and
//! a dot for each track and bus that feeds the master (a pair of dots for stereo ones). A drag
//! moves a dot, widens a pair by its side or turns it by its arrows; the wheel raises or lowers
//! it. Where things sit and snap is the app's own (`space_ui.rs`), and so is how it sounds.

use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::hash::{Hash, Hasher};

use egui::{pos2, vec2, Color32, Pos2, Rect, Shape, Stroke};
use serde_json::{json, Value};

use crate::form::{Face, Form};
use crate::session::model::{ChannelLayout, Output, SpaceListen, SpacePos};
use crate::shell::{r, Scene, View, P};
use crate::space_ui::{
    angle_of, from_view, layout_name, sides, snap_angle, snap_spot, speaker_spots, tidy_pos,
    to_view, wrap_deg, SpeakerSpot, LAYOUTS, SNAP_TOL,
};
use crate::theme::*;

pub const ID: &str = "space";
const APP: &str = "app.settings";
const LISTEN: [(&str, &str); 3] = [
    ("stereo", "Stereo speakers"),
    ("binaural", "Headphones (binaural)"),
    ("speakers", "Speakers (each on its own output)"),
];
/// How wide the settings beside the room are.
const SIDE: f32 = 200.0;
/// Narrower than this and they go under it.
const NARROW: f32 = 460.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Track(usize),
    Bus(usize),
}

/// A track or bus that plays in the room.
#[derive(Clone, Debug)]
struct Source {
    key: Key,
    id: String,
    name: String,
    colour: Color32,
    stereo: bool,
    pos: SpacePos,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Room {
    /// The layout and how it is heard; none for a stereo session.
    pub(crate) space: Option<(String, String)>,
    sources: Vec<Source>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// The spot itself, held this far from its middle.
    Move(f64, f64),
    /// A pair's side; true is the right one.
    Side(bool),
    /// Turning, from this angle of the pointer.
    Turn(f64),
    /// A fader: which, the value it had and where it was pressed.
    Fader(usize, f64, f32),
}

struct Drag {
    source: Source,
    grab: Grab,
    now: SpacePos,
}

pub struct SpacePanel {
    /// Snapping is on.
    pub snap: bool,
    /// The layout offered to a stereo session.
    layout: String,
    /// A bus was picked here; else the selected track is.
    bus: Option<usize>,
    drag: Option<Drag>,
    /// The room as it was last read from the session, and what it was read from.
    room: RefCell<Option<(u64, Room)>>,
}

impl Default for SpacePanel {
    fn default() -> Self {
        Self {
            snap: true,
            layout: "7.1.4".into(),
            bus: None,
            drag: None,
            room: RefCell::new(None),
        }
    }
}

fn tidy(p: Option<&SpacePos>) -> SpacePos {
    let v = p.and_then(|p| serde_json::to_value(p).ok());
    serde_json::from_value(tidy_pos(v.as_ref())).expect("a tidy spot")
}

/// One setting of the picked source.
struct Fader {
    label: &'static str,
    min: f64,
    max: f64,
    step: f64,
    /// Where its mark is, and a double press puts it.
    origin: f64,
    stereo: bool,
    of: fn(&mut SpacePos) -> &mut f64,
}

const FADERS: [Fader; 9] = {
    const fn one(
        label: &'static str,
        min: f64,
        max: f64,
        step: f64,
        origin: f64,
        stereo: bool,
        of: fn(&mut SpacePos) -> &mut f64,
    ) -> Fader {
        Fader {
            label,
            min,
            max,
            step,
            origin,
            stereo,
            of,
        }
    }
    [
        one("Height", -1.0, 1.0, 0.01, 0.0, false, |p| &mut p.z),
        one("Size", 0.0, 1.0, 0.01, 0.0, false, |p| &mut p.size),
        one("Spread", 0.0, 1.0, 0.01, 0.0, false, |p| &mut p.spread),
        one("Width", 0.0, 1.0, 0.01, 0.0, true, |p| &mut p.width),
        one("Rotation", -180.0, 180.0, 1.0, 0.0, true, |p| {
            &mut p.rotation
        }),
        one("Spatialize", 0.0, 1.0, 0.01, 0.0, true, |p| {
            &mut p.spatialize
        }),
        one("LFE send", 0.0, 1.0, 0.01, 0.0, false, |p| &mut p.lfe),
        one("Left / right", -1.0, 1.0, 0.01, 0.0, false, |p| &mut p.x),
        one("Back / front", -1.0, 1.0, 0.01, 0.0, false, |p| &mut p.y),
    ]
};

impl Fader {
    fn get(&self, p: &SpacePos) -> f64 {
        *(self.of)(&mut p.clone())
    }

    fn set(&self, p: &mut SpacePos, v: f64) {
        *(self.of)(p) = ((v / self.step).round() * self.step).clamp(self.min, self.max);
    }

    fn says(&self, v: f64) -> String {
        match self.label {
            "Rotation" => format!("{}\u{b0}", v.round()),
            "LFE send" if v <= 0.0 => "Off".into(),
            "LFE send" => format!("{:.1} dB", 20.0 * v.log10()),
            "Left / right" | "Back / front" => format!("{v:.2}"),
            _ => format!("{}%", (v * 100.0).round()),
        }
    }
}

/// Where the panel's parts are.
struct Places {
    /// The room, a square.
    room: Rect,
    side: Rect,
}

fn places(rect: Rect) -> Places {
    let top = rect.min.y + 24.0 + 32.0;
    let narrow = rect.width() < NARROW;
    let wide = rect.width() - if narrow { 0.0 } else { SIDE };
    let high = (rect.max.y - top) * if narrow { 0.55 } else { 1.0 };
    let size = wide.min(high).max(160.0);
    let x = rect.min.x + ((wide - size) / 2.0).max(0.0);
    let room = Rect::from_min_size(pos2(x, top), vec2(size, size));
    let side = if narrow {
        r(
            rect.min.x + 8.0,
            room.max.y + 6.0,
            rect.max.x - 8.0,
            rect.max.y,
        )
    } else {
        r(
            rect.max.x - SIDE + 6.0,
            top + 6.0,
            rect.max.x - 10.0,
            rect.max.y,
        )
    };
    Places { room, side }
}

/// A place in the room as a point of the picture.
fn seen(room: Rect, x: f64, y: f64) -> Pos2 {
    let (px, py) = to_view(x, y, f64::from(room.width()));
    room.min + vec2(px as f32, py as f32)
}

/// Dots grow with the room.
fn unit(room: Rect) -> f32 {
    (room.width() * 0.014).max(6.0)
}

/// The two sides of a pair, kept far enough from the middle that a narrow pair can be widened.
fn pair(room: Rect, p: &SpacePos) -> [Pos2; 2] {
    let mid = seen(room, p.x, p.y);
    let [a, b] = sides(p.x, p.y, p.width, p.rotation);
    let (a, b) = (seen(room, a.0, a.1), seen(room, b.0, b.1));
    let least = unit(room) * 2.2;
    if b.distance(mid) >= least {
        return [a, b];
    }
    let t = (p.rotation as f32).to_radians();
    let d = vec2(t.cos(), t.sin()) * least;
    [mid - d, mid + d]
}

/// The middle angle of a pair's turn arrow, across the pair.
fn turn_middle(p: &SpacePos, flip: bool) -> f32 {
    let a = (p.rotation as f32).to_radians();
    (-a.cos()).atan2(a.sin()) + if flip { PI } else { 0.0 }
}

const TURN_SPAN: f32 = 0.55;

/// What is under `at` in the room: the source and what holding it does. The picked one is on top.
fn grab_at(room: Rect, sources: &[Source], picked: Option<Key>, at: Pos2) -> Option<(usize, Grab)> {
    let u = unit(room);
    let inside = at - room.min;
    let (gx, gy) = from_view(
        f64::from(inside.x),
        f64::from(inside.y),
        f64::from(room.width()),
    );
    let mut order: Vec<usize> = (0..sources.len()).rev().collect();
    order.sort_by_key(|i| Some(sources[*i].key) != picked);
    order.into_iter().find_map(|i| {
        let p = &sources[i].pos;
        let mid = seen(room, p.x, p.y);
        let hold = Grab::Move(gx - p.x, gy - p.y);
        if at.distance(mid) <= u * 1.6 {
            return Some((i, hold));
        }
        if !sources[i].stereo {
            return (at.distance(mid) <= dot(room, p)).then_some((i, hold));
        }
        let ends = pair(room, p);
        let near = |e: Pos2| at.distance(e) <= dot(room, p) * 0.75 + 2.0;
        if let Some(right) = [false, true]
            .into_iter()
            .find(|k| near(ends[usize::from(*k)]))
        {
            return Some((i, Grab::Side(right)));
        }
        let d = at - mid;
        let on_arc = (d.length() - u * 3.4).abs() <= 6.0
            && [false, true].into_iter().any(|flip| {
                let off = (d.angle() - turn_middle(p, flip)).rem_euclid(TAU);
                off.min(TAU - off) <= TURN_SPAN + 0.15
            });
        (Some(sources[i].key) == picked && on_arc)
            .then(|| (i, Grab::Turn(angle_of(p.x, p.y, gx, gy))))
    })
}

fn dot(room: Rect, p: &SpacePos) -> f32 {
    unit(room) * (1.0 + p.z.max(0.0) as f32 * 0.5 + p.size as f32 * 1.2)
}

impl View {
    pub(crate) fn space_command(&mut self, path: &str) -> bool {
        if path != "Multitrack > 3D Space..." {
            return false;
        }
        self.show_panel(ID);
        true
    }

    pub(crate) fn load_space(&mut self, app: Option<&Value>) {
        self.space.snap = app.is_none_or(|a| a["spaceSnap"] != false);
    }

    /// The session is a 3D Space one.
    pub(crate) fn in_room(&self) -> bool {
        self.room_now().space.is_some()
    }

    /// The speaker channels the meters show one by one: none in a stereo session.
    pub(crate) fn speakers_now(&self) -> Vec<&'static str> {
        let room = self.room_now();
        let names = room.space.map(|s| crate::space_ui::channel_names(&s.0));
        names.filter(|n| n.len() > 2).unwrap_or_default()
    }

    /// The room now, with a source that is being dragged where it is held.
    pub(crate) fn room_now(&self) -> Room {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let base = self.master.base.as_ref();
        base.map(|b| std::sync::Arc::as_ptr(b) as usize)
            .hash(&mut h);
        self.session_source.as_ref().map(|s| &s.0).hash(&mut h);
        for t in &self.tracks {
            (t.origin, &t.name, t.mono, &t.row.output, t.colour).hash(&mut h);
        }
        for b in &self.master.buses {
            (&b.id, &b.name, b.mono, &b.output, b.colour).hash(&mut h);
        }
        let stamp = h.finish();
        let mut kept = self.space.room.borrow_mut();
        if kept.as_ref().is_none_or(|k| k.0 != stamp) {
            *kept = Some((stamp, self.read_room().unwrap_or_default()));
        }
        let mut room = kept.as_ref().map(|k| k.1.clone()).unwrap_or_default();
        if let Some(d) = &self.space.drag {
            if let Some(s) = room.sources.iter_mut().find(|s| s.key == d.source.key) {
                s.pos = d.now;
            }
        }
        room
    }

    fn read_room(&self) -> Option<Room> {
        if self.scene == Scene::Empty {
            return None;
        }
        let s = self.session_now().ok()?;
        let space = s.space.map(|sp| {
            let v = serde_json::to_value(sp.layout).unwrap_or_default();
            let listen = match sp.listen {
                SpaceListen::Binaural => "binaural",
                SpaceListen::Speakers => "speakers",
                SpaceListen::Stereo => "stereo",
            };
            (
                v.as_str().unwrap_or("7.1.4").to_string(),
                listen.to_string(),
            )
        });
        let mut sources = Vec::new();
        for (i, (t, shown)) in s.tracks.iter().zip(&self.tracks).enumerate() {
            if matches!(t.output, Output::Master) {
                sources.push(Source {
                    key: Key::Track(i),
                    id: t.id.to_string(),
                    name: t.name.clone(),
                    colour: shown.colour,
                    stereo: t.channels != ChannelLayout::Mono && !t.mono,
                    pos: tidy(t.space.as_ref()),
                });
            }
        }
        for (i, b) in s.buses.iter().enumerate() {
            if matches!(b.output, Output::Master) {
                let own = self.master.buses.iter().find(|m| m.id == b.id.to_string());
                sources.push(Source {
                    key: Key::Bus(i),
                    id: b.id.to_string(),
                    name: b.name.clone(),
                    colour: own.map_or(ACCENT, |b| b.colour),
                    stereo: b.channels != ChannelLayout::Mono && !b.mono,
                    pos: tidy(b.space.as_ref()),
                });
            }
        }
        Some(Room { space, sources })
    }

    fn space_picked(&self) -> Option<Key> {
        match self.space.bus {
            Some(b) => Some(Key::Bus(b)),
            None => self.selected_track.map(Key::Track),
        }
    }

    /// The panel's buttons, lists and faders.
    fn space_form(&self, rect: Rect, room: &Room) -> Form {
        let mut f = Form::new(rect, 0.0, None);
        let y = rect.min.y + 29.0;
        let x = rect.min.x + 8.0;
        let Some((layout, listen)) = &room.space else {
            if room.sources.is_empty() && self.scene == Scene::Empty {
                f.note("Open a session to place its tracks in a room.");
                return f;
            }
            let wide = (rect.width() - 16.0).min(420.0);
            f.text(
                r(x, y, x + wide, y + 20.0),
                "This is a stereo session.",
                FONT_SIZE,
                TEXT,
                Face::Strong,
            );
            for (i, line) in [
                "A 3D Space session places each track at a spot in a room",
                "instead of panning it. You hear it on stereo speakers or",
                "headphones while you work, and export it to any speaker",
                "layout: 5.1, 7.1, 7.1.4 and more, or stereo and headphone",
                "mixes, from the same session.",
            ]
            .iter()
            .enumerate()
            {
                let y = y + 28.0 + i as f32 * 17.0;
                f.text(
                    r(x, y, x + wide, y + 17.0),
                    line,
                    FONT_SIZE_SMALL,
                    TEXT_DIM,
                    Face::Plain,
                );
            }
            let y = y + 124.0;
            f.text(
                r(x, y, x + 100.0, y + 22.0),
                "Speaker layout",
                FONT_SIZE_SMALL,
                TEXT_DIM,
                Face::Plain,
            );
            let shown = layout_name(&self.space.layout).unwrap_or_default();
            f.pick(r(x + 100.0, y, x + 300.0, y + 22.0), shown, true, "offer");
            f.main_button(
                r(x, y + 32.0, x + 210.0, y + 56.0),
                "Make This a 3D Space Session",
                true,
                "make",
            );
            return f;
        };
        // The bar. What does not fit on a narrow panel is left to the menus.
        let mut at = x;
        let mut place = |w: f32| {
            let b = r(at, y, at + w, y + 22.0);
            at += w + 6.0;
            (b.max.x <= rect.max.x - 4.0).then_some(b)
        };
        if let Some(b) = place(170.0) {
            f.pick(b, layout_name(layout).unwrap_or(layout), true, "layout");
        }
        if let Some(b) = place(180.0) {
            let shown = LISTEN.iter().find(|l| l.0 == listen).map_or("", |l| l.1);
            f.pick(b, shown, true, "listen");
        }
        if let Some(b) = place(64.0) {
            f.tick(b, self.space.snap, "Snap", "snap");
        }
        if let Some(b) = place(104.0) {
            f.small_button(b, "Stereo Session", true, "stereo");
        }
        if let Some(b) = place(122.0) {
            f.small_button(b, "Export Mixdown...", true, "export");
        }
        let side = places(rect).side;
        let picked = self.space_picked();
        let Some(s) = room.sources.iter().find(|s| Some(s.key) == picked) else {
            let mut y = side.min.y;
            for line in [
                "Click a dot, or a track, to set its",
                "height, size, spread, width and more.",
                "Drag a dot, or a pair's diamond, to",
                "move it. Drag a pair's L or R to set",
                "its width, and its arrows to turn it.",
                "The wheel raises or lowers one.",
                "Hold Alt to place without snapping.",
                "Tracks routed to a bus play where",
                "the bus sits.",
            ] {
                f.text(
                    r(side.min.x, y, side.max.x, y + 17.0),
                    line,
                    FONT_SIZE_SMALL,
                    TEXT_DIM,
                    Face::Plain,
                );
                y += 17.0;
            }
            return f;
        };
        f.text(
            r(side.min.x, side.min.y, side.max.x, side.min.y + 18.0),
            &s.name,
            FONT_SIZE,
            TEXT,
            Face::Strong,
        );
        for (n, b) in fader_boxes(side, s.stereo) {
            let d = &FADERS[n];
            let words = r(b.min.x, b.min.y, b.max.x, b.min.y + 15.0);
            f.text(words, d.label, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            f.text_right(words, &d.says(d.get(&s.pos)), 11.0, TEXT, Face::Number);
        }
        let last = fader_boxes(side, s.stereo)
            .last()
            .map_or(side.min.y, |b| b.1.max.y);
        let b = r(side.min.x, last + 6.0, side.max.x, last + 28.0);
        f.small_button(b, "Back to Front Center", true, "home");
        f
    }

    /// What a control of the panel is for.
    pub(crate) fn space_hint(&self, w: f32, h: f32, at: Pos2) -> Option<String> {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) || at.y < rect.min.y + 24.0 {
            return None;
        }
        let room = self.room_now();
        let form = self.space_form(rect, &room);
        let words = match form.hit(at).as_deref() {
            Some("layout") => "The speakers the session plays and exports in. Spots are kept in the room, so changing this never moves anything; any export can pick another layout too.",
            Some("listen") => "How you hear it while working. Stereo folds each sound to your speakers by where it sits left to right. Headphones plays the layout's speakers as if they stood around your head (binaural). Speakers plays each speaker on its own output of your audio device (Settings > Channel Routing picks the outputs).",
            Some("snap") => "Snapping: dots snap to speakers, the center lines and a quarter-room grid, widths to quarter steps and turns to 15 degrees. Hold Alt while dragging to place freely.",
            Some("stereo") => "Make it an ordinary stereo session again. Spots are kept, so turning it back on puts everything where it was.",
            Some("export") => "Export the mix in any speaker layout, stereo, or headphones. Pick the layout under Speakers in the export window.",
            _ => {
                let picked = self.space_picked();
                let s = room.sources.iter().find(|s| Some(s.key) == picked)?;
                let boxes = fader_boxes(places(rect).side, s.stereo);
                let (n, _) = boxes.into_iter().find(|b| b.1.contains(at))?;
                match FADERS[n].label {
                    "Size" => "0 is a point; turn it up to blend it toward more of the speakers around it",
                    "Spread" => "Spreads the sound through the room as a diffuse field: decorrelated copies on every speaker in use, so it surrounds you instead of sitting at a point. 100% is all diffuse.",
                    "Width" => "How far its left and right sides sit from its center. Also drag a side dot away from or toward the center.",
                    "Rotation" => "Turns the pair around its center, clockwise seen from above. Also drag the turn arrows, or Shift and the wheel over it.",
                    "Spatialize" => "Opens a stereo sound out into the room: what differs between its left and right goes, delayed and decorrelated, to the surround and height speakers, and what the sides share is fed to the center.",
                    "LFE send" => "Also sends it to the low-frequency (subwoofer) channel, filtered to 20 to 120 Hz. For kick, bass, booms. Layouts without that channel (2.0) leave it out.",
                    _ => return None,
                }
            }
        };
        Some(words.into())
    }

    /// A press in the panel. False when it is not in it.
    pub(crate) fn space_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) || at.y < rect.min.y + 24.0 {
            return false;
        }
        let room = self.room_now();
        let form = self.space_form(rect, &room);
        if let (Some(act), Some(from)) = (form.hit(at), form.under(at)) {
            let layouts = |what: &str| {
                let row = |l: &&str| {
                    let name = layout_name(l).unwrap_or(l).to_string();
                    (name, format!("{what}:{l}"))
                };
                LAYOUTS.iter().map(row).collect()
            };
            match act.as_str() {
                "offer" => self.small.list = Some((ID, from, layouts("offered"))),
                "layout" => self.small.list = Some((ID, from, layouts("use"))),
                "listen" => {
                    let rows = LISTEN.map(|l| (l.1.to_string(), format!("hear:{}", l.0)));
                    self.small.list = Some((ID, from, rows.to_vec()));
                }
                _ => self.space_act(&act, w, h),
            }
            return true;
        }
        if room.space.is_none() {
            return true;
        }
        let p = places(rect);
        let picked = self.space_picked();
        if let Some(s) = room.sources.iter().find(|s| Some(s.key) == picked) {
            let slot = fader_boxes(p.side, s.stereo)
                .into_iter()
                .find(|b| b.1.contains(at));
            if let Some((n, b)) = slot {
                // The slot jumps to the press; the cap keeps where it is held.
                let d = &FADERS[n];
                let cap = cap_x(b, d, d.get(&s.pos));
                let mut now = s.pos;
                if (at.x - cap).abs() > 7.0 {
                    d.set(&mut now, value_at(b, d, at.x));
                }
                self.space.drag = Some(Drag {
                    source: s.clone(),
                    grab: Grab::Fader(n, d.get(&now), at.x),
                    now,
                });
                return true;
            }
        }
        if let Some((i, grab)) = grab_at(p.room, &room.sources, picked, at) {
            let s = room.sources[i].clone();
            self.pick_source(s.key);
            self.space.drag = Some(Drag {
                now: s.pos,
                source: s,
                grab,
            });
        }
        true
    }

    fn pick_source(&mut self, key: Key) {
        match key {
            Key::Track(i) => {
                self.space.bus = None;
                self.selected_track = Some(i);
            }
            Key::Bus(b) => self.space.bus = Some(b),
        }
    }

    /// The pointer moved while something of the panel is held. False when nothing is.
    pub(crate) fn space_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        let free = self.alt || !self.space.snap;
        let fine = self.ctrl;
        let Some(layout) = self.room_now().space.map(|s| s.0) else {
            return false;
        };
        let p = places(rect);
        let Some(d) = &mut self.space.drag else {
            return false;
        };
        let start = d.source.pos;
        let q = at - p.room.min;
        let (x, y) = from_view(f64::from(q.x), f64::from(q.y), f64::from(p.room.width()));
        let mut now = start;
        match d.grab {
            Grab::Move(dx, dy) => {
                (now.x, now.y) = (x - dx, y - dy);
                if !free {
                    let spots: Vec<(f64, f64)> =
                        speaker_spots(&layout).iter().map(|s| (s.x, s.y)).collect();
                    (now.x, now.y) = snap_spot(now.x, now.y, &spots, SNAP_TOL);
                }
            }
            Grab::Turn(from) => {
                let turned = wrap_deg(start.rotation + angle_of(start.x, start.y, x, y) - from);
                now.rotation = if free { turned } else { snap_angle(turned) };
            }
            Grab::Side(right) => {
                let wide = (x - start.x).hypot(y - start.y).min(1.0);
                let step = (wide * 4.0).round() / 4.0;
                let near = !free && (step - wide).abs() <= 0.04;
                now.width = if near { step } else { wide };
                if self.alt {
                    let toward = angle_of(start.x, start.y, x, y);
                    let turned = if right {
                        toward
                    } else {
                        wrap_deg(toward + 180.0)
                    };
                    now.rotation = turned.round();
                }
            }
            Grab::Fader(n, was, from) => {
                let f = &FADERS[n];
                let wide = p.side.width().max(1.0);
                let by = f64::from((at.x - from) / wide) * (f.max - f.min);
                now = d.now;
                f.set(&mut now, was + if fine { by * 0.1 } else { by });
            }
        }
        d.now = tidy(Some(&now));
        true
    }

    pub(crate) fn space_released(&mut self) {
        if let Some(d) = self.space.drag.take() {
            self.put_source(&d.source, d.now);
        }
    }

    /// A double press on a fader puts it back. False when it is not on one.
    pub(crate) fn space_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) {
            return false;
        }
        self.space.drag = None;
        let room = self.room_now();
        let picked = self.space_picked();
        let own = room.sources.iter().find(|s| Some(s.key) == picked);
        let Some(s) = own.filter(|_| room.space.is_some()) else {
            return false;
        };
        let boxes = fader_boxes(places(rect).side, s.stereo);
        let Some((n, _)) = boxes.into_iter().find(|b| b.1.contains(at)) else {
            return false;
        };
        let mut now = s.pos;
        FADERS[n].set(&mut now, FADERS[n].origin);
        self.put_source(s, now);
        true
    }

    fn put_source(&mut self, s: &Source, now: SpacePos) {
        if now == s.pos {
            return;
        }
        let (op, label) = match s.key {
            Key::Track(_) => ("set_track", "Move Track in Space"),
            Key::Bus(_) => ("set_bus", "Move Bus in Space"),
        };
        let picked = (self.selected_track, self.space.bus);
        self.run_ops_said(label, "Nothing moved.", |doc, _| {
            // A track made in this window has an id only from here on.
            let id = match s.key {
                Key::Track(i) => doc.tracks.get(i).map(|t| t.id.to_string()),
                Key::Bus(_) => Some(s.id.clone()),
            };
            let id = id.ok_or("The track is gone.")?;
            Ok(vec![
                json!({ "op": op, "id": id, "changes": { "space": now } }),
            ])
        });
        (self.selected_track, self.space.bus) = picked;
    }

    /// The wheel over a dot raises or lowers it, with Shift it turns a pair; over a fader it steps
    /// it. False when it is over neither.
    pub(crate) fn space_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) -> bool {
        let rect = self.dock.rect(w, h, ID);
        if !rect.contains(at) {
            return false;
        }
        let room = self.room_now();
        if room.space.is_none() {
            return true;
        }
        let up = if lines > 0.0 { 1.0 } else { -1.0 };
        let p = places(rect);
        let picked = self.space_picked();
        let own = room.sources.iter().find(|s| Some(s.key) == picked);
        let slot = own.and_then(|s| {
            let all = fader_boxes(p.side, s.stereo);
            let hit = all.into_iter().find(|b| b.1.contains(at))?;
            Some((s.clone(), hit.0))
        });
        if let Some((s, n)) = slot {
            let mut now = s.pos;
            let f = &FADERS[n];
            f.set(
                &mut now,
                f.get(&s.pos) + up * f.step * if self.shift { 10.0 } else { 1.0 },
            );
            self.put_source(&s, now);
        } else if let Some((i, _)) = grab_at(p.room, &room.sources, picked, at) {
            let s = room.sources[i].clone();
            self.pick_source(s.key);
            let mut now = s.pos;
            if self.shift && s.stereo {
                now.rotation = wrap_deg(now.rotation + 5.0 * up);
            } else {
                now.z += 0.05 * up;
            }
            self.put_source(&s, tidy(Some(&now)));
        }
        true
    }

    pub(crate) fn space_act(&mut self, act: &str, w: f32, h: f32) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let (layout, listen) = self
            .room_now()
            .space
            .unwrap_or_else(|| (self.space.layout.clone(), "stereo".into()));
        let mut set = |space: Value, label: &'static str| {
            let keep = self.selected_track;
            self.run_ops_said(label, "Nothing changed.", |_, _| {
                Ok(vec![json!({ "op": "set_space", "space": space })])
            });
            self.selected_track = keep;
        };
        let room = |layout: &str, listen: &str| json!({ "layout": layout, "listen": listen });
        match what {
            "offered" => self.space.layout = rest.into(),
            "make" => set(room(&layout, "stereo"), "Make 3D Space Session"),
            "use" => set(room(rest, &listen), "Speaker Layout"),
            "hear" => set(room(&layout, rest), "Listen To 3D Space"),
            "stereo" => set(Value::Null, "Make Stereo Session"),
            "export" => self.choose("File > Export > Session Mixdown...", w, h),
            "snap" => {
                self.space.snap = !self.space.snap;
                let on = self.space.snap;
                self.save_preference(APP, |v| v["spaceSnap"] = on.into());
            }
            "home" => {
                let picked = self.space_picked();
                let room = self.room_now();
                if let Some(s) = room.sources.iter().find(|s| Some(s.key) == picked) {
                    let mut now = tidy(None);
                    now.lfe = s.pos.lfe;
                    self.put_source(s, now);
                }
            }
            _ => {}
        }
    }
}

/// The faders a source has, each with its box.
fn fader_boxes(side: Rect, stereo: bool) -> Vec<(usize, Rect)> {
    let shown = (0..FADERS.len()).filter(|n| stereo || !FADERS[*n].stereo);
    shown
        .enumerate()
        .map(|(k, n)| {
            let y = side.min.y + 24.0 + k as f32 * 34.0;
            (n, r(side.min.x, y, side.max.x, y + 31.0))
        })
        .collect()
}

fn cap_x(b: Rect, d: &Fader, v: f64) -> f32 {
    b.min.x + ((v - d.min) / (d.max - d.min)) as f32 * b.width()
}

fn value_at(b: Rect, d: &Fader, x: f32) -> f64 {
    d.min + f64::from(((x - b.min.x) / b.width()).clamp(0.0, 1.0)) * (d.max - d.min)
}

pub(crate) fn draw(p: &P, w: f32, h: f32, view: &View) {
    let rect = view.dock.rect(w, h, ID);
    if rect == crate::dock::HIDDEN {
        return;
    }
    p.rect(rect, SURFACE_1);
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(rect));
    let p = &P { p: &inside };
    let now = view.room_now();
    // The form paints the panel, so the room goes on top of it.
    view.space_form(rect, &now).draw(p, rect);
    if let Some((layout, _)) = &now.space {
        let at = places(rect);
        let picked = view.space_picked();
        draw_room(p, at.room, &speaker_spots(layout));
        for s in &now.sources {
            draw_source(p, at.room, s, Some(s.key) == picked);
        }
        if let Some(s) = now.sources.iter().find(|s| Some(s.key) == picked) {
            for (n, b) in fader_boxes(at.side, s.stereo) {
                draw_fader(p, b, &FADERS[n], FADERS[n].get(&s.pos));
            }
        }
    }
}

fn draw_room(p: &P, room: Rect, spots: &[SpeakerSpot]) {
    let u = unit(room);
    let walls = Rect::from_two_pos(seen(room, -1.0, 1.0), seen(room, 1.0, -1.0));
    let mid = walls.center();
    p.p.rect_filled(walls, 6.0, SURFACE_0);
    p.outline_round(walls, BORDER_STRONG, 6.0);
    for k in [0.33, 0.66, 1.0] {
        let ring = Stroke::new(1.0, BORDER.gamma_multiply(0.6));
        p.p.circle_stroke(mid, walls.width() / 2.0 * k, ring);
    }
    p.vline(mid.x, walls.min.y, walls.max.y, BORDER.gamma_multiply(0.6));
    p.hline(mid.y, walls.min.x, walls.max.x, BORDER.gamma_multiply(0.6));
    p.text_center(mid.x, walls.min.y - 30.0, "FRONT", 10.0, TEXT_FAINT);
    // The listener, facing front.
    let head = [
        vec2(-5.0, -u * 1.2),
        vec2(0.0, -u * 1.9),
        vec2(5.0, -u * 1.2),
    ];
    let nose = head.iter().map(|d| mid + *d).collect();
    p.p.add(Shape::convex_polygon(nose, SURFACE_3, Stroke::NONE));
    for x in [-1.35, 1.35] {
        p.p.circle_filled(mid + vec2(u * x, 0.0), u * 0.45, SURFACE_3);
    }
    p.p.circle(mid, u * 1.3, SURFACE_3, Stroke::new(1.0, BORDER_STRONG));
    for s in spots {
        let at = seen(room, s.x, s.y);
        if s.z > 0.0 {
            let toward = |v: f64| -(v.signum() * f64::from(v != 0.0)) as f32;
            let at = at + vec2(toward(s.x), -toward(s.y)) * u * 2.4;
            diamond(p, at, u * 1.1, SURFACE_2, BORDER_STRONG);
            let below = s.y > 0.0;
            let y = at.y + if below { u * 2.3 } else { -u * 2.0 };
            p.text_center(at.x, y, s.name, 9.0, TEXT_FAINT);
            continue;
        }
        let b = Rect::from_center_size(at, vec2(u * 2.0, u * 2.0));
        p.p.rect_filled(b, 3.0, SURFACE_2);
        p.outline_round(b, BORDER_STRONG, 3.0);
        p.p.circle_filled(at, u * 0.45, BORDER_STRONG);
        let (x, y) = (at.x, at.y);
        if s.y >= 0.99 {
            p.text_center(x, y - u - 8.0, s.name, 10.0, TEXT_DIM);
        } else if s.y <= -0.99 {
            p.text_center(x, y + u + 8.0, s.name, 10.0, TEXT_DIM);
        } else if s.x < 0.0 {
            p.text_right(x - u - 5.0, y, s.name, 10.0, TEXT_DIM);
        } else {
            p.text(x + u + 5.0, y, s.name, 10.0, TEXT_DIM);
        }
    }
}

fn diamond(p: &P, at: Pos2, half: f32, fill: Color32, edge: Color32) {
    let points = [
        vec2(0.0, -half),
        vec2(half, 0.0),
        vec2(0.0, half),
        vec2(-half, 0.0),
    ];
    let points = points.iter().map(|d| at + *d).collect();
    p.p.add(Shape::convex_polygon(points, fill, Stroke::new(1.0, edge)));
}

fn draw_source(p: &P, room: Rect, s: &Source, on: bool) {
    let u = unit(room);
    let big = dot(room, &s.pos);
    let mid = seen(room, s.pos.x, s.pos.y);
    let edge = if on { Color32::WHITE } else { GUTTER };
    let raised = s.pos.z > 0.02;
    if s.stereo {
        let ends = pair(room, &s.pos);
        let line = Stroke::new(if on { 2.0 } else { 1.0 }, s.colour);
        p.p.line_segment(ends, line);
        if on {
            for flip in [false, true] {
                draw_turn(p, mid, turn_middle(&s.pos, flip), u * 3.4, s.colour);
            }
        }
        for (at, name) in ends.into_iter().zip(["L", "R"]) {
            if raised {
                p.p.circle_stroke(at, big * 0.75 + 4.0, Stroke::new(1.0, s.colour));
            }
            p.p.circle(at, big * 0.75, s.colour, Stroke::new(1.0, edge));
            p.text_center(at.x, at.y, name, (u * 0.9).max(8.0), Color32::WHITE);
        }
        diamond(p, mid, u, s.colour, edge);
    } else {
        if raised {
            p.p.circle_stroke(mid, big + 4.0, Stroke::new(1.0, s.colour));
        }
        p.p.circle(mid, big, s.colour, Stroke::new(1.0, edge));
    }
    let high = (s.pos.z.abs() * 100.0).round();
    let tag = match s.pos.z {
        z if z > 0.02 => format!("{} \u{2191}{high}%", s.name),
        z if z < -0.02 => format!("{} \u{2193}{high}%", s.name),
        _ => s.name.clone(),
    };
    let tag = if s.pos.lfe > 0.0 {
        format!("{tag} \u{b7} LFE")
    } else {
        tag
    };
    let y = mid.y + big.max(u * 1.6) + u * 1.6;
    let wide = p.width(&tag, 10.0) + 12.0;
    let b = Rect::from_center_size(pos2(mid.x, y), vec2(wide, 14.0));
    p.p.rect_filled(b, 7.0, if on { SURFACE_3 } else { SURFACE_2 });
    p.text_center(mid.x, y, &tag, 10.0, if on { TEXT } else { TEXT_DIM });
}

/// A turn arrow: an arc with a head at each end.
fn draw_turn(p: &P, mid: Pos2, middle: f32, far: f32, colour: Color32) {
    let on = |t: f32| mid + vec2(t.cos(), t.sin()) * far;
    let steps = 14;
    let arc = (0..=steps)
        .map(|i| on(middle - TURN_SPAN + 2.0 * TURN_SPAN * i as f32 / steps as f32))
        .collect();
    p.p.add(Shape::line(arc, Stroke::new(2.0, colour)));
    for dir in [1.0, -1.0] {
        let t = middle + TURN_SPAN * dir;
        let (out, along) = (vec2(t.cos(), t.sin()), vec2(-t.sin(), t.cos()) * dir);
        let head = vec![on(t) + along * 5.0, on(t) + out * 4.0, on(t) - out * 4.0];
        p.p.add(Shape::convex_polygon(head, colour, Stroke::NONE));
    }
}

fn draw_fader(p: &P, b: Rect, d: &Fader, v: f64) {
    let y = b.min.y + 22.0;
    p.rect(r(b.min.x, y - 2.0, b.max.x, y + 2.0), GUTTER);
    let mark = cap_x(b, d, d.origin);
    p.vline(mark, y - 5.0, y + 5.0, BORDER_STRONG);
    let x = cap_x(b, d, v);
    p.rect(r(x.min(mark), y - 1.0, x.max(mark), y + 1.0), ACCENT_DIM);
    let cap = r(x - 5.0, y - 7.0, x + 5.0, y + 7.0);
    p.p.rect_filled(cap, 2.0, SURFACE_3);
    p.outline_round(cap, BORDER_STRONG, 2.0);
    p.vline(x, y - 5.0, y + 5.0, TEXT);
}
