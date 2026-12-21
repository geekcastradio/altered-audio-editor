// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust peak column rules must agree with `shared-fixtures/peak-columns.json`, the same file
//! the TypeScript test keeps in step with its own rules.

use altered_audio_editor_lib::peak_columns::*;
use serde_json::Value;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

#[test]
fn rules_match() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/peak-columns.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();

    for c in fx["smooth"].as_array().unwrap() {
        let data: Vec<i16> = c["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| f(v) as i16)
            .collect();
        let (lo, hi) = smooth_peak_range(
            &data,
            f(&c["block"]),
            f(&c["channels"]) as usize,
            f(&c["ch"]) as usize,
            f(&c["from"]),
            f(&c["to"]),
        );
        assert!(
            close(lo, f(&c["out"][0])) && close(hi, f(&c["out"][1])),
            "{c} got {lo} {hi}"
        );
    }
    for c in fx["limits"].as_array().unwrap() {
        let blocks: Vec<f64> = c["blocks"].as_array().unwrap().iter().map(f).collect();
        assert!(close(exact_sample_limit(&blocks), f(&c["out"])), "{c}");
    }
    for c in fx["columns"].as_array().unwrap() {
        let (x, w) = device_column(f(&c["px"]), f(&c["dpr"]));
        assert!(
            close(x, f(&c["out"][0])) && close(w, f(&c["out"][1])),
            "{c} got {x} {w}"
        );
    }
}
