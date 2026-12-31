// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A session of every layout a release has written opens in the window, and Save leaves what is in
//! it as it was. The files are in `src-tauri/tests/fixtures/v1/releases`: each has every field its
//! release knew, filled in.
#![cfg(feature = "media")]

use aae_native_ui::session_save::{save, MediaUse};
use aae_native_ui::shell::{Scene, View};
use serde_json::Value;
use std::path::PathBuf;

/// What `was` has that `now` does not have, or has another way.
fn lost(at: &str, was: &Value, now: &Value, out: &mut Vec<String>) {
    match (was, now) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                let at = format!("{at}/{k}");
                match b.get(k) {
                    Some(n) => lost(&at, v, n, out),
                    None if is_nothing(v) => {}
                    None => out.push(format!("{at} is gone (was {v})")),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(format!("{at} had {} and has {}", a.len(), b.len()));
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                lost(&format!("{at}[{i}]"), x, y, out);
            }
        }
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-4 * a.abs().max(1.0) {
                out.push(format!("{at} was {a} and is {b}"));
            }
        }
        (a, b) if a != b => out.push(format!("{at} was {a} and is {b}")),
        _ => {}
    }
}

/// Off, empty, none and the usual choice of a few settings may be left out.
fn is_nothing(v: &Value) -> bool {
    let usual = ["audio", "normal", "balance"];
    v.as_str().is_some_and(|s| usual.contains(&s))
        || v.is_null()
        || v.as_bool() == Some(false)
        || v.as_f64() == Some(0.0)
        || v.as_array().is_some_and(Vec::is_empty)
}

#[test]
fn a_session_of_every_release_is_saved_as_it_was() {
    let from =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/tests/fixtures/v1/releases");
    let to = std::env::temp_dir().join(format!("aae-releases-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&to);
    std::fs::create_dir_all(&to).unwrap();
    let mut names: Vec<_> = std::fs::read_dir(from)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "altaudio"))
        .collect();
    names.sort();
    assert!(names.len() >= 20, "{}", names.len());
    let mut all = Vec::new();
    for path in names {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let show = to.join(&name);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&show, &text).unwrap();
        let s = aae_native_ui::model::load(&show).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut v = View::empty();
        v.tracks = s.tracks;
        v.master = s.master;
        v.name = s.name;
        v.scene = Scene::Multitrack;
        v.history.clear(Some("Open"));
        v.session_source = Some((show.clone(), text.clone()));
        v.save_session();
        let req = v.session_save.take().expect("a save");
        let used = MediaUse {
            added: &req.added,
            rate: req.rate,
        };
        save(
            &req.original,
            &req.target,
            &req.tracks,
            &req.master,
            &used,
            req.over,
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        let was: Value = serde_json::from_str(&text).unwrap();
        let now = serde_json::from_str(&std::fs::read_to_string(&req.target).unwrap()).unwrap();
        let mut out = Vec::new();
        lost("", &was, &now, &mut out);
        out.retain(|l| !l.starts_with("/modified ") && l != "/tempo/beat_unit is gone (was 4)");
        all.extend(out.into_iter().map(|l| format!("{name}: {l}")));
    }
    assert!(
        all.is_empty(),
        "{} things changed:\n{}",
        all.len(),
        all.join("\n")
    );
}
