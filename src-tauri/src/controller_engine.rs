// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Hardware controllers at work: takes messages from fader boxes and control surfaces and turns
//! them into the same edits the mouse makes. A fader moved while a take records goes through the
//! take (so Write, Latch and Touch work with a real fader); otherwise it is an ordinary undoable
//! edit, merged with the moves before it. The Rust copy of `Controller` in
//! `src/app/controller/controller.ts`, tested against `shared-fixtures/controller.json`.
//!
//! A surface shows eight tracks at a time. `bank` is how far along the tracks it is; Mackie
//! surfaces page with their bank buttons. The session, messages, bindings and ops are JSON, as
//! the interface holds them. The TypeScript starts a timer with a callback; here the app starts
//! the timer ([`ControllerDeps::set_timer`]) and calls [`Controller::fire_timer`] when it runs
//! out, which does what the callback did.

use crate::auto_take::Phase;
use crate::controller_map::{frames, matches, pan_at, position, turn};
use crate::fader::fader_to_db;
use crate::js_compat::js_round;
use crate::mix_routing::bus_op;
use crate::panel_nav::track_op;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// A moved fader counts as let go this long after its last move, when the surface sends no touch message.
pub const IDLE_RELEASE_MS: u64 = 400;

/// What the controller needs from the app.
pub trait ControllerDeps {
    /// The open session, if any.
    fn doc(&self) -> Option<Value>;
    /// Applies an op as an undoable edit.
    fn edit(&mut self, label: &str, op: &Value);
    /// A control of a track or bus was touched, moved or let go: lets a take handle it. True
    /// when a take did.
    fn auto_control(&mut self, owner: &str, target: &Value, phase: Phase, value: f64) -> bool;
    /// Runs a menu command by its id.
    fn run_action(&mut self, id: &str);
    /// Called when the bank changes, so the screen can say where the surface is.
    fn on_bank(&mut self, bank: usize);
    /// Whether messages can be sent back to a device at all.
    fn can_send(&self) -> bool;
    /// Sends MIDI messages back to a device (by its input name).
    fn send(&mut self, port: &str, messages: &[Vec<i64>]);
    /// Whether the person switched feedback on.
    fn feedback(&self) -> bool;
    /// The devices listened to, which feedback is sent to.
    fn ports(&self) -> Vec<String>;
    /// Starts a timer of `ms`; the app calls `fire_timer` with the returned handle when it runs out.
    fn set_timer(&mut self, ms: u64) -> u64;
    fn clear_timer(&mut self, handle: u64);
    /// Whether soloing one strip unsolos the others (the app setting).
    fn solo_exclusive(&self) -> bool;
    /// The control learned: `{ kind, channel, number }`.
    fn on_learned(&mut self, source: &Value);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Track,
    Bus,
}

struct Strip {
    kind: Kind,
    doc: Value,
}

struct Idle {
    handle: u64,
    id: String,
    is_volume: bool,
    value: f64,
}

pub struct Controller<D: ControllerDeps> {
    deps: D,
    bindings: Vec<Value>,
    pub bank: usize,
    /// The latest message, for the Controllers dialog to show so a person can see their device is heard.
    pub last_message: Option<Value>,
    learning: Option<u64>,
    next_learn: u64,
    idle: Vec<(String, Idle)>,
    held: HashSet<String>,
    /// What was last sent for each control, so a repeat is skipped.
    sent: HashMap<String, String>,
    /// Faders let go since the last sync: send their position even if it matches what was sent.
    flush: HashSet<String>,
}

