// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust automation recording must behave like the TypeScript one, from
//! `shared-fixtures/auto-take.json`: the same calls in the same order, with the same ops.

#[path = "common/diff.rs"]
mod diff;

use altered_audio_editor_lib::auto_record::RecordMode;
use altered_audio_editor_lib::auto_take::*;
use diff::diff;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Deps {
    doc: Value,
    catalog: Vec<Value>,
    pos: Rc<Cell<f64>>,
    thin: f64,
    calls: Rc<RefCell<Vec<Value>>>,
    n: u32,
}

impl AutoTakeDeps for Deps {
    fn doc(&self) -> Option<Value> {
        Some(self.doc.clone())
    }
    fn position(&self) -> f64 {
        self.pos.get()
    }
    fn thin(&self) -> f64 {
        self.thin
    }
    fn apply_direct(&mut self, op: &Value) {
        self.calls.borrow_mut().push(json!(["direct", op]));
    }
    fn commit(&mut self, label: &str, op: &Value) {
        self.calls.borrow_mut().push(json!(["commit", label, op]));
    }
    fn live(&mut self, owner: &str, target: &Value, value: Option<f64>) {
        self.calls
            .borrow_mut()
            .push(json!(["live", owner, target, value]));
    }
    fn clear_live(&mut self) {
        self.calls.borrow_mut().push(json!(["clearLive"]));
    }
    fn catalog(&self) -> Vec<Value> {
        self.catalog.clone()
    }
    fn new_id(&mut self) -> String {
        self.n += 1;
        format!("lane-{}", self.n)
    }
}

#[test]
fn recording_matches() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/auto-take.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let catalog: Vec<Value> = fx["catalog"].as_array().unwrap().clone();
    for sc in fx["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let pos = Rc::new(Cell::new(0.0));
        let calls: Rc<RefCell<Vec<Value>>> = Rc::default();
        let mut take = AutoTake::new(Deps {
            doc: fx["docs"][sc["doc"].as_str().unwrap()].clone(),
            catalog: catalog.clone(),
            pos: pos.clone(),
            thin: sc["thin"].as_f64().unwrap(),
            calls: calls.clone(),
            n: 0,
        });
        for (i, s) in sc["steps"].as_array().unwrap().iter().enumerate() {
            calls.borrow_mut().clear();
            if let Some(p) = s["pos"].as_f64() {
                pos.set(p);
            }
            let mut res = Value::Null;
            match s["op"].as_str().unwrap() {
                "start" => take.start(),
                "control" => {
                    let phase = match s["phase"].as_str().unwrap() {
                        "grab" => Phase::Grab,
                        "move" => Phase::Move,
                        _ => Phase::Release,
                    };
                    res = json!(take.control(
                        s["owner"].as_str().unwrap(),
                        &s["target"],
                        phase,
                        s["value"].as_f64().unwrap()
                    ));
                }
                "mode" => {
                    res = match take.mode_of(s["id"].as_str().unwrap()) {
                        Some(RecordMode::Write) => json!("write"),
                        Some(RecordMode::Latch) => json!("latch"),
                        Some(RecordMode::Touch) => json!("touch"),
                        None => Value::Null,
                    }
                }
                _ => take.stop(),
            }
            let want = &sc["results"][i];
            let got = json!({ "res": res, "active": take.active(), "calls": *calls.borrow() });
            assert_eq!(
                diff(want, &got),
                None,
                "{name} step {i}: {s}\nwant {want}\ngot  {got}"
            );
        }
    }
}
