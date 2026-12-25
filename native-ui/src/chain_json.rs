// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A Voice Chain as the app's own rules read it, and back.

use serde_json::{json, Value};

use crate::multitrack::{Levels, Slot, SlotId};

/// The chain as the app's rules read it.
pub(crate) fn to_json(slots: &[Slot], l: Levels) -> Value {
    let one = |s: &Slot| {
        json!({
            "id": s.id.0.to_string(), "effect": s.effect, "enabled": s.enabled,
            "params": s.params, "preset": s.preset, "position": s.at,
        })
    };
    json!({
        "enabled": l.on, "input_gain_db": l.input_db, "output_gain_db": l.output_db,
        "mix": l.mix, "slots": slots.iter().map(one).collect::<Vec<_>>(),
    })
}

/// The chain the rules gave back. An effect that was there before keeps what the rules do not know
/// of: a plug-in's own settings and what an effect has loaded.
pub(crate) fn from_json(v: &Value, was: &[Slot]) -> (Vec<Slot>, Levels) {
    let one = |s: &Value| {
        let id = s["id"].as_str().and_then(|i| uuid::Uuid::parse_str(i).ok());
        let old = was.iter().find(|w| Some(w.id.0) == id);
        let mut out = old.cloned().unwrap_or_default();
        out.id = id.map_or_else(Default::default, SlotId);
        out.effect = s["effect"].as_str().unwrap_or("").to_string();
        out.enabled = s["enabled"] != false;
        out.params = serde_json::from_value(s["params"].clone()).unwrap_or_default();
        out.preset = s["preset"].as_str().map(str::to_string);
        out.at = s["position"].as_f64().map(|p| p as u32);
        out
    };
    let slots = v["slots"]
        .as_array()
        .into_iter()
        .flatten()
        .map(one)
        .collect();
    let num = |key: &str, or: f64| v[key].as_f64().unwrap_or(or) as f32;
    let levels = Levels {
        input_db: num("input_gain_db", 0.0),
        output_db: num("output_gain_db", 0.0),
        mix: num("mix", 1.0),
        on: v["enabled"] != false,
        after: v["after_fader"] == true,
    };
    (slots, levels)
}
