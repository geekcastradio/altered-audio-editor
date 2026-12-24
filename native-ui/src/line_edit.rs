// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Dragging what sits on a clip: the points of its volume and pan lines, and the level handle in
//! its lower left corner. The same rules as the web page.

use egui::{pos2, Align2, Color32, FontId, Pos2, Rect};

use crate::clip_draw::{gain_box, value_y};
use crate::envelope::{format_value, range_of, snap_value, y_to_value, EnvKind};
use crate::multitrack::{DemoClip, HEADER_W};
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
    /// A point of the volume line (false) or the pan line (true), by its place in the line.
    Point { pan: bool, at: usize },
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
}

/// A point picked by a press, which Delete takes away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Picked {
    pub track: usize,
    pub clip: usize,
    pub pan: bool,
    pub at: usize,
}

struct Found {
    track: usize,
    clip: usize,
    x0: f32,
    x1: f32,
    body: Rect,
}

fn kind(pan: bool) -> EnvKind {
    if pan {
        EnvKind::Pan
    } else {
        EnvKind::Volume
    }
}

fn line(k: &DemoClip, pan: bool) -> &[(f32, f64)] {
    if pan {
        &k.more.pan
    } else {
        &k.more.volume
    }
}

fn line_mut(k: &mut DemoClip, pan: bool) -> &mut Vec<(f32, f64)> {
    if pan {
        &mut k.more.pan
    } else {
        &mut k.more.volume
    }
}

/// The line's value `t` seconds into the clip.
fn level(points: &[(f32, f64)], t: f32) -> f64 {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return 0.0;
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

fn value_at(kind: EnvKind, y: f32, body: Rect, fine: bool) -> f64 {
    let (top, high) = (f64::from(body.min.y) + 2.0, f64::from(body.height()) - 4.0);
    let v = y_to_value(f64::from(y), top, high.max(1.0), range_of(kind));
    if fine {
        v
    } else {
        snap_value(kind, v)
    }
}

fn gain_after(start: f32, by: egui::Vec2, fine: bool) -> f32 {
    let step = if fine { 0.02 } else { 0.1 };
    let v = (start + (by.x - by.y) * step).clamp(GAIN_MIN, GAIN_MAX);
    (v * 10.0).round() / 10.0
}

impl View {
    /// The clip under `at`, with where it is drawn.
    fn clip_under(&self, w: f32, h: f32, at: Pos2) -> Option<Found> {
        let rect = layout(w, h).editor;
        let tl = self.timeline();
        let lane_x = rect.min.x + HEADER_W;
        let top = rect.min.y + 96.0 + tl.head;
        if at.x < lane_x || at.y < top || at.y >= rect.max.y - 32.0 {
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
        let row_top = at.y - y_in;
        for (j, k) in self.tracks.get(i)?.clips.iter().enumerate().rev() {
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

    /// The button went down at `at`: true when it took the level handle or a line.
    pub(crate) fn line_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        self.point_picked = None;
        let Some(f) = self.clip_under(w, h, at) else {
            return false;
        };
        let tl = self.timeline();
        let lane_x = layout(w, h).editor.min.x + HEADER_W;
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
        // Lines stay under the title bar, and a looped clip has none.
        if what.is_none() && at.y > row_top + TITLE && k.looped.is_none() {
            let lines = [(tl.volume, false), (tl.pan, true)];
            // Points win over lines, so a point on the other line stays reachable.
            for (on, pan) in lines {
                if !on || what.is_some() {
                    continue;
                }
                let hit = line(k, pan).iter().position(|p| {
                    (f.x0 + p.0 * tl.pps - at.x).abs() <= 5.0
                        && (value_y(kind(pan), p.1, f.body) - at.y).abs() <= 5.0
                });
                what = hit.map(|n| What::Point { pan, at: n });
            }
            for (on, pan) in lines {
                if !on || what.is_some() {
                    continue;
                }
                let t = ((at.x - f.x0) / tl.pps).clamp(0.0, k.length);
                let y = value_y(kind(pan), level(line(k, pan), t), f.body);
                if (y - at.y).abs() > 4.0 {
                    continue;
                }
                let v = value_at(kind(pan), at.y, f.body, false);
                let k = &mut self.tracks[f.track].clips[f.clip];
                let points = line_mut(k, pan);
                let n = points.partition_point(|p| p.0 < t);
                points.insert(n, (t, v));
                added = true;
                what = Some(What::Point { pan, at: n });
                break;
            }
        }
        let Some(what) = what else {
            return false;
        };
        self.selected_track = Some(f.track);
        self.selected_clip = Some((f.track, f.clip));
        if let What::Point { pan, at } = what {
            self.point_picked = Some(Picked {
                track: f.track,
                clip: f.clip,
                pan,
                at,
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
        });
        true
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
                What::Point { pan, at: n } => {
                    let length = k.length;
                    let points = line_mut(k, pan);
                    if n < points.len() {
                        let gap = 1.0 / 48_000.0;
                        let low = if n > 0 { points[n - 1].0 + gap } else { 0.0 };
                        let top = points.get(n + 1).map_or(length, |p| p.0 - gap);
                        // Shift keeps the time and changes only the value.
                        let t = if shift {
                            points[n].0
                        } else {
                            ((at.x - d.x0) / pps).clamp(low, top.max(low))
                        };
                        points[n] = (t, value_at(kind(pan), at.y, d.body, alt));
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
            What::Gain => "Clip Level",
            What::Point { pan: false, .. } if d.added => "Add Volume Point",
            What::Point { pan: true, .. } if d.added => "Add Pan Point",
            What::Point { pan: false, .. } => "Move Volume Point",
            What::Point { pan: true, .. } => "Move Pan Point",
        };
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
        let Some(p) = self.point_picked.take() else {
            return false;
        };
        let Some(k) = self.tracks.get(p.track).and_then(|t| t.clips.get(p.clip)) else {
            return false;
        };
        if p.at >= line(k, p.pan).len() {
            return false;
        }
        let before = k.clone();
        let mut after = before.clone();
        line_mut(&mut after, p.pan).remove(p.at);
        self.edit(crate::edits::Edit::SwapClip {
            track: p.track,
            index: p.clip,
            before,
            after,
            label: if p.pan {
                "Delete Pan Points"
            } else {
                "Delete Volume Points"
            },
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
                self.point_picked = None;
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
            What::Point { pan, at } => {
                let Some(q) = line(k, pan).get(at) else {
                    return;
                };
                let shown = format_value(kind(pan), q.1, "");
                if pan {
                    format!("Pan {shown}")
                } else if shown.starts_with(['-', '+']) {
                    shown
                } else {
                    format!("+{shown}")
                }
            }
        };
        let wide = crate::form::measure(&text, 11.0, false) + 12.0;
        let back = Rect::from_min_size(at + egui::vec2(12.0, -24.0), egui::vec2(wide, 18.0));
        p.rect_filled(back, 3.0, Color32::from_rgba_unmultiplied(14, 14, 16, 230));
        p.text(
            back.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(11.0),
            Color32::from_gray(0xf2),
        );
    }
}
