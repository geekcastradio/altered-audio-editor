// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What is known before the window opens: where the settings are, whether playback is logged, and
//! the files the program was started with.

use std::path::{Path, PathBuf};

/// The per-user config area as the system names it,
/// found from the environment so it can be read before any window exists.
pub fn system_config_dir(os: &str, get: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let non_empty = |k: &str| get(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    match os {
        "windows" => non_empty("APPDATA"),
        "macos" => non_empty("HOME").map(|h| h.join("Library").join("Application Support")),
        _ => non_empty("XDG_CONFIG_HOME").or_else(|| non_empty("HOME").map(|h| h.join(".config"))),
    }
}

/// The folder holding the saved preferences: `data/config` beside the program in portable mode,
/// otherwise `Altered Audio` in the config area (the same as `paths::config_dir`).
pub fn settings_dir_for(exe_dir: Option<&Path>, system: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(dir) = exe_dir {
        if dir.join("portable").exists() {
            return Some(dir.join("data").join("config"));
        }
    }
    system.map(|d| d.join("Altered Audio"))
}

/// Where this run keeps its preferences.
pub fn settings_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok();
    settings_dir_for(
        exe.as_deref().and_then(Path::parent),
        system_config_dir(std::env::consts::OS, &|k| std::env::var(k).ok()),
    )
}

/// Where the playback log goes: set when it is switched on in the saved settings.
pub fn video_log_for(dir: &Path) -> Option<PathBuf> {
    crate::session::preferences::load_preferences(dir)
        .get("app.settings")
        .and_then(|s| s.get("videoLog"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
        .then(|| dir.join("video-playback.log"))
}

/// What to hand the window from the program's arguments: each file given to open (as
/// File Explorer does) becomes `--session` for a session file and `--file` for an audio file.
/// Options such as the old `--ui=web` are not passed.
pub fn native_args(args: &[String]) -> Vec<String> {
    let files = args.iter().filter(|a| !a.starts_with("--"));
    let one = |path: &String| {
        let is_session = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("altaudio"));
        let kind = if is_session { "--session" } else { "--file" };
        [kind.to_string(), path.clone()]
    };
    files.flat_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_config_area_is_found_from_the_environment() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| pairs.iter().find(|p| p.0 == k).map(|p| p.1.to_string())
        };
        assert_eq!(
            system_config_dir(
                "windows",
                &env(&[("APPDATA", "C:\\Users\\a\\AppData\\Roaming")])
            ),
            Some(PathBuf::from("C:\\Users\\a\\AppData\\Roaming"))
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
    fn the_native_window_logs_only_when_the_log_is_on() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(video_log_for(dir.path()), None);
        let mut values = std::collections::BTreeMap::new();
        values.insert(
            "app.settings".to_string(),
            serde_json::json!({ "videoLog": true }),
        );
        crate::session::preferences::save_preferences(dir.path(), values).unwrap();
        assert_eq!(
            video_log_for(dir.path()),
            Some(dir.path().join("video-playback.log"))
        );
    }

    #[test]
    fn a_file_given_to_the_program_is_handed_on() {
        assert_eq!(
            native_args(&args(&["--ui=native", "Show.ALTAUDIO"])),
            args(&["--session", "Show.ALTAUDIO"])
        );
        assert_eq!(
            native_args(&args(&["voice.wav"])),
            args(&["--file", "voice.wav"])
        );
        assert_eq!(
            native_args(&args(&["a.wav", "--ui=native", "b.altaudio"])),
            args(&["--file", "a.wav", "--session", "b.altaudio"])
        );
        assert!(native_args(&args(&["--ui=native"])).is_empty());
    }
}
