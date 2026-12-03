// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust overlap rule and double-click reset rule must agree with
//! `shared-fixtures/clip-overlap.json` and `clip-gain.json`, the same files the
//! TypeScript tests read.

use altered_audio_editor_lib::clip_gain::{handle_at_rest, Handle};
use altered_audio_editor_lib::clip_overlap::{overlap_spans, OverlapClip};
use serde_json::Value;
use std::collections::BTreeMap;

fn fixture(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn i(v: &Value) -> i64 {
    v.as_i64().unwrap()
}

#[test]
fn overlap_spans_match() {
    for c in fixture("clip-overlap.json")["overlap"].as_array().unwrap() {
        let clips: Vec<OverlapClip> = c["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| OverlapClip {
                id: k["id"].as_str().unwrap().to_string(),
                start: i(&k["start"]),
                length: i(&k["length"]),
                fade_in: i(&k["fade_in"]),
                fade_out: i(&k["fade_out"]),
            })
            .collect();
        let want: BTreeMap<String, Vec<(i64, i64)>> = c["want"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                let spans = v
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| (i(&s[0]), i(&s[1])))
                    .collect();
                (k.clone(), spans)
            })
            .collect();
        assert_eq!(overlap_spans(&clips), want, "{}", c["name"]);
    }
}

#[test]
fn handle_at_rest_matches() {
    for c in fixture("clip-gain.json")["handleAtRest"]
        .as_array()
        .unwrap()
    {
        let handle = match c["handle"].as_str().unwrap() {
            "gain" => Handle::Gain,
            "fade-in" => Handle::FadeIn,
            _ => Handle::FadeOut,
        };
        let got = handle_at_rest(
            handle,
            c["gain_db"].as_f64().unwrap(),
            c["fade_length"].as_f64().unwrap(),
            c["fade_curve"].as_f64().unwrap(),
        );
        assert_eq!(got, c["want"].as_bool().unwrap(), "{c}");
    }
}