fn num(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

impl<D: ControllerDeps> Controller<D> {
    pub fn new(deps: D) -> Self {
        Self {
            deps,
            bindings: Vec::new(),
            bank: 0,
            last_message: None,
            learning: None,
            next_learn: 0,
            idle: Vec::new(),
            held: HashSet::new(),
            sent: HashMap::new(),
            flush: HashSet::new(),
        }
    }

    pub fn deps(&self) -> &D {
        &self.deps
    }

    pub fn deps_mut(&mut self) -> &mut D {
        &mut self.deps
    }

    pub fn set_bindings(&mut self, b: Vec<Value>) {
        self.bindings = b;
        self.sent.clear();
    }

    fn idle_has(&self, key: &str) -> bool {
        self.idle.iter().any(|(k, _)| k == key)
    }

    /// Tells the surface where things are now: motorized fader positions and button and ring
    /// lights. Only what changed is sent (`force` sends it all). A fader being touched or moved
    /// is left alone, so it is never fought; it gets its position once it is let go.
    pub fn sync(&mut self, force: bool) {
        let ports = self.deps.ports();
        if !self.deps.can_send() || !self.deps.feedback() || ports.is_empty() {
            self.flush.clear();
            return;
        }
        let doc = self.deps.doc();
        let strips: Vec<Option<Value>> = self
            .strips()
            .into_iter()
            .skip(self.bank)
            .take(64)
            .map(|s| Some(s.doc))
            .collect();
        let master = doc
            .as_ref()
            .map_or(0.0, |d| d["master"]["volume_db"].as_f64().unwrap_or(0.0));
        let mut out: Vec<Vec<i64>> = Vec::new();
        for f in frames(&self.bindings, &strips, master) {
            let hold = f["hold"].as_str();
            if let Some(h) = hold {
                if self.held.contains(h) || self.idle_has(h) {
                    continue;
                }
            }
            let bytes: Vec<i64> = f["bytes"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_i64).collect())
                .unwrap_or_default();
            let key = f["key"].as_str().unwrap_or("").to_string();
            let sig = bytes
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let released = hold.is_some_and(|h| self.flush.contains(h));
            if !force && !released && self.sent.get(&key) == Some(&sig) {
                continue;
            }
            self.sent.insert(key, sig);
            out.push(bytes);
        }
        self.flush.clear();
        if !out.is_empty() {
            for p in &ports {
                self.deps.send(p, &out);
            }
        }
    }

    /// A fader was let go: put the surface's fader where the screen has it.
    fn let_go(&mut self, key: &str) {
        self.flush.insert(key.to_string());
        self.sync(false);
    }

    /// The next control touched is reported to `on_learned` and does nothing else. Returns an id
    /// for `cancel_learn`.
    pub fn learn(&mut self) -> u64 {
        self.next_learn += 1;
        self.learning = Some(self.next_learn);
        self.next_learn
    }

    /// Stops waiting, unless a later `learn` has taken over.
    pub fn cancel_learn(&mut self, id: u64) {
        if self.learning == Some(id) {
            self.learning = None;
        }
    }

    /// The strips a surface shows: tracks not hidden, then buses (the Mixer's order).
    fn strips(&self) -> Vec<Strip> {
        let Some(doc) = self.deps.doc() else {
            return Vec::new();
        };
        let list = |key: &str| doc[key].as_array().cloned().unwrap_or_default();
        let tracks = list("tracks")
            .into_iter()
            .filter(|t| !t["hidden"].as_bool().unwrap_or(false))
            .map(|t| Strip {
                kind: Kind::Track,
                doc: t,
            });
        let buses = list("buses").into_iter().map(|b| Strip {
            kind: Kind::Bus,
            doc: b,
        });
        tracks.chain(buses).collect()
    }

    fn strip(&self, track: usize) -> Option<Strip> {
        self.strips().into_iter().nth(track + self.bank)
    }

    /// Handles one message. Returns true when something was bound to it (or it was taken for learning).
    pub fn handle(&mut self, m: &Value) -> bool {
        self.last_message = Some(m.clone());
        if self.learning.is_some() {
            // A fader or knob sends a stream of messages and a button a press and a release: take the first press or move.
            if m["kind"] == "note" && m["value"].as_f64() == Some(0.0) {
                return true;
            }
            self.learning = None;
            let source =
                json!({ "kind": m["kind"], "channel": m["channel"], "number": m["number"] });
            self.deps.on_learned(&source);
            return true;
        }
        let mut used = false;
        for b in self.bindings.clone() {
            if !matches(&b, m) {
                continue;
            }
            used = true;
            self.apply(&b, m);
        }
        used
    }

    fn apply(&mut self, b: &Value, m: &Value) {
        let t = &b["target"];
        let value = num(m, "value");
        let track = t["track"].as_u64().unwrap_or(0) as usize;
        match t["type"].as_str().unwrap_or("") {
            "volume" | "pan" => self.level(t, b, m),
            "touch" => self.touch(track, value > 0.0),
            "master" => self.master(b, m),
            "mute" | "solo" | "arm" => {
                if value > 0.0 {
                    self.toggle(t);
                }
            }
            "action" => {
                if value > 0.0 {
                    self.deps.run_action(t["action"].as_str().unwrap_or(""));
                }
            }
            "bank" if value > 0.0 => self.page(t["by"].as_f64().unwrap_or(0.0)),
            _ => {}
        }
    }

    fn page(&mut self, by: f64) {
        let total = self.strips().len() as f64;
        let next = (self.bank as f64 + by).min((total - 1.0).max(0.0)).max(0.0);
        self.bank = next as usize;
        self.deps.on_bank(self.bank);
        self.sync(true);
    }

    fn level(&mut self, t: &Value, b: &Value, m: &Value) {
        let Some(s) = self.strip(t["track"].as_u64().unwrap_or(0) as usize) else {
            return;
        };
        let is_volume = t["type"] == "volume";
        let cur = num(&s.doc, if is_volume { "volume_db" } else { "pan" });
        let value = if b["relative"] == json!(true) {
            let d = turn(num(m, "value"));
            if d == 0.0 {
                return;
            }
            if is_volume {
                (-96f64).max(12f64.min(js_round((cur + d * 0.5) * 10.0) / 10.0))
            } else {
                (-100f64).max(100f64.min(cur + d * 2.0))
            }
        } else {
            let pos = position(m["kind"].as_str().unwrap_or(""), num(m, "value"));
            if is_volume {
                fader_to_db(pos)
            } else {
                pan_at(pos)
            }
        };
        self.move_strip(&s, is_volume, value);
    }

    /// Moves a strip's fader or pan: through a take when one is recording, else as an edit.
    fn move_strip(&mut self, s: &Strip, is_volume: bool, value: f64) {
        let id = s.doc["id"].as_str().unwrap_or("").to_string();
        let kind = if is_volume { "volume" } else { "pan" };
        let key = format!("{id}:{kind}");
        let cur = num(&s.doc, if is_volume { "volume_db" } else { "pan" });
        let target = json!({ "type": kind });
        if !self.held.contains(&key) && !self.idle_has(&key) {
            self.deps.auto_control(&id, &target, Phase::Grab, cur);
        }
        if !self.held.contains(&key) {
            self.rearm(&key, &id, is_volume, value);
        }
        if self.deps.auto_control(&id, &target, Phase::Move, value) {
            return;
        }
        let changes = if is_volume {
            json!({ "volume_db": value })
        } else {
            json!({ "pan": value })
        };
        let doc = self.deps.doc();
        let exclusive = self.deps.solo_exclusive();
        let op = if s.kind == Kind::Bus {
            bus_op(doc.as_ref(), &id, &changes, exclusive)
        } else {
            track_op(doc.as_ref(), &id, &changes, exclusive)
        };
        let label = match (is_volume, s.kind) {
            (true, Kind::Bus) => "Bus Volume",
            (true, Kind::Track) => "Track Volume",
            (false, Kind::Bus) => "Bus Pan",
            (false, Kind::Track) => "Track Pan",
        };
        self.deps.edit(label, &op);
    }

    fn rearm(&mut self, key: &str, id: &str, is_volume: bool, value: f64) {
        if let Some(pos) = self.idle.iter().position(|(k, _)| k == key) {
            let old = self.idle[pos].1.handle;
            self.deps.clear_timer(old);
        }
        let handle = self.deps.set_timer(IDLE_RELEASE_MS);
        let entry = Idle {
            handle,
            id: id.to_string(),
            is_volume,
            value,
        };
        match self.idle.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = entry,
            None => self.idle.push((key.to_string(), entry)),
        }
    }

    /// A timer started by the controller ran out: the fader counts as let go.
    pub fn fire_timer(&mut self, handle: u64) {
        let Some(pos) = self.idle.iter().position(|(_, i)| i.handle == handle) else {
            return;
        };
        let (key, idle) = self.idle.remove(pos);
        let kind = if idle.is_volume { "volume" } else { "pan" };
        self.deps.auto_control(
            &idle.id,
            &json!({ "type": kind }),
            Phase::Release,
            idle.value,
        );
        if idle.is_volume {
            self.let_go(&key);
        }
    }

    /// A Mackie fader's touch sensor: exact grab and release, so no idle timer.
    fn touch(&mut self, track: usize, down: bool) {
        let Some(s) = self.strip(track) else { return };
        let id = s.doc["id"].as_str().unwrap_or("").to_string();
        let key = format!("{id}:volume");
        let target = json!({ "type": "volume" });
        let vol = num(&s.doc, "volume_db");
        if down {
            self.held.insert(key);
            self.deps.auto_control(&id, &target, Phase::Grab, vol);
        } else if self.held.remove(&key) {
            self.deps.auto_control(&id, &target, Phase::Release, vol);
            self.let_go(&key);
        }
    }

    fn master(&mut self, b: &Value, m: &Value) {
        let Some(doc) = self.deps.doc() else { return };
        let cur = doc["master"]["volume_db"].as_f64().unwrap_or(0.0);
        let db = if b["relative"] == json!(true) {
            let d = turn(num(m, "value"));
            if d == 0.0 {
                return;
            }
            (-60f64).max(12f64.min(js_round((cur + d * 0.5) * 10.0) / 10.0))
        } else {
            fader_to_db(position(m["kind"].as_str().unwrap_or(""), num(m, "value")))
        };
        self.deps.edit(
            "Master Volume",
            &json!({ "op": "set_master_volume", "volume_db": db }),
        );
    }

    fn toggle(&mut self, t: &Value) {
        let Some(s) = self.strip(t["track"].as_u64().unwrap_or(0) as usize) else {
            return;
        };
        let id = s.doc["id"].as_str().unwrap_or("").to_string();
        let doc = self.deps.doc();
        let exclusive = self.deps.solo_exclusive();
        let ty = t["type"].as_str().unwrap_or("");
        if ty == "arm" {
            if s.kind == Kind::Track {
                let armed = s.doc["record_armed"].as_bool().unwrap_or(false);
                let op = track_op(
                    doc.as_ref(),
                    &id,
                    &json!({ "record_armed": !armed }),
                    exclusive,
                );
                self.deps.edit("Arm Track", &op);
            }
            return;
        }
        let key = if ty == "mute" { "muted" } else { "solo" };
        let next = !s.doc[key].as_bool().unwrap_or(false);
        let label = format!(
            "{}{} {}",
            if next { "" } else { "Un" },
            if ty == "mute" { "Mute" } else { "Solo" },
            if s.kind == Kind::Bus { "Bus" } else { "Track" }
        );
        let changes = json!({ key: next });
        let op = if s.kind == Kind::Bus {
            bus_op(doc.as_ref(), &id, &changes, exclusive)
        } else {
            track_op(doc.as_ref(), &id, &changes, exclusive)
        };
        self.deps.edit(&label, &op);
    }
}
