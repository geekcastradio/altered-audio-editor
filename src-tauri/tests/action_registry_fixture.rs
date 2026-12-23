// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust action registry must agree with `shared-fixtures/action-registry.json`, the same
//! file the TypeScript test reads.

use altered_audio_editor_lib::action_registry::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type Flags = Rc<RefCell<HashMap<String, bool>>>;
type Log = Rc<RefCell<Vec<String>>>;

fn flag(flags: &Flags, name: &str) -> bool {
    flags.borrow().get(name).copied().unwrap_or(false)
}

fn build(spec: &Value, flags: &Flags, log: &Log) -> Action {
    let id = spec["id"].as_str().unwrap();
    let tag = spec["tag"].as_str().unwrap_or(id).to_string();
    let log = log.clone();
    let mut a = Action::new(id, move || log.borrow_mut().push(tag.clone()));
    let named = |key: &str| spec[key].as_str().map(str::to_string);
    let pair = |key: &str| {
        spec[key].as_array().map(|p| {
            (
                p[0].as_str().unwrap().to_string(),
                p[1].as_str().unwrap().to_string(),
            )
        })
    };
    if let Some(n) = named("enabled") {
        let f = flags.clone();
        a.enabled = Some(Box::new(move || flag(&f, &n)));
    }
    if let Some(n) = named("checked") {
        let f = flags.clone();
        a.checked = Some(Box::new(move || Some(flag(&f, &n))));
    }
    if let Some((n, text)) = pair("label") {
        let f = flags.clone();
        a.label = Some(Box::new(move || flag(&f, &n).then(|| text.clone())));
    }
    if let Some((n, text)) = pair("reason") {
        let f = flags.clone();
        a.reason = Some(Box::new(move || flag(&f, &n).then(|| text.clone())));
    }
    if let Some(n) = named("visible") {
        let f = flags.clone();
        a.visible = Some(Box::new(move || flag(&f, &n)));
    }
    a
}

fn snap(reg: &ActionRegistry, probes: &[String], log: &Log) -> Value {
    let rows: Vec<Value> = probes
        .iter()
        .map(|id| {
            json!([
                id,
                reg.has(id),
                reg.is_enabled(id),
                reg.is_checked(id),
                reg.label(id),
                reg.is_visible(id),
                reg.reason(id)
            ])
        })
        .collect();
    json!({ "log": *log.borrow(), "repeat": reg.repeat_target(), "probes": rows })
}

#[test]
fn registry_matches() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/action-registry.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let probes: Vec<String> = fx["probes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    for sc in fx["scenarios"].as_array().unwrap() {
        let flags: Flags = Rc::default();
        let log: Log = Rc::default();
        let mut reg = ActionRegistry::new();
        let mut handles: Vec<(String, Handle, bool)> = Vec::new();
        let outs = sc["out"].as_array().unwrap();
        assert_eq!(snap(&reg, &probes, &log), outs[0]);
        for (i, st) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let mut res = Value::Null;
            match st["op"].as_str().unwrap() {
                "flag" => {
                    flags.borrow_mut().insert(
                        st["name"].as_str().unwrap().to_string(),
                        st["value"].as_bool().unwrap(),
                    );
                }
                "register" => {
                    let a = build(&st["action"], &flags, &log);
                    let id = a.id.clone();
                    handles.push((id, reg.register(a), false));
                }
                "overlay" => {
                    let a = build(&st["action"], &flags, &log);
                    let id = a.id.clone();
                    let f = flags.clone();
                    let when = st["when"].as_str().unwrap().to_string();
                    handles.push((id, reg.overlay(move || flag(&f, &when), a), true));
                }
                "drop" => {
                    let (id, h, overlay) = handles[st["n"].as_u64().unwrap() as usize].clone();
                    if overlay {
                        reg.remove_overlay(&id, h);
                    } else {
                        reg.unregister(&id, h);
                    }
                }
                _ => res = json!(reg.run(st["id"].as_str().unwrap())),
            }
            let mut want = snap(&reg, &probes, &log);
            want["res"] = res;
            assert_eq!(want, outs[i + 1], "step {i}: {st}");
        }
    }
    for c in fx["rep"].as_array().unwrap() {
        assert_eq!(
            is_repeatable(c["id"].as_str().unwrap()),
            c["out"].as_bool().unwrap(),
            "{c}"
        );
    }
}
