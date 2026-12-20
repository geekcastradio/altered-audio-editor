// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust menu model must answer like the TypeScript one, from
//! `shared-fixtures/menus.json` (kept equal to `model.ts` by a TypeScript test).

use altered_audio_editor_lib::menu_model::*;
use serde_json::Value;

#[test]
fn action_ids_and_commands_match() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/menus.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let want_ids: Vec<String> = fx["actionIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert!(want_ids.len() > 100, "the menus should not be empty");
    assert_eq!(menu_action_ids(menus()), want_ids);

    let want: Vec<(String, String)> = fx["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["id"].as_str().unwrap().to_string(),
                c["path"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let got: Vec<(String, String)> = command_list(menus())
        .into_iter()
        .map(|c| (c.id, c.path))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn settings_menu_sits_before_help() {
    let labels: Vec<&str> = menus_with_settings()
        .iter()
        .map(|m| m.label.as_str())
        .collect();
    let help = labels.iter().position(|l| *l == "Help").unwrap();
    assert_eq!(labels[help - 1], "Settings");
    assert_eq!(menus().len() + 1, menus_with_settings().len());
}
