// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What a press and a drag do over the Multitrack lanes with each tool: moving clips (over tracks
//! too, and as copies with Alt), the Razor, slipping the sound inside a clip, selecting time, a box
//! that picks clips, the space between two clips, sliding the view, and the pointer's shape. The
//! same rules as the web page.

use crate::multitrack::{header_w, hit, time_at, DemoClip, DemoTrack, Hit, Zone};
use crate::rows::What;
use crate::shell::{layout, Scene, View, P};
use egui::{pos2, vec2, Color32, CursorIcon, Pos2, Rect, Shape, Stroke};

/// The tools of the strip, by their place in it.
pub const MOVE: usize = 2;
pub const RAZOR: usize = 3;
pub const SLIP: usize = 4;
pub const TIME: usize = 5;

/// How far the pointer goes before a press is a drag, in pixels.
const FAR: f32 = 3.0;
/// How near a border of the time selection picks it up.
const GRAB: f32 = 5.0;

/// What is held.
#[derive(Clone, Debug)]
pub enum Hold {
    /// The sound inside a clip.
    Slip {
        at: (usize, usize),
        before: Box<DemoClip>,
    },
    /// Time, from `anchor`. `fixed` when a border of the selection was picked up.
    Range { anchor: f32, fixed: bool },
    /// A box from this time and height (from the first track's top), with what was picked before.
    Pick {
        time: f32,
        y: f32,
        keep: Vec<(usize, usize)>,
    },
    /// Clips, the one under the pointer first, and how many tracks down they are.
    Clips {
        from: Vec<(usize, usize)>,
        rows: i32,
    },
}

/// A press over the lanes and what became of it.
#[derive(Clone, Copy, Debug)]
pub struct Press {
    pub at: Pos2,
    /// The time under it.
    pub time: f32,
    /// It went far enough to be a drag.
    pub moved: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LaneTools {
    pub press: Option<Press>,
    pub hold: Option<Hold>,
    /// What to say beside the pointer.
    pub tip: Option<String>,
    /// A place in the empty space between two clips, which Delete closes.
    pub gap: Option<(usize, f32)>,
    /// The tracks before a drag that changes several clips.
    pub before: Option<Vec<DemoTrack>>,
    /// The held clip went to another band of an unfolded track.
    restacked: bool,
    /// The middle button slides the view: where it went down, and the view then.
    slide: Option<(Pos2, f32, f32)>,
}

/// The empty space around `at` on a track, between the clips on either side.
pub fn gap_at(t: &DemoTrack, at: f32) -> Option<(f32, f32)> {
    let (mut from, mut to) = (0.0f32, f32::INFINITY);
    for k in &t.clips {
        let end = k.start + k.length;
        if at >= k.start && at < end {
            return None;
        }
        if end <= at {
            from = from.max(end);
        } else {
            to = to.min(k.start);
        }
    }
    (to.is_finite() && to > from).then_some((from, to))
}

/// How fast the view moves with the pointer at `at` near an end, in pixels a step.
fn pull(at: f32, low: f32, high: f32, band: f32, most: f32, by: f32) -> f32 {
    if at > high - band {
        most.min(by + (at - (high - band)) / 3.0)
    } else if at < low + band {
        -most.min(by + (low + band - at) / 3.0)
    } else {
        0.0
    }
}

impl View {
    pub(crate) fn in_lanes(&self, w: f32, h: f32, at: Pos2) -> bool {
        self.lanes_rect(w, h).contains(at)
    }

    /// A fade's handle moved up or down bends the fade. Only across does it change the length.
    pub(crate) fn bend_fade(&mut self, i: usize, j: usize, was: &DemoClip, zone: Zone, at: Pos2) {
        let Some(p) = self.lane.press else {
            return;
        };
        let look = &mut self.tracks[i].clips[j].look;
        let (name, fade, was) = if zone == Zone::FadeIn {
            ("Fade in", &mut look.fade_in, &was.look.fade_in)
        } else {
            ("Fade out", &mut look.fade_out, &was.look.fade_out)
        };
        if (at.x - p.at.x).abs() < FAR {
            fade.length = was.length;
        }
        let bend = ((was.curve - (at.y - p.at.y) / 80.0) * 100.0).round() / 100.0;
        let bend = bend.clamp(-1.0, 1.0);
        let bend = if bend.abs() < 0.02 { 0.0 } else { bend };
        fade.curve = if fade.length > 0.0 { bend } else { was.curve };
        self.lane.tip = Some(format!(
            "{name} {:.2} s, skew {}{}",
            fade.length,
            if bend > 0.0 { "+" } else { "" },
            (bend * 100.0).round()
        ));
    }

