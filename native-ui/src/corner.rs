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
    /// The effect being dragged: its track, its place in the chain, and where it was pressed.
    pub slot: Option<(usize, usize, Pos2)>,
    /// The held clip edge stretches the clip.
    pub stretch: bool,
    /// The track and numbered slot the open menu is for.
    pub(crate) menu: Option<(usize, usize)>,
    /// How far the slots of a header are scrolled, and the header whose bar is held.
    pub(crate) rolled: std::collections::BTreeMap<usize, f32>,
    pub(crate) rolling: Option<usize>,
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
        editor.max.y - crate::transport_bar::high(editor.width()),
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
    pub(crate) fn own_chain(&self, track: usize) -> &[Slot] {
        match bus_number(track) {
            Some(b) => self.master.buses.get(b).map_or(&[], |b| &b.chain),
            None => self.tracks.get(track).map_or(&[], |t| &t.chain),
        }
    }

    /// The track or bus whose row is at `at`, how far down it, and the row's height.
    pub(crate) fn row_spot(&self, w: f32, h: f32, at: Pos2) -> Option<(usize, f32, f32)> {
        let editor = layout(w, h).editor;
        let tl = self.timeline();
        let top = editor.min.y + 96.0 + tl.head;
        if self.scene != Scene::Multitrack
            || at.y < top
            || at.y >= editor.max.y - crate::transport_bar::high(editor.width())
        {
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
        self.head_fx_pressed(w, h, at)
    }

    /// The track or bus is the chosen one, with its own chain in the Voice Chain panel.
    pub(crate) fn pick_owner(&mut self, i: usize) {
        self.selected_bus = bus_number(i);
        self.selected_track = self.selected_bus.is_none().then_some(i);
        self.selected_clip = None;
        self.clip_scope = false;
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

    pub(crate) fn set_track_chain(&mut self, i: usize, after: Vec<Slot>, label: &'static str) {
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
            label,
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
                    format!("{mark}{}", name.trim_start_matches("Strength: ")),
                    format!("do:Edit > Snapping > {name}"),
                )
            });
            self.small.list = Some((ID, from, rows.to_vec()));
            return true;
        }
        self.head_fx_menu(w, h, at)
    }

    pub(crate) fn corner_act(&mut self, act: &str, w: f32, h: f32) {
        if let Some(path) = act.strip_prefix("do:") {
            return self.choose(path, w, h);
        }
        self.head_fx_act(act);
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
