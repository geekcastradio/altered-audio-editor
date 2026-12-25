// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! No dialog is only a picture: every button of every dialog the menus open does something.
#![cfg(feature = "media")]

use aae_native_ui::dialogs::Op;
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

#[test]
fn every_button_of_every_dialog_does_something() {
    let dir = std::env::temp_dir().join(format!("aae-painted-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut dead = Vec::new();
    for (scene, text) in [
        (
            Scene::Multitrack,
            include_str!("../data/dialogs-multitrack.json"),
        ),
        (
            Scene::Waveform,
            include_str!("../data/dialogs-waveform.json"),
        ),
    ] {
        let all: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text).unwrap();
        for key in all.keys() {
            // These two are drawn live, with what is on this computer.
            if key.ends_with("> Cache and Files") || key.ends_with("> Network Library") {
                continue;
            }
            let fresh = || {
                let mut v = View::demo(scene);
                v.size = (W, H);
                v.settings_dir = Some(dir.clone());
                v.choose(key, W, H);
                v
            };
            let v = fresh();
            let Some((d, _)) = v.dialog_shown(W, H) else {
                continue;
            };
            let buttons: Vec<_> = d
                .ops
                .iter()
                .filter_map(|o| match o {
                    Op::Button {
                        x, y, w, h, label, ..
                    } if !label.is_empty() => {
                        Some((label.clone(), egui::pos2(x + w / 2.0, y + h / 2.0)))
                    }
                    _ => None,
                })
                .collect();
            for (label, at) in buttons {
                let mut v = fresh();
                v.click(W, H, at);
                // What the window says when it knows of nothing to do.
                if v.chosen.as_deref() == Some(&format!("{key} > {label}")) {
                    dead.push(format!("{key} > {label}"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(dead.is_empty(), "{} dead: {dead:#?}", dead.len());
}
