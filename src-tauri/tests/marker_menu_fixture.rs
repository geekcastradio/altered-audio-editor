// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust marker menu must build the same tree as the TypeScript one, from
//! `shared-fixtures/marker-menu.json`.

use altered_audio_editor_lib::marker_menu::*;
use altered_audio_editor_lib::session::model::MarkerKind;
use serde_json::{json, Value};

fn kind_id(k: MarkerKind) -> String {
    serde_json::to_value(k)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

fn change_json(c: &MarkerChange) -> Value {
    match c {
        MarkerChange::Duration(d) => json!({ "duration": d }),
        MarkerChange::ClipId(id) => json!({ "clip_id": id }),
        MarkerChange::Kind(k) => {
            let mut v = json!({ "kind": kind_id(k.kind) });
            if let Some(c) = k.contracted_duration {
                v["contracted_duration"] = json!(c as u64);
            }
            if k.clear_contracted {
                v["clear_contracted"] = json!(true);
            }
            v
        }
    }
}

fn action_json(a: &Option<MarkerAction>) -> Value {
    match a {
        None => Value::Null,
        Some(MarkerAction::GoTo) => json!("goto"),
        Some(MarkerAction::ShowInPanel) => json!("show"),
        Some(MarkerAction::Rename) => json!("rename"),
        Some(MarkerAction::Delete) => json!("delete"),
        Some(MarkerAction::SetPlaylist(ids)) => json!({ "playlist": ids }),
        Some(MarkerAction::Change { label, change }) => {
            json!({ "label": label, "change": change_json(change) })
        }
    }
}

fn rows_json(rows: &[Row]) -> Value {
    Value::Array(
        rows.iter()
            .map(|r| match r {
                Row::Sep => json!({ "kind": "sep" }),
                Row::Sub { label, items } => {
                    json!({ "kind": "sub", "label": label, "items": rows_json(items) })
                }
                Row::Item {
                    label,
                    disabled,
                    reason,
                    checked,
                    action,
                } => json!({
                    "kind": "item", "label": label, "disabled": disabled, "reason": reason,
                    "checked": checked, "action": action_json(action)
                }),
            })
            .collect(),
    )
}

#[test]
fn menu_tree_matches() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/marker-menu.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for c in fx["cases"].as_array().unwrap() {
        let m = &c["marker"];
        let marker = MarkerView {
            id: m["id"].as_str().unwrap().to_string(),
            kind: serde_json::from_value(m["kind"].clone()).unwrap(),
            duration: m["duration"].as_u64().unwrap(),
            position: m["position"].as_u64().unwrap(),
            contracted_duration: m["contracted_duration"].as_u64(),
        };
        let s = &c["deps"];
        let deps = MenuDeps {
            rate: s["rate"].as_f64().unwrap(),
            selection: s["selection"].is_object().then(|| {
                (
                    s["selection"]["start"].as_f64().unwrap(),
                    s["selection"]["end"].as_f64().unwrap(),
                )
            }),
            playlist: s["playlist"]
                .as_array()
                .map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()),
            show_in_panel: s["showInPanel"].as_bool().unwrap(),
            has_playlist: s["hasPlaylist"].as_bool().unwrap(),
            clip: s["clip"].is_object().then(|| ClipInfo {
                id: s["clip"]["id"].as_str().map(str::to_string),
                attached: s["clip"]["attached"].as_bool().unwrap(),
            }),
        };
        assert_eq!(rows_json(&marker_menu(&marker, &deps)), c["out"], "{c}");
    }
}
