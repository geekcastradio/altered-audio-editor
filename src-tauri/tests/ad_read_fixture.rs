// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust ad read check must agree with `shared-fixtures/ad-read.json`, the same file the
//! TypeScript test keeps in step with its own rules.

use altered_audio_editor_lib::ad_read::*;
use serde_json::Value;

fn marker(v: &Value) -> AdMarker {
    AdMarker {
        name: v["name"].as_str().unwrap().to_string(),
        kind: v["kind"].as_str().unwrap().to_string(),
        duration: v["duration"].as_f64().unwrap(),
        contracted_duration: v["contracted_duration"].as_f64(),
    }
}

#[test]
fn rules_match() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/ad-read.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for c in fx["cases"].as_array().unwrap() {
        let markers: Vec<AdMarker> = c["markers"]
            .as_array()
            .unwrap()
            .iter()
            .map(marker)
            .collect();
        let rate = c["rate"].as_f64().unwrap();
        let issues = ad_read_issues(&markers, rate);
        let want = c["issues"].as_array().unwrap();
        assert_eq!(issues.len(), want.len(), "{c}");
        for (g, w) in issues.iter().zip(want) {
            assert_eq!(g.name, w["name"].as_str().unwrap(), "{c}");
            assert!(
                (g.contracted - w["contracted"].as_f64().unwrap()).abs() < 1e-9,
                "{c}"
            );
            assert!(
                (g.actual - w["actual"].as_f64().unwrap()).abs() < 1e-9,
                "{c}"
            );
        }
        assert_eq!(
            ad_read_note(&markers, rate),
            c["note"].as_str().unwrap(),
            "{c}"
        );
    }
}
