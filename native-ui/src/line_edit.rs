// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Dragging what sits on a clip: the points of its volume, pan and effect setting lines, and the
//! level handle in its lower left corner. The same rules as the web page.

use egui::{pos2, Pos2, Rect};

use crate::clip_draw::{gain_box, range_y};
use crate::envelope::{
    clamp_value, format_value, range_of, snap_value, y_to_value, EnvKind, EnvRange,
};
use crate::fx_line::Shown;
use crate::multitrack::{header_w, DemoClip};
use crate::shell::{layout, View};

/// The clip's title bar, which the lines stay under.
const TITLE: f32 = 14.0;
const GAIN_MIN: f32 = -96.0;
const GAIN_MAX: f32 = 24.0;

/// What is being dragged.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    /// The level handle.
    Gain,
    /// A point of one of the lines, by its place in it.
    Point { kind: EnvKind, at: usize },
}

/// A drag under way.
#[derive(Clone, Debug)]
pub struct LineDrag {
    pub track: usize,
    pub clip: usize,
    before: DemoClip,
    what: What,
    from: Pos2,
    /// The clip's left edge and its body, on screen.
    x0: f32,
    body: Rect,
    added: bool,
    moved: bool,
    /// The effect setting whose line is held.
    fx: Option<Shown>,
    /// Every picked point, when more than one moves.
    group: Vec<usize>,
}

/// Points of one clip's one line, picked by a press (Shift or Ctrl adds more). Delete takes them
/// away, and dragging one moves them all.
#[derive(Clone, PartialEq, Debug)]
pub struct Picked {
    pub track: usize,
    pub clip: usize,
    pub kind: EnvKind,
    pub at: Vec<usize>,
}

struct Found {
    track: usize,
    clip: usize,
    x0: f32,
    x1: f32,
    body: Rect,
}

/// The points of one of a clip's lines.
pub(crate) fn line<'a>(k: &'a DemoClip, kind: EnvKind, fx: Option<&Shown>) -> &'a [(f32, f64)] {
    match kind {
        EnvKind::Volume => &k.more.volume,
        EnvKind::Pan => &k.more.pan,
        EnvKind::Fx => fx
            .and_then(|f| k.more.fx.iter().find(|l| f.is(l)))
            .map_or(&[], |l| &l.points),
    }
}

fn line_mut<'a>(k: &'a mut DemoClip, kind: EnvKind, fx: Option<&Shown>) -> &'a mut Vec<(f32, f64)> {
    match (kind, fx) {
        (EnvKind::Fx, Some(f)) => {
            let all = &mut k.more.fx;
            let n = all.iter().position(|l| f.is(l)).unwrap_or_else(|| {
                all.push(crate::multitrack::FxLine {
                    slot: f.slot,
                    param: f.param.clone(),
                    points: Vec::new(),
                });
                all.len() - 1
            });
            &mut all[n].points
        }
        (EnvKind::Pan, _) => &mut k.more.pan,
        _ => &mut k.more.volume,
    }
}

fn range(kind: EnvKind, fx: Option<&Shown>) -> EnvRange {
    match (kind, fx) {
        (EnvKind::Fx, Some(f)) => f.range,
        _ => range_of(kind),
    }
}

/// What the history and the tip call the line.
fn name(kind: EnvKind, fx: Option<&Shown>) -> String {
    match kind {
        EnvKind::Volume => "Volume".into(),
        EnvKind::Pan => "Pan".into(),
        EnvKind::Fx => fx.map_or("Effect".into(), |f| f.name.clone()),
    }
}

/// The line's value `t` seconds into the clip.
fn level(points: &[(f32, f64)], t: f32, rest: f64) -> f64 {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return rest;
    };
    if t <= first.0 {
        return first.1;
    }
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if t <= b.0 {
            let span = (b.0 - a.0).max(f32::EPSILON);
            return a.1 + (b.1 - a.1) * f64::from((t - a.0) / span);
        }
    }
    last.1
}

