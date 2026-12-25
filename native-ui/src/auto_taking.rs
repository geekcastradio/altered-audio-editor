// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Recording automation: while a session plays, the volumes and pans of tracks and buses in Write,
//! Latch or Touch go into their lanes as they are moved, as one undo step when it stops. The rules
//! are the app's own (`auto_take.rs`); here they get the window's knobs and faders.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::auto_take::{AutoTake, AutoTakeDeps, Phase};
use crate::dials::Dial;
use crate::engine::automation::{clear_live, set_live, LiveKey};
use crate::session::model::Id;
use crate::shell::View;

/// What the rules ask of the window, done once they return.
enum Ask {
    /// A volume or pan put at a value with no undo step.
    Set(String, Value),
    /// The settings of an effect in a chain.
    Chain(Value),
    Commit(Value),
}

pub struct Deps {
    pub(crate) doc: Value,
    pub(crate) position: f64,
    thin: f64,
    asks: Vec<Ask>,
}

impl AutoTakeDeps for Deps {
    fn doc(&self) -> Option<Value> {
        Some(self.doc.clone())
    }
    fn position(&self) -> f64 {
        self.position
    }
    fn thin(&self) -> f64 {
        self.thin
    }
    fn apply_direct(&mut self, op: &Value) {
        if op["op"] == "set_effects" {
            self.asks.push(Ask::Chain(op["chain"].clone()));
            return;
        }
        let id = op["id"].as_str().unwrap_or_default().to_string();
        self.asks.push(Ask::Set(id, op["changes"].clone()));
    }
    fn commit(&mut self, _: &str, op: &Value) {
        self.asks.push(Ask::Commit(op.clone()));
    }
    fn live(&mut self, owner: &str, target: &Value, value: Option<f64>) {
        let key = match target["type"].as_str() {
            Some("volume") => LiveKey::Volume,
            Some("pan") => LiveKey::Pan,
            Some("effect_param") => {
                let slot = serde_json::from_value::<Id>(target["slot_id"].clone());
                let param = target["param"].as_str();
                let (Ok(slot), Some(param)) = (slot, param) else {
                    return;
                };
                LiveKey::Param(slot, param.into())
            }
            _ => return,
        };
        if let Ok(id) = serde_json::from_value::<Id>(json!(owner)) {
            set_live(id, key, value.map(|v| v as f32));
        }
    }
    fn clear_live(&mut self) {
        clear_live();
    }
    fn catalog(&self) -> Vec<Value> {
        Vec::clone(&Arc::unwrap_or_clone(crate::auto_rows::catalog()))
    }
    fn new_id(&mut self) -> String {
        crate::session::model::new_id().to_string()
    }
}

pub type Taking = AutoTake<Deps>;

impl View {
    pub(crate) fn samples_now(&self) -> f64 {
        (f64::from(self.playhead) * f64::from(self.session_rate)).round()
    }

