// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust time entry rule must agree with `shared-fixtures/time-entry.json`,
//! the same file the TypeScript tests read.

use altered_audio_editor_lib::time_entry::parse_time;
use serde_json::Value;

#[test]
fn matches_the_shared_fixture() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/time-entry.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let rate = v["rate"].as_f64().unwrap();
    let fps = v["fps"].as_f64().unwrap();
    for c in v["cases"].as_array().unwrap() {
        let got = parse_time(
            c["text"].as_str().unwrap(),
            rate,
            c["format"] == "samples",
            fps,
        );
        assert_eq!(got, c["want"].as_i64(), "{}", c["text"]);
    }
}
