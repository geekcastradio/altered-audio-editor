// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Voice Chain presets the app ships with (`src-tauri/data/voice-presets.json`, read as it is):
//! whole chains with their settings and the levels around them, picked from a list.

use crate::dialogs::{Op, Snapshot};
use crate::multitrack::{Levels, Slot};
use serde::Deserialize;
use std::sync::OnceLock;

/// The key of the list of presets as a dialog.
pub const PICKER: &str = "preset-picker";

#[derive(Debug, Clone)]
pub struct Preset {
    pub name: String,
    pub group: String,
    pub slots: Vec<Slot>,
    pub levels: Levels,
}

#[derive(Deserialize)]
struct File {
    builtin: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    #[serde(default)]
    group: String,
    chain: Chain,
}

#[derive(Deserialize)]
struct Chain {
    #[serde(default)]
    input_gain_db: f64,
    #[serde(default)]
    output_gain_db: f64,
    #[serde(default = "one")]
    mix: f64,
    #[serde(default)]
    slots: Vec<Raw>,
}

#[derive(Deserialize)]
struct Raw {
    effect: String,
    #[serde(default = "yes")]
    enabled: bool,
    #[serde(default)]
    params: std::collections::BTreeMap<String, f64>,
}

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}

/// The presets the app ships with, in its order.
pub fn builtin() -> &'static [Preset] {
    static ALL: OnceLock<Vec<Preset>> = OnceLock::new();
    ALL.get_or_init(|| {
        let text = include_str!("../../src-tauri/data/voice-presets.json");
        let file: File = serde_json::from_str(text).expect("the app's voice presets");
        file.builtin
            .into_iter()
            .map(|e| Preset {
                name: e.name,
                group: e.group,
                levels: Levels {
                    input_db: e.chain.input_gain_db as f32,
                    output_db: e.chain.output_gain_db as f32,
                    mix: e.chain.mix as f32,
                    on: true,
                    after: false,
                },
                slots: e
                    .chain
                    .slots
                    .into_iter()
                    .map(|s| Slot {
                        effect: s.effect,
                        enabled: s.enabled,
                        params: s.params,
                        preset: None,
                        ..Default::default()
                    })
                    .collect(),
            })
            .collect()
    })
}

/// The preset called `name`.
pub fn named(name: &str) -> Option<&'static Preset> {
    builtin().iter().find(|p| p.name == name)
}

/// The key under which the user's own presets are kept in the preferences (the web page's key, so
/// both interfaces share them).
pub const USER_KEY: &str = "voiceChain.presets";

#[cfg(all(feature = "media", not(test)))]
/// The presets the person saved, from the preferences in `dir`.
pub fn user(dir: &std::path::Path) -> Vec<Preset> {
    let values = crate::session::preferences::load_preferences(dir);
    let Some(list) = values.get(USER_KEY).and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|v| serde_json::from_value::<Entry>(v.clone()).ok())
        .filter(|e| !e.name.trim().is_empty())
        .map(from_entry)
        .collect()
}

#[cfg(all(feature = "media", not(test)))]
fn from_entry(e: Entry) -> Preset {
    Preset {
        name: e.name,
        group: e.group,
        levels: Levels {
            input_db: e.chain.input_gain_db as f32,
            output_db: e.chain.output_gain_db as f32,
            mix: e.chain.mix as f32,
            on: true,
            after: false,
        },
        slots: e
            .chain
            .slots
            .into_iter()
            .map(|s| Slot {
                effect: s.effect,
                enabled: s.enabled,
                params: s.params,
                preset: None,
                ..Default::default()
            })
            .collect(),
    }
}

/// Keeps `chain` as the user's preset `name` in the preferences in `dir` (replacing one of that
/// name), sorted by name as the web page keeps them. Every other preference stays as it is.
#[cfg(all(feature = "media", not(test)))]
pub fn save_user(
    dir: &std::path::Path,
    name: &str,
    slots: &[Slot],
    levels: Levels,
) -> Result<(), String> {
    if builtin().iter().any(|p| p.name == name) {
        return Err(format!(
            "\"{name}\" is a built-in preset. Pick another name."
        ));
    }
    let mut values = crate::session::preferences::load_preferences(dir);
    let mut list: Vec<serde_json::Value> = values
        .get(USER_KEY)
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    list.retain(|v| v.get("name").and_then(serde_json::Value::as_str) != Some(name));
    list.push(serde_json::json!({
        "name": name,
        "group": "Voice chains",
        "chain": {
            "enabled": true,
            "input_gain_db": levels.input_db,
            "output_gain_db": levels.output_db,
            "mix": levels.mix,
            "slots": slots.iter().map(|s| serde_json::json!({
                "effect": s.effect,
                "enabled": s.enabled,
                "params": s.params,
            })).collect::<Vec<_>>(),
        }
    }));
    list.sort_by(|a, b| {
        let n = |v: &serde_json::Value| v["name"].as_str().unwrap_or("").to_lowercase();
        n(a).cmp(&n(b))
    });
    values.insert(USER_KEY.to_string(), serde_json::Value::Array(list));
    crate::session::preferences::save_preferences(dir, values).map_err(|e| e.to_string())
}

