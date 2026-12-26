// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The buttons in the corner left of the Multitrack ruler: what the track headers show (the mix or
//! the effects), following the playhead, stretch handles, snapping and a cue marker. Also the
//! effects view of a header, and stretching a clip by its handles or by its edge with Alt.

use egui::{pos2, Color32, Pos2, Rect, Shape, Stroke};

use crate::mixer::Who;
use crate::multitrack::{bus_number, DemoClip, Hit, Slot, BUS};
use crate::rows::What;
use crate::shell::{layout, r, Scene, View, P};
use crate::theme::*;

pub const ID: &str = "corner";
/// The height of a slot's row in the effects view of a header.
const SLOT: f32 = 17.0;
/// The size of a stretch handle, and the title it sits in.
const HANDLE: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Mix,
    Effects,
    Metronome,
    Follow,
    Handles,
    Snap,
    Cue,
}

/// Each button with its left edge and width from the panel's left, and its icon.
const BUTTONS: [(Button, f32, f32, &str); 7] = [
    (Button::Mix, 4.0, 22.0, "ep1"),
    (Button::Effects, 48.0, 22.0, "ep3"),
    // Only with Music Mode on.
    (Button::Metronome, 95.0, 22.0, "ep5"),
    (Button::Follow, 118.0, 21.5, "ep6"),
    (Button::Handles, 141.0, 22.0, "ep7"),
    (Button::Snap, 164.0, 22.0, "ep8"),
    (Button::Cue, 187.0, 22.0, "ep9"),
];

/// What the headers show and hold.
#[derive(Clone, Debug, Default)]
pub struct Corner {
    /// The headers show their Voice Chains.
    pub effects: bool,
    /// The slot being dragged: its track and number, and where it was pressed.
    pub slot: Option<(usize, usize, Pos2)>,
    /// The held clip edge stretches the clip.
    pub stretch: bool,
    /// The slot the open menu is for.
    menu: Option<(usize, usize)>,
}

/// The first two are at the left of the headers and the others at their right.
fn box_of(rect: Rect, b: (f32, f32)) -> Rect {
    let e = if b.0 > 90.0 {
        crate::multitrack::wider()
    } else {
        0.0
    };
    let (x, y) = (rect.min.x + b.0 + e, rect.min.y + 74.0);
    r(x, y + 2.0, x + b.1, y + 19.5)
}

pub(crate) fn draw(p: &P, rect: Rect, view: &View) {
    let c = &view.choices;
    for (what, x, w, icon) in BUTTONS {
        let on = match what {
            Button::Mix => !view.corner.effects,
            Button::Effects => view.corner.effects,
            Button::Metronome if !view.beat.music => continue,
            Button::Metronome => view.beat.on,
            Button::Follow => c.follow,
            Button::Handles => c.handles,
            Button::Snap => c.snap,
            Button::Cue => false,
        };
        let b = box_of(rect, (x, w));
        if on {
            p.outline_round(b, ACCENT, 3.0);
        }
        let ink = if on { TEXT } else { TEXT_DIM };
        if what == Button::Effects {
            let words = egui::TextFormat {
                font_id: egui::FontId::proportional(10.0),
                color: ink,
                italics: true,
                ..Default::default()
            };
            let words = egui::text::LayoutJob::single_section("fx".into(), words);
            let words = p.p.layout_job(words);
            p.p.galley(b.center() - words.size() / 2.0, words, ink);
            continue;
        }
        crate::icons::draw(p, icon, b.center().x, b.center().y, 13.0, ink);
        if what == Button::Follow && c.follow && c.smooth {
            p.text(b.max.x - 6.0, b.min.y + 4.0, "S", 8.0, TEXT);
        }
    }
    // Inputs and an equalizer in the headers are not in either interface yet.
    let off = TEXT_DIM.gamma_multiply(0.35);
    for (x, icon) in [(37.0, "ep2"), (84.0, "ep4")] {
        let y = rect.min.y + 85.0;
        crate::icons::draw(p, icon, rect.min.x + x, y, 13.0, off);
    }
}

/// How many slots' rows a header `high` pixels tall has room for.
fn room(high: f32) -> usize {
    ((high - 30.0) / SLOT).max(0.0) as usize
}

fn slot_box(x0: f32, y0: f32, n: usize) -> Rect {
    let y = y0 + 25.0 + n as f32 * SLOT;
    r(
        x0 + 14.0,
        y,
        x0 + 187.0 + crate::multitrack::wider(),
        y + SLOT - 1.0,
    )
}