    /// The edge or fade that was dragged is let go: one step, with every clip that came along and
    /// the crossfades it made.
    pub(crate) fn trim_released(&mut self, i: usize, j: usize, before: DemoClip, zone: Zone) {
        let all = self.lane.before.take();
        let edge = matches!(zone, Zone::Start | Zone::End) && !self.corner.stretch;
        let Some(all) = all.filter(|_| edge) else {
            self.commit_clip(i, j, before, zone);
            return;
        };
        let several = self.trims_several((i, j));
        let mut after = self.tracks.clone();
        let touched = if several {
            self.chosen_clips()
        } else {
            vec![(i, j)]
        };
        let mut n = 0;
        for (i, j) in touched {
            if after[i].clips[j] == all[i].clips[j] {
                continue;
            }
            n += 1;
            if self.choices.crossfade {
                crate::choices::crossfade(all.get(i), &mut after[i], j);
            }
        }
        if n < 2 && after == self.tracks {
            self.commit_clip(i, j, before, zone);
            return;
        }
        self.tracks = all;
        let label = if n > 1 {
            crate::fx_line::kept(format!("Trim {n} Clips"))
        } else {
            "Trim Clip"
        };
        self.arrange(label, after);
    }

    /// The lanes, without the ruler over them and the bar under them.
    pub(crate) fn lanes_rect(&self, w: f32, h: f32) -> Rect {
        let e = layout(w, h).editor;
        let top = e.min.y + 96.0 + self.timeline().head;
        Rect::from_min_max(
            pos2(e.min.x + header_w(), top),
            pos2(
                e.max.x - 14.0,
                e.max.y - crate::transport_bar::high(e.width()),
            ),
        )
    }

    fn lane_hit(&self, w: f32, h: f32, at: Pos2) -> Hit {
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        hit(layout(w, h).editor, tracks, buses, self.timeline(), at)
    }

    /// The time under the pointer.
    fn lane_time(&self, w: f32, h: f32, at: Pos2) -> f32 {
        time_at(layout(w, h).editor, self.mt_view, at.x)
    }

    /// Where the first track's top is on the screen.
    pub(crate) fn rows_top(&self, w: f32, h: f32) -> f32 {
        let e = layout(w, h).editor;
        let tl = self.timeline();
        let long = crate::rows::length(&self.tracks, &self.master.buses);
        e.min.y + 96.0 + tl.head - crate::multitrack::scrolled(e, long, tl)
    }

    /// The button went down over the lanes: what the tool does before anything of a clip is tried.
    /// True when it took the press.
    pub(crate) fn tool_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        self.lane = LaneTools {
            press: Some(Press {
                at,
                time: self.lane_time(w, h, at),
                moved: false,
            }),
            ..Default::default()
        };
        if !self.lanes_rect(w, h).contains(at) {
            return false;
        }
        let under = self.lane_hit(w, h, at);
        let clip = matches!(under, Hit::Clip(..));
        match self.tool {
            TIME if clip => {
                if self.chip_pressed(w, h, at) {
                    return true;
                }
                if let Hit::Clip(i, _) = under {
                    self.selected_track = Some(i);
                    self.selected_clip = None;
                }
                self.range_from(w, h, at);
                true
            }
            RAZOR if clip || self.shift => {
                if clip && self.chip_pressed(w, h, at) {
                    return true;
                }
                self.razor(w, h, at);
                true
            }
            _ => false,
        }
    }

    /// The Slip tool on a clip, away from its handles.
    pub(crate) fn slip_pressed(&mut self, at: (usize, usize)) -> bool {
        if self.tool != SLIP {
            return false;
        }
        let Some(k) = self.tracks.get(at.0).and_then(|t| t.clips.get(at.1)) else {
            return false;
        };
        if !k.locked {
            self.lane.hold = Some(Hold::Slip {
                at,
                before: Box::new(k.clone()),
            });
        }
        self.selected_track = Some(at.0);
        if !self.chosen_clips().contains(&at) {
            self.selected_clip = Some(at);
        }
        true
    }

    /// A press on empty space in the lanes: a box with the Move tool, time with the others.
    pub(crate) fn empty_pressed(&mut self, w: f32, h: f32, at: Pos2) {
        if self.tool != MOVE {
            self.range_from(w, h, at);
            return;
        }
        let keep = if self.shift {
            self.chosen_clips()
        } else {
            Vec::new()
        };
        self.lane.hold = Some(Hold::Pick {
            time: self.lane_time(w, h, at),
            y: at.y - self.rows_top(w, h),
            keep,
        });
    }

