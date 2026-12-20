// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust edit stack must behave like the TypeScript one, from
//! `shared-fixtures/undo-stack.json`: same calls in the same order, same errors, same history.

use altered_audio_editor_lib::undo_stack::*;
use serde_json::{json, Value};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

struct Leaf {
    label: String,
    name: String,
    key: Option<String>,
    fail_do: bool,
    fail_undo: bool,
    log: Log,
}

impl Command for Leaf {
    fn label(&self) -> String {
        self.label.clone()
    }
    fn do_(&mut self) -> Result<(), String> {
        self.log.borrow_mut().push(format!("do:{}", self.name));
        if self.fail_do {
            return Err(format!("do failed: {}", self.name));
        }
        Ok(())
    }
    fn undo(&mut self) -> Result<(), String> {
        self.log.borrow_mut().push(format!("undo:{}", self.name));
        if self.fail_undo {
            return Err(format!("undo failed: {}", self.name));
        }
        Ok(())
    }
    fn merge_with(&mut self, next: &dyn Command) -> bool {
        match (&self.key, next.as_any().downcast_ref::<Leaf>()) {
            (Some(k), Some(n)) => n.key.as_ref() == Some(k),
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn leaf(v: &Value, label: &str, log: &Log) -> Leaf {
    Leaf {
        label: label.to_string(),
        name: v["name"].as_str().unwrap().to_string(),
        key: v["key"].as_str().map(str::to_string),
        fail_do: v["failDo"].as_bool().unwrap_or(false),
        fail_undo: v["failUndo"].as_bool().unwrap_or(false),
        log: log.clone(),
    }
}

fn build(spec: &Value, log: &Log) -> Box<dyn Command> {
    if let Some(children) = spec["children"].as_array() {
        let kids: Vec<Box<dyn Command>> = children
            .iter()
            .map(|c| Box::new(leaf(c, c["name"].as_str().unwrap(), log)) as Box<dyn Command>)
            .collect();
        return Box::new(CompoundCommand::new(spec["label"].as_str().unwrap(), kids));
    }
    Box::new(leaf(&spec["leaf"], spec["label"].as_str().unwrap(), log))
}

#[test]
fn stack_matches() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/undo-stack.json");
    let fx: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for sc in fx["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let clock = Rc::new(Cell::new(0i64));
        let c2 = clock.clone();
        let log: Log = Rc::default();
        let mut st = UndoStack::new(
            None,
            Some(sc["limit"].as_u64().unwrap() as usize),
            None,
            move || c2.get(),
        );
        let mut stash = None;
        for (i, s) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let before = log.borrow().len();
            let mut res = Value::Null;
            let mut fail = |r: Result<(), String>| {
                if let Err(e) = r {
                    res = json!({ "error": e });
                }
            };
            match s["op"].as_str().unwrap() {
                "exec" => {
                    clock.set(s["spec"]["time"].as_i64().unwrap());
                    fail(st.execute(build(&s["spec"], &log)));
                }
                "undo" | "redo" => {
                    let r = if s["op"] == "undo" {
                        st.undo()
                    } else {
                        st.redo()
                    };
                    match r {
                        Ok(b) => res = json!(b),
                        Err(e) => res = json!({ "error": e }),
                    }
                }
                "jump" => fail(st.jump_to(s["to"].as_u64().unwrap() as usize)),
                "save" => st.mark_saved(),
                "unsave" => st.mark_unsaved(),
                "clear" => st.clear(s["base"].as_str()),
                "stash" => stash = Some(st.stash()),
                _ => st.restore(stash.take().unwrap()),
            }
            let snap = st.snapshot();
            let got = json!({
                "res": res,
                "log": log.borrow()[before..].to_vec(),
                "base": snap.base_label,
                "entries": snap.entries.iter().map(|e| json!([e.id, e.label, e.time])).collect::<Vec<_>>(),
                "position": snap.position,
                "undoLabel": snap.undo_label,
                "redoLabel": snap.redo_label,
                "dirty": snap.dirty,
            });
            assert_eq!(got, sc["results"][i], "{name} step {i}: {s}");
        }
    }
}
