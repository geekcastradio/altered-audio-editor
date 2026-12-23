// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust keymap must agree with `shared-fixtures/keymap.json`, the same file the TypeScript
//! test reads.

use altered_audio_editor_lib::keymap_state::*;
use serde_json::Value;

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn pairs(v: &Value) -> Bindings {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_str().unwrap().to_string(), strings(&p[1])))
        .collect()
}

fn opt(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

/// The same view the TypeScript test takes after each step.
fn check(k: &Keymap, want: &Value, what: &str) {
    assert_eq!(k.overrides(), pairs(&want["overrides"]), "overrides {what}");
    for c in want["chords"].as_array().unwrap() {
        let id = c[0].as_str().unwrap();
        assert_eq!(k.chords_for(id), strings(&c[1]), "chords {id} {what}");
        assert_eq!(k.display_for(id), opt(&c[2]), "display {id} {what}");
        assert_eq!(
            k.is_changed(id),
            c[3].as_bool().unwrap(),
            "changed {id} {what}"
        );
    }
    for a in want["actions"].as_array().unwrap() {
        let chord = a[0].as_str().unwrap();
        assert_eq!(
            k.action_for(chord).map(str::to_string),
            opt(&a[1]),
            "action {chord} {what}"
        );
    }
}

#[test]
fn keymap_matches() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/keymap.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for sc in fx["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let mut k = Keymap::new(pairs(&sc["defaults"]));
        let outs = sc["out"].as_array().unwrap();
        check(&k, &outs[0], name);
        for (i, s) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let id = s["id"].as_str().unwrap_or("");
            let want = &outs[i + 1];
            let res: Value = match s["op"].as_str().unwrap() {
                "assign" => match k.assign(id, s["chord"].as_str().unwrap()) {
                    Ok(Some(p)) => Value::String(p),
                    Ok(None) => Value::Null,
                    Err(e) => serde_json::json!({ "error": e }),
                },
                "clear" => {
                    k.clear(id);
                    Value::Null
                }
                "reset" => {
                    k.reset(id);
                    Value::Null
                }
                "resetAll" => {
                    k.reset_all();
                    Value::Null
                }
                _ => {
                    let value: Bindings = s["value"]
                        .as_object()
                        .unwrap()
                        .iter()
                        .map(|(k, v)| (k.clone(), strings(v)))
                        .collect();
                    k.set_overrides(&value);
                    Value::Null
                }
            };
            assert_eq!(res, want["res"], "result of step {i} in {name}");
            check(&k, want, &format!("step {i} in {name}"));
        }
    }
}

#[test]
fn shipped_defaults_are_read_from_the_file() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/keymap.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let shipped = fx["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "shipped")
        .unwrap();
    // The fixture holds the defaults as the TypeScript reads them, keys in the file's order.
    // The Rust reader sorts keys (serde_json's default), so compare as sets of pairs.
    let mut want = pairs(&shipped["defaults"]);
    let mut got = default_bindings();
    want.sort();
    got.sort();
    assert_eq!(got, want);
    // With no chord held twice, key order cannot change who holds it.
    let mut all: Vec<&String> = got.iter().flat_map(|(_, c)| c).collect();
    let n = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), n, "a shipped chord is bound twice");
}
