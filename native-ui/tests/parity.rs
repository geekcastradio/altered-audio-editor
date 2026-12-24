// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The 1:1 check of what the menus do. Every command the web interface offers in the Waveform and
//! Multitrack editors is chosen here, and the ones nothing answers are counted. The count may only
//! go down: a change that adds one fails. `PARITY_OUT=<file>` writes the list out as a table.

// The effects are in the media build only, so only that one is counted.
#![cfg(feature = "media")]

use aae_native_ui::menus::{menus_for, Kind};
use aae_native_ui::shell::{Scene, View};
use std::fmt::Write as _;

/// Every command of `scene`'s menus the web interface has switched on.
fn commands(scene: Scene) -> Vec<String> {
    let mut out = Vec::new();
    for m in menus_for(scene) {
        let on = |k: &Kind, off: bool| *k == Kind::Item && !off;
        for row in &m.dropdown.rows {
            if on(&row.kind, row.disabled) {
                out.push(format!("{} > {}", m.label, row.label));
            }
        }
        for (k, sub) in &m.subs {
            let parent = k
                .parse::<usize>()
                .ok()
                .and_then(|i| m.dropdown.rows.get(i))
                .map_or("", |r| r.label.as_str());
            for row in &sub.rows {
                if on(&row.kind, row.disabled) {
                    out.push(format!("{} > {parent} > {}", m.label, row.label));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn missing(scene: Scene) -> (usize, Vec<String>) {
    let all = commands(scene);
    let gone = all
        .iter()
        .filter(|path| {
            let mut v = View::demo(scene);
            v.selected_track = Some(0);
            if scene == Scene::Multitrack {
                v.selected_clip = Some((0, 0));
            }
            v.missing = None;
            v.choose(path, 1600.0, 900.0);
            v.missing.is_some()
        })
        .cloned()
        .collect();
    (all.len(), gone)
}

#[test]
fn menu_commands_nothing_answers_only_go_down() {
    let mut table = String::new();
    for (name, scene, most) in [
        ("Multitrack editor", Scene::Multitrack, 44),
        ("Waveform editor", Scene::Waveform, 35),
    ] {
        let (all, gone) = missing(scene);
        let _ = writeln!(
            table,
            "\n## {name}: {} of {all} commands answer\n\nNot yet:\n",
            all - gone.len()
        );
        for g in &gone {
            let _ = writeln!(table, "- {g}");
        }
        assert!(
            gone.len() <= most,
            "{name}: {} > {most}\n{gone:#?}",
            gone.len()
        );
    }
    if let Some(path) = std::env::var_os("PARITY_OUT") {
        std::fs::write(path, table).expect("the parity table");
    }
}
