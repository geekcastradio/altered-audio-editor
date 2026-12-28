// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Workspaces saved in the web view show up in the native window (feature `media`).
#![cfg(feature = "media")]

use aae_native_ui::shell::View;
use serde_json::{json, Value};

fn leaf(size: f64, ids: &[&str]) -> Value {
    json!({"type": "leaf", "size": size, "data": {"views": ids, "activeView": ids.last(), "id": "1"}})
}

fn file(name: &str, built_in: bool) -> Value {
    json!({
        "format": "altaudio.workspace", "schema_version": 1, "id": "default-copy", "name": name,
        "built_in": built_in,
        "layout": {"defaultVersion": 6, "dockview": {"grid": {
            "orientation": "HORIZONTAL", "width": 1600, "height": 800,
            "root": {"type": "branch", "size": 800, "data": [
                {"type": "branch", "size": 300, "data": [
                    leaf(200.0, &["files"]),
                    leaf(600.0, &["voice-chain", "quickpass", "not-a-panel"]),
                ]},
                leaf(1000.0, &["editor"]),
                leaf(300.0, &["libraries"]),
            ]},
        }}},
    })
}

fn view(name: &str, files: &[(&str, Value)], prefs: &Value) -> View {
    let dir = std::env::temp_dir().join(format!("aae-webws-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("workspaces")).unwrap();
    for (id, f) in files {
        let at = dir.join("workspaces").join(format!("{id}.alworkspace"));
        std::fs::write(at, f.to_string()).unwrap();
    }
    let all = prefs.as_object().unwrap().clone().into_iter().collect();
    aae_native_ui::session::preferences::save_preferences(&dir, all).unwrap();
    let mut v = View::empty();
    v.settings_dir = Some(dir);
    v.read_workspaces();
    v.read_web_workspaces();
    v
}

#[test]
fn a_workspace_of_the_web_view_is_taken_over_with_its_sizes() {
    let v = view(
        "sizes",
        &[
            ("default-copy", file("Default copy", false)),
            ("default", file("Default", true)),
            ("broken", json!({"name": "Broken", "built_in": false})),
        ],
        &json!({"workspace.current": "default-copy"}),
    );
    assert_eq!(
        v.workspaces.len(),
        1,
        "built-in and broken ones are left out"
    );
    assert_eq!(
        v.dock.workspace, "user:Default copy",
        "the one in use there"
    );
    let files = v.dock.rect(1600.0, 900.0, "files");
    let libs = v.dock.rect(1600.0, 900.0, "libraries");
    assert!((files.width() - 300.0).abs() < 5.0, "{files:?}");
    assert!((libs.width() - 300.0).abs() < 5.0, "{libs:?}");
    // A quarter of the column's height, as there.
    let chain = v.dock.rect(1600.0, 900.0, "voice-chain");
    let share = files.height() / (files.height() + chain.height());
    assert!((share - 0.25).abs() < 0.05, "{share}");
    assert!(!v.dock.is_open("not-a-panel"));
}

#[test]
fn one_deleted_here_does_not_come_back() {
    let mut v = view(
        "deleted",
        &[("default-copy", file("Default copy", false))],
        &json!({}),
    );
    assert_eq!(v.dock.workspace, "default", "nobody was using it");
    v.choose("Window > Workspace > Default copy", 1600.0, 900.0);
    assert_eq!(v.dock.workspace, "user:Default copy");
    v.choose("Window > Workspace > Delete Workspace", 1600.0, 900.0);
    v.read_workspaces();
    v.read_web_workspaces();
    assert!(v.workspaces.is_empty());
}

#[test]
fn the_picker_in_the_menu_bar_opens_and_switches() {
    let mut v = view(
        "picker",
        &[("default-copy", file("Default copy", false))],
        &json!({}),
    );
    let at = aae_native_ui::shell::workspace_box(1600.0).center();
    v.click(1600.0, 900.0, at);
    let rows = v.small.list.as_ref().expect("the list is open").2.clone();
    assert_eq!(rows[0].0, "Default");
    assert_eq!(rows.last().unwrap().0, "Default copy");
    // The second row, just under the box.
    v.click(1600.0, 900.0, at + egui::vec2(0.0, 44.0));
    assert!(v.small.list.is_none());
    assert_ne!(v.dock.workspace, "default");
}

#[test]
fn one_saved_again_in_the_web_view_is_read_again() {
    let mut v = view("again", &[("mine", file("Mine", false))], &json!({}));
    v.choose("Window > Workspace > Mine", 1600.0, 900.0);
    let before = v.dock.rect(1600.0, 900.0, "files").width();
    let at = v
        .settings_dir
        .clone()
        .unwrap()
        .join("workspaces/mine.alworkspace");
    let write = |n: f64, seconds: u64| {
        let mut f = file("Mine", false);
        f["layout"]["dockview"]["grid"]["root"]["data"][0]["size"] = json!(n);
        std::fs::write(&at, f.to_string()).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(seconds);
        std::fs::File::options()
            .write(true)
            .open(&at)
            .unwrap()
            .set_modified(later)
            .unwrap();
    };
    write(420.0, 60);
    v.read_workspaces();
    v.read_web_workspaces();
    let now = v.dock.rect(1600.0, 900.0, "files").width();
    assert!((now - before - 120.0).abs() < 5.0, "{before} {now}");
    // Not saved there since: what is here stays.
    v.workspaces.clear();
    v.read_web_workspaces();
    assert!(v.workspaces.is_empty());
}
