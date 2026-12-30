// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The automation lanes under a track: one line for one setting (volume, pan, a spot in 3D Space
//! or an effect's control) over the session's time. A press adds a point and a drag places it, a
//! double press takes one out, Shift or Ctrl picks several. What a lane can move, its range and its
//! names are the app's own rules (`auto_lanes.rs`, `automation.rs`).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{pos2, Color32, Pos2, Rect, Shape, Stroke};
use serde_json::{json, Value};

use crate::auto_lanes as names;
use crate::automation::{auto_format, auto_y, lane_height, AutoRange, Target};
use crate::envelope::Point;
use crate::model::mix;
use crate::multitrack::DemoTrack;
use crate::shell::{r, P};
use crate::theme::*;
use crate::timeline::Timeline;

/// A track's automation as the session holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Auto {
    pub shown: bool,
    pub lanes: Vec<Value>,
    /// Its spot in a 3D Space session, and whether it is a mono track.
    pub space: Value,
    pub one_side: bool,
}

/// What of a lane is held.
#[derive(Clone, Debug, PartialEq)]
pub enum Grab {
    /// A point, picked ones going along; the points as they were.
    Point { at: usize, was: Vec<Point> },
    /// The lane's lower edge, and its height as it was.
    Edge(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub track: usize,
    pub lane: usize,
    pub from: Pos2,
    pub grab: Grab,
    /// The points where they are held now.
    pub now: Vec<Point>,
    pub moved: bool,
    pub added: bool,
}

/// What the lanes show besides the session.
#[derive(Clone, Debug, Default)]
pub struct Look {
    pub held: Option<Held>,
    /// The picked points: the track, the lane and their numbers.
    pub picked: Option<(usize, usize, Vec<usize>)>,
    /// The picked points of a clip's line.
    pub clip_points: Option<crate::line_edit::Picked>,
    /// How much is read of each file that still is, from 0 to 1.
    pub read: Vec<(std::sync::Weak<crate::waveform::WaveData>, f32)>,
    /// The effect setting picked to show on a clip, by the slot it is in.
    pub fx_lanes: std::collections::HashMap<uuid::Uuid, String>,
}

impl Look {
    /// How much of `file` is read, when it is one that still is.
    pub fn share_of(&self, file: &crate::waveform::WaveData) -> f32 {
        let one = self.read.iter().find(|r| std::ptr::eq(r.0.as_ptr(), file));
        one.map_or(0.0, |r| r.1)
    }
}

/// Every effect with its controls, as the app lists them. Made again now and then, since a scan can
/// add plug-ins.
pub fn catalog() -> Arc<Vec<Value>> {
    static KEPT: Mutex<Option<(Instant, Arc<Vec<Value>>)>> = Mutex::new(None);
    let Ok(mut kept) = KEPT.lock() else {
        return Arc::default();
    };
    if let Some((at, all)) = kept.as_ref() {
        if at.elapsed() < Duration::from_secs(5) {
            return all.clone();
        }
    }
    #[cfg(all(feature = "media", not(test)))]
    let all: Vec<Value> = crate::dsp::effects::full_catalog()
        .iter()
        .filter_map(|e| serde_json::to_value(e).ok())
        .collect();
    #[cfg(not(all(feature = "media", not(test))))]
    let all: Vec<Value> = Vec::new();
    let all = Arc::new(all);
    *kept = Some((Instant::now(), all.clone()));
    all
}

/// The track as the lane rules take it.
pub fn owner(t: &DemoTrack) -> Value {
    let slot = |s: &crate::multitrack::Slot| json!({ "id": s.id.0, "effect": s.effect, "params": s.params });
    json!({
        "volume_db": t.volume_db,
        "pan": t.pan,
        "effects": {
            "input_gain_db": t.levels.input_db,
            "output_gain_db": t.levels.output_db,
            "mix": t.levels.mix,
            "enabled": t.levels.on,
            "slots": t.chain.iter().map(slot).collect::<Vec<_>>() },
        "envelopes": t.auto.lanes,
        "space": t.auto.space,
        "channels": if t.auto.one_side { "mono" } else { "stereo" },
        "mono": t.mono,
    })
}

/// The lanes that show: the track's own, or a Volume lane to start from.
pub fn lanes(t: &DemoTrack) -> Vec<Value> {
    if t.auto.lanes.is_empty() {
        return names::shown_lanes(&json!({}));
    }
    t.auto.lanes.clone()
}

/// How high each lane that shows is.
pub fn heights(t: &DemoTrack) -> Vec<f32> {
    if !t.auto.shown || t.row.folded {
        return Vec::new();
    }
    if t.auto.lanes.is_empty() {
        return vec![lane_height(None) as f32];
    }
    let high = |l: &Value| lane_height(l["height"].as_f64()) as f32;
    t.auto.lanes.iter().map(high).collect()
}

pub fn target_of(l: &Value) -> Target {
    let t = &l["target"];
    let text = |k: &str| t[k].as_str().unwrap_or_default().to_string();
    match t["type"].as_str() {
        Some("pan") => Target::Pan,
        Some("space") => Target::Space(text("param")),
        Some("effect_param") => Target::EffectParam {
            slot_id: text("slot_id"),
            param: text("param"),
        },
        _ => Target::Volume,
    }
}

pub fn points_of(l: &Value) -> Vec<Point> {
    let all = l["points"].as_array();
    let one = |p: &Value| Point {
        position: p["position"].as_f64().unwrap_or(0.0),
        value: p["value"].as_f64().unwrap_or(0.0),
        curve: p["curve"].as_str().unwrap_or("linear").to_string(),
    };
    all.map(|a| a.iter().map(one).collect()).unwrap_or_default()
}

/// Where a lane's line can go: its top and its height.
pub fn span(lane: Rect) -> (f32, f32) {
    (lane.min.y + 5.0, (lane.height() - 10.0).max(8.0))
}

pub fn y_of(lane: Rect, range: &AutoRange, v: f64) -> f32 {
    let (top, high) = span(lane);
    auto_y(v, range, f64::from(top), f64::from(high)) as f32
}

/// The boxes of a lane's header: its setting, Read or Off, add and remove.
pub fn head_boxes(x0: f32, y: f32) -> [Rect; 4] {
    let b = |x: f32, dy: f32, w: f32| r(x0 + x, y + dy, x0 + x + w, y + dy + 17.0);
    let e = crate::multitrack::wider();
    [
        b(14.0, 5.0, 172.0 + e),
        b(14.0, 27.0, 34.0),
        b(148.0 + e, 27.0, 18.0),
        b(168.0 + e, 27.0, 18.0),
    ]
}

pub(crate) fn draw_head(p: &P, x0: f32, y: f32, high: f32, t: &DemoTrack, k: usize, odd: bool) {
    let lanes = lanes(t);
    let Some(l) = lanes.get(k) else { return };
    let rect = r(
        x0,
        y,
        x0 + 211.0 + crate::multitrack::wider(),
        y + high - crate::rows::GAP,
    );
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(rect));
    let p = &P { p: &inside };
    let base = if odd { SURFACE_2 } else { SURFACE_1 };
    p.rect(rect, base);
    p.rect(r(x0, y, x0 + 4.0, rect.max.y), t.colour);
    let own = owner(t);
    let list = catalog();
    let [pick, read, add, gone] = head_boxes(x0, y);
    let name = names::auto_name(&own, &list, &l["target"]);
    p.rect(pick, SURFACE_1);
    p.outline(pick, BORDER_STRONG);
    p.text(
        pick.min.x + 5.0,
        pick.center().y,
        &name,
        FONT_SIZE_SMALL,
        TEXT,
    );
    p.chevron(pick.max.x - 9.0, pick.center().y, TEXT_DIM);
    let kept = l["id"].as_str().is_some_and(|i| !i.is_empty());
    let on = l["enabled"] != false;
    let label = if on { "Read" } else { "Off" };
    crate::multitrack::toggle(p, read.min.x, read.min.y, 34.0, 17.0, label, 0, on && kept);
    let n = l["points"].as_array().map_or(0, Vec::len);
    let said = match n {
        0 => "Click to add points".to_string(),
        1 => "1 point".to_string(),
        n => format!("{n} points"),
    };
    p.text(read.max.x + 6.0, read.center().y, &said, 10.0, TEXT_FAINT);
    if k + 1 == lanes.len() {
        crate::multitrack::toggle(p, add.min.x, add.min.y, 18.0, 17.0, "+", 0, false);
    }
    if kept {
        crate::multitrack::toggle(p, gone.min.x, gone.min.y, 18.0, 17.0, "\u{d7}", 0, false);
    }
}

