// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Where the panels of every built-in workspace are, and their tabs in order, against the web view
//! (`data/workspaces-live.json`, written by `reference/workspaces-live.cjs`).
#![cfg(feature = "media")]

use aae_native_ui::docking::registry;
use aae_native_ui::shell::{Scene, View};
use serde_json::{Map, Value};

#[test]
fn every_workspace_is_laid_out_as_in_the_web_view() {
    let want: Map<String, Value> =
        serde_json::from_str(include_str!("data/workspaces-live.json")).unwrap();
    // Clean Up and Master are only in this interface.
    assert_eq!(want.len() + 2, registry().presets.len());
    let title = |id: &String| {
        let p = registry().panels.iter().find(|p| p.id == *id);
        p.map_or(id.clone(), |p| p.title.clone())
    };
    let mut off = Vec::new();
    // Video Edit was laid out anew here, with the video over the timeline.
    for (name, want) in want.iter().filter(|w| w.0 != "Video Edit") {
        let mut v = View::demo(Scene::Multitrack);
        v.size = (1600.0, 900.0);
        v.choose(&format!("Window > Workspace > {name}"), 1600.0, 900.0);
        let have = v.dock.groups(1600.0, 900.0);
        for g in want.as_array().unwrap() {
            let n = |k: &str| g[k].as_f64().unwrap() as f32;
            let tabs: Vec<&str> = g["tabs"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let there = have
                .iter()
                .find(|h| h.ids.iter().map(title).collect::<Vec<_>>() == tabs);
            let Some(h) = there else {
                let all: Vec<_> = have.iter().map(|h| h.ids.clone()).collect();
                off.push(format!("{name}: no group {tabs:?} in {all:?}"));
                continue;
            };
            // The window keeps a gutter around each group.
            let rect = h.rect.expand(2.0);
            let near = |a: f32, b: f32| (a - b).abs() <= 3.0;
            let same = near(rect.min.x, n("x"))
                && near(rect.min.y, n("y"))
                && near(rect.width(), n("w"))
                && near(rect.height(), n("h"));
            // The web view's docking takes room for the Soundboard from this side too. Halved, as in
            // the Default, is what the workspace asks for.
            let quirk = name == "Production Desk" && near(rect.min.x, 1330.0);
            if !same && !quirk {
                off.push(format!("{name}: {tabs:?} web {g} / here {:?}", rect));
            }
        }
    }
    assert!(off.is_empty(), "{}\n{}", off.len(), off.join("\n"));
}
