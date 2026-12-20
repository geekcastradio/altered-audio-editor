// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust RMS combining must agree with `shared-fixtures/rms.json`, the same file the
//! TypeScript test reads.

use altered_audio_editor_lib::rms_overview::*;
use serde_json::Value;

#[test]
fn rms_over_matches() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/rms.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for set in fx["rms"].as_array().unwrap() {
        let data: Vec<f32> = set["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        let o = RmsOverview {
            channels: set["channels"].as_u64().unwrap() as usize,
            bucket: set["bucket"].as_f64().unwrap(),
            data: &data,
        };
        for q in set["q"].as_array().unwrap() {
            let got = rms_over(
                &o,
                q["ch"].as_u64().unwrap() as usize,
                q["from"].as_f64().unwrap(),
                q["to"].as_f64().unwrap(),
            );
            let want = q["out"].as_f64().unwrap();
            assert!((got - want).abs() < 1e-12, "{got} vs {want} for {q}");
        }
    }
}
