// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Recording automation while playing: sits between the controls (Mixer faders and pans, track
//! and bus dials) and the session. A track or bus in Write, Latch or Touch mode takes its moves
//! while the transport plays: they are heard at once (applied without history, and held over the
//! lane in the engine), and written into the lane as one undoable step when playback stops. The
//! Rust copy of `AutoTake` in `src/app/auto-take.ts`, tested against
//! `shared-fixtures/auto-take.json`. The take itself is `auto_record::Take`. The session, ops and
//! effect catalog are JSON, as the interface holds them; everything the take needs from outside
//! comes through [`AutoTakeDeps`].

use crate::auto_lanes::{auto_range, auto_rest, is_orphan, new_lane, put_lane, target_key};
use crate::auto_record::{tolerance_for, RecordMode, Take};
use crate::envelope::Point;
use crate::js_compat::js_round;
use serde_json::{json, Map, Value};

/// What a take needs from the app.
pub trait AutoTakeDeps {
    /// The open session, if any.
    fn doc(&self) -> Option<Value>;
    /// The playhead, in session samples.
    fn position(&self) -> f64;
    /// Share of a lane's range under which a recorded point is dropped.
    fn thin(&self) -> f64;
    /// Applies an op at once without an undo step.
    fn apply_direct(&mut self, op: &Value);
    /// Applies an op as one undoable step.
    fn commit(&mut self, label: &str, op: &Value);
    /// Holds a setting over its lane in the engine (`None` gives it back).
    fn live(&mut self, owner: &str, target: &Value, value: Option<f64>);
    /// Gives every held setting back.
    fn clear_live(&mut self);
    /// The built-in effects with their controls.
    fn catalog(&self) -> Vec<Value>;
    /// An id for a new lane.
    fn new_id(&mut self) -> String;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Grab,
    Move,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Track,
    Bus,
}

struct Armed {
    owner: String,
    kind: Kind,
    target: Value,
    /// What the control read when the take began; put back at the end.
    original: f64,
}

/// Settings a take can record: the fader, the pan, and a built-in effect's controls.
fn recordable(t: &Value) -> bool {
    matches!(
        t["type"].as_str(),
        Some("volume") | Some("pan") | Some("effect_param")
    )
}

