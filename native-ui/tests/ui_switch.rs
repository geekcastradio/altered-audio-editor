// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The start-up switch's rules, run here because the app's own tests need its whole build (feature
//! `media`).
#![cfg(feature = "media")]

use aae_native_ui::ui_switch::*;
use std::path::PathBuf;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_saved_setting_chooses_native_but_an_argument_always_wins() {
    assert_eq!(resolve(None, &[], false), UiChoice::Web);
    assert_eq!(resolve(None, &[], true), UiChoice::Native);
    assert_eq!(resolve(Some("web"), &[], true), UiChoice::Web);
    assert_eq!(resolve(None, &args(&["--ui=web"]), true), UiChoice::Web);
    assert_eq!(
        resolve(None, &args(&["--ui=native"]), false),
        UiChoice::Native
    );
    assert_eq!(explicit_choice(None, &[]), None);
}

#[test]
fn the_config_area_is_found_from_the_environment() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |k: &str| pairs.iter().find(|p| p.0 == k).map(|p| p.1.to_string())
    };
    assert_eq!(
        system_config_dir("windows", &env(&[("APPDATA", "C:\\Roaming")])),
        Some(PathBuf::from("C:\\Roaming"))
    );
    assert_eq!(
        system_config_dir("linux", &env(&[("HOME", "/home/a")])),
        Some(PathBuf::from("/home/a/.config"))
    );
    assert_eq!(
        system_config_dir(
            "linux",
            &env(&[("XDG_CONFIG_HOME", "/x"), ("HOME", "/home/a")])
        ),
        Some(PathBuf::from("/x"))
    );
    assert_eq!(
        system_config_dir("macos", &env(&[("HOME", "/Users/a")])),
        Some(PathBuf::from("/Users/a/Library/Application Support"))
    );
    assert_eq!(system_config_dir("linux", &env(&[])), None);
    assert_eq!(
        settings_dir_for(None, Some(PathBuf::from("/c"))),
        Some(PathBuf::from("/c/Altered Audio"))
    );
}

#[test]
fn the_setting_is_kept_with_the_other_preferences() {
    let dir = std::env::temp_dir().join(format!("aae-uiswitch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!setting_native(&dir));
    let mut v = aae_native_ui::session::preferences::load_preferences(&dir);
    v.insert(
        "drive-manager.folder".into(),
        serde_json::Value::from("C:\\Shows"),
    );
    aae_native_ui::session::preferences::save_preferences(&dir, v).unwrap();
    set_setting_native(&dir, true).unwrap();
    assert!(setting_native(&dir));
    let kept = aae_native_ui::session::preferences::load_preferences(&dir);
    assert_eq!(
        kept.get("drive-manager.folder").and_then(|v| v.as_str()),
        Some("C:\\Shows")
    );
    set_setting_native(&dir, false).unwrap();
    assert!(!setting_native(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_settings_page_shows_and_saves_the_experimental_switch() {
    use aae_native_ui::dialogs::Op;
    use aae_native_ui::shell::{Scene, View};
    let dir = std::env::temp_dir().join(format!("aae-uiswitch-page-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.clone());
    let key = "Edit > Settings > General";
    v.choose(key, w, h);
    assert_eq!(v.dialog.as_deref(), Some(key));
    // The switch is the Check beside "Start the native interface instead of this one", down the
    // page.
    v.wheel(w, h, egui::pos2(w / 2.0, h / 2.0), -100.0);
    let (d, _) = v.dialog_shown(w, h).unwrap();
    let label_y = d
        .ops
        .iter()
        .find_map(|o| match o {
            Op::Text { text, y, .. }
                if text == "Start the native interface instead of this one" =>
            {
                Some(*y)
            }
            _ => None,
        })
        .expect("the page has the experimental switch");
    let (at, was_on) = d
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::Check { x, y, w, h, on } => Some((
                egui::pos2(x + w / 2.0, y + h / 2.0),
                *on,
                (*y - label_y).abs(),
            )),
            _ => None,
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(p, on, _)| (p, on))
        .unwrap();
    assert!(!was_on && !setting_native(&dir), "off to begin with");
    v.click(w, h, at);
    assert!(setting_native(&dir), "pressing it saves it at once");
    assert!(v
        .chosen
        .as_deref()
        .unwrap_or("")
        .contains("native interface starts"));
    // Opened again, it shows what was saved; pressing again turns it off.
    v.dialog = None;
    v.choose(key, w, h);
    let idx = d
        .ops
        .iter()
        .position(|o| matches!(o, Op::Check { x, y, w, h, .. } if egui::pos2(x + w / 2.0, y + h / 2.0) == at))
        .unwrap();
    assert_eq!(v.dialog_fields.get(&idx), Some(&1.0));
    v.click(w, h, at);
    assert!(!setting_native(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_given_to_the_program_is_handed_on_to_the_native_one() {
    assert!(native_args(&args(&["--ui=native"])).is_empty());
    assert_eq!(
        native_args(&args(&["--ui=native", "C:\\Shows\\ep1.altaudio"])),
        ["--session", "C:\\Shows\\ep1.altaudio"]
    );
    assert_eq!(native_args(&args(&["take.WAV"])), ["--file", "take.WAV"]);
    assert_eq!(
        native_args(&args(&["a.altaudio", "b.wav"])),
        ["--session", "a.altaudio", "--file", "b.wav"]
    );
}
