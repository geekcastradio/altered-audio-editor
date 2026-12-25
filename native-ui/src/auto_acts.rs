// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the automation lanes do. Every finished change is one step of the app's own operations.

use egui::{vec2, Pos2, Rect};
use serde_json::{json, Value};

use crate::auto_lanes as names;
use crate::auto_rows::{
    catalog, head_boxes, lanes, owner, points_of, span, target_of, y_of, Grab, Held,
};
use crate::automation::{auto_add, auto_at, auto_move, auto_move_many, auto_snap, auto_value};
use crate::envelope::Point;
use crate::multitrack::Hit;
use crate::rows::What;
use crate::session::model::new_id;
use crate::shell::{layout, r, View};

pub const ID: &str = "auto-lane";

fn fresh() -> String {
    new_id().to_string()
}

/// The lane with these points.
fn with(lane: &Value, points: &[Point]) -> Value {
    let one = |p: &Point| json!({ "position": p.position, "value": p.value, "curve": p.curve });
    let mut l = lane.clone();
    l["points"] = points.iter().map(one).collect();
    l
}

impl View {
    /// Track `i`'s lanes as one step: `make` gives them from what it has now.
    fn change_lanes(
        &mut self,
        i: usize,
        label: &'static str,
        make: impl FnOnce(&Value) -> Vec<Value>,
    ) {
        let picked = self.selected_track;
        self.run_ops_said(label, "Nothing changed.", |_, doc| {
            let t = doc["tracks"].get(i).ok_or("The track is gone.")?;
            Ok(vec![
                json!({ "op": "set_envelopes", "owner": t["id"], "envelopes": make(t) }),
            ])
        });
        self.selected_track = picked;
    }

    fn put_lane(&mut self, i: usize, lane: &Value, label: &'static str) {
        self.change_lanes(i, label, |t| names::put_lane(t, lane, &mut fresh));
    }

    pub(crate) fn toggle_lanes(&mut self, i: usize) {
        let shown = self.tracks[i].auto.shown;
        let label = if shown {
            "Hide Automation Lanes"
        } else {
            "Show Automation Lanes"
        };
        self.run_ops_said(label, "Nothing changed.", |s, _| {
            let t = s.tracks.get(i).ok_or("The track is gone.")?;
            Ok(vec![
                json!({ "op": "set_track", "id": t.id, "changes": { "show_automation": !shown } }),
            ])
        });
        self.selected_track = Some(i);
        self.auto.picked = None;
    }

    fn in_a_room(&self) -> bool {
        let base = self.master.base.as_ref();
        match base {
            Some(b) => b.space.is_some(),
            None => self.session_now().is_ok_and(|s| s.space.is_some()),
        }
    }

    fn add_lane(&mut self, i: usize) {
        let room = self.in_a_room();
        self.change_lanes(i, "Add Automation Lane", |t| {
            // The Volume lane to start from is not saved until it has points; it is kept too.
            let mut all = t["envelopes"].as_array().cloned().unwrap_or_default();
            if all.is_empty() {
                all.push(names::new_lane(&json!({ "type": "volume" }), &fresh()));
            }
            if let Some(next) = names::next_target(t, &catalog(), room) {
                all.push(names::new_lane(&next, &fresh()));
            }
            all
        });
    }

    /// Where lane `k` of track `i` is.
    fn auto_rect(&self, w: f32, h: f32, i: usize, k: usize) -> Option<Rect> {
        let editor = layout(w, h).editor;
        let tl = self.timeline();
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let places = crate::rows::places(tracks, buses);
        let p = places.iter().find(|p| p.what == What::Auto(i, k))?;
        let end = crate::rows::length(tracks, buses);
        let top =
            editor.min.y + 96.0 + tl.head + p.top - crate::multitrack::scrolled(editor, end, tl);
        let x1 = editor.max.x - 14.0;
        let x0 = x1 - crate::multitrack::lane_width(editor);
        Some(r(x0, top, x1, top + p.high - crate::rows::GAP))
    }

    fn lane_pos(&self, rect: Rect, x: f32) -> f64 {
        let s = f64::from(self.timeline().time(rect.min.x, x).max(0.0));
        (s * f64::from(self.session_rate)).round()
    }

    fn point_near(&self, rect: Rect, i: usize, lane: &Value, at: Pos2) -> Option<usize> {
        let t = &self.tracks[i];
        let range = names::auto_range(&owner(t), &catalog(), &lane["target"]);
        let (tl, rate) = (self.timeline(), f64::from(self.session_rate));
        let far = |p: &Point| {
            let x = tl.x(rect.min.x, (p.position / rate) as f32);
            at.distance(egui::pos2(x, y_of(rect, &range, p.value)))
        };
        let points = points_of(lane);
        let near = points.iter().enumerate().map(|(n, p)| (n, far(p)));
        near.filter(|p| p.1 <= 7.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|p| p.0)
    }

