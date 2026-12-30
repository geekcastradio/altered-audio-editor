// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust hardware controller must behave like the TypeScript one, from
//! `shared-fixtures/controller.json`: the same calls in the same order, the same bank and the
//! same last message after every step.

#[path = "common/diff.rs"]
mod diff;

use altered_audio_editor_lib::auto_take::Phase;
use altered_audio_editor_lib::controller_engine::*;
use diff::diff;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct Flags {
    feedback: bool,
    take: bool,
    can_send: bool,
    exclusive: bool,
    ports: Vec<String>,
    doc: Value,
    timers: u64,
}

struct Deps {
    flags: Rc<RefCell<Flags>>,
    calls: Rc<RefCell<Vec<Value>>>,
}

impl ControllerDeps for Deps {
    fn doc(&self) -> Option<Value> {
        let d = self.flags.borrow().doc.clone();
        (!d.is_null()).then_some(d)
    }
    fn edit(&mut self, label: &str, op: &Value) {
        self.calls.borrow_mut().push(json!(["edit", label, op]));
    }
    fn auto_control(&mut self, owner: &str, target: &Value, phase: Phase, value: f64) -> bool {
        let p = match phase {
            Phase::Grab => "grab",
            Phase::Move => "move",
            Phase::Release => "release",
        };
        self.calls
            .borrow_mut()
            .push(json!(["auto", owner, target, p, value]));
        self.flags.borrow().take
    }
    fn run_action(&mut self, id: &str) {
        self.calls.borrow_mut().push(json!(["action", id]));
    }
    fn on_bank(&mut self, bank: usize) {
        self.calls.borrow_mut().push(json!(["bank", bank]));
    }
    fn can_send(&self) -> bool {
        self.flags.borrow().can_send
    }
    fn send(&mut self, port: &str, messages: &[Vec<i64>]) {
        self.calls
            .borrow_mut()
            .push(json!(["send", port, messages]));
    }
    fn feedback(&self) -> bool {
        self.flags.borrow().feedback
    }
    fn ports(&self) -> Vec<String> {
        self.flags.borrow().ports.clone()
    }
    fn set_timer(&mut self, ms: u64) -> u64 {
        let n = {
            let mut f = self.flags.borrow_mut();
            f.timers += 1;
            f.timers
        };
        self.calls.borrow_mut().push(json!(["setTimer", ms, n]));
        n
    }
    fn clear_timer(&mut self, handle: u64) {
        self.calls.borrow_mut().push(json!(["clearTimer", handle]));
    }
    fn solo_exclusive(&self) -> bool {
        self.flags.borrow().exclusive
    }
    fn on_learned(&mut self, source: &Value) {
        self.calls.borrow_mut().push(json!(["learned", source]));
    }
}

#[test]
fn controller_matches() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/controller.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for sc in fx["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let flags = Rc::new(RefCell::new(Flags {
            can_send: true,
            ports: vec!["dev".into()],
            doc: fx["docs"][sc["doc"].as_str().unwrap()].clone(),
            ..Flags::default()
        }));
        let calls: Rc<RefCell<Vec<Value>>> = Rc::default();
        let mut c = Controller::new(Deps {
            flags: flags.clone(),
            calls: calls.clone(),
        });
        let mut learns: Vec<u64> = Vec::new();
        for (i, s) in sc["steps"].as_array().unwrap().iter().enumerate() {
            calls.borrow_mut().clear();
            let mut res = Value::Null;
            match s["op"].as_str().unwrap() {
                "bindings" => c.set_bindings(s["value"].as_array().unwrap().clone()),
                "msg" => res = json!(c.handle(&s["m"])),
                "fire" => c.fire_timer(s["n"].as_u64().unwrap()),
                "sync" => c.sync(s["force"].as_bool().unwrap()),
                "doc" => {
                    flags.borrow_mut().doc = fx["docs"][s["name"].as_str().unwrap()].clone();
                }
                "flags" => {
                    let mut f = flags.borrow_mut();
                    if let Some(v) = s["feedback"].as_bool() {
                        f.feedback = v;
                    }
                    if let Some(v) = s["take"].as_bool() {
                        f.take = v;
                    }
                    if let Some(v) = s["exclusive"].as_bool() {
                        f.exclusive = v;
                    }
                    if let Some(v) = s["canSend"].as_bool() {
                        f.can_send = v;
                    }
                    if let Some(v) = s["ports"].as_array() {
                        f.ports = v.iter().map(|p| p.as_str().unwrap().to_string()).collect();
                    }
                }
                "learn" => learns.push(c.learn()),
                _ => c.cancel_learn(learns[s["n"].as_u64().unwrap() as usize]),
            }
            let want = &sc["results"][i];
            let got = json!({
                "res": res, "bank": c.bank, "last": c.last_message, "calls": *calls.borrow()
            });
            assert_eq!(
                diff(want, &got),
                None,
                "{name} step {i}: {s}\nwant {want}\ngot  {got}"
            );
        }
    }
}
