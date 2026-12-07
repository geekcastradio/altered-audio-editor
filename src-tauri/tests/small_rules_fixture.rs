// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust small rules must agree with `shared-fixtures/small-rules.json`, the same
//! file the TypeScript test reads.

use altered_audio_editor_lib::clip_math::ClipSpan;
use altered_audio_editor_lib::isolated_clips::ClipIn;
use altered_audio_editor_lib::small_rules::*;
use serde_json::Value;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn fixture() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/small-rules.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn meters_and_direction() {
    let fx = fixture();
    for c in fx["meter"].as_array().unwrap() {
        let r = f(&c["range"]);
        let ticks: Vec<f64> = c["ticks"].as_array().unwrap().iter().map(f).collect();
        assert_eq!(meter_ticks(r), ticks);
        // serde_json can read a long decimal one step off, so derived floats compare closely.
        assert!(
            (meter_pos(f(&c["db"]), r) - f(&c["pos"])).abs() < 1e-9,
            "pos {c}"
        );
        assert_eq!(range_label(r), c["label"].as_str().unwrap(), "label {c}");
    }
    for c in fx["orient"].as_array().unwrap() {
        let to = |s: &str| {
            if s == "vertical" {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            }
        };
        let got = levels_orientation(f(&c["w"]), f(&c["h"]), to(c["prev"].as_str().unwrap()));
        assert_eq!(got, to(c["out"].as_str().unwrap()), "orient {c}");
    }
}

#[test]
fn recent_and_text() {
    let fx = fixture();
    for c in fx["recent"].as_array().unwrap() {
        let o = order_recent(&strings(&c["paths"]));
        assert_eq!(o, strings(&c["ordered"]));
        assert_eq!(recent_break_after(&o), c["brk"].as_u64().unwrap() as usize);
    }
    for c in fx["secs"].as_array().unwrap() {
        assert_eq!(
            session_duration(f(&c["s"])),
            c["text"].as_str().unwrap(),
            "secs {c}"
        );
    }
    for c in fx["sizes"].as_array().unwrap() {
        assert_eq!(
            backup_size(f(&c["b"])),
            c["text"].as_str().unwrap(),
            "size {c}"
        );
    }
    for c in fx["warns"].as_array().unwrap() {
        assert_eq!(
            restore_warning(c["name"].as_str().unwrap(), c["unsaved"].as_bool().unwrap()),
            c["text"].as_str().unwrap()
        );
    }
}

#[test]
fn where_imported_audio_lands() {
    let fx = fixture();
    let cases = fx["place"].as_array().unwrap();
    assert!(cases.len() > 100);
    for c in cases {
        let doc = &c["doc"];
        let rate = f(&doc["sample_rate"]);
        let media = doc["media"].as_array().unwrap();
        let tracks: Vec<PlaceTrack> = doc["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| PlaceTrack {
                id: t["id"].as_str().unwrap().into(),
                midi: t["kind"].as_str() == Some("midi"),
                clips: t["clips"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|k| {
                        let mid = k["media_id"].as_str().unwrap();
                        ClipIn {
                            id: k["id"].as_str().unwrap().into(),
                            name: String::new(),
                            span: ClipSpan {
                                start: f(&k["start"]),
                                source_in: f(&k["source_in"]),
                                source_out: f(&k["source_out"]),
                                looped: k["looped"].as_object().map(|o| f(&o["length"])),
                                stretch: k["stretch"].as_object().map(|o| f(&o["ratio"])),
                            },
                            media_rate: media
                                .iter()
                                .find(|m| m["id"].as_str() == Some(mid))
                                .map(|m| f(&m["sample_rate"])),
                            locked: false,
                            muted: false,
                        }
                    })
                    .collect(),
            })
            .collect();
        let start = f(&c["start"]);
        assert_eq!(
            tracks_with_room(&tracks, rate, start, f(&c["length"])),
            strings(&c["room"]),
            "room {c}"
        );
        let lengths: Vec<f64> = c["lengths"].as_array().unwrap().iter().map(f).collect();
        let want: Vec<Option<String>> = c["side"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().map(String::from))
            .collect();
        assert_eq!(
            side_by_side_targets(&tracks, rate, c["first"].as_str(), start, &lengths),
            want,
            "side {c}"
        );
    }
}