    pub(crate) fn auto_pressed(&mut self, w: f32, h: f32, at: Pos2, hit: Hit) -> bool {
        let Hit::Auto(i, k) = hit else {
            self.auto.picked = None;
            return false;
        };
        self.selected_track = Some(i);
        self.selected_clip = None;
        self.selected_bus = None;
        let all = lanes(&self.tracks[i]);
        let (Some(rect), Some(lane)) = (self.auto_rect(w, h, i, k), all.get(k)) else {
            return true;
        };
        let kept = lane["id"].as_str().is_some_and(|l| !l.is_empty());
        if at.x < rect.min.x {
            let x0 = layout(w, h).editor.min.x;
            let [pick, read, add, gone] = head_boxes(x0, rect.min.y);
            if at.y >= rect.max.y - 5.0 && kept {
                self.auto.held = Some(Held {
                    track: i,
                    lane: k,
                    from: at,
                    grab: Grab::Edge(rect.height() + crate::rows::GAP),
                    now: Vec::new(),
                    moved: false,
                    added: false,
                });
            } else if pick.contains(at) {
                self.lane_choices(i, k, pick);
            } else if read.contains(at) && kept {
                self.lane_on_off(i, lane);
            } else if add.contains(at) && k + 1 == all.len() {
                self.add_lane(i);
            } else if gone.contains(at) && kept {
                let id = lane["id"].as_str().unwrap_or_default().to_string();
                self.change_lanes(i, "Remove Automation Lane", |t| names::drop_lane(t, &id));
            }
            return true;
        }
        let mut points = points_of(lane);
        let mut picked = match self.auto.picked.take() {
            Some((a, b, n)) if (a, b) == (i, k) => n,
            _ => Vec::new(),
        };
        let found = self.point_near(rect, i, lane, at);
        let n = match found {
            Some(n) if self.shift || self.ctrl => {
                if picked.contains(&n) {
                    picked.retain(|p| *p != n);
                    self.auto.picked = Some((i, k, picked));
                    return true;
                }
                picked.push(n);
                n
            }
            Some(n) => {
                if !picked.contains(&n) {
                    picked = vec![n];
                }
                n
            }
            None => {
                let v = self.lane_value(rect, i, lane, at.y);
                let (next, n) = auto_add(&points, self.lane_pos(rect, at.x), v);
                points = next;
                picked = vec![n];
                n
            }
        };
        self.auto.picked = Some((i, k, picked));
        self.auto.held = Some(Held {
            track: i,
            lane: k,
            from: at,
            grab: Grab::Point {
                at: n,
                was: points.clone(),
            },
            now: points,
            moved: false,
            added: found.is_none(),
        });
        true
    }

    /// The value at height `y` of a lane, pulled onto 0 dB or the centre unless Alt is held.
    fn lane_value(&self, rect: Rect, i: usize, lane: &Value, y: f32) -> f64 {
        let range = names::auto_range(&owner(&self.tracks[i]), &catalog(), &lane["target"]);
        let (top, high) = span(rect);
        let v = auto_value(f64::from(y), &range, f64::from(top), f64::from(high));
        if self.alt {
            v
        } else {
            auto_snap(&target_of(lane), v)
        }
    }