fn value_at((kind, range): (EnvKind, EnvRange), y: f32, body: Rect, fine: bool) -> f64 {
    let (top, high) = (f64::from(body.min.y) + 2.0, f64::from(body.height()) - 4.0);
    let v = y_to_value(f64::from(y), top, high.max(1.0), range);
    let v = if fine { v } else { snap_value(kind, v) };
    clamp_value(v, range)
}

fn gain_after(start: f32, by: egui::Vec2, fine: bool) -> f32 {
    let step = if fine { 0.02 } else { 0.1 };
    let v = (start + (by.x - by.y) * step).clamp(GAIN_MIN, GAIN_MAX);
    (v * 10.0).round() / 10.0
}

/// The least time between two points, in seconds.
const GAP: f32 = 1.0 / 48_000.0;

/// The points in `picked` moved `by` seconds together, held so the line stays in order, each with
/// the value `value` gives for the one it had.
fn moved_together(
    was: &[(f32, f64)],
    picked: &[usize],
    by: f32,
    length: f32,
    value: impl Fn(f64) -> f64,
) -> Vec<(f32, f64)> {
    let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
    for n in picked.iter().copied().filter(|n| *n < was.len()) {
        let t = was[n].0;
        let below = match n.checked_sub(1) {
            Some(q) if !picked.contains(&q) => was[q].0 + GAP,
            _ => 0.0,
        };
        let above = match was.get(n + 1) {
            Some(q) if !picked.contains(&(n + 1)) => q.0 - GAP,
            _ => length,
        };
        (low, high) = (low.max(below - t), high.min(above - t));
    }
    let by = by.min(high).max(low);
    let step = |(n, p): (usize, &(f32, f64))| {
        if picked.contains(&n) {
            (p.0 + by, value(p.1))
        } else {
            *p
        }
    };
    was.iter().enumerate().map(step).collect()
}

/// The history keeps its labels for good, and there are only as many as there are effect settings.
fn said(label: String) -> &'static str {
    crate::fx_line::kept(label)
}

impl View {
    /// The clip under `at`, with where it is drawn.
    fn clip_under(&self, w: f32, h: f32, at: Pos2) -> Option<Found> {
        let rect = layout(w, h).editor;
        let tl = self.timeline();
        let lane_x = rect.min.x + header_w();
        let top = rect.min.y + 96.0 + tl.head;
        if at.x < lane_x
            || at.y < top
            || at.y >= rect.max.y - crate::transport_bar::high(rect.width())
        {
            return None;
        }
        let length = crate::rows::length(&self.tracks, &self.master.buses);
        let down = crate::multitrack::scrolled(rect, length, tl);
        let from_top = at.y - top + down;
        let (place, y_in) = crate::rows::at(&self.tracks, &self.master.buses, from_top)?;
        let crate::rows::What::Track(i) = place.what else {
            return None;
        };
        let high = place.high - crate::rows::GAP;
        if y_in >= high {
            return None;
        }
        let layers = crate::layers::of(self.tracks.get(i)?);
        for (j, k) in self.tracks[i].clips.iter().enumerate().rev() {
            if layers
                .as_ref()
                .is_some_and(|l| !l.holds(j, y_in, place.high))
            {
                continue;
            }
            let (down, high) = layers.as_ref().map_or((0.0, high), |l| l.place(j, high));
            let row_top = at.y - y_in + down;
            let (x0, x1) = (tl.x(lane_x, k.start), tl.x(lane_x, k.start + k.length));
            if at.x >= x0 && at.x <= x1 {
                return Some(Found {
                    track: i,
                    clip: j,
                    x0,
                    x1,
                    body: Rect::from_min_max(
                        pos2(x0, row_top + 1.0 + TITLE),
                        pos2(x1, row_top + high - 1.0),
                    ),
                });
            }
        }
        None
    }

    /// The clip whose small menu of lines is under `at`, and where that menu is.
    pub(crate) fn chip_under(&self, w: f32, h: f32, at: Pos2) -> Option<(usize, usize, Rect)> {
        let f = self.clip_under(w, h, at)?;
        let chip = self.chip_rect(&f)?;
        chip.contains(at).then_some((f.track, f.clip, chip))
    }