/// The effects view of a header with this chain, whose row starts at `y0`.
pub(crate) fn effects(p: &P, x0: f32, y0: f32, high: f32, chain: &[Slot]) {
    let shown = room(high).min((chain.len() + 1).max(4));
    for n in 0..shown {
        let b = slot_box(x0, y0, n);
        p.rect(b, SURFACE_1);
        p.outline(b, BORDER);
        let mid = b.center().y;
        let slot = chain.get(n);
        if let Some(s) = slot {
            let on = if s.enabled { ACCENT } else { SURFACE_3 };
            p.p.circle(
                pos2(b.min.x + 8.0, mid),
                3.5,
                on,
                Stroke::new(1.0, BORDER_STRONG),
            );
        }
        p.text(b.min.x + 17.0, mid, &format!("{}", n + 1), 10.0, TEXT_FAINT);
        let name = slot.map(|s| crate::chain_panel::slot_label(&s.effect));
        let ink = if slot.is_some_and(|s| s.enabled) {
            TEXT
        } else {
            TEXT_DIM
        };
        let room = r(b.min.x + 31.0, b.min.y, b.max.x - 14.0, b.max.y);
        let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(room));
        P { p: &inside }.text(room.min.x, mid, name.as_deref().unwrap_or(""), 11.0, ink);
        p.text(b.max.x - 10.0, mid, "\u{203a}", 11.0, TEXT_DIM);
    }
}

/// The two triangles in the top corners of a clip that stretch it.
pub(crate) fn handles(p: &P, clip: Rect, k: &DemoClip) {
    if k.looped.is_some() || k.locked || clip.width() <= 26.0 {
        return;
    }
    let fill = if k.stretch.is_some() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(204)
    };
    for (x, dir) in [(clip.min.x + 1.0, 1.0), (clip.max.x - 1.0, -1.0)] {
        let y = clip.min.y;
        let corner = vec![pos2(x, y), pos2(x + dir * HANDLE, y), pos2(x, y + HANDLE)];
        let edge = Stroke::new(1.0, Color32::from_rgb(0x0e, 0x0e, 0x10));
        p.p.add(Shape::convex_polygon(corner, fill, edge));
    }
}

/// The height a header needs to show its sends, and where they start in it.
const TRACK_SENDS: (f32, f32) = (146.0, 115.0);
const BUS_SENDS: (f32, f32) = (116.0, 71.0);

/// The sends in the headers that are tall enough for them.
pub(crate) fn draw_sends(p: &P, w: f32, h: f32, view: &View) {
    let editor = layout(w, h).editor;
    let tl = view.timeline();
    let area = r(
        editor.min.x,
        editor.min.y + 96.0 + tl.head,
        editor.min.x + 188.0 + crate::multitrack::wider(),
        editor.max.y - 32.0,
    );
    for (who, y, room) in view.header_sends_at(w, h) {
        let clip = area.intersect(r(area.min.x, y, area.max.x, y + room));
        let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(clip));
        let n = view.mixer_routing(who).map_or(0, |r| r.sends.len());
        let (boxes, add) = crate::mixer::header_sends(editor.min.x, y, n);
        crate::mixer::send_rows(&P { p: &inside }, view, who, &boxes, add);
    }
}

