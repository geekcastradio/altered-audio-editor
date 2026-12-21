// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust text rules must agree with `shared-fixtures/text-rules.json`, the same file the
//! TypeScript test keeps in step with its own rules.

use altered_audio_editor_lib::text_rules::*;
use serde_json::Value;

fn notice(v: &Value) -> Notice {
    Notice {
        name: v["name"].as_str().unwrap().to_string(),
        version: v["version"].as_str().unwrap().to_string(),
        license: v["license"].as_str().unwrap().to_string(),
        kind: v["kind"].as_str().unwrap().to_string(),
    }
}

#[test]
fn rules_match() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/text-rules.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();

    for c in fx["matches"].as_array().unwrap() {
        let fields: Vec<&str> = c["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap())
            .collect();
        assert_eq!(
            matches_words(c["query"].as_str().unwrap(), &fields),
            c["out"].as_bool().unwrap(),
            "{c}"
        );
    }

    let all: Vec<Notice> = fx["notices"]["all"]
        .as_array()
        .unwrap()
        .iter()
        .map(notice)
        .collect();
    for c in fx["notices"]["cases"].as_array().unwrap() {
        let want: Vec<Notice> = c["out"].as_array().unwrap().iter().map(notice).collect();
        assert_eq!(
            filter_notices(&all, c["query"].as_str().unwrap()),
            want,
            "{c}"
        );
    }

    for c in fx["keys"].as_array().unwrap() {
        let stream = c["stream"].as_u64().map(|n| n as u32);
        assert_eq!(
            source_key(c["path"].as_str().unwrap(), stream),
            c["key"].as_str().unwrap(),
            "{c}"
        );
    }
    for c in fx["splits"].as_array().unwrap() {
        let (path, stream) = split_source_key(c["key"].as_str().unwrap());
        assert_eq!(path, c["path"].as_str().unwrap(), "{c}");
        assert_eq!(stream, c["stream"].as_u64(), "{c}");
    }
    for c in fx["many"].as_array().unwrap() {
        assert_eq!(
            may_have_many_streams(c["path"].as_str().unwrap()),
            c["out"].as_bool().unwrap(),
            "{c}"
        );
    }
    for c in fx["labels"].as_array().unwrap() {
        let s = &c["s"];
        let stream = Stream {
            number: s["number"].as_u64().unwrap() as u32,
            codec: s["codec"].as_str().unwrap().to_string(),
            channels: s["channels"].as_u64().map(|n| n as u32),
            language: s["language"].as_str().map(str::to_string),
            name: s["name"].as_str().map(str::to_string),
        };
        assert_eq!(stream_label(&stream), c["out"].as_str().unwrap(), "{c}");
    }
    for c in fx["steps"].as_array().unwrap() {
        assert_eq!(
            step_pixels(c["streak"].as_i64().unwrap()) as u64,
            c["out"].as_u64().unwrap(),
            "{c}"
        );
    }

    for c in fx["setup"].as_array().unwrap() {
        let got = setup_lines(c["path"].as_str().unwrap());
        let want = c["out"].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "{c}");
        for (g, w) in got.iter().zip(want) {
            assert_eq!(g.client, w["client"].as_str().unwrap(), "{c}");
            assert_eq!(g.whence, w["where"].as_str().unwrap(), "{c}");
            assert_eq!(g.text, w["text"].as_str().unwrap(), "{c}");
        }
    }
}
