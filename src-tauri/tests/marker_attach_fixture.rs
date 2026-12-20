// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust marker attach rules must agree with `shared-fixtures/marker-attach.json`, the
//! same file the TypeScript test reads.

use altered_audio_editor_lib::marker_attach::*;
use serde_json::Value;
use std::collections::HashSet;

fn fixture() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/marker-attach.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn opt(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

#[test]
fn attach_rules() {
    let fx = fixture();
    for c in fx["cases"].as_array().unwrap() {
        let clips: Vec<AttachClip> = c["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| AttachClip {
                id: k["id"].as_str().unwrap().to_string(),
                start: k["start"].as_f64().unwrap(),
                end: k["end"].as_f64().unwrap(),
            })
            .collect();
        let preferred: HashSet<String> = c["preferred"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap().to_string())
            .collect();
        let positions: Vec<f64> = c["positions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_f64().unwrap())
            .collect();
        let want: Vec<Option<String>> = c["clipFor"].as_array().unwrap().iter().map(opt).collect();
        let got: Vec<Option<String>> = positions
            .iter()
            .map(|p| clip_for_marker(&clips, *p, &preferred))
            .collect();
        assert_eq!(got, want, "clipFor {c}");

        let ids = c["ids"].as_array().unwrap();
        let attached = c["attached"].as_array().unwrap();
        for (id, want) in ids.iter().zip(attached) {
            assert_eq!(
                attached_clip(&clips, id.as_str()),
                want.as_bool().unwrap(),
                "attached {id}"
            );
        }

        let marks: Vec<(f64, Option<String>)> = c["marks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| (m["position"].as_f64().unwrap(), opt(&m["clip_id"])))
            .collect();
        for (key, on) in [("on", true), ("off", false)] {
            let want: Vec<Option<String>> = c[key].as_array().unwrap().iter().map(opt).collect();
            assert_eq!(
                attach_new_markers(&clips, &marks, on, &preferred),
                want,
                "{key} {c}"
            );
        }
    }
}
