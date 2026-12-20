// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust shell rules must agree with `shared-fixtures/shell-rules.json`, the same file the
//! TypeScript test keeps in step with its own rules.

use altered_audio_editor_lib::shell_rules::*;
use serde_json::Value;

fn side(v: &Value) -> Side {
    if v.as_str() == Some("left") {
        Side::Left
    } else {
        Side::Right
    }
}

#[test]
fn rules_match() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/shell-rules.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();

    for (got, want) in THEME_CHOICES.iter().zip(fx["choices"].as_array().unwrap()) {
        assert_eq!(got.0, want["id"].as_str().unwrap());
        assert_eq!(got.1, want["label"].as_str().unwrap());
        assert_eq!(got.2, want["help"].as_str().unwrap());
    }
    assert_eq!(THEME_CHOICES.len(), fx["choices"].as_array().unwrap().len());
    for c in fx["themes"].as_array().unwrap() {
        assert_eq!(
            effective_theme(c["choice"].as_str().unwrap(), c["light"].as_bool().unwrap()),
            c["out"].as_str().unwrap(),
            "{c}"
        );
    }

    let mut m = ListenMute::default();
    for c in fx["listen"].as_array().unwrap() {
        let s = side(&c["side"]);
        m = if c["op"] == "solo" {
            solo(m, s)
        } else {
            toggle(m, s)
        };
        assert_eq!(m.left, c["out"]["left"].as_bool().unwrap(), "{c}");
        assert_eq!(m.right, c["out"]["right"].as_bool().unwrap(), "{c}");
        let want = c["solo"].as_str().map(|_| side(&c["solo"]));
        assert_eq!(solo_side(m), want, "{c}");
    }

    assert_eq!(FRESH_MS, fx["freshMs"].as_f64().unwrap());
    for c in fx["fresh"].as_array().unwrap() {
        assert_eq!(
            is_fresh(c["at"].as_f64(), c["now"].as_f64().unwrap()),
            c["out"].as_bool().unwrap(),
            "{c}"
        );
    }
    for c in fx["boxes"].as_array().unwrap() {
        let f = |k: &str| c[k].as_f64().unwrap();
        let got = clamp_box(f("x"), f("y"), f("w"), f("h"), f("vw"), f("vh"));
        assert_eq!(
            got,
            (
                c["out"]["x"].as_f64().unwrap(),
                c["out"]["y"].as_f64().unwrap()
            ),
            "{c}"
        );
    }

    let mut names = AsioNames::default();
    for (driver, list) in fx["asioNames"].as_object().unwrap() {
        let inputs: Vec<String> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap().to_string())
            .collect();
        names.remember(driver, &inputs);
    }
    for c in fx["asio"].as_array().unwrap() {
        let (d, n) = (c["driver"].as_str().unwrap(), c["c"].as_i64().unwrap());
        assert_eq!(names.input_name(d, n), c["name"].as_str().unwrap(), "{c}");
        assert_eq!(
            names.channel_label(d, n),
            c["label"].as_str().unwrap(),
            "{c}"
        );
    }
}