/// Draws lane `k` of track number `i` in `rect`. `rate` turns its points' places into seconds.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_lane(
    p: &P,
    rect: Rect,
    t: &DemoTrack,
    (i, k): (usize, usize),
    look: &Look,
    tl: Timeline,
    rate: f64,
    playhead: f32,
) {
    let lanes = lanes(t);
    let Some(l) = lanes.get(k) else { return };
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(rect));
    let p = &P { p: &inside };
    let off = l["enabled"] == false;
    let ink = |c: Color32| if off { c.gamma_multiply(0.55) } else { c };
    p.rect(rect, mix(SURFACE_1, t.colour, 0.12));
    let own = owner(t);
    let list = catalog();
    let target = target_of(l);
    let range = names::auto_range(&own, &list, &l["target"]);
    let rest = names::auto_rest(&own, &list, &l["target"]);
    let held = look.held.as_ref().filter(|h| (h.track, h.lane) == (i, k));
    let points = match held {
        Some(h) if matches!(h.grab, Grab::Point { .. }) => h.now.clone(),
        _ => points_of(l),
    };
    let y = |v: f64| y_of(rect, &range, v);
    if matches!(target, Target::Volume | Target::Pan) {
        let mut x = rect.min.x;
        while x < rect.max.x {
            p.hline(y(0.0), x, x + 3.0, BORDER);
            x += 7.0;
        }
    }
    let at = |q: &Point| pos2(tl.x(rect.min.x, (q.position / rate) as f32), y(q.value));
    let mut line = vec![pos2(
        rect.min.x,
        y(points.first().map_or(rest, |q| q.value)),
    )];
    let drawn = match range.steps {
        true => crate::automation::step_points(&points),
        false => points.clone(),
    };
    line.extend(drawn.iter().map(at));
    line.push(pos2(rect.max.x, y(points.last().map_or(rest, |q| q.value))));
    // Points before the view must not pull the line back across it.
    let line: Vec<Pos2> = line
        .windows(2)
        .enumerate()
        .flat_map(|(n, w)| if n == 0 { vec![w[0], w[1]] } else { vec![w[1]] })
        .collect();
    let (top, high) = span(rect);
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b.x > a.x && b.x > rect.min.x && a.x < rect.max.x {
            let foot = top + high;
            let body = vec![a, b, pos2(b.x, foot), pos2(a.x, foot)];
            let fill = ink(t.colour.gamma_multiply(0.14));
            p.p.add(Shape::convex_polygon(body, fill, Stroke::NONE));
        }
    }
    let pen = Stroke::new(1.6, ink(t.colour));
    let mut run = Vec::new();
    for q in line {
        // A line from the left edge to a first point that is out of view is not drawn backwards.
        if run.last().is_none_or(|l: &Pos2| q.x >= l.x) {
            run.push(q);
        } else {
            run = vec![q];
        }
    }
    p.p.add(Shape::line(run, pen));
    let picked = look.picked.as_ref().filter(|h| (h.0, h.1) == (i, k));
    for (n, q) in points.iter().enumerate() {
        let c = at(q);
        if c.x < rect.min.x - 6.0 || c.x > rect.max.x + 6.0 {
            continue;
        }
        let on = picked.is_some_and(|h| h.2.contains(&n));
        let (big, fill, edge) = if on {
            (4.5, t.colour, Stroke::new(2.0, TEXT))
        } else {
            (3.5, SURFACE_0, pen)
        };
        p.p.circle(c, big, ink(fill), edge);
    }
    let px = tl.x(rect.min.x, playhead);
    p.vline(px, rect.min.y, rect.max.y, PLAYHEAD);
    // What the held point is at, or the line under the pointer.
    let tip = match held.map(|h| (&h.grab, h)) {
        Some((Grab::Point { at: n, .. }, h)) => h.now.get(*n).map(|q| (at(q), q.value)),
        _ => {
            let over = p.p.ctx().input(|i| i.pointer.hover_pos());
            over.filter(|o| rect.contains(*o)).map(|o| {
                let pos = f64::from(tl.time(rect.min.x, o.x)) * rate;
                (o, crate::automation::auto_at(&drawn, pos, rest))
            })
        }
    };
    if let Some((c, v)) = tip {
        let said = auto_format(&target, v, &range);
        let wide = p.width(&said, FONT_SIZE_SMALL) + 10.0;
        let x = (c.x + 10.0).min(rect.max.x - wide);
        let y = (c.y - 18.0).max(rect.min.y);
        let b = r(x, y, x + wide, y + 15.0);
        p.p.rect_filled(b, 3.0, SURFACE_3);
        p.text(b.min.x + 5.0, b.center().y, &said, FONT_SIZE_SMALL, TEXT);
    }
}
