// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Settings do what they say in the native window.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};
use serde_json::json;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn with(settings: serde_json::Value) -> (std::path::PathBuf, View) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("aae-prefs-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    v.save_value("app.settings", settings);
    v.load_settings();
    (dir, v)
}

#[test]
fn new_markers_have_the_chosen_name() {
    let (dir, mut v) = with(json!({ "markerName": " Topic " }));
    v.choose("Edit > Markers > Add Cue Marker", W, H);
    let last = v.master.markers.last().unwrap();
    assert!(last.name.starts_with("Topic "), "{}", last.name);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_added_effect_shows_the_voice_chain_unless_told_not_to() {
    for (on, shown) in [(true, true), (false, false)] {
        let (dir, mut v) = with(json!({ "openChainOnAdd": on }));
        v.show_panel("quickpass");
        v.selected_track = Some(0);
        v.choose("Effects > Filter and EQ > Parametric EQ", W, H);
        if v.dock.is_front("quickpass") == shown {
            panic!("{on}: {:?}", v.chosen);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn take_lanes_can_be_off() {
    let (dir, v) = with(json!({ "takeLanes": false }));
    let rect = v.dock.rect(W, H, "voice-chain");
    let f = v.small_form("takes", rect);
    assert!(f.hits_of("make").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn settings_can_have_a_menu_on_the_bar() {
    let (dir, mut v) = with(json!({ "showSettingsMenu": true, "textSize": 125 }));
    assert_eq!(v.prefs.size, 1.25);
    let menus = v.live_menus();
    let at = menus.iter().position(|m| m.label == "Settings").unwrap();
    assert_eq!(menus[at + 1].label, "Help");
    let x = menus[at].bar.x + 10.0;
    drop(menus);
    v.click(W, H, egui::pos2(x, 11.0));
    assert!(v.open.is_some());
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join("settings-menu.png"), png).unwrap();
    }
    v.choose("Settings > Appearance", W, H);
    assert_eq!(v.dialog.as_deref(), Some("Edit > Settings > Appearance"));
    let _ = std::fs::remove_dir_all(dir);
}
