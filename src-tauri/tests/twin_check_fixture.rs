// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The swap seam must answer with the same JSON the TypeScript rules return. Every case of the
//! shared fixtures for the rules it covers goes through `compare`, so a shape that drifts shows
//! up here and not in a user's log.

use altered_audio_editor_lib::twin_check::*;
use serde_json::{json, Value};

fn fixture(name: &str) -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn agree(name: &str, input: Value, ts: &Value) {
    assert_eq!(
        compare(name, &input, ts),
        Ok(None),
        "{name} with {input} should give {ts}"
    );
}

#[test]
fn normalize_rules_agree_with_the_typescript() {
    let fx = fixture("normalize.json");
    for c in fx["plans"].as_array().unwrap() {
        agree(
            "normalize.plan",
            json!({ "l": c["l"], "kind": c["kind"], "target": c["target"], "pc": c["pc"] }),
            &c["out"],
        );
    }
    for c in fx["labels"].as_array().unwrap() {
        agree(
            "normalize.label",
            json!({ "kind": c["kind"], "target": c["t"], "pc": c["pc"] }),
            &c["out"],
        );
    }
}

#[test]
fn settings_search_agrees_with_the_typescript() {
    let fx = fixture("settings-search.json");
    for c in fx["search"].as_array().unwrap() {
        agree(
            "settings.search",
            json!({ "index": fx["index"], "query": c["q"] }),
            &c["out"],
        );
    }
}

#[test]
fn notice_and_stretch_settings_agree_with_the_typescript() {
    for c in fixture("network-updates.json")["notices"]
        .as_array()
        .unwrap()
    {
        agree(
            "network.notice",
            json!({ "counts": c["counts"] }),
            &c["out"],
        );
    }
    for c in fixture("stretch-settings.json")["settings"]
        .as_array()
        .unwrap()
    {
        agree(
            "stretch.settings",
            json!({ "looped": c["looped"], "stretch": c["stretch"] }),
            &c["out"],
        );
    }
}

#[test]
fn the_mode_comes_from_the_variable() {
    assert_eq!(mode_from(None), Mode::Off);
    assert_eq!(mode_from(Some("")), Mode::Off);
    assert_eq!(mode_from(Some("0")), Mode::Off);
    assert_eq!(mode_from(Some("yes")), Mode::Off);
    assert_eq!(mode_from(Some("1")), Mode::Shadow);
    assert_eq!(mode_from(Some(" shadow ")), Mode::Shadow);
    assert_eq!(mode_from(Some("swap")), Mode::Swap);
    assert_eq!(Mode::Off.id(), "off");
}

#[test]
fn differences_are_found_and_described() {
    assert_eq!(
        diff(&json!({"a": 1, "b": [1, 2]}), &json!({"a": 1, "b": [1, 2]})),
        None
    );
    // A missing key counts as null, and tiny float noise is ignored.
    assert_eq!(diff(&json!({"a": null}), &json!({})), None);
    assert_eq!(diff(&json!(0.1), &json!(0.1 + 1e-12)), None);
    let d = diff(
        &json!({"plan": {"gains": [3, 4]}}),
        &json!({"plan": {"gains": [3, 5]}}),
    )
    .unwrap();
    assert!(
        d.contains(".plan.gains[1]") && d.contains("TypeScript 4") && d.contains("Rust 5"),
        "{d}"
    );
    assert!(diff(&json!([1]), &json!([1, 2]))
        .unwrap()
        .contains("1 items"));
    assert!(diff(&json!("a"), &json!("b")).is_some());
}

#[test]
fn an_unknown_rule_is_an_error_and_the_log_line_is_short() {
    assert!(compare("no.such.rule", &json!({}), &json!(null)).is_err());
    assert!(rust_output("normalize.plan", &json!({})).is_err());
    let long = json!({ "text": "x".repeat(5000) });
    let line = log_line("2026-12-20T00:00:00Z", "a.b", "differs", &long);
    assert!(line.starts_with("2026-12-20T00:00:00Z a.b: differs | input "));
    assert!(line.ends_with("...\n") && line.chars().count() < 2200);
    for name in NAMES {
        assert!(!name.is_empty());
    }
}

#[test]
fn assistant_read_agrees_with_the_typescript() {
    let fx = fixture("assistant-read.json");
    for c in fx["cases"].as_array().unwrap() {
        // The measurement answers get_loudness, so the seam leaves it to the TypeScript.
        if c["method"] == "get_loudness" {
            continue;
        }
        let session = if c["session"] == "none" {
            Value::Null
        } else {
            fx["docs"][c["session"].as_str().unwrap()].clone()
        };
        agree(
            "assistant.read",
            json!({
                "method": c["method"], "params": c["params"], "session": session,
                "playhead": 100000, "selectedClips": ["c1", "c3"], "selectedTrack": "t2",
                "selectedMarkers": ["k1"],
                "history": { "baseLabel": "Open", "entries": [{"label": "Add Track"}, {"label": "Split"}, {"label": "Delete"}], "position": 2 },
                "actions": [{"id": "file.save", "path": "File > Save"}, {"id": "edit.undo", "path": "Edit > Undo"}],
            }),
            &c["out"],
        );
    }
}

#[test]
fn marker_and_theme_rules_agree_with_the_typescript() {
    for c in fixture("marker-follow.json")["cases"].as_array().unwrap() {
        agree(
            "marker.follow",
            json!({ "starts": c["clips"], "markers": c["markers"], "op": c["op"] }),
            &c["out"],
        );
    }
    for c in fixture("marker-attach.json")["cases"].as_array().unwrap() {
        let positions = c["positions"].as_array().unwrap();
        for (i, p) in positions.iter().enumerate() {
            agree(
                "marker.attach",
                json!({ "clips": c["clips"], "position": p, "preferred": c["preferred"] }),
                &c["clipFor"][i],
            );
        }
    }
    for c in fixture("shell-rules.json")["themes"].as_array().unwrap() {
        agree(
            "theme.effective",
            json!({ "choice": c["choice"], "light": c["light"] }),
            &c["out"],
        );
    }
}