    /// A double press on the space between two clips picks it, so that Delete closes it.
    pub(crate) fn gap_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Hit::Lane(i) = self.lane_hit(w, h, at) else {
            return false;
        };
        let t = self.lane_time(w, h, at);
        if self.tool != MOVE || self.tracks.get(i).and_then(|k| gap_at(k, t)).is_none() {
            return false;
        }
        self.lane.hold = None;
        self.selected_clip = None;
        self.selected_track = Some(i);
        self.lane.gap = Some((i, t));
        self.chosen = Some("Press Delete to close this gap.".into());
        true
    }

    fn range_from(&mut self, w: f32, h: f32, at: Pos2) {
        let t = self.lane_time(w, h, at).max(0.0);
        let near = |x: f32| (x - t).abs() * self.mt_view.pps;
        // A press on a border of the selection picks that border up; the other one stays put.
        let held = self
            .mt_selection
            .filter(|(a, b)| !self.shift && b > a && near(*a).min(near(*b)) <= GRAB)
            .map(|(a, b)| if near(a) <= near(b) { b } else { a });
        let snapped = self.snapped(w, h, t, &[], None).unwrap_or(t);
        self.lane.hold = Some(Hold::Range {
            anchor: held.unwrap_or(snapped),
            fixed: held.is_some(),
        });
        if let (Some(_), Some(p)) = (held, &mut self.lane.press) {
            p.moved = true;
        }
    }

    /// Cuts the clip under the pointer, every picked clip with it, or with Shift every clip there.
    fn razor(&mut self, w: f32, h: f32, at: Pos2) {
        let t = self.razor_time(w, h, at);
        let under = self.lane_hit(w, h, at);
        let chosen = self.chosen_clips();
        let mut cut: Vec<(usize, usize)> = Vec::new();
        let mut label = "Razor Split";
        if self.shift {
            label = "Split All Tracks";
            for (i, track) in self.tracks.iter().enumerate() {
                cut.extend((0..track.clips.len()).map(|j| (i, j)));
            }
        } else if let Hit::Clip(i, j) = under {
            cut.push((i, j));
            if chosen.len() > 1 && chosen.contains(&(i, j)) {
                label = "Razor Split Selected";
                cut = chosen;
            }
        }
        cut.retain(|(i, j)| {
            let k = &self.tracks[*i].clips[*j];
            !k.locked && crate::edits::can_split(k, t)
        });
        if cut.is_empty() {
            return;
        }
        cut.sort_unstable();
        let mut after = self.tracks.clone();
        // From the last, so the places of the others stay.
        for (i, j) in cut.into_iter().rev() {
            let (a, b) = crate::edits::split(&after[i].clips[j], t);
            after[i].clips[j] = a;
            after[i].clips.insert(j + 1, b);
        }
        self.arrange(label, after);
    }

    /// Where the Razor cuts: on what is near, unless Alt is held.
    fn razor_time(&self, w: f32, h: f32, at: Pos2) -> f32 {
        let t = self.lane_time(w, h, at);
        if self.alt {
            return t;
        }
        self.snapped_any(w, h, t, &[], None).unwrap_or(t)
    }

    /// Shift and a click on a clip: every clip of its track from the nearest picked one to it.
    pub(crate) fn pick_to(&mut self, at: (usize, usize)) -> bool {
        if !self.shift {
            return false;
        }
        let starts: Vec<f32> = self.tracks[at.0].clips.iter().map(|k| k.start).collect();
        let to = starts[at.1];
        let mut now = self.chosen_clips();
        let near = now
            .iter()
            .filter(|c| c.0 == at.0)
            .map(|c| starts[c.1])
            .min_by(|a, b| (a - to).abs().total_cmp(&(b - to).abs()));
        let Some(near) = near else {
            return false;
        };
        for (j, s) in starts.iter().enumerate() {
            let inside = *s >= near.min(to) && *s <= near.max(to);
            if inside && !now.contains(&(at.0, j)) {
                now.push((at.0, j));
            }
        }
        self.choose_clips(&now);
        true
    }

    /// The clips are picked up by the one at `at`.
    pub(crate) fn hold_clips(&mut self, at: (usize, usize)) {
        let mut from = self.chosen_clips();
        from.retain(|c| *c != at && !self.tracks[c.0].clips[c.1].locked);
        from.insert(0, at);
        self.lane.before = Some(self.tracks.clone());
        self.lane.hold = Some(Hold::Clips { from, rows: 0 });
    }

    /// The pointer moved with something held. True when the lanes had it.
    pub(crate) fn lane_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(p) = &mut self.lane.press else {
            return false;
        };
        p.moved |= (at - p.at).length() >= FAR;
        let p = *p;
        // A press that has not gone anywhere is still a click, for edges and fades too.
        if self.zone_drag.is_some() && !p.moved {
            return true;
        }
        let Some(hold) = self.lane.hold.clone() else {
            return false;
        };
        if !p.moved {
            return true;
        }
        let t = self.lane_time(w, h, at);
        match hold {
            Hold::Slip { at: (i, j), before } => {
                let whole = self.source_seconds(&before);
                let k = &mut self.tracks[i].clips[j];
                // Dragging right brings earlier sound into the clip.
                let by = (t - p.time) / before.ratio();
                k.offset = match before.looped {
                    Some((from, long)) => {
                        from + (before.offset - from - by).rem_euclid(long.max(0.001))
                    }
                    None => {
                        let last = (whole - before.length / before.ratio()).max(before.offset);
                        (before.offset - by).clamp(0.0, last)
                    }
                };
            }
            Hold::Range { anchor, .. } => {
                let t = t.max(0.0);
                let t = self.snapped(w, h, t, &[], None).unwrap_or(t);
                self.mt_selection = Some((anchor.min(t), anchor.max(t)));
            }
            Hold::Pick { time, y, keep } => {
                let there = at.y - self.rows_top(w, h);
                let (a, b) = (time.min(t), time.max(t));
                let (top, bottom) = (y.min(there), y.max(there));
                let mut now = keep;
                for place in crate::rows::places(&self.tracks, &self.master.buses) {
                    let What::Track(i) = place.what else {
                        continue;
                    };
                    let high = place.high - crate::rows::GAP;
                    if place.top + high < top || place.top > bottom {
                        continue;
                    }
                    for (j, k) in self.tracks[i].clips.iter().enumerate() {
                        let over = k.start + k.length > a && k.start < b;
                        if over && !now.contains(&(i, j)) {
                            now.push((i, j));
                        }
                    }
                }
                self.choose_clips(&now);
            }
            Hold::Clips { from, rows } => self.drag_clips(w, h, at, t - p.time, from, rows),
        }
        true
    }

    /// How much sound a clip's file has, in seconds. One that is not known ends with the clip.
    pub(crate) fn source_seconds(&self, k: &DemoClip) -> f32 {
        let file = k.media.and_then(|m| self.media.get(m)?.as_ref());
        file.map_or(k.offset + k.length / k.ratio(), |f| {
            (f.length as f64 / f64::from(f.rate.max(1))) as f32
        })
    }

    /// The held clips `by` seconds and some tracks away from where they were.
    fn drag_clips(
        &mut self,
        w: f32,
        h: f32,
        at: Pos2,
        by: f32,
        from: Vec<(usize, usize)>,
        rows: i32,
    ) {
        let Some(before) = self.lane.before.clone() else {
            return;
        };
        // The tracks scroll and stand where they did; only the clips move.
        self.tracks.clone_from(&before);
        let editor = layout(w, h).editor;
        let (buses, tl) = (&self.master.buses, self.timeline());
        let over = crate::multitrack::row_at(editor, &before, buses, tl, at.y);
        let rows = over.map_or(rows, |o| o as i32 - from[0].0 as i32);
        let top = from.iter().map(|c| c.0).min().unwrap_or(0) as i32;
        let bottom = from.iter().map(|c| c.0).max().unwrap_or(0) as i32;
        let mut rows = rows.min(before.len() as i32 - 1 - bottom).max(-top);
        let to = |i: usize, rows: i32| (i as i32 + rows) as usize;
        if from.iter().any(|c| before[to(c.0, rows)].midi.is_some()) {
            rows = 0;
        }
        let clip = |c: &(usize, usize)| &before[c.0].clips[c.1];
        let first = from.iter().map(|c| clip(c).start).fold(f32::MAX, f32::min);
        let ends = from.iter().map(|c| clip(c).start + clip(c).length);
        let last = ends.fold(0.0, f32::max);
        let by = by + self.snapped_span(w, h, (first + by, last + by), &from);
        let by = by.max(-first);
        let mut now = from.clone();
        let band = |y: f32| {
            let l = crate::layers::of(&before[from[0].0])?;
            let from_top = y - self.rows_top(w, h);
            let (p, y_in) = crate::rows::at(&before, buses, from_top)?;
            (p.what == What::Track(from[0].0)).then(|| l.at(y_in, p.high))
        };
        let start = self.lane.press.and_then(|p| band(p.at.y));
        let went = start
            .zip(band(at.y))
            .filter(|_| from.len() == 1 && rows == 0);
        let restack = went.filter(|(a, b)| a != b).map(|(a, b)| b > a);
        self.lane.restacked = restack.is_some();
        if rows == 0 {
            for (i, j) in &from {
                self.tracks[*i].clips[*j].start += by;
            }
            // Unfolded: one clip dragged to another band goes in front (down) or behind (up).
            if let Some(front) = restack {
                let (i, j) = from[0];
                let on = &mut self.tracks[i].clips;
                let k = on.remove(j);
                let to = if front { on.len() } else { 0 };
                on.insert(to, k);
                now[0] = (i, to);
            }
        } else {
            for (i, t) in self.tracks.iter_mut().enumerate() {
                let mut j = 0;
                t.clips.retain(|_| {
                    j += 1;
                    !from.contains(&(i, j - 1))
                });
            }
            for (n, c) in from.iter().enumerate() {
                let mut k = clip(c).clone();
                k.start += by;
                let on = &mut self.tracks[to(c.0, rows)].clips;
                on.push(k);
                now[n] = (to(c.0, rows), on.len() - 1);
            }
        }
        self.choose_clips(&now);
        self.lane.tip = self.alt.then(|| match from.len() {
            1 => "Copy".to_string(),
            n => format!("Copy {n} clips"),
        });
        self.lane.hold = Some(Hold::Clips { from, rows });
    }

    /// The button came up over the lanes.
    pub(crate) fn lane_released(&mut self) {
        self.lane.tip = None;
        let Some(p) = self.lane.press.take() else {
            return;
        };
        match self.lane.hold.take() {
            Some(Hold::Slip { at: (i, j), before }) => {
                let Some(k) = self.tracks.get_mut(i).and_then(|t| t.clips.get_mut(j)) else {
                    return;
                };
                let after = std::mem::replace(k, (*before).clone());
                if after.offset != before.offset {
                    self.edit(crate::edits::Edit::SwapClip {
                        track: i,
                        index: j,
                        before: *before,
                        after,
                        label: "Slip Clip",
                    });
                }
            }
            Some(Hold::Range { fixed, .. }) => {
                if !p.moved && !fixed {
                    self.lane_click(p.time);
                }
            }
            Some(Hold::Pick { .. }) if !p.moved => {
                if !self.shift {
                    self.selected_clip = None;
                    // One press takes the track. The space itself is picked by a double press.
                    self.lane.gap = None;
                }
                self.lane_click(p.time);
            }
            Some(Hold::Clips { from, rows }) => {
                if let (true, Some(before)) = (p.moved, self.lane.before.take()) {
                    self.drop_clips(before, &from, rows);
                }
            }
            _ => {}
        }
    }

    /// A click on empty space: no time selection, and the playhead there. While it plays only the
    /// ruler moves the playhead.
    fn lane_click(&mut self, t: f32) {
        self.mt_selection = None;
        if !self.playing {
            self.seek_sound(t.max(0.0));
        }
    }

    /// The dragged clips were let go: one step.
    fn drop_clips(&mut self, before: Vec<DemoTrack>, from: &[(usize, usize)], rows: i32) {
        let now = self.chosen_clips();
        let mut after = std::mem::replace(&mut self.tracks, before.clone());
        if after == before || now.len() != from.len() {
            self.choose_clips(from);
            return;
        }
        let starts: Vec<f32> = now.iter().map(|(i, j)| after[*i].clips[*j].start).collect();
        #[cfg(all(feature = "media", not(test)))]
        if self.alt {
            self.choose_clips(from);
            self.drop_copies(from, &starts, rows);
            return;
        }
        let _ = &starts;
        let mut now = now;
        // A clip dropped over others lands on top of them, unless it was already under one.
        if rows == 0 && !std::mem::take(&mut self.lane.restacked) {
            let mut lift: Vec<usize> = (0..now.len())
                .filter(|n| lands_on_top(&before, &after, now[*n]))
                .collect();
            lift.sort_by_key(|n| now[*n]);
            for n in lift {
                let (i, j) = now[n];
                let k = after[i].clips.remove(j);
                after[i].clips.push(k);
                let last = after[i].clips.len() - 1;
                for c in now.iter_mut().filter(|c| c.0 == i && c.1 > j) {
                    c.1 -= 1;
                }
                now[n] = (i, last);
            }
        }
        if self.choices.crossfade {
            for (i, j) in &now {
                // The crossfade rule wants the track as it was, with the clips in the same order.
                let was = (rows == 0).then(|| in_order_of(&before[*i], &after[*i]));
                crate::choices::crossfade(was.flatten().as_ref(), &mut after[*i], *j);
            }
        }
        let label = if now.len() > 1 {
            crate::fx_line::kept(format!("Move {} Clips", now.len()))
        } else if rows == 0 {
            "Move Clip"
        } else {
            "Move Clip to Track"
        };
        self.arrange(label, after);
        self.choose_clips(&now);
    }

    /// Alt was held at the drop: copies where the clips were let go, and the clips stay.
    #[cfg(all(feature = "media", not(test)))]
    fn drop_copies(&mut self, from: &[(usize, usize)], starts: &[f32], rows: i32) {
        use serde_json::{json, Value};
        let label = match from.len() {
            1 => "Copy Clip",
            n => crate::fx_line::kept(format!("Copy {n} Clips")),
        };
        let mut made: Vec<String> = Vec::new();
        let kept = &mut made;
        self.run_ops_said(label, "Nothing was copied", |s, doc| {
            let rate = f64::from(s.sample_rate);
            let mut ids = Vec::new();
            let mut changes: Vec<Value> = Vec::new();
            for (c, start) in from.iter().zip(starts) {
                let to = (c.0 as i32 + rows) as usize;
                let (Some(id), Some(t)) = (View::clip_id(s, *c), s.tracks.get(to)) else {
                    continue;
                };
                let start = (f64::from(*start) * rate).round();
                changes.push(json!({ "id": id, "start": start, "track_id": t.id }));
                ids.push(id);
            }
            let mut new_id = || crate::session::model::new_id().to_string();
            let (op, ids) = crate::clip_edit::copy_moved(doc, &ids, &changes, &mut new_id);
            *kept = ids;
            Ok(vec![op])
        });
        if let Some(s) = &self.master.base {
            let mut now = Vec::new();
            for (i, t) in s.tracks.iter().enumerate() {
                for (j, c) in t.clips.iter().enumerate() {
                    if made.contains(&c.id.to_string()) {
                        now.push((i, j));
                    }
                }
            }
            self.choose_clips(&now);
        }
    }

    /// The other picked clips when the edge of one of several is dragged. The grabbed edge is at
    /// `edge` now and was at `was`: the others meet it, each within its own limits.
    pub(crate) fn trim_with(&mut self, lead: (usize, usize), zone: Zone, was: f32, edge: f32) {
        let Some(before) = self.lane.before.clone() else {
            return;
        };
        let left = zone == Zone::Start;
        let shorter = if left { edge > was } else { edge < was };
        for (i, j) in self.chosen_clips() {
            let k = &before[i].clips[j];
            if (i, j) == lead || k.locked {
                continue;
            }
            let own = if left { k.start } else { k.start + k.length };
            // Shortening takes the nearer of its own edge and the grabbed one.
            let want = if shorter == left {
                own.max(edge)
            } else {
                own.min(edge)
            };
            if want == own {
                self.tracks[i].clips[j] = k.clone();
            } else {
                self.drag_zone(i, j, k, zone, want);
            }
        }
    }

    /// Whether the edge drag under way takes the other picked clips along.
    pub(crate) fn trims_several(&self, at: (usize, usize)) -> bool {
        let chosen = self.chosen_clips();
        !self.corner.stretch && chosen.len() > 1 && chosen.contains(&at)
    }

    /// Holding a drag near an end of the lanes slides the view under it. True while it does, so the
    /// window keeps drawing.
    pub fn edge_scroll(&mut self, w: f32, h: f32, at: Pos2, dt: f32) -> bool {
        let moved = self.lane.press.is_some_and(|p| p.moved);
        let edge = matches!(self.zone_drag, Some((_, _, _, Zone::Start | Zone::End)));
        let (across, down) = match &self.lane.hold {
            Some(Hold::Range { .. }) => (true, false),
            Some(Hold::Pick { .. } | Hold::Clips { .. }) => (true, true),
            _ if self.row_moves() => (false, true),
            _ => (edge, false),
        };
        let moved = moved || self.row_moves();
        if !moved || !(across || down) || self.scene != Scene::Multitrack {
            return false;
        }
        let area = self.lanes_rect(w, h);
        let steps = (dt / 0.03).clamp(0.0, 3.0);
        let x = match across {
            true => pull(at.x, area.min.x, area.max.x, 40.0, 40.0, 4.0),
            false => 0.0,
        };
        let start = (self.mt_view.start + x * steps / self.mt_view.pps).max(0.0);
        let y = if down {
            pull(at.y, area.min.y, area.max.y, 36.0, 30.0, 3.0)
        } else {
            0.0
        };
        let long = crate::rows::length(&self.tracks, &self.master.buses);
        let most = crate::multitrack::max_down(layout(w, h).editor, long, self.timeline().head);
        let down = (self.mt_view.down + y * steps).clamp(0.0, most.max(0.0));
        let changed = start != self.mt_view.start || down != self.mt_view.down;
        self.mt_view.start = start;
        self.mt_view.down = down;
        changed
    }

    /// The middle button went down: it slides the timeline, and with Shift the tracks too.
    pub fn middle_pressed(&mut self, w: f32, h: f32, at: Pos2) {
        #[cfg(all(feature = "media", not(test)))]
        if self.roll_middle(at) {
            return;
        }
        if self.covered(at) {
            return;
        }
        let files = layout(w, h).files;
        if files.contains(at) && self.nothing_open() {
            if let Some(i) = self.session_at(at.y - files.min.y) {
                self.close_session_row(i);
            }
            return;
        }
        let e = layout(w, h).editor;
        let lanes = Rect::from_min_max(pos2(e.min.x + header_w(), e.min.y + 74.0), e.max);
        if self.scene == Scene::Multitrack && self.nothing_open() && lanes.contains(at) {
            self.lane.slide = Some((at, self.mt_view.start, self.mt_view.down));
        } else if self.nothing_open() {
            self.wave_middle(w, h, at);
        }
    }

    /// No menu, box or dialog is over the editors.
    pub(crate) fn nothing_open(&self) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            return false;
        }
        self.dialog.is_none() && self.open.is_none()
    }

    /// The top of the ruler is a hand: a drag there slides the view.
    pub(crate) fn ruler_hand(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let on = at.y < layout(w, h).editor.min.y + 74.0 + crate::wave_tools::HAND;
        if on {
            self.lane.slide = Some((at, self.mt_view.start, self.mt_view.down));
        }
        on
    }

    /// The pointer moved with the view held. False when it is not.
    pub fn middle_dragged(&mut self, at: Pos2) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        self.roll_panned(at);
        let Some((from, start, down)) = self.lane.slide else {
            let (w, h) = self.size;
            return matches!(self.wave_hold, Some(crate::wave_tools::Hold::View(..)))
                && self.wave_dragged(w, h, at);
        };
        self.mt_view.start = (start - (at.x - from.x) / self.mt_view.pps).max(0.0);
        if self.shift {
            self.mt_view.down = (down - (at.y - from.y)).max(0.0);
        }
        true
    }

    pub fn middle_released(&mut self) {
        #[cfg(all(feature = "media", not(test)))]
        self.roll_released();
        self.lane.slide = None;
        if let Some(crate::wave_tools::Hold::View(..)) = self.wave_hold {
            self.wave_hold = None;
        }
    }

    /// Delete with a space between clips picked closes it. False when none is.
    pub(crate) fn close_picked_gap(&mut self) -> bool {
        let Some((i, at)) = self.lane.gap.take() else {
            return false;
        };
        let there = self.selected_clip.is_none() && self.gap_shown_at(i, at).is_some();
        #[cfg(all(feature = "media", not(test)))]
        if there {
            self.close_gap_at(i, at);
        }
        there
    }

    fn gap_shown_at(&self, i: usize, at: f32) -> Option<(f32, f32)> {
        gap_at(self.tracks.get(i)?, at)
    }

    /// The pointer's shape over the lanes and headers, or None for the usual one.
    pub(crate) fn lane_cursor(&self, w: f32, h: f32, at: Pos2) -> Option<CursorIcon> {
        use CursorIcon as C;
        if self.scene == Scene::Waveform {
            return self.wave_cursor(w, h, at);
        }
        if self.scene != Scene::Multitrack || !self.nothing_open() {
            return None;
        }
        if self.lane.slide.is_some() {
            return Some(C::Grabbing);
        }
        if let Some(Hold::Clips { .. }) = self.lane.hold {
            let moved = self.lane.press.is_some_and(|p| p.moved);
            return Some(if moved && self.alt {
                C::Copy
            } else {
                C::Grabbing
            });
        }
        let e = layout(w, h).editor;
        if !e.contains(at) {
            return None;
        }
        let under = self.lane_hit(w, h, at);
        if self.row_moves() {
            return Some(C::Grabbing);
        }
        match under {
            Hit::Edge(_) => return Some(C::ResizeVertical),
            Hit::Grip => return Some(C::ResizeHorizontal),
            _ => {}
        }
        let on = |c: C| Some(c);
        match self.dial_part(w, h, at) {
            Some(true) => return on(C::Text),
            Some(false) => return on(C::ResizeVertical),
            None => {}
        }
        if let Some(c) = self.overview_pointer(e, at) {
            return on(c);
        }
        // An empty place on a header takes the track.
        if matches!(under, Hit::Header(_)) {
            return on(C::Grab);
        }
        if let Hit::Ruler(_) = under {
            let hand = at.y < e.min.y + 74.0 + crate::wave_tools::HAND;
            return on(if hand { C::Grab } else { C::Text });
        }
        if !self.lanes_rect(w, h).contains(at) {
            return None;
        }
        if self.chip_under(w, h, at).is_some() {
            return on(C::PointingHand);
        }
        match self.tool {
            TIME => {
                let t = self.lane_time(w, h, at);
                let near = |x: f32| (x - t).abs() * self.mt_view.pps <= GRAB;
                let border = self.mt_selection.is_some_and(|(a, b)| near(a) || near(b));
                return on(if border { C::ResizeHorizontal } else { C::Text });
            }
            RAZOR => {
                let cuts = self.shift || matches!(under, Hit::Clip(..));
                return cuts.then_some(C::Crosshair);
            }
            _ => {}
        }
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let zone = crate::multitrack::zone(e, tracks, buses, self.timeline(), at);
        let of = match (zone, under) {
            (Some((i, j, _)), _) | (None, Hit::Clip(i, j)) => &tracks[i].clips[j],
            _ => return None,
        };
        if of.locked {
            return on(C::NotAllowed);
        }
        if self.over_gain(w, h, at) {
            return on(C::ResizeVertical);
        }
        match zone {
            Some(_) => on(C::ResizeHorizontal),
            None if self.over_line(w, h, at) => None,
            None if self.tool == SLIP => on(C::ResizeHorizontal),
            None => on(C::Grab),
        }
    }

    /// The bracket to show over the edge of a clip that a press would trim.
    pub(crate) fn trim_under(&self, w: f32, h: f32, at: Pos2) -> Option<crate::pointers::Own> {
        use crate::multitrack::Zone;
        let editor = layout(w, h).editor;
        let shaped = self.lane_cursor(w, h, at) == Some(CursorIcon::ResizeHorizontal);
        if !shaped
            || self.alt
            || matches!(self.tool, TIME | RAZOR)
            || !self.lanes_rect(w, h).contains(at)
        {
            return None;
        }
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        match crate::multitrack::zone(editor, tracks, buses, self.timeline(), at)?.2 {
            Zone::Start => Some(crate::pointers::Own::TrimLeft),
            Zone::End => Some(crate::pointers::Own::TrimRight),
            _ => None,
        }
    }

    /// What the lanes show while a tool is at work: the box, the picked space and the Razor's cut.
    pub(crate) fn draw_tools(&self, p: &P, w: f32, h: f32, pointer: Option<Pos2>) {
        if self.scene != Scene::Multitrack {
            return;
        }
        let area = self.lanes_rect(w, h);
        let inside = p.p.with_clip_rect(area);
        let tl = self.timeline();
        let top = self.rows_top(w, h);
        let places = crate::rows::places(&self.tracks, &self.master.buses);
        let row = |i: usize| places.iter().find(|q| q.what == What::Track(i));
        if let Some((i, at)) = self.lane.gap {
            if let (Some((a, b)), Some(q)) = (self.gap_shown_at(i, at), row(i)) {
                let (x0, x1) = (tl.x(area.min.x, a), tl.x(area.min.x, b));
                let y = top + q.top;
                let of = Rect::from_min_max(
                    pos2(x0, y),
                    pos2(x1.max(x0 + 2.0), y + q.high - crate::rows::GAP),
                );
                let c = crate::theme::ACCENT;
                inside.rect_filled(of, 0.0, c.gamma_multiply(0.22));
                let edge = Stroke::new(1.0, c);
                inside.rect_stroke(of, 0.0, edge, egui::StrokeKind::Inside);
            }
        }
        let moved = self.lane.press.is_some_and(|p| p.moved);
        if let (Some(Hold::Pick { time, y, .. }), true, Some(to)) =
            (&self.lane.hold, moved, self.last_at)
        {
            let of = Rect::from_two_pos(pos2(tl.x(area.min.x, *time), top + y), to);
            inside.rect_filled(of, 0.0, Color32::from_white_alpha(13));
            outline(
                &inside,
                of,
                Stroke::new(1.0, Color32::from_white_alpha(217)),
            );
        }
        let Some(at) = pointer.filter(|at| area.contains(*at)) else {
            return;
        };
        if self.tool == RAZOR && self.nothing_open() && self.context.is_none() {
            let x = tl.x(area.min.x, self.razor_time(w, h, at)).round();
            let red = crate::theme::DANGER;
            let whole = [pos2(x, area.min.y), pos2(x, area.max.y)];
            let faint = Stroke::new(1.0, red.gamma_multiply(0.55));
            inside.extend(Shape::dashed_line(&whole, faint, 4.0, 3.0));
            if let (false, Hit::Clip(i, _) | Hit::Lane(i)) = (self.shift, self.lane_hit(w, h, at)) {
                if let Some(q) = row(i) {
                    let y = top + q.top;
                    let part = [pos2(x, y), pos2(x, y + q.high - crate::rows::GAP)];
                    inside.extend(Shape::dashed_line(&part, Stroke::new(2.0, red), 4.0, 3.0));
                }
            }
        }
    }
}