fn points_of(lane: Option<&Value>) -> Vec<Point> {
    lane.and_then(|l| l["points"].as_array())
        .map(|a| {
            a.iter()
                .map(|p| Point {
                    position: p["position"].as_f64().unwrap_or(0.0),
                    value: p["value"].as_f64().unwrap_or(0.0),
                    curve: p["curve"].as_str().unwrap_or("linear").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn points_json(points: &[Point]) -> Value {
    Value::Array(
        points
            .iter()
            .map(|p| json!({ "position": p.position, "value": p.value, "curve": p.curve }))
            .collect(),
    )
}

pub struct AutoTake<D: AutoTakeDeps> {
    deps: D,
    take: Option<Take>,
    armed: Vec<(String, Armed)>,
}

impl<D: AutoTakeDeps> AutoTake<D> {
    pub fn new(deps: D) -> Self {
        Self {
            deps,
            take: None,
            armed: Vec::new(),
        }
    }

    pub fn deps(&self) -> &D {
        &self.deps
    }

    pub fn deps_mut(&mut self) -> &mut D {
        &mut self.deps
    }

    /// True from Play to Stop while a take runs.
    pub fn active(&self) -> bool {
        self.take.is_some()
    }

    fn find(&self, id: &str) -> Option<(Kind, Value)> {
        let doc = self.deps.doc()?;
        let by_id = |key: &str| {
            doc[key]
                .as_array()
                .and_then(|a| a.iter().find(|x| x["id"].as_str() == Some(id)))
                .cloned()
        };
        by_id("tracks")
            .map(|t| (Kind::Track, t))
            .or_else(|| by_id("buses").map(|b| (Kind::Bus, b)))
    }

    /// The mode a track or bus records in, or `None` when it only plays its lanes.
    pub fn mode_of(&self, id: &str) -> Option<RecordMode> {
        self.find(id)
            .and_then(|(_, o)| o["record_mode"].as_str().and_then(RecordMode::parse))
    }

    fn rest_of(&self, owner: &Value, target: &Value) -> f64 {
        auto_rest(owner, &self.deps.catalog(), target)
    }

    /// Playback started: a take begins. Write-mode lanes that exist start writing at once.
    pub fn start(&mut self) {
        let Some(doc) = self.deps.doc() else { return };
        self.take = Some(Take::new(doc["sample_rate"].as_f64().unwrap_or(0.0)));
        self.armed.clear();
        let pos = self.deps.position();
        let owners: Vec<Value> = ["tracks", "buses"]
            .iter()
            .flat_map(|k| doc[*k].as_array().cloned().unwrap_or_default())
            .collect();
        for o in owners {
            if o["record_mode"].as_str() != Some("write") {
                continue;
            }
            let id = o["id"].as_str().unwrap_or("").to_string();
            for lane in o["envelopes"].as_array().cloned().unwrap_or_default() {
                let has_points = lane["points"].as_array().is_some_and(|p| !p.is_empty());
                if lane["enabled"].as_bool() != Some(true) || !has_points {
                    continue;
                }
                let target = &lane["target"];
                if !recordable(target) || is_orphan(&o, &self.deps.catalog(), target) {
                    continue;
                }
                let value = self.rest_of(&o, target);
                self.arm(&id, target, pos, value);
                // Write holds the control's own value over the old lane from the start.
                self.deps.live(&id, target, Some(value));
            }
        }
    }

    fn arm(&mut self, owner: &str, target: &Value, pos: f64, value: f64) -> Option<String> {
        let (kind, found) = self.find(owner)?;
        self.take.as_ref()?;
        let mode = found["record_mode"].as_str().and_then(RecordMode::parse)?;
        let tk = target_key(target);
        let key = format!("{owner}:{tk}");
        if !self.take.as_ref()?.has(&key) {
            let lane = found["envelopes"]
                .as_array()
                .and_then(|a| a.iter().find(|e| target_key(&e["target"]) == tk));
            let range = auto_range(&found, &self.deps.catalog(), target);
            let rest = self.rest_of(&found, target);
            let tolerance = tolerance_for(range.top, range.bottom, self.deps.thin());
            let base = points_of(lane);
            self.take
                .as_mut()?
                .arm(&key, mode, &base, rest, tolerance, pos, value);
            self.armed.push((
                key.clone(),
                Armed {
                    owner: owner.to_string(),
                    kind,
                    target: target.clone(),
                    original: rest,
                },
            ));
        }
        Some(key)
    }

    fn direct_op(&self, a: &Armed, value: f64) -> Value {
        let id = &a.owner;
        if a.target["type"] == "effect_param" {
            let slot_id = a.target["slot_id"].as_str().unwrap_or("");
            let param = a.target["param"].as_str().unwrap_or("");
            let chain = self.find(id).and_then(|(_, o)| {
                let c = o["effects"].clone();
                c.is_object().then_some(c)
            });
            let next = chain.map(|mut c| {
                if let Some(slots) = c["slots"].as_array_mut() {
                    for sl in slots.iter_mut() {
                        if sl["id"].as_str() == Some(slot_id) {
                            let mut params = sl["params"].as_object().cloned().unwrap_or_default();
                            params.insert(param.to_string(), json!(value));
                            sl["params"] = Value::Object(params);
                            sl["preset"] = Value::Null;
                        }
                    }
                }
                c
            });
            let kind = if a.kind == Kind::Bus { "bus" } else { "track" };
            let mut op = json!({ "op": "set_effects", "target": { "kind": kind, "id": id } });
            if let Some(c) = next {
                op["chain"] = c;
            }
            return op;
        }
        let changes = if a.target["type"] == "volume" {
            json!({ "volume_db": value })
        } else {
            json!({ "pan": js_round(value) })
        };
        let op = if a.kind == Kind::Bus {
            "set_bus"
        } else {
            "set_track"
        };
        json!({ "op": op, "id": id, "changes": changes })
    }

    /// A control of `owner` was touched (`Grab`), moved (`Move`) or let go (`Release`). Returns
    /// true when a take handled it: the caller then makes no edit of its own.
    pub fn control(&mut self, owner: &str, target: &Value, phase: Phase, value: f64) -> bool {
        if self.take.is_none() || !recordable(target) {
            return false;
        }
        let pos = self.deps.position();
        let Some(key) = self.arm(owner, target, pos, value) else {
            return false;
        };
        let pos = self.deps.position();
        let a_index = self.armed.iter().position(|(k, _)| *k == key).unwrap();
        match phase {
            Phase::Grab => {
                if let Some(t) = self.take.as_mut() {
                    t.grab(&key, pos, value);
                }
            }
            Phase::Release => {
                let writing = self.take.as_mut().is_some_and(|t| {
                    t.release(&key, pos);
                    t.writing(&key)
                });
                if !writing {
                    self.deps.live(owner, target, None);
                }
                return true;
            }
            Phase::Move => {}
        }
        // Heard at once, whatever the lane says; no undo step for each move.
        let op = self.direct_op(&self.armed[a_index].1, value);
        self.deps.apply_direct(&op);
        let writing = self.take.as_ref().is_some_and(|t| t.writing(&key));
        if writing {
            if let Some(t) = self.take.as_mut() {
                t.set(&key, pos, value);
            }
            self.deps.live(owner, target, Some(value));
        } else if phase == Phase::Move {
            if let Some(t) = self.take.as_mut() {
                t.set(&key, pos, value);
            }
        }
        true
    }

    /// Playback stopped: the controls go back where they were and the lanes take what was
    /// written, in one undoable step.
    pub fn stop(&mut self) {
        let Some(mut take) = self.take.take() else {
            return;
        };
        self.deps.clear_live();
        let results = take.finish(self.deps.position());
        let armed: Vec<(String, Armed)> = std::mem::take(&mut self.armed);
        // Controls first return to where they were, so undo brings back the lanes and nothing else.
        for (_, a) in &armed {
            let op = self.direct_op(a, a.original);
            self.deps.apply_direct(&op);
        }
        if results.is_empty() || self.deps.doc().is_none() {
            return;
        }
        let mut by_owner: Vec<(String, Vec<Value>)> = Vec::new();
        for (key, points) in &results {
            let Some((_, a)) = armed.iter().find(|(k, _)| k == key).or_else(|| {
                armed
                    .iter()
                    .find(|(_, x)| format!("{}:{}", x.owner, target_key(&x.target)) == *key)
            }) else {
                continue;
            };
            let Some((_, found)) = self.find(&a.owner) else {
                continue;
            };
            let envs: Vec<Value> = by_owner
                .iter()
                .find(|(o, _)| *o == a.owner)
                .map(|(_, e)| e.clone())
                .unwrap_or_default();
            let mut base = found.clone();
            base["envelopes"] = if envs.is_empty() {
                found["envelopes"].clone()
            } else {
                Value::Array(envs)
            };
            let tk = target_key(&a.target);
            let existing = base["envelopes"]
                .as_array()
                .and_then(|e| e.iter().find(|e| target_key(&e["target"]) == tk))
                .cloned();
            let mut lane = match existing {
                Some(l) => l,
                None => {
                    let id = self.deps.new_id();
                    new_lane(&a.target, &id)
                }
            };
            lane["enabled"] = json!(true);
            lane["points"] = points_json(points);
            let deps = &mut self.deps;
            let put = put_lane(&base, &lane, &mut || deps.new_id());
            match by_owner.iter_mut().find(|(o, _)| *o == a.owner) {
                Some(slot) => slot.1 = put,
                None => by_owner.push((a.owner.clone(), put)),
            }
        }
        let ops: Vec<Value> = by_owner
            .into_iter()
            .map(|(owner, envelopes)| {
                let mut m = Map::new();
                m.insert("op".into(), json!("set_envelopes"));
                m.insert("owner".into(), json!(owner));
                m.insert("envelopes".into(), Value::Array(envelopes));
                Value::Object(m)
            })
            .collect();
        if !ops.is_empty() {
            let op = if ops.len() == 1 {
                ops[0].clone()
            } else {
                json!({ "op": "batch", "ops": ops })
            };
            self.deps.commit("Record Automation", &op);
        }
    }
}
