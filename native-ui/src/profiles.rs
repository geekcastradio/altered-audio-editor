// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack > Host Profile: a per-person starting Voice Chain with the breath gate set for how
//! close that person is to the mic. The same three profiles and the same chains as the web
//! interface (`src/app/host-profiles.ts`), read from the app's own preset file.

use serde_json::{json, Value};

use crate::edits::Edit;
use crate::multitrack::{Levels, Slot};
use crate::shell::{Scene, View};

pub struct Profile {
    pub id: &'static str,
    pub name: &'static str,
    pub gate_db: f32,
    pub guest: bool,
}

pub const PROFILES: [Profile; 3] = [
    Profile {
        id: "close-mic",
        name: "Close Mic",
        gate_db: -14.0,
        guest: false,
    },
    Profile {
        id: "standard-mic",
        name: "Standard Mic",
        gate_db: -20.0,
        guest: false,
    },
    Profile {
        id: "remote-guest",
        name: "Remote Guest",
        gate_db: -30.0,
        guest: true,
    },
];

const GATE: &str = "altaudio.breath_gate";

/// The chain a profile puts on a track, with its input, output and mix levels.
pub fn chain(p: &Profile) -> Option<(Vec<Slot>, Levels)> {
    let file: Value =
        serde_json::from_str(include_str!("../../src-tauri/data/voice-presets.json")).ok()?;
    let wanted = if p.guest {
        "Remote Guest Cleanup"
    } else {
        "Podcast Voice"
    };
    let preset = file["builtin"]
        .as_array()?
        .iter()
        .find(|e| e["name"] == wanted)?;
    let preset = &preset["chain"];
    let mut slots: Vec<Slot> = preset["slots"]
        .as_array()?
        .iter()
        .filter_map(|s| {
            let effect = s["effect"].as_str()?.to_string();
            let mut params = s["params"].clone();
            // Phone band: the low-pass keeps call-codec fizz out above 7 kHz.
            if p.guest && effect == "altaudio.parametric_eq" {
                params["lp_on"] = json!(1);
                params["lp_freq"] = json!(7000);
            }
            Some(Slot {
                effect,
                enabled: true,
                params: serde_json::from_value(params).ok()?,
                preset: None,
                ..Default::default()
            })
        })
        .filter(|s| s.effect != GATE)
        .collect();
    slots.push(Slot {
        effect: GATE.into(),
        enabled: true,
        params: serde_json::from_value(json!({
            "threshold": p.gate_db, "attack": 2, "hold": 50, "release": 200, "range": -30
        }))
        .ok()?,
        preset: None,
        ..Default::default()
    });
    let level = |key: &str, or: f32| preset[key].as_f64().map_or(or, |v| v as f32);
    let base = Levels::default();
    Some((
        slots,
        Levels {
            input_db: level("input_gain_db", base.input_db),
            output_db: level("output_gain_db", base.output_db),
            mix: level("mix", base.mix),
            on: true,
            after: base.after,
        },
    ))
}

impl View {
    /// Gives the selected track the profile called `id` in the session file.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn use_profile(&mut self, id: &str) {
        if let Some(p) = PROFILES.iter().find(|p| p.id == id) {
            self.profile_command(&format!("Multitrack > Host Profile > {}", p.name));
        }
    }

    /// Runs a Host Profile menu row. False when `path` is not one.
    pub(crate) fn profile_command(&mut self, path: &str) -> bool {
        let Some(name) = path.strip_prefix("Multitrack > Host Profile > ") else {
            return false;
        };
        if self.scene != Scene::Multitrack {
            return false;
        }
        let Some(i) = self.selected_track.filter(|i| *i < self.tracks.len()) else {
            self.chosen = Some("Select a track first".into());
            return true;
        };
        let mut after = self.tracks.clone();
        let label = if name == "Clear Profile" {
            if after[i].profile.is_empty() {
                self.chosen = Some("The selected track has no host profile".into());
                return true;
            }
            after[i].profile.clear();
            "Clear Host Profile"
        } else {
            let name = name.split(" (").next().unwrap_or(name);
            let Some(p) = PROFILES.iter().find(|p| p.name == name) else {
                return false;
            };
            let Some((slots, levels)) = chain(p) else {
                self.chosen = Some("The profile's preset could not be read".into());
                return true;
            };
            after[i].profile = p.id.into();
            after[i].chain = slots;
            after[i].levels = levels;
            "Host Profile"
        };
        self.edit(Edit::Arrange {
            tracks_before: self.tracks.clone().into(),
            tracks_after: after.into(),
            markers_before: self.master.markers.clone(),
            markers_after: self.master.markers.clone(),
            label,
        });
        self.show_panel("voice-chain");
        self.chosen = Some(format!("{label}: {}", self.tracks[i].name));
        true
    }
}
