// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Favorites: pinned from a menu, kept, shown in the Favorites menu and on the Quick Actions bar.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// A right press on the row `label` of the menu `menu`, and a press on what it offers.
fn pin(v: &mut View, menu: &str, label: &str) {
    let menus = v.live_menus().to_vec();
    let m = menus.iter().find(|m| m.label == menu).unwrap();
    v.click(W, H, pos2(m.bar.x + 5.0, 10.0));
    let d = &m.dropdown;
    let row = d.rows.iter().find(|r| r.label == label).unwrap();
    let at = pos2(d.x + row.x + 20.0, d.y + row.y + row.h / 2.0);
    v.pointer_moved(at);
    v.right_click(W, H, at);
    let menu = v.context.as_ref().expect("a menu");
    let b = menu.row_named(&menu.rows[0].label, W, H).unwrap();
    v.click(W, H, b.center());
}

#[test]
fn a_command_is_pinned_run_and_unpinned() {
    let dir = std::env::temp_dir().join(format!("aae-favs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    pin(&mut v, "Clip", "Split at Playhead");
    pin(&mut v, "View", "Quick Actions Bar");
    assert_eq!(v.favs.list, ["clip.split", "view.quick-actions"]);
    v.choose("View > Quick Actions Bar", W, H);
    let menus = v.live_menus().to_vec();
    let bar = aae_native_ui::favs::buttons(&v.favs, &menus, W);
    assert_eq!(bar[0].label, "Split at Playhead");
    // The button does what the menu row does.
    v.playhead = v.tracks[0].clips[0].start + 0.5;
    v.selected_clip = Some((0, 0));
    let n = v.tracks[0].clips.len();
    v.click(W, H, bar[0].at.center());
    assert_eq!(v.tracks[0].clips.len(), n + 1);
    // Kept for the next start.
    let mut again = View::demo(Scene::Multitrack);
    again.load_choices(&dir);
    assert!(again.favs.bar && again.favs.list == v.favs.list);
    // Unpinned from its button.
    v.right_click(W, H, bar[0].at.center());
    v.click(W, H, bar[0].at.center() + egui::vec2(10.0, 10.0));
    assert_eq!(v.favs.list, ["view.quick-actions"]);
    let _ = std::fs::remove_dir_all(&dir);
}