    pub(crate) fn auto_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(mut held) = self.auto.held.clone() else {
            return false;
        };
        let (i, k) = (held.track, held.lane);
        held.moved |= held.from.distance(at) >= 3.0;
        if !held.moved {
            return true;
        }
        match &held.grab {
            Grab::Edge(was) => {
                let high = (was + at.y - held.from.y).round().clamp(24.0, 400.0);
                if let Some(l) = self.tracks[i].auto.lanes.get_mut(k) {
                    l["height"] = json!(high);
                }
            }
            Grab::Point { at: n, was } => {
                let all = lanes(&self.tracks[i]);
                let (Some(rect), Some(lane)) = (self.auto_rect(w, h, i, k), all.get(k)) else {
                    return true;
                };
                let p0 = &was[*n];
                let group = self.auto.picked.as_ref().map_or(&[][..], |p| &p.2[..]);
                if group.len() > 1 {
                    let range =
                        names::auto_range(&owner(&self.tracks[i]), &catalog(), &lane["target"]);
                    let (top, high) = span(rect);
                    let down = at.y - held.from.y;
                    let along = if self.shift {
                        0.0
                    } else {
                        self.lane_pos(rect, at.x) - self.lane_pos(rect, held.from.x)
                    };
                    let set = group.iter().copied().collect();
                    held.now = auto_move_many(was, &set, along, |p| {
                        let y = f64::from(y_of(rect, &range, p.value) + down);
                        auto_value(y, &range, f64::from(top), f64::from(high))
                    });
                } else {
                    let v = self.lane_value(rect, i, lane, at.y);
                    // Shift keeps the time and moves only the value.
                    let pos = if self.shift {
                        p0.position
                    } else {
                        self.lane_pos(rect, at.x)
                    };
                    held.now = auto_move(was, *n, pos, v);
                }
            }
        }
        self.auto.held = Some(held);
        true
    }

    pub(crate) fn auto_released(&mut self) {
        let Some(held) = self.auto.held.take() else {
            return;
        };
        let (i, k) = (held.track, held.lane);
        let all = lanes(&self.tracks[i]);
        let Some(lane) = all.get(k) else { return };
        match held.grab {
            Grab::Edge(_) if held.moved => self.put_lane(i, lane, "Lane Height"),
            Grab::Point { .. } if held.moved || held.added => {
                let many = self.auto.picked.as_ref().is_some_and(|p| p.2.len() > 1);
                let label = match (held.added, many) {
                    (true, _) => "Add Automation Point",
                    (_, true) => "Move Automation Points",
                    _ => "Move Automation Point",
                };
                let picked = self.auto.picked.take();
                self.put_lane(i, &with(lane, &held.now), label);
                self.auto.picked = picked;
            }
            _ => {}
        }
    }

    pub(crate) fn auto_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some((i, k)) = self.auto_under(w, h, at) else {
            return false;
        };
        self.auto.held = None;
        let all = lanes(&self.tracks[i]);
        let (Some(rect), Some(lane)) = (self.auto_rect(w, h, i, k), all.get(k)) else {
            return true;
        };
        if at.x >= rect.min.x {
            if let Some(n) = self.point_near(rect, i, lane, at) {
                self.auto.picked = None;
                self.drop_points(i, lane, &[n]);
            }
        }
        true
    }

    fn drop_points(&mut self, i: usize, lane: &Value, gone: &[usize]) {
        let left: Vec<Point> = points_of(lane)
            .into_iter()
            .enumerate()
            .filter(|(n, _)| !gone.contains(n))
            .map(|p| p.1)
            .collect();
        let label = if gone.len() > 1 {
            "Delete Automation Points"
        } else {
            "Delete Automation Point"
        };
        self.put_lane(i, &with(lane, &left), label);
    }

    /// Delete with points picked. False when there are none.
    pub(crate) fn delete_auto_points(&mut self) -> bool {
        let Some((i, k, gone)) = self.auto.picked.take().filter(|p| !p.2.is_empty()) else {
            return false;
        };
        let Some(t) = self.tracks.get(i) else {
            return false;
        };
        let all = lanes(t);
        let Some(lane) = all.get(k) else { return false };
        self.drop_points(i, lane, &gone);
        true
    }

    fn auto_under(&self, w: f32, h: f32, at: Pos2) -> Option<(usize, usize)> {
        if self.scene != crate::shell::Scene::Multitrack {
            return None;
        }
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let editor = layout(w, h).editor;
        match crate::multitrack::hit(editor, tracks, buses, self.timeline(), at) {
            Hit::Auto(i, k) => Some((i, k)),
            _ => None,
        }
    }

    fn lane_choices(&mut self, i: usize, k: usize, from: Rect) {
        let own = owner(&self.tracks[i]);
        let choices = names::auto_choices(&own, &catalog(), self.in_a_room());
        let all = lanes(&self.tracks[i]);
        let used: Vec<String> = all
            .iter()
            .map(|l| names::target_key(&l["target"]))
            .collect();
        let row = |c: &Value| {
            let key = names::target_key(&c["target"]);
            let label = c["label"].as_str().unwrap_or_default().to_string();
            (used.get(k) == Some(&key) || !used.contains(&key))
                .then(|| (label, format!("pick:{key}")))
        };
        self.auto_menu = Some((i, k, None));
        self.small.list = Some((ID, from, choices.iter().filter_map(row).collect()));
    }

    fn lane_on_off(&mut self, i: usize, lane: &Value) {
        let on = lane["enabled"] != false;
        let mut l = lane.clone();
        l["enabled"] = json!(!on);
        let label = if on {
            "Automation Lane Off"
        } else {
            "Automation Lane On"
        };
        self.put_lane(i, &l, label);
    }

    pub(crate) fn auto_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some((i, k)) = self.auto_under(w, h, at) else {
            return false;
        };
        self.selected_track = Some(i);
        let all = lanes(&self.tracks[i]);
        let (Some(rect), Some(lane)) = (self.auto_rect(w, h, i, k), all.get(k)) else {
            return true;
        };
        let on_lane = at.x >= rect.min.x;
        let point = on_lane
            .then(|| self.point_near(rect, i, lane, at))
            .flatten();
        let points = points_of(lane);
        let name = names::auto_name(&owner(&self.tracks[i]), &catalog(), &lane["target"]);
        let kept = lane["id"].as_str().is_some_and(|l| !l.is_empty());
        let mut rows = Vec::new();
        let mut row = |on: bool, label: &str, act: &str| {
            if on {
                rows.push((label.to_string(), act.to_string()));
            }
        };
        row(point.is_some(), "Delete Point", "drop");
        row(true, "Add Point at Playhead", "here");
        let inside = self.points_selected(&points);
        row(inside, "Delete Points in Time Selection", "span");
        row(!points.is_empty(), &format!("Clear {name} Lane"), "clear");
        let on = lane["enabled"] != false;
        row(
            kept,
            if on { "Turn Lane Off" } else { "Turn Lane On" },
            "onoff",
        );
        row(true, "Add Lane", "add");
        row(kept, "Remove Lane", "remove");
        row(true, "Hide Automation Lanes", "hide");
        self.auto_menu = Some((i, k, point));
        self.small.list = Some((ID, Rect::from_min_size(at, vec2(210.0, 1.0)), rows));
        true
    }

    fn selected_samples(&self) -> Option<(f64, f64)> {
        let (a, b) = self.mt_selection?;
        let rate = f64::from(self.session_rate);
        let at = |s: f32| (f64::from(s) * rate).round();
        Some((at(a.min(b)), at(a.max(b))))
    }

    fn points_selected(&self, points: &[Point]) -> bool {
        let span = self.selected_samples();
        span.is_some_and(|(a, b)| points.iter().any(|p| p.position >= a && p.position <= b))
    }

    pub(crate) fn auto_act(&mut self, act: &str) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let Some((i, k, point)) = self.auto_menu.take() else {
            return;
        };
        let Some(t) = self.tracks.get(i) else { return };
        let all = lanes(t);
        let Some(lane) = all.get(k) else { return };
        let own = owner(t);
        let points = points_of(lane);
        match what {
            "pick" => {
                let choices = names::auto_choices(&own, &catalog(), self.in_a_room());
                let to = choices
                    .iter()
                    .find(|c| names::target_key(&c["target"]) == rest);
                let Some(to) = to.filter(|_| names::target_key(&lane["target"]) != rest) else {
                    return;
                };
                // Its points are kept only where the values mean the same.
                let same = to["target"]["type"] == lane["target"]["type"]
                    && to["target"]["type"] != "effect_param";
                let mut l = if same { lane.clone() } else { with(lane, &[]) };
                l["target"] = to["target"].clone();
                self.put_lane(i, &l, "Automate Another Setting");
            }
            "drop" => {
                if let Some(n) = point {
                    self.auto.picked = None;
                    self.drop_points(i, lane, &[n]);
                }
            }
            "here" => {
                let rest = names::auto_rest(&own, &catalog(), &lane["target"]);
                let at = (f64::from(self.playhead) * f64::from(self.session_rate)).round();
                let (next, _) = auto_add(&points, at, auto_at(&points, at, rest));
                self.put_lane(i, &with(lane, &next), "Add Automation Point");
            }
            "span" => {
                if let Some((a, b)) = self.selected_samples() {
                    let out = |p: &&Point| p.position < a || p.position > b;
                    let left: Vec<Point> = points.iter().filter(out).cloned().collect();
                    self.put_lane(i, &with(lane, &left), "Delete Automation Points");
                }
            }
            "clear" => self.put_lane(i, &with(lane, &[]), "Clear Automation Lane"),
            "onoff" => self.lane_on_off(i, lane),
            "add" => self.add_lane(i),
            "remove" => {
                let id = lane["id"].as_str().unwrap_or_default().to_string();
                self.change_lanes(i, "Remove Automation Lane", |t| names::drop_lane(t, &id));
            }
            "hide" => self.toggle_lanes(i),
            _ => {}
        }
    }
}
