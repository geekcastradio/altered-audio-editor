// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust scrubber must agree with `shared-fixtures/scrubber.json`, the same file the
//! TypeScript test reads.

use altered_audio_editor_lib::scrubber::*;
use serde_json::Value;

fn action(v: &Value) -> ScrubAction {
    match v[0].as_str().unwrap() {
        "play" => ScrubAction::Play(v[1].as_f64().unwrap()),
        "pause" => ScrubAction::Pause,
        _ => ScrubAction::Seek(v[1].as_f64().unwrap()),
    }
}

#[test]
fn scrubbing_matches() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/scrubber.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for sc in fx["scenarios"].as_array().unwrap() {
        let gap = sc["gap"].as_f64().unwrap_or(DEFAULT_GAP_MS);
        let mut s = Scrubber::new(
            sc["enabled"].as_bool().unwrap(),
            sc["playing"].as_bool().unwrap(),
            gap,
        );
        assert_eq!(s.active, sc["active"].as_bool().unwrap(), "{sc}");
        for (st, want) in sc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["out"].as_array().unwrap())
        {
            let got: Vec<ScrubAction> = if let Some(pos) = st["move"].as_f64() {
                s.move_to(pos, st["now"].as_f64().unwrap())
                    .into_iter()
                    .collect()
            } else {
                s.end(st["end"].as_f64().unwrap())
            };
            let want: Vec<ScrubAction> = want.as_array().unwrap().iter().map(action).collect();
            assert_eq!(got, want, "{st}");
        }
    }
}