impl View {
    /// Whether any header is tall enough to show its sends.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn headers_show_sends(&self) -> bool {
        let (w, h) = self.size;
        !self.header_sends_at(w, h).is_empty()
    }

    /// The headers that show their sends: whose they are, where they start and the room for them.
    fn header_sends_at(&self, w: f32, h: f32) -> Vec<(Who, f32, f32)> {
        if self.corner.effects || self.scene != Scene::Multitrack {
            return Vec::new();
        }
        let editor = layout(w, h).editor;
        let tl = self.timeline();
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let end = crate::rows::length(tracks, buses);
        let top = editor.min.y + 96.0 + tl.head - crate::multitrack::scrolled(editor, end, tl);
        let one = |p: crate::rows::Place| {
            let (who, (least, down)) = match p.what {
                What::Track(i) => (Who::Track(i), TRACK_SENDS),
                What::Bus(b) => (Who::Bus(b), BUS_SENDS),
                What::Auto(..) => return None,
            };
            let room = p.high - crate::rows::GAP - down - 8.0;
            (p.high >= least).then_some((who, top + p.top + down, room))
        };
        crate::rows::places(tracks, buses)
            .into_iter()
            .filter_map(one)
            .collect()
    }

    fn header_send_under(&self, w: f32, h: f32, at: Pos2) -> Option<(Who, Vec<[Rect; 5]>, Rect)> {
        let x0 = layout(w, h).editor.min.x;
        if at.x > x0 + 188.0 + crate::multitrack::wider() {
            return None;
        }
        let all = self.header_sends_at(w, h);
        let (who, y, _) = all
            .into_iter()
            .find(|(_, y, room)| at.y >= *y && at.y < y + room)?;
        let n = self.mixer_routing(who).map_or(0, |r| r.sends.len());
        let (boxes, add) = crate::mixer::header_sends(x0, y, n);
        Some((who, boxes, add))
    }

    /// A double press on a send's level in a header: back to 0 dB.
    pub(crate) fn corner_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some((who, boxes, _)) = self.header_send_under(w, h, at) else {
            return false;
        };
        let level = boxes.iter().position(|b| b[4].contains(at));
        if let Some(n) = level {
            self.send_to_zero(who, n);
        }
        level.is_some()
    }

    /// The chain of a track or bus, whichever tab the Voice Chain panel has in front.
    fn own_chain(&self, track: usize) -> &[Slot] {
        match bus_number(track) {
            Some(b) => self.master.buses.get(b).map_or(&[], |b| &b.chain),
            None => self.tracks.get(track).map_or(&[], |t| &t.chain),
        }
    }

    /// The track or bus whose row is at `at`, how far down it, and the row's height.
    fn row_spot(&self, w: f32, h: f32, at: Pos2) -> Option<(usize, f32, f32)> {
        let editor = layout(w, h).editor;
        let tl = self.timeline();
        let top = editor.min.y + 96.0 + tl.head;
        if self.scene != Scene::Multitrack || at.y < top || at.y >= editor.max.y - 32.0 {
            return None;
        }
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let end = crate::rows::length(tracks, buses);
        let from_top = at.y - top + crate::multitrack::scrolled(editor, end, tl);
        let (p, y) = crate::rows::at(tracks, buses, from_top)?;
        match p.what {
            What::Track(i) => Some((i, y, p.high)),
            What::Bus(b) => Some((BUS + b, y, p.high)),
            What::Auto(..) => None,
        }
    }

    /// The slot of a header's effects view under `at`.
    fn slot_spot(&self, w: f32, h: f32, at: Pos2) -> Option<(usize, usize, f32)> {
        if !self.corner.effects {
            return None;
        }
        let x = at.x - layout(w, h).editor.min.x;
        let (i, y, high) = self.row_spot(w, h, at)?;
        let n = ((y - 25.0) / SLOT).floor();
        let on = (14.0..187.0 + crate::multitrack::wider()).contains(&x)
            && n >= 0.0
            && (n as usize) < room(high);
        let folded = self.tracks.get(i).is_some_and(|t| t.row.folded);
        (on && !folded).then_some((i, n as usize, x))
    }

    /// A press on the Metronome track or the tempo strip.
    pub(crate) fn beat_pressed(&mut self, _w: f32, _h: f32, _at: Pos2) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        return self.tempo_pressed(_w, _h, _at);
        #[cfg(not(all(feature = "media", not(test))))]
        false
    }

    /// What a button over the headers is for.
    pub(crate) fn corner_hint(&self, editor: Rect, at: Pos2) -> Option<String> {
        let music = self.beat.music;
        let there = |b: &&(Button, f32, f32, &str)| {
            (music || b.0 != Button::Metronome) && box_of(editor, (b.1, b.2)).contains(at)
        };
        let words = match BUTTONS.iter().find(there)?.0 {
            Button::Mix => "Mix: volume, pan, mute, solo and arm, input, output and automation, with sends as the track gets taller",
            Button::Effects => "Effects: each track's Voice Chain in its header. Drag an effect to move it, or onto another track to copy it.",
            Button::Metronome => "Metronome: a click on every beat while playing and recording, on its own track at the top (never in an export)",
            Button::Follow => "Follow: whether the view moves with the playhead. Click for off, by the page, or smoothly.",
            Button::Handles => "Stretch Handles: each clip shows a triangle in its top corners; drag one to stretch the clip (no Alt needed)",
            Button::Snap => "Snapping: clips and selections snap to clips, the playhead and markers. Right-click to set how strongly.",
            Button::Cue => return Some(self.keyed("Add Cue Marker", "Add Cue Marker")),
        };
        Some(words.into())
    }

    pub(crate) fn corner_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        let editor = layout(w, h).editor;
        let music = self.beat.music;
        let hit = BUTTONS
            .iter()
            .filter(|b| music || b.0 != Button::Metronome)
            .find(|b| box_of(editor, (b.1, b.2)).contains(at));
        if let Some((what, ..)) = hit {
            self.corner_button(*what, w, h);
            return true;
        }
        if let Some((who, boxes, add)) = self.header_send_under(w, h, at) {
            if self.sends_pressed(who, &boxes, add, at) {
                return true;
            }
        }
        let Some((i, n, x)) = self.slot_spot(w, h, at) else {
            // The dials and lists of the mix view are not there now.
            let row =
                self.corner.effects && at.x < editor.min.x + 190.0 + crate::multitrack::wider();
            let on = self.row_spot(w, h, at);
            return row && on.is_some_and(|(_, y, high)| y > 24.0 && y < high - 9.0);
        };
        self.pick_owner(i);
        let chain = self.own_chain(i).to_vec();
        if n >= chain.len() {
            #[cfg(all(feature = "media", not(test)))]
            self.open_effects(false);
            return true;
        }
        if x < 30.0 {
            let mut chain = chain;
            chain[n].enabled = !chain[n].enabled;
            self.set_track_chain(i, chain);
        } else {
            self.corner.slot = Some((i, n, at));
        }
        true
    }

    /// The track or bus is the chosen one, with its own chain in the Voice Chain panel.
    pub(crate) fn pick_owner(&mut self, i: usize) {
        self.selected_bus = bus_number(i);
        self.selected_track = self.selected_bus.is_none().then_some(i);
        self.selected_clip = None;
        self.clip_scope = false;
    }

    /// The track or bus, and the row of its effects, under `at` in the headers' effects view.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn header_slot_at(&self, w: f32, h: f32, at: Pos2) -> Option<(usize, usize)> {
        self.slot_spot(w, h, at).map(|s| (s.0, s.1))
    }

    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn header_chain(&self, i: usize) -> Vec<Slot> {
        self.own_chain(i).to_vec()
    }

    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn set_header_chain(&mut self, i: usize, chain: Vec<Slot>) {
        self.set_track_chain(i, chain);
    }

    /// Off, then page by page, then smooth, then off again.
    pub(crate) fn next_follow(&mut self) {
        let c = &mut self.choices;
        (c.follow, c.smooth) = match (c.follow, c.smooth) {
            (false, _) => (true, false),
            (true, false) => (true, true),
            (true, true) => (false, false),
        };
        self.keep_choices(false);
    }

    fn corner_button(&mut self, what: Button, w: f32, h: f32) {
        match what {
            Button::Mix => self.corner.effects = false,
            Button::Effects => self.corner.effects = true,
            Button::Follow => self.next_follow(),
            Button::Metronome => {
                #[cfg(all(feature = "media", not(test)))]
                self.toggle_metronome();
            }
            Button::Handles => {
                self.choices.handles = !self.choices.handles;
                self.keep_choices(false);
            }
            Button::Snap => self.choose("Edit > Snapping > Snap On", w, h),
            Button::Cue => self.choose("Edit > Markers > Add Cue Marker", w, h),
        }
    }

    fn set_track_chain(&mut self, i: usize, after: Vec<Slot>) {
        let before = self.own_chain(i).to_vec();
        let levels = match bus_number(i) {
            Some(b) => self.master.buses[b].levels,
            None => self.tracks[i].levels,
        };
        self.preset_of.remove(&i);
        self.edit(crate::edits::Edit::Chain {
            track: i,
            clip: None,
            before,
            after,
            levels_before: levels,
            levels_after: levels,
            label: "Voice Chain",
        });
    }

    /// A right press on the corner or on a slot in a header: its menu.
    pub(crate) fn corner_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        let from = Rect::from_min_size(at, egui::vec2(190.0, 1.0));
        let snap = BUTTONS[5];
        if box_of(layout(w, h).editor, (snap.1, snap.2)).contains(at) {
            let rows = crate::choices::STRENGTHS.map(|(name, px)| {
                let mark = if self.choices.px == px {
                    "\u{2713} "
                } else {
                    ""
                };
                (
                    format!("{mark}{name}"),
                    format!("do:Edit > Snapping > {name}"),
                )
            });
            self.small.list = Some((ID, from, rows.to_vec()));
            return true;
        }
        let Some((i, n, _)) = self.slot_spot(w, h, at) else {
            return false;
        };
        self.pick_owner(i);
        self.corner.menu = Some((i, n));
        let row = |l: &str, a: &str| (l.to_string(), a.to_string());
        let rows = match self.own_chain(i).get(n) {
            None => vec![row("Add Effect...", "add")],
            Some(s) => vec![
                row("Edit Effect", "open"),
                row(if s.enabled { "Bypass" } else { "Turn On" }, "onoff"),
                row("Remove Effect", "remove"),
            ],
        };
        self.small.list = Some((ID, from, rows));
        true
    }

    pub(crate) fn corner_act(&mut self, act: &str, w: f32, h: f32) {
        if let Some(path) = act.strip_prefix("do:") {
            return self.choose(path, w, h);
        }
        let Some((i, n)) = self.corner.menu.take() else {
            return;
        };
        self.clip_scope = false;
        let mut chain = self.own_chain(i).to_vec();
        match act {
            "add" => {
                #[cfg(all(feature = "media", not(test)))]
                self.open_effects(false);
            }
            "open" => {
                #[cfg(all(feature = "media", not(test)))]
                self.open_slot_settings(i, n);
            }
            "onoff" if n < chain.len() => {
                chain[n].enabled = !chain[n].enabled;
                self.set_track_chain(i, chain);
            }
            "remove" if n < chain.len() => {
                chain.remove(n);
                self.set_track_chain(i, chain);
            }
            _ => {}
        }
    }

    /// A slot is let go: on its own row it opens, on another it goes there, and on another track
    /// it is copied there with its settings.
    pub(crate) fn corner_released(&mut self, w: f32, h: f32, at: Pos2) {
        self.corner.stretch = false;
        let Some((i, n, from)) = self.corner.slot.take() else {
            return;
        };
        let to = self.slot_spot(w, h, at);
        if from.distance(at) < 4.0 {
            #[cfg(all(feature = "media", not(test)))]
            self.open_slot_settings(i, n);
            return;
        }
        let Some((k, m, _)) = to else { return };
        let Some(mut slot) = self.own_chain(i).get(n).cloned() else {
            return;
        };
        let mut chain = self.own_chain(k).to_vec();
        if k == i {
            chain.remove(n);
        } else {
            slot.id = Default::default();
        }
        chain.insert(m.min(chain.len()), slot);
        if k != i || m != n {
            self.set_track_chain(k, chain);
        }
    }

    /// A press on a clip's edge that stretches it: its handle, or the edge with Alt held.
    pub(crate) fn stretch_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        use crate::multitrack::Zone;
        let editor = layout(w, h).editor;
        let tl = self.timeline();
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let mut found = None;
        if self.choices.handles {
            if let (Hit::Clip(i, j), Some((_, y, _))) = (
                crate::multitrack::hit(editor, tracks, buses, tl, at),
                self.row_spot(w, h, at),
            ) {
                let k = &tracks[i].clips[j];
                let lane_x = editor.max.x - 14.0 - crate::multitrack::lane_width(editor);
                let (a, b) = (tl.x(lane_x, k.start), tl.x(lane_x, k.start + k.length));
                if y <= crate::clip_draw::TITLE + 1.0 && b - a > 2.0 * HANDLE + 4.0 {
                    if at.x - a <= HANDLE {
                        found = Some((i, j, Zone::Start));
                    } else if b - at.x <= HANDLE {
                        found = Some((i, j, Zone::End));
                    }
                }
            }
        }
        if found.is_none() && self.alt {
            let edge = crate::multitrack::zone(editor, tracks, buses, tl, at);
            found = edge.filter(|z| matches!(z.2, Zone::Start | Zone::End));
        }
        let Some((i, j, z)) = found else {
            return false;
        };
        let k = self.tracks[i].clips[j].clone();
        if k.locked || k.looped.is_some() {
            return false;
        }
        self.selected_track = Some(i);
        self.selected_clip = Some((i, j));
        self.zone_drag = Some((i, j, k, z));
        self.corner.stretch = true;
        true
    }

    /// Clip `j` of track `i`, which was `before`, stretched so the held edge is at time `t`.
    pub(crate) fn stretch_clip_to(
        &mut self,
        i: usize,
        j: usize,
        before: &DemoClip,
        start: bool,
        t: f32,
    ) {
        let end = before.start + before.length;
        let long = if start { end - t } else { t - before.start }.max(0.01);
        let mut s = crate::small_panels::Settings::of(before);
        s.percent = (s.percent * f64::from(long / before.length)).clamp(25.0, 400.0);
        if s.mode == 0 {
            s.mode = 1;
        }
        let mut c = before.clone();
        s.give(&mut c);
        if start {
            c.start = (end - c.length).max(0.0);
        }
        if let Some(k) = self.tracks.get_mut(i).and_then(|t| t.clips.get_mut(j)) {
            *k = c;
        }
    }
}
