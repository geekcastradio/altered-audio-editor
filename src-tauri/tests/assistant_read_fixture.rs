// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust read tools must answer like the TypeScript ones, from
//! `shared-fixtures/assistant-read.json`.

#[path = "common/diff.rs"]
mod diff;

use altered_audio_editor_lib::assistant_read::*;
use diff::diff;
use serde_json::{json, Value};

#[test]
fn answers_match() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/assistant-read.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for c in fx["cases"].as_array().unwrap() {
        let session = match c["session"].as_str().unwrap() {
            "none" => None,
            name => Some(&fx["docs"][name]),
        };
        let view = ReadView {
            session,
            playhead: 100_000.0,
            selected_clips: vec!["c1".into(), "c3".into()],
            selected_track: Some("t2".into()),
            selected_markers: vec!["k1".into()],
            history: History {
                base_label: "Open".into(),
                entries: vec!["Add Track".into(), "Split".into(), "Delete".into()],
                position: 2,
            },
            actions: vec![
                ("file.save".into(), "File > Save".into()),
                ("edit.undo".into(), "Edit > Undo".into()),
            ],
        };
        let got = answer_read(c["method"].as_str().unwrap(), &c["params"], &view);
        let want = &c["out"];
        if c["method"] == "get_loudness" && want.get("ok").is_some() {
            // The measurement answers this one; this module only checks the clip id.
            let e = got.unwrap_err();
            assert!(e.contains("measurement"), "{e}");
            continue;
        }
        let got = match got {
            Ok(v) => json!({ "ok": v }),
            Err(e) => json!({ "error": e }),
        };
        assert_eq!(diff(want, &got), None, "{c}\nRust gave {got}");
    }
}

#[test]
fn long_lists_are_cut() {
    let markers: Vec<Value> = (0..LIMIT + 5)
        .map(|i| json!({ "id": format!("k{i}"), "name": "m", "kind": "cue", "position": 0, "duration": 0, "description": "" }))
        .collect();
    let doc = json!({ "sample_rate": 48000, "markers": markers, "tracks": [] });
    let view = ReadView {
        session: Some(&doc),
        playhead: 0.0,
        selected_clips: vec![],
        selected_track: None,
        selected_markers: vec![],
        history: History {
            base_label: String::new(),
            entries: vec![],
            position: 0,
        },
        actions: vec![],
    };
    let out = answer_read("get_markers", &json!({}), &view).unwrap();
    assert_eq!(out["total"], LIMIT + 5);
    assert_eq!(out["truncated"], true);
    assert_eq!(out["markers"].as_array().unwrap().len(), LIMIT);
}