    /// Once a frame: a take begins when playback does, if a track or bus records its moves, and
    /// ends with it.
    pub(crate) fn auto_take_tick(&mut self) {
        self.wheel_let_go(!self.playing);
        if self.playing == self.auto_take.is_some() {
            return;
        }
        if let Some(mut take) = self.auto_take.take() {
            take.deps_mut().position = self.samples_now();
            take.stop();
            self.auto_asked(&mut take);
            return;
        }
        let writes = |m: &str| matches!(m, "write" | "latch" | "touch");
        let session = matches!(
            self.scene,
            crate::shell::Scene::Multitrack | crate::shell::Scene::Mixer
        );
        let any = self.tracks.iter().any(|t| writes(&t.row.auto))
            || self.master.buses.iter().any(|b| writes(&b.auto));
        if !session || !any {
            return;
        }
        let doc = self
            .session_now()
            .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()));
        let Ok(doc) = doc else { return };
        let percent = self.saved_value("app.settings")["autoThinPercent"].as_f64();
        let mut take = AutoTake::new(Deps {
            doc,
            position: self.samples_now(),
            thin: percent.unwrap_or(0.3).clamp(0.0, 2.0) / 100.0,
            asks: Vec::new(),
        });
        take.start();
        self.auto_asked(&mut take);
        self.auto_take = Some(take);
    }

    /// A knob or fader was taken hold of, moved or let go. True when a take has it, and it is then
    /// no edit of its own.
    pub(crate) fn auto_control(&mut self, dial: Dial, phase: Phase) -> bool {
        let Some(mut take) = self.auto_take.take() else {
            return false;
        };
        let doc = &take.deps().doc;
        let (list, i, target) = match dial {
            Dial::Volume(i) => ("tracks", i, "volume"),
            Dial::Pan(i) => ("tracks", i, "pan"),
            Dial::BusVolume(b) => ("buses", b, "volume"),
            Dial::BusPan(b) => ("buses", b, "pan"),
            Dial::Master => {
                self.auto_take = Some(take);
                return false;
            }
        };
        let id = doc[list][i]["id"].as_str().unwrap_or_default().to_string();
        let value = dial.get(&self.tracks, &self.master).unwrap_or(0.0);
        take.deps_mut().position = self.samples_now();
        let has = take.control(&id, &json!({ "type": target }), phase, f64::from(value));
        self.auto_asked(&mut take);
        self.auto_take = Some(take);
        has
    }

    /// The same for a setting of an effect in the chain of a track or bus.
    pub(crate) fn auto_effect(
        &mut self,
        track: usize,
        slot: crate::multitrack::SlotId,
        param: &str,
        phase: Phase,
        value: f64,
    ) -> bool {
        let Some(mut take) = self.auto_take.take() else {
            return false;
        };
        let (list, i) = match crate::multitrack::bus_number(track) {
            Some(b) => ("buses", b),
            None => ("tracks", track),
        };
        let id = take.deps().doc[list][i]["id"].as_str().unwrap_or_default();
        let id = id.to_string();
        take.deps_mut().position = self.samples_now();
        let target = json!({ "type": "effect_param", "slot_id": slot.0, "param": param });
        let has = take.control(&id, &target, phase, value);
        self.auto_asked(&mut take);
        self.auto_take = Some(take);
        has
    }

    /// Does what the rules asked for.
    pub(crate) fn auto_asked(&mut self, take: &mut Taking) {
        let asks = std::mem::take(&mut take.deps_mut().asks);
        let doc = &take.deps().doc;
        let place = |id: &str| {
            let find = |list: &str| {
                let all = doc[list].as_array()?;
                all.iter().position(|o| o["id"] == id)
            };
            find("tracks")
                .map(|i| (true, i))
                .or_else(|| find("buses").map(|b| (false, b)))
        };
        for ask in asks {
            match ask {
                Ask::Set(id, changes) => {
                    let Some((track, i)) = place(&id) else {
                        continue;
                    };
                    let (volume, pan) = if track {
                        (Dial::Volume(i), Dial::Pan(i))
                    } else {
                        (Dial::BusVolume(i), Dial::BusPan(i))
                    };
                    for (dial, key) in [(volume, "volume_db"), (pan, "pan")] {
                        if let Some(v) = changes[key].as_f64() {
                            dial.set(&mut self.tracks, &mut self.master, v as f32);
                        }
                    }
                }
                Ask::Chain(chain) => {
                    let mut all: Vec<&mut crate::multitrack::Slot> = self
                        .tracks
                        .iter_mut()
                        .flat_map(|t| t.chain.iter_mut())
                        .chain(
                            self.master
                                .buses
                                .iter_mut()
                                .flat_map(|b| b.chain.iter_mut()),
                        )
                        .collect();
                    for s in chain["slots"].as_array().into_iter().flatten() {
                        let id = s["id"].as_str().unwrap_or_default();
                        let Some(own) = all.iter_mut().find(|o| o.id.0.to_string() == id) else {
                            continue;
                        };
                        for (k, v) in s["params"].as_object().into_iter().flatten() {
                            if let Some(v) = v.as_f64() {
                                own.params.insert(k.clone(), v);
                            }
                        }
                    }
                }
                Ask::Commit(op) => {
                    let ops = match op["op"].as_str() {
                        Some("batch") => op["ops"].as_array().cloned().unwrap_or_default(),
                        _ => vec![op],
                    };
                    let picked = (self.selected_track, self.selected_bus);
                    self.run_ops_said("Record Automation", "Nothing was recorded.", |_, now| {
                        let one = |op: &Value| {
                            // A track made in this window has a new id each time it is asked for.
                            let (track, i) = place(op["owner"].as_str()?)?;
                            let list = if track { "tracks" } else { "buses" };
                            let mut op = op.clone();
                            op["owner"] = now[list][i]["id"].clone();
                            Some(op)
                        };
                        Ok(ops.iter().filter_map(one).collect())
                    });
                    (self.selected_track, self.selected_bus) = picked;
                }
            }
        }
    }
}
