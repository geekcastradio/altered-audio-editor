// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust Network Library update rules must agree with
//! `shared-fixtures/network-updates.json`, the same file the TypeScript test reads.

use altered_audio_editor_lib::network_updates::*;
use serde_json::Value;

fn view(v: &Value) -> LibraryView {
    LibraryView {
        id: v["id"].as_str().unwrap().to_string(),
        name: v["name"].as_str().unwrap().to_string(),
        items: v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| ItemView {
                id: i["id"].as_str().unwrap().to_string(),
                origin: i["origin"].is_object().then(|| Origin {
                    library: i["origin"]["library"].as_str().unwrap().to_string(),
                    item: i["origin"]["item"].as_str().unwrap().to_string(),
                    version: i["origin"]["version"].as_u64().unwrap(),
                    hash: i["origin"]["hash"].as_str().unwrap().to_string(),
                }),
            })
            .collect(),
    }
}

fn counts(v: &Value) -> Vec<(String, usize)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["name"].as_str().unwrap().to_string(),
                c["count"].as_u64().unwrap() as usize,
            )
        })
        .collect()
}

#[test]
fn updates_counts_and_notices_match() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/network-updates.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let net = view(&fx["net"]);
    for c in fx["updates"].as_array().unwrap() {
        let got: Vec<(String, String)> = network_updates(&view(&c["lib"]), &net)
            .into_iter()
            .map(|u| (u.item, u.latest))
            .collect();
        let want: Vec<(String, String)> = c["out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| {
                (
                    u["item"].as_str().unwrap().to_string(),
                    u["latest"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(got, want, "{c}");
    }
    for c in fx["countSets"].as_array().unwrap() {
        let libs: Vec<LibraryView> = c["libs"].as_array().unwrap().iter().map(view).collect();
        assert_eq!(network_update_counts(&libs, &net), counts(&c["out"]), "{c}");
    }
    for c in fx["notices"].as_array().unwrap() {
        assert_eq!(
            network_update_notice(&counts(&c["counts"])).as_deref(),
            c["out"].as_str(),
            "{c}"
        );
    }
}
