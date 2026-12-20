// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust Presets menu must build the same tree as the TypeScript one, from
//! `shared-fixtures/preset-menu.json` and the built-in info in `data/voice-presets.json`.

use altered_audio_editor_lib::preset_menu::*;
use serde_json::{json, Value};

fn refs(v: &Value) -> Vec<PresetRef> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| PresetRef {
            name: p["name"].as_str().unwrap().to_string(),
            group: p["group"].as_str().unwrap().to_string(),
        })
        .collect()
}

fn to_json(rows: &[MenuRow]) -> Value {
    Value::Array(
        rows.iter()
            .map(|r| match r {
                MenuRow::Sep => json!({ "kind": "sep" }),
                MenuRow::Sub { label, items } => {
                    json!({ "kind": "sub", "label": label, "items": to_json(items) })
                }
                MenuRow::Item {
                    label,
                    hint,
                    action,
                } => {
                    let a = match action {
                        RowAction::Pick(n) => format!("pick:{n}"),
                        RowAction::ExportPresets => "export".to_string(),
                        RowAction::ImportPresets => "import".to_string(),
                        RowAction::ImportChainsFromXml => "xml".to_string(),
                    };
                    json!({ "kind": "item", "label": label, "hint": hint, "action": a })
                }
            })
            .collect(),
    )
}

#[test]
fn menu_tree_matches() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("../shared-fixtures/preset-menu.json")).unwrap(),
    )
    .unwrap();
    let data: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("data/voice-presets.json")).unwrap(),
    )
    .unwrap();
    let info = info_from_json(&data["info"]);
    assert!(info.len() > 10);
    for c in fx["cases"].as_array().unwrap() {
        let favorites: Vec<String> = c["favorites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap().to_string())
            .collect();
        let got = preset_menu(
            &refs(&c["user"]),
            &refs(&c["builtin"]),
            &info,
            &favorites,
            c["pack"].as_bool().unwrap(),
            c["xml"].as_bool().unwrap(),
        );
        assert_eq!(to_json(&got), c["out"], "case {c}");
    }
}
