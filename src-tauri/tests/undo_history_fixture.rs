// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Runs the undo history bookkeeping through `shared-fixtures/undo-history.json`, which the
//! TypeScript undo stack is checked against too.

use altered_audio_editor_lib::undo_history::*;
use serde_json::Value;

fn fixture() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../shared-fixtures/undo-history.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn every_scenario_matches() {
    let fx = fixture();
    for sc in fx["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let o = &sc["options"];
        let mut h: History<Option<String>> = History::new(
            o["baseLabel"].as_str(),
            o["limit"].as_u64().map(|n| n as usize),
            o["mergeWindowMs"].as_i64(),
        );
        let mut stash = None;
        let steps = sc["steps"].as_array().unwrap();
        let expect = sc["expect"].as_array().unwrap();
        for (i, (s, e)) in steps.iter().zip(expect).enumerate() {
            let mut ret: Option<bool> = None;
            match s["op"].as_str().unwrap() {
                "exec" => {
                    let key = s["key"].as_str().map(str::to_string);
                    let incoming = key.clone();
                    h.record(
                        s["label"].as_str().unwrap(),
                        s["time"].as_i64().unwrap(),
                        key,
                        |top| top.is_some() && *top == incoming,
                    );
                }
                "undo" => ret = Some(h.step(Step::Undo, |_| Ok::<(), ()>(())).unwrap()),
                "redo" => ret = Some(h.step(Step::Redo, |_| Ok::<(), ()>(())).unwrap()),
                "jump" => h
                    .jump_to(s["to"].as_u64().unwrap() as usize, |_, _| Ok::<(), ()>(()))
                    .unwrap(),
                "clear" => h.clear(s["base"].as_str()),
                "save" => h.mark_saved(),
                "unsave" => h.mark_unsaved(),
                "stash" => stash = Some(h.stash()),
                "restore" => h.restore(stash.take().unwrap()),
                other => panic!("unknown op {other}"),
            }
            let at = format!("{name}, step {i}");
            let snap = h.snapshot();
            assert_eq!(ret, e["ret"].as_bool(), "{at}: result");
            assert_eq!(snap.base_label, e["base"].as_str().unwrap(), "{at}: base");
            let rows: Vec<(i64, String, i64)> = snap
                .entries
                .iter()
                .map(|r| (r.id, r.label.clone(), r.time))
                .collect();
            let want: Vec<(i64, String, i64)> = e["entries"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    (
                        r[0].as_i64().unwrap(),
                        r[1].as_str().unwrap().to_string(),
                        r[2].as_i64().unwrap(),
                    )
                })
                .collect();
            assert_eq!(rows, want, "{at}: entries");
            assert_eq!(
                snap.position as u64,
                e["position"].as_u64().unwrap(),
                "{at}: position"
            );
            assert_eq!(
                snap.can_undo,
                e["canUndo"].as_bool().unwrap(),
                "{at}: canUndo"
            );
            assert_eq!(
                snap.can_redo,
                e["canRedo"].as_bool().unwrap(),
                "{at}: canRedo"
            );
            assert_eq!(
                snap.undo_label.as_deref(),
                e["undoLabel"].as_str(),
                "{at}: undoLabel"
            );
            assert_eq!(
                snap.redo_label.as_deref(),
                e["redoLabel"].as_str(),
                "{at}: redoLabel"
            );
            assert_eq!(snap.dirty, e["dirty"].as_bool().unwrap(), "{at}: dirty");
        }
    }
}