/// Takes the user's preset `name` out of the preferences in `dir`.
#[cfg(all(feature = "media", not(test)))]
pub fn delete_user(dir: &std::path::Path, name: &str) -> Result<(), String> {
    let mut values = crate::session::preferences::load_preferences(dir);
    if let Some(serde_json::Value::Array(list)) = values.get_mut(USER_KEY) {
        list.retain(|v| v.get("name").and_then(serde_json::Value::as_str) != Some(name));
    }
    crate::session::preferences::save_preferences(dir, values).map_err(|e| e.to_string())
}

/// Registers the list of presets (the app's and the person's own) as a dialog of buttons in three
/// columns, with Cancel, and gives its key. Made again when `user` changes.
pub fn picker() -> &'static str {
    // Made with the app's presets alone unless the person's own were put in it already.
    if crate::dialogs::dialog_for(crate::shell::Scene::Multitrack, PICKER).is_none() {
        picker_with(&[]);
    }
    PICKER
}

/// The list with the person's own presets after the app's.
pub fn picker_with(user: &[Preset]) -> &'static str {
    {
        let mut all: Vec<&Preset> = builtin().iter().collect();
        all.extend(user.iter());
        let rows = all.len().div_ceil(3);
        let (w, h) = (676.0f32, 100.0 + rows as f32 * 28.0);
        let (x0, y0) = ((1600.0 - w) / 2.0, ((900.0 - h) / 2.0).max(10.0));
        let text = |t: &str, x: f32, y: f32, c: [u8; 4], bold: bool| Op::Text {
            text: t.to_string(),
            x,
            y,
            w: 200.0,
            h: 20.0,
            s: 13.0,
            wt: if bold { 600.0 } else { 400.0 },
            mono: false,
            c,
            input: false,
            boxx: 0.0,
            boxw: 0.0,
            empty: false,
        };
        let mut ops = vec![
            Op::Rect {
                x: 0.0,
                y: 0.0,
                w: 1600.0,
                h: 900.0,
                c: [0, 0, 0, 128],
                r: 0.0,
            },
            Op::Rect {
                x: x0,
                y: y0,
                w,
                h,
                c: [49, 49, 55, 255],
                r: 5.0,
            },
            Op::Stroke {
                x: x0,
                y: y0,
                w,
                h,
                c: [88, 88, 97, 255],
                r: 5.0,
                t: 1.0,
            },
            Op::Rect {
                x: x0 + 1.0,
                y: y0 + 1.0,
                w: w - 2.0,
                h: 40.0,
                c: [198, 199, 206, 255],
                r: 6.0,
            },
            text(
                "Voice Chain presets",
                x0 + 15.0,
                y0 + 11.0,
                [26, 26, 30, 255],
                true,
            ),
        ];
        for (n, p) in all.iter().copied().enumerate() {
            let (col, row) = (n % 3, n / 3);
            let (bx, by) = (
                x0 + 12.0 + col as f32 * 218.0,
                y0 + 52.0 + row as f32 * 28.0,
            );
            ops.push(Op::Rect {
                x: bx,
                y: by,
                w: 210.0,
                h: 24.0,
                c: [59, 59, 66, 255],
                r: 3.0,
            });
            ops.push(Op::Stroke {
                x: bx,
                y: by,
                w: 210.0,
                h: 24.0,
                c: [88, 88, 97, 255],
                r: 3.0,
                t: 1.0,
            });
            ops.push(Op::Button {
                x: bx,
                y: by,
                w: 210.0,
                h: 24.0,
                label: p.name.clone(),
                primary: false,
                off: false,
            });
            ops.push(text(
                &p.name,
                bx + 8.0,
                by + 3.0,
                [222, 222, 226, 255],
                false,
            ));
        }
        let (bx, by) = (x0 + w - 88.0, y0 + h - 38.0);
        ops.push(Op::Rect {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            c: [59, 59, 66, 255],
            r: 3.0,
        });
        ops.push(Op::Stroke {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            c: [88, 88, 97, 255],
            r: 3.0,
            t: 1.0,
        });
        ops.push(Op::Button {
            x: bx,
            y: by,
            w: 76.0,
            h: 26.0,
            label: "Cancel".into(),
            primary: false,
            off: false,
        });
        ops.push(text(
            "Cancel",
            bx + 20.0,
            by + 4.0,
            [222, 222, 226, 255],
            false,
        ));
        crate::dialogs::replace(
            PICKER,
            Snapshot {
                title: "Voice Chain presets".into(),
                ops,
            },
        );
    }
    PICKER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apps_presets_are_read_with_their_chains_and_levels() {
        let all = builtin();
        assert_eq!(all.len(), 45);
        let p = named("Podcast Voice").expect("a preset");
        assert!(p.slots.len() >= 3);
        assert_eq!(p.slots[0].effect, "altaudio.noise_reducer");
        assert_eq!(p.slots[0].params.get("reduction"), Some(&10.0));
        let minus3 = named("Podcast Voice 3 -3 dB").unwrap();
        assert!(minus3.levels.output_db <= 0.0);
        assert!(all.iter().all(|p| p.levels.mix > 0.0));
    }
}