fn outline(p: &egui::Painter, b: Rect, s: Stroke) {
    let b = b.shrink(0.5);
    let ring = [
        b.min,
        pos2(b.max.x, b.min.y),
        b.max,
        pos2(b.min.x, b.max.y),
        b.min,
    ];
    p.extend(Shape::dashed_line(&ring, s, 4.0, 3.0));
}

fn over(a: &DemoClip, b: &DemoClip) -> bool {
    a.start < b.start + b.length && b.start < a.start + a.length
}

/// Whether a clip that moved along its track is over one it was not already under.
fn lands_on_top(before: &[DemoTrack], after: &[DemoTrack], (i, j): (usize, usize)) -> bool {
    let (was, now) = (&before[i].clips, &after[i].clips);
    let mut any = false;
    for n in (0..now.len()).filter(|n| *n != j && over(&now[*n], &now[j])) {
        if n > j && over(&was[n], &was[j]) {
            return false;
        }
        any = true;
    }
    any
}

/// The track as it was, with its clips in the order they are in now. None when they are not the
/// same clips.
fn in_order_of(was: &DemoTrack, now: &DemoTrack) -> Option<DemoTrack> {
    if was.clips.len() != now.clips.len() {
        return None;
    }
    let mut left: Vec<DemoClip> = was.clips.clone();
    let mut out = was.clone();
    out.clips.clear();
    for k in &now.clips {
        let same = |c: &DemoClip| {
            c.origin == k.origin && c.name == k.name && c.offset == k.offset && c.length == k.length
        };
        let n = left
            .iter()
            .position(|c| same(c) && c.start == k.start)
            .or_else(|| left.iter().position(same))?;
        out.clips.push(left.remove(n));
    }
    Some(out)
}

/// A few words beside the pointer.
pub(crate) fn tip(p: &egui::Painter, at: Pos2, text: &str) {
    let wide = crate::form::measure(text, 11.0, false) + 12.0;
    let back = Rect::from_min_size(at + vec2(12.0, -24.0), vec2(wide, 18.0));
    p.rect_filled(back, 3.0, Color32::from_rgba_unmultiplied(14, 14, 16, 230));
    p.text(
        back.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(11.0),
        Color32::from_gray(0xf2),
    );
}
