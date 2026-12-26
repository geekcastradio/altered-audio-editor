// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack > Duck Music Under Voice. The rules are the app's own (`mix_routing.rs`), which is
//! checked against the web interface, so both put the same effects on the same tracks.

use serde_json::{json, Value};

use crate::form::Form;
use crate::mix_routing::{duck_plan, has_duck, with_duck, without_duck, DuckPlan, DUCK_DEPTHS};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::{Scene, View};
use crate::theme::*;

/// The most effects a Voice Chain holds.
const SLOTS: usize = 16;

/// The dialog that asks how far the music drops.
#[derive(Clone, Debug)]
pub struct Duck {
    says: String,
    /// True when a run before this one left effects that can be taken off.
    own: bool,
}

impl Duck {
    pub(crate) fn body(&self, f: &mut Form) {
        f.para(&self.says, TEXT);
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let mut out = Vec::new();
        for (id, label, _) in DUCK_DEPTHS {
            let b = foot(label, &format!("duck:{id}"));
            out.push(if id == "medium" { b.main() } else { b });
        }
        if self.own {
            out.push(foot("Remove Ducking", "duck:remove"));
        }
        out.push(foot("Cancel", "close"));
        out
    }
}

fn name_of(t: &Value) -> &str {
    t.get("name").and_then(Value::as_str).unwrap_or_default()
}

/// What is turned down, and who it listens to, in words.
fn names(plan: &DuckPlan) -> (String, String) {
    let what = match plan.targets.as_slice() {
        [one] => name_of(one).to_string(),
        many => format!("{} Ducked tracks", many.len()),
    };
    let who = match plan.keys.as_slice() {
        [one] => name_of(one).to_string(),
        many => {
            let kind = if plan.by_role { "Foreground" } else { "voice" };
            format!("{} {kind} tracks", many.len())
        }
    };
    (what, who)
}

impl View {
    /// Whether the row can be used: it needs a music track and a voice track.
    pub(crate) fn can_duck(&self) -> bool {
        self.scene == Scene::Multitrack
            && self.tracks.iter().filter(|t| !t.clips.is_empty()).count() > 0
            && self.tracks.len() > 1
    }

    fn duck_now(&self) -> Result<Option<DuckPlan>, String> {
        let s = self.session_now()?;
        let doc = serde_json::to_value(&s).map_err(|e| e.to_string())?;
        let selected = self
            .selected_track
            .and_then(|i| doc["tracks"].get(i))
            .cloned();
        Ok(duck_plan(&doc, selected.as_ref()).filter(|p| !p.keys.is_empty()))
    }

    pub(crate) fn open_duck(&mut self) {
        let plan = match self.duck_now() {
            Ok(Some(p)) => p,
            Ok(None) => {
                self.chosen =
                    Some("Select the music track. Another track needs a voice on it.".into());
                return;
            }
            Err(e) => return self.went_wrong(&e),
        };
        let (what, who) = names(&plan);
        let each = if plan.targets.len() == 1 {
            what.as_str()
        } else {
            "each one"
        };
        let says = format!(
            "Turn {what} down while {who} talks, and bring it back after. It adds plain Dynamics \
             effects to {each} that you can still edit in the Voice Chain. How far should it drop?"
        );
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Duck(Duck {
                says,
                own: plan.targets.iter().any(has_duck),
            }),
            job: None,
        });
    }

    pub(crate) fn duck_act(&mut self, what: &str, rest: &str) {
        if what != "duck" {
            return;
        }
        let depth = DUCK_DEPTHS.iter().find(|d| d.0 == rest).map(|d| d.2);
        if depth.is_none() && rest != "remove" {
            return;
        }
        self.close_modal();
        let label = if depth.is_some() {
            "Duck Music Under Voice"
        } else {
            "Remove Ducking"
        };
        // Read and changed in one pass: a track added since the session was saved has a new id
        // each time the session is built.
        let selected = self.selected_track;
        let mut told = None;
        let done = self.run_ops(label, |_, doc| {
            let sel = selected.and_then(|i| doc["tracks"].get(i));
            let Some(plan) = duck_plan(doc, sel).filter(|p| !p.keys.is_empty()) else {
                return Ok(Vec::new());
            };
            let (what, who) = names(&plan);
            let keys: Vec<String> = plan
                .keys
                .iter()
                .filter_map(|k| Some(k.get("id")?.as_str()?.to_string()))
                .collect();
            let mut ops = Vec::new();
            let mut full = Vec::new();
            for t in &plan.targets {
                let chain = match t.get("effects") {
                    Some(c) if c.is_object() => c.clone(),
                    _ => json!({
                        "enabled": true, "input_gain_db": 0.0, "output_gain_db": 0.0,
                        "mix": 1.0, "slots": [],
                    }),
                };
                let mut new_id = || crate::session::model::new_id().to_string();
                let next = match depth {
                    Some(db) => with_duck(&chain, &keys, db, &mut new_id, SLOTS),
                    None => Some(without_duck(&chain)),
                };
                match next {
                    Some(chain) => ops.push(json!({
                        "op": "set_effects",
                        "target": { "kind": "track", "id": t.get("id") },
                        "chain": chain,
                    })),
                    None => full.push(name_of(t).to_string()),
                }
            }
            told = Some((what, who, full, plan.targets.len() == 1));
            Ok(ops)
        });
        let done = match done {
            Ok(d) => d,
            Err(e) => return self.went_wrong(&e),
        };
        let Some((what, who, full, one)) = told else {
            return;
        };
        if !done {
            self.chosen = Some(format!(
                "{}: the Voice Chain is full, it holds {SLOTS} effects.",
                full.join(", ")
            ));
            return;
        }
        let skipped = if full.is_empty() {
            String::new()
        } else {
            format!(
                " {} was skipped because its Voice Chain is full.",
                full.join(", ")
            )
        };
        let s = if one { "s" } else { "" };
        self.chosen = Some(match depth {
            Some(db) => format!(
                "{what} now duck{s} about {db} dB under {who}. Adjust it in the Voice Chain.{skipped}"
            ),
            None => format!("Removed ducking from {what}."),
        });
    }
}
