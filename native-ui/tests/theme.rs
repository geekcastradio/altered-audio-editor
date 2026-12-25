// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! View > Theme: what is chosen is drawn, lit in the menu and on the tool strip, and kept.
#![cfg(feature = "media")]

use aae_native_ui::render_view;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::skin::Choice;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// How bright the menu bar is, away from its words.
fn bar(v: &View) -> u8 {
    render_view(1600, 900, 1.0, v).to_rgba()[(5 * 1600 + 900) * 4]
}

#[test]
fn themes_are_drawn_and_kept() {
    let dir = std::env::temp_dir().join(format!("aae-theme-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    let dark = bar(&v);
    v.choose("View > Theme > Light Mode", W, H);
    assert!(dark < 0x40 && bar(&v) > 0xc0);
    let mut again = View::demo(Scene::Multitrack);
    again.load_choices(&dir);
    assert_eq!(again.theme, Choice::Light);
    // The middle box follows the computer.
    v.click(W, H, egui::pos2(W - 52.0, 39.0));
    assert_eq!(v.theme, Choice::System);
    assert_eq!(bar(&v), dark);
    v.system_light = true;
    assert!(bar(&v) > 0xc0);
    v.click(W, H, egui::pos2(W - 22.0, 39.0));
    assert_eq!(v.theme, Choice::Dark);
    assert_eq!(bar(&v), dark);
    let _ = std::fs::remove_dir_all(&dir);
}