    /// Where the picked clip's small menu is.
    pub(crate) fn chip_box_of(&self, w: f32, h: f32) -> Option<Rect> {
        let (i, j) = self.selected_clip?;
        let t = self.tracks.get(i)?;
        let k = t.clips.get(j)?;
        let rect = layout(w, h).editor;
        let tl = self.timeline();
        let places = crate::rows::places(&self.tracks, &self.master.buses);
        let what = crate::rows::What::Track(i);
        let place = places.iter().find(|p| p.what == what)?;
        let high = place.high - crate::rows::GAP;
        let (down, high) = crate::layers::of(t).map_or((0.0, high), |l| l.place(j, high));
        let length = crate::rows::length(&self.tracks, &self.master.buses);
        let top = rect.min.y + 96.0 + tl.head - crate::multitrack::scrolled(rect, length, tl);
        let lane_x = rect.min.x + header_w();
        let (x0, x1) = (tl.x(lane_x, k.start), tl.x(lane_x, k.start + k.length));
        self.chip_rect(&Found {
            track: i,
            clip: j,
            x0,
            x1,
            body: Rect::from_min_max(
                pos2(x0, top + place.top + down + 1.0 + TITLE),
                pos2(x1, top + place.top + down + high),
            ),
        })
    }

    fn chip_rect(&self, f: &Found) -> Option<Rect> {
        let tl = self.timeline();
        let label = crate::envelope::chip_label(tl.volume, tl.pan, tl.fx);
        let (x, wide) = crate::envelope::chip_box(f64::from(f.x0), f64::from(f.x1), &label)?;
        let top = f.body.min.y - 1.0 - TITLE;
        let b = egui::vec2(wide as f32, TITLE - 2.0);
        Some(Rect::from_min_size(pos2(x as f32, top + 2.0), b))
    }

