// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust Favorites rules must agree with `shared-fixtures/favorites.json`,
//! the same file the TypeScript tests read.

use altered_audio_editor_lib::favorites::*;
use serde_json::Value;

fn fixture() -> Value {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/favorites.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn limit_matches() {
    assert_eq!(MAX_FAVORITES as u64, fixture()["max"].as_u64().unwrap());
}

#[test]
fn pinnable_matches() {
    for c in fixture()["pinnable"].as_array().unwrap() {
        assert_eq!(
            is_pinnable(c["id"].as_str().unwrap()),
            c["want"].as_bool().unwrap(),
            "{c}"
        );
    }
}

#[test]
fn toggle_matches() {
    for c in fixture()["toggle"].as_array().unwrap() {
        let got = toggle(&strings(&c["list"]), c["id"].as_str().unwrap());
        assert_eq!(got, strings(&c["want"]), "{c}");
    }
}

#[test]
fn sanitize_matches() {
    for c in fixture()["sanitize"].as_array().unwrap() {
        assert_eq!(sanitize(&c["value"]), strings(&c["want"]), "{c}");
    }
}

#[test]
fn short_label_matches() {
    for c in fixture()["shortLabel"].as_array().unwrap() {
        assert_eq!(
            short_label(c["label"].as_str().unwrap()),
            c["want"].as_str().unwrap(),
            "{c}"
        );
    }
}
