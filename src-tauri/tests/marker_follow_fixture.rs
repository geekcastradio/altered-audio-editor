// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust marker follow rule must agree with `shared-fixtures/marker-follow.json`, the same
//! file the TypeScript test reads.

use altered_audio_editor_lib::marker_follow::*;
use serde_json::Value;
use std::collections::HashMap;

fn changes(v: &Value, key: &str) -> Vec<(String, Option<f64>)> {
    v["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["id"].as_str().unwrap().to_string(), c[key].as_f64()))
        .collect()
}

fn follow_op(v: &Value) -> FollowOp {
    match v["op"].as_str().unwrap() {
        "set_clips" => FollowOp::SetClips(changes(v, "start")),
        "set_markers" => FollowOp::SetMarkers(changes(v, "position")),
        "batch" => FollowOp::Batch(v["ops"].as_array().unwrap().iter().map(follow_op).collect()),
        _ => FollowOp::Other,
    }
}

#[test]
fn following_matches() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/marker-follow.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for c in fx["cases"].as_array().unwrap() {
        let starts: HashMap<String, f64> = c["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_f64().unwrap()))
            .collect();
        let markers: Vec<FollowMarker> = c["markers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| FollowMarker {
                id: m["id"].as_str().unwrap().to_string(),
                clip_id: m["clip_id"].as_str().map(str::to_string),
                position: m["position"].as_f64().unwrap(),
            })
            .collect();
        let got = follow_markers(&starts, &markers, &follow_op(&c["op"]));
        let want: Option<Vec<MarkerMove>> = c["out"].as_array().map(|a| {
            a.iter()
                .map(|m| MarkerMove {
                    id: m["id"].as_str().unwrap().to_string(),
                    position: m["position"].as_f64().unwrap(),
                })
                .collect()
        });
        assert_eq!(got, want, "{c}");
    }
}