    /// The button went down at `at`: true when it took the level handle or a line.
    pub(crate) fn line_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let kept = self.auto.clip_points.take();
        let Some(f) = self.clip_under(w, h, at) else {
            return false;
        };
        let tl = self.timeline();
        let lane_x = layout(w, h).editor.min.x + header_w();
        let Some(k) = self.tracks.get(f.track).and_then(|t| t.clips.get(f.clip)) else {
            return false;
        };
        if k.locked {
            return false;
        }
        let row_top = f.body.min.y - 1.0 - TITLE;
        let high = f.body.max.y + 1.0 - row_top;
        let on_gain = gain_box(f.x0.max(lane_x), f.x1, high).is_some_and(|b| {
            b.translate(egui::vec2(0.0, row_top))
                .expand(2.0)
                .contains(at)
        });
        let mut what = on_gain.then_some(What::Gain);
        let before = k.clone();
        let mut added = false;
        let fx = self.auto.fx_line(k, tl.fx);
        // Lines stay under the title bar, and a looped clip has none.
        if what.is_none() && at.y > row_top + TITLE && k.looped.is_none() {
            let lines = [
                (tl.volume, EnvKind::Volume),
                (tl.pan, EnvKind::Pan),
                (fx.is_some(), EnvKind::Fx),
            ];
            let shown = fx.as_ref();
            // Points win over lines, so a point on the other line stays reachable.
            for (on, kind) in lines {
                if !on || what.is_some() {
                    continue;
                }
                let hit = line(k, kind, shown).iter().position(|p| {
                    (f.x0 + p.0 * tl.pps - at.x).abs() <= 5.0
                        && (range_y(range(kind, shown), p.1, f.body) - at.y).abs() <= 5.0
                });
                what = hit.map(|n| What::Point { kind, at: n });
            }
            // Shift or Ctrl on a point picks it along with the others.
            if let (Some(What::Point { kind, at }), true) = (what, self.shift || self.ctrl) {
                let mut all = kept
                    .filter(|p| (p.track, p.clip, p.kind) == (f.track, f.clip, kind))
                    .map_or(Vec::new(), |p| p.at);
                match all.iter().position(|n| *n == at) {
                    Some(n) => {
                        all.remove(n);
                    }
                    None => all.push(at),
                }
                self.auto.clip_points = (!all.is_empty()).then_some(Picked {
                    track: f.track,
                    clip: f.clip,
                    kind,
                    at: all,
                });
                return true;
            }
            for (on, kind) in lines {
                if !on || what.is_some() {
                    continue;
                }
                let t = ((at.x - f.x0) / tl.pps).clamp(0.0, k.length);
                let span = range(kind, shown);
                let rest = shown
                    .filter(|_| kind == EnvKind::Fx)
                    .map_or(0.0, |s| s.rest);
                let y = range_y(span, level(line(k, kind, shown), t, rest), f.body);
                if (y - at.y).abs() > 4.0 {
                    continue;
                }
                let v = value_at((kind, span), at.y, f.body, false);
                let k = &mut self.tracks[f.track].clips[f.clip];
                let points = line_mut(k, kind, shown);
                let n = points.partition_point(|p| p.0 < t);
                points.insert(n, (t, v));
                added = true;
                what = Some(What::Point { kind, at: n });
                break;
            }
        }
        let Some(what) = what else {
            return false;
        };
        self.selected_track = Some(f.track);
        self.selected_clip = Some((f.track, f.clip));
        let mut group = Vec::new();
        if let What::Point { kind, at } = what {
            let all = kept
                .filter(|p| !added && (p.track, p.clip, p.kind) == (f.track, f.clip, kind))
                .map_or(Vec::new(), |p| p.at);
            if all.len() > 1 && all.contains(&at) {
                group = all.clone();
            }
            self.auto.clip_points = Some(Picked {
                track: f.track,
                clip: f.clip,
                kind,
                at: if group.is_empty() { vec![at] } else { all },
            });
        }
        self.line_drag = Some(LineDrag {
            track: f.track,
            clip: f.clip,
            before,
            what,
            from: at,
            x0: f.x0,
            body: f.body,
            added,
            moved: false,
            fx,
            group,
        });
        true
    }

    /// Whether the level handle of a clip is under `at`.
    pub(crate) fn over_gain(&self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(f) = self.clip_under(w, h, at) else {
            return false;
        };
        let left = f.x0.max(layout(w, h).editor.min.x + header_w());
        let row_top = f.body.min.y - 1.0 - TITLE;
        let high = f.body.max.y + 1.0 - row_top;
        gain_box(left, f.x1, high).is_some_and(|b| {
            let b = b.translate(egui::vec2(0.0, row_top));
            b.expand(2.0).contains(at)
        })
    }

    /// The line of a clip under `at`, with the point there if there is one.
    fn line_under(&self, w: f32, h: f32, at: Pos2) -> Option<(Found, EnvKind, Option<usize>)> {
        let f = self.clip_under(w, h, at)?;
        let k = self.tracks.get(f.track)?.clips.get(f.clip)?;
        if k.locked || k.looped.is_some() || at.y <= f.body.min.y - 1.0 {
            return None;
        }
        let tl = self.timeline();
        let fx = self.auto.fx_line(k, tl.fx);
        let shown = fx.as_ref();
        let lines = [
            (tl.volume, EnvKind::Volume),
            (tl.pan, EnvKind::Pan),
            (fx.is_some(), EnvKind::Fx),
        ];
        let shows = || lines.iter().filter(|l| l.0).map(|l| l.1);
        for kind in shows() {
            let y = |v: f64| range_y(range(kind, shown), v, f.body);
            let on = |p: &(f32, f64)| {
                (f.x0 + p.0 * tl.pps - at.x).abs() <= 5.0 && (y(p.1) - at.y).abs() <= 5.0
            };
            if let Some(n) = line(k, kind, shown).iter().position(on) {
                return Some((f, kind, Some(n)));
            }
        }
        let t = (at.x - f.x0) / tl.pps;
        let on = |kind: &EnvKind| {
            let rest = shown
                .filter(|_| *kind == EnvKind::Fx)
                .map_or(0.0, |s| s.rest);
            let v = level(line(k, *kind, shown), t, rest);
            (range_y(range(*kind, shown), v, f.body) - at.y).abs() <= 4.0
        };
        let kind = shows().find(on)?;
        Some((f, kind, None))
    }

    pub(crate) fn over_line(&self, w: f32, h: f32, at: Pos2) -> bool {
        self.line_under(w, h, at).is_some()
    }

    /// A right press on a line of a clip: its own short menu.
    pub(crate) fn line_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some((f, kind, point)) = self.line_under(w, h, at) else {
            return false;
        };
        let k = &self.tracks[f.track].clips[f.clip];
        let fx = self.auto.fx_line(k, true);
        let name = name(kind, fx.as_ref());
        let mut rows = Vec::new();
        if let Some(n) = point {
            rows.push((format!("Delete {name} Point"), format!("point:{n}")));
        }
        if !line(k, kind, fx.as_ref()).is_empty() {
            rows.push((format!("Reset {name} Envelope"), "reset".to_string()));
        }
        rows.push(("Clip Menu...".to_string(), "clip".to_string()));
        self.auto.clip_points = Some(Picked {
            track: f.track,
            clip: f.clip,
            kind,
            at: point.into_iter().collect(),
        });
        let from = Rect::from_min_size(at, egui::vec2(210.0, 1.0));
        self.small.list = Some((crate::fx_line::ID, from, rows));
        true
    }

    /// Takes every point off the line the menu was opened on.
    pub(crate) fn reset_line(&mut self) {
        let Some(p) = self.auto.clip_points.take() else {
            return;
        };
        let Some(before) = self.tracks.get(p.track).and_then(|t| t.clips.get(p.clip)) else {
            return;
        };
        let before = before.clone();
        let fx = self.auto.fx_line(&before, true);
        let mut after = before.clone();
        line_mut(&mut after, p.kind, fx.as_ref()).clear();
        self.edit(crate::edits::Edit::SwapClip {
            track: p.track,
            index: p.clip,
            before,
            after,
            label: said(format!("Reset {} Envelope", name(p.kind, fx.as_ref()))),
        });
    }

    /// The pointer moved with the handle or a point held. True when there was one.
    pub(crate) fn line_dragged(&mut self, at: Pos2) -> bool {
        let Some(mut d) = self.line_drag.clone() else {
            return false;
        };
        if !d.moved && (at - d.from).length() < 3.0 {
            return true;
        }
        d.moved = true;
        let pps = self.timeline().pps;
        let (shift, alt) = (self.shift, self.alt);
        if let Some(k) = self
            .tracks
            .get_mut(d.track)
            .and_then(|t| t.clips.get_mut(d.clip))
        {
            match d.what {
                What::Gain => {
                    k.look.gain_db = gain_after(d.before.look.gain_db, at - d.from, shift)
                }
                What::Point { kind, at: n } => {
                    let length = k.length;
                    let span = range(kind, d.fx.as_ref());
                    if !d.group.is_empty() {
                        let was = line(&d.before, kind, d.fx.as_ref());
                        let by = if shift { 0.0 } else { (at.x - d.from.x) / pps };
                        let down = at.y - d.from.y;
                        let moved = moved_together(was, &d.group, by, length, |v| {
                            let y = range_y(span, v, d.body) + down;
                            value_at((kind, span), y, d.body, true)
                        });
                        *line_mut(k, kind, d.fx.as_ref()) = moved;
                    } else {
                        let points = line_mut(k, kind, d.fx.as_ref());
                        if n < points.len() {
                            let low = if n > 0 { points[n - 1].0 + GAP } else { 0.0 };
                            let top = points.get(n + 1).map_or(length, |p| p.0 - GAP);
                            // Shift keeps the time and changes only the value.
                            let t = if shift {
                                points[n].0
                            } else {
                                ((at.x - d.x0) / pps).clamp(low, top.max(low))
                            };
                            points[n] = (t, value_at((kind, span), at.y, d.body, alt));
                        }
                    }
                }
            }
        }
        self.line_drag = Some(d);
        true
    }

    /// The button came up: the drag becomes one history entry.
    pub(crate) fn line_released(&mut self) {
        let Some(d) = self.line_drag.take() else {
            return;
        };
        if !d.moved && !d.added {
            return;
        }
        let Some(k) = self
            .tracks
            .get_mut(d.track)
            .and_then(|t| t.clips.get_mut(d.clip))
        else {
            return;
        };
        let label = match d.what {
            What::Gain => "Clip Level".to_string(),
            What::Point { kind, .. } => {
                let name = name(kind, d.fx.as_ref());
                if d.added {
                    format!("Add {name} Point")
                } else if d.group.is_empty() {
                    format!("Move {name} Point")
                } else {
                    format!("Move {name} Points")
                }
            }
        };
        let label = said(label);
        let after = std::mem::replace(k, d.before.clone());
        if after == d.before {
            return;
        }
        self.edit(crate::edits::Edit::SwapClip {
            track: d.track,
            index: d.clip,
            before: d.before,
            after,
            label,
        });
    }

    /// Delete with a point picked takes the point away, and leaves the clip.
    pub(crate) fn delete_point(&mut self) -> bool {
        let Some(p) = self.auto.clip_points.take() else {
            return false;
        };
        let Some(k) = self.tracks.get(p.track).and_then(|t| t.clips.get(p.clip)) else {
            return false;
        };
        let fx = self.auto.fx_line(k, true);
        if line(k, p.kind, fx.as_ref()).len() <= p.at.iter().copied().max().unwrap_or(0) {
            return false;
        }
        let before = k.clone();
        let mut after = before.clone();
        let mut n = 0;
        line_mut(&mut after, p.kind, fx.as_ref()).retain(|_| {
            n += 1;
            !p.at.contains(&(n - 1))
        });
        self.edit(crate::edits::Edit::SwapClip {
            track: p.track,
            index: p.clip,
            before,
            after,
            label: said(format!("Delete {} Points", name(p.kind, fx.as_ref()))),
        });
        true
    }

    /// A double press on the level handle puts the clip back to no change. True when it was one.
    pub(crate) fn line_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if !self.line_pressed(w, h, at) {
            return false;
        }
        let Some(d) = self.line_drag.take() else {
            return false;
        };
        if d.what != What::Gain {
            // The second press of a double is not another point.
            if d.added {
                self.tracks[d.track].clips[d.clip] = d.before;
                self.auto.clip_points = None;
            }
            return true;
        }
        if d.before.look.gain_db != 0.0 {
            let mut after = d.before.clone();
            after.look.gain_db = 0.0;
            self.edit(crate::edits::Edit::SwapClip {
                track: d.track,
                index: d.clip,
                before: d.before,
                after,
                label: "Reset Clip Gain",
            });
        }
        true
    }

    /// The value beside the pointer while a handle or point is held.
    pub(crate) fn draw_line_tip(&self, p: &egui::Painter, at: Option<Pos2>) {
        let (Some(d), Some(at)) = (&self.line_drag, at) else {
            return;
        };
        let Some(k) = self.tracks.get(d.track).and_then(|t| t.clips.get(d.clip)) else {
            return;
        };
        let text = match d.what {
            What::Gain => format!("{:+.1} dB", k.look.gain_db),
            What::Point { kind, at } => {
                let fx = d.fx.as_ref();
                let Some(q) = line(k, kind, fx).get(at) else {
                    return;
                };
                let shown = format_value(kind, q.1, fx.map_or("", |f| &f.unit));
                if kind != EnvKind::Volume {
                    format!("{} {shown}", name(kind, fx))
                } else if shown.starts_with(['-', '+']) {
                    shown
                } else {
                    format!("+{shown}")
                }
            }
        };
        crate::lane_tools::tip(p, at, &text);
    }
}
