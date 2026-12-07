// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust window rules must agree with `shared-fixtures/window-bounds.json`, the same
//! file the TypeScript test reads.

use altered_audio_editor_lib::window_bounds::*;
use serde_json::Value;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn bounds(v: &Value) -> Option<WindowBounds> {
    if v.is_null() {
        return None;
    }
    Some(WindowBounds {
        x: f(&v["x"]),
        y: f(&v["y"]),
        width: f(&v["width"]),
        height: f(&v["height"]),
        maximized: v["maximized"].as_bool().unwrap(),
    })
}

#[test]
fn window_rules_match() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/window-bounds.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = fx["cases"].as_array().unwrap();
    assert!(cases.len() > 100);
    for c in cases {
        let screens: Vec<Screen> = c["screens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| Screen {
                x: f(&s["x"]),
                y: f(&s["y"]),
                width: f(&s["width"]),
                height: f(&s["height"]),
            })
            .collect();
        let got = sanitize_bounds(&c["raw"]);
        assert_eq!(got, bounds(&c["bounds"]), "sanitize {}", c["raw"]);
        match (&got, &c["onScreen"]) {
            (Some(b), want) => assert_eq!(Some(on_a_screen(b, &screens)), want.as_bool()),
            (None, want) => assert!(want.is_null()),
        }
        let plan = plan_restore(got.as_ref(), &screens);
        let want = &c["plan"];
        if want.is_null() {
            assert!(plan.is_none());
        } else {
            let p = plan.unwrap();
            assert_eq!(p.size, (f(&want["size"][0]), f(&want["size"][1])));
            assert_eq!(
                p.position,
                if want["position"].is_null() {
                    None
                } else {
                    Some((f(&want["position"][0]), f(&want["position"][1])))
                }
            );
            assert_eq!(p.maximized, want["maximized"].as_bool().unwrap());
        }
    }
}
