// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust settings search must agree with `shared-fixtures/settings-search.json`, the same
//! file the TypeScript test reads.

use altered_audio_editor_lib::settings_search::*;
use serde_json::Value;

fn s(v: &Value) -> String {
    v.as_str().unwrap().to_string()
}

#[test]
fn search_and_snippets_match() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/settings-search.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let index: Vec<PageText> = fx["index"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| PageText {
            page: s(&p["page"]),
            text: s(&p["text"]),
        })
        .collect();
    for c in fx["search"].as_array().unwrap() {
        let q = c["q"].as_str().unwrap();
        let want_words: Vec<String> = c["words"].as_array().unwrap().iter().map(s).collect();
        assert_eq!(words(q), want_words, "words {q:?}");
        let want: Vec<Hit> = c["out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| Hit {
                page: s(&h["page"]),
                snippet: s(&h["snippet"]),
            })
            .collect();
        assert_eq!(search_settings(&index, q), want, "search {q:?}");
    }
    for c in fx["snips"].as_array().unwrap() {
        let page = c["page"].as_str().unwrap();
        let text = &index.iter().find(|p| p.page == page).unwrap().text;
        let ws: Vec<String> = c["ws"].as_array().unwrap().iter().map(s).collect();
        assert_eq!(
            snippet_around(text, &ws),
            s(&c["out"]),
            "snippet {page} {ws:?}"
        );
    }
}
