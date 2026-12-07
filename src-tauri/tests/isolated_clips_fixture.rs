// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust isolated clips check must agree with `shared-fixtures/isolated-clips.json`,
//! the same file the TypeScript test reads.

use altered_audio_editor_lib::clip_math::ClipSpan;
use altered_audio_editor_lib::isolated_clips::*;
use serde_json::Value;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn isolated_clips_match() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/isolated-clips.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = fx["cases"].as_array().unwrap();
    assert!(cases.len() > 100);
    let mut nonempty = 0;
    for c in cases {
        let doc = &c["doc"];
        let rate = f(&doc["sample_rate"]);
        let media = doc["media"].as_array().unwrap();
        let tracks: Vec<TrackIn> = doc["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| TrackIn {
                id: t["id"].as_str().unwrap().into(),
                name: t["name"].as_str().unwrap().into(),
                clips: t["clips"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|k| {
                        let mid = k["media_id"].as_str().unwrap();
                        let mr = media
                            .iter()
                            .find(|m| m["id"].as_str() == Some(mid))
                            .map(|m| f(&m["sample_rate"]));
                        ClipIn {
                            id: k["id"].as_str().unwrap().into(),
                            name: k["name"].as_str().unwrap().into(),
                            span: ClipSpan {
                                start: f(&k["start"]),
                                source_in: f(&k["source_in"]),
                                source_out: f(&k["source_out"]),
                                looped: k["looped"].as_object().map(|o| f(&o["length"])),
                                stretch: k["stretch"].as_object().map(|o| f(&o["ratio"])),
                            },
                            media_rate: mr,
                            locked: k["locked"].as_bool().unwrap(),
                            muted: k["muted"].as_bool().unwrap(),
                        }
                    })
                    .collect(),
            })
            .collect();
        let o = Options {
            max_len: f(&c["opts"]["maxLen"]),
            gap: f(&c["opts"]["gap"]),
        };
        let got = isolated_clips(&tracks, rate, o);
        let want = c["want"].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "count in {c}");
        nonempty += usize::from(!want.is_empty());
        for (g, w) in got.iter().zip(want) {
            assert_eq!(g.id, w["id"].as_str().unwrap());
            assert_eq!(g.track_id, w["trackId"].as_str().unwrap());
            assert_eq!(g.track_name, w["trackName"].as_str().unwrap());
            assert_eq!(g.clip_name, w["clipName"].as_str().unwrap());
            assert_eq!(g.start, f(&w["start"]));
            assert_eq!(g.end, f(&w["end"]));
            assert_eq!(g.overlaps_others, w["overlapsOthers"].as_bool().unwrap());
        }
    }
    assert!(nonempty > 50);
}
