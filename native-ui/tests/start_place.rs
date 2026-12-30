// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What is known before the window opens, tested here because the app's own tests need its whole build (feature
//! `media`).
#![cfg(feature = "media")]

use aae_native_ui::start_place::*;
use std::path::PathBuf;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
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
