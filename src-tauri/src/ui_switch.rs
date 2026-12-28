// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The start-up switch between the web interface (the default) and the native interface.
//!
//! Nothing happens unless it is asked for: with no `--ui=native` argument, no `AAE_UI=native`
//! in the environment and the experimental setting off (Edit > Settings > General, saved as the
//! preference `experimental.native-ui`) the web interface starts exactly as before. Asking for the
//! native one opens it in this same program (feature `native-ui`, from `native-ui/`): there is no
//! second program. If it cannot open, the web interface starts as usual, so the old interface is
//! always the fallback. `--ui=web` (or `AAE_UI=web`) asks for the web interface plainly, and wins
//! over the environment.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiChoice {
    Web,
    Native,
}

/// What was asked for in the arguments or the environment, if anything. A `--ui=` argument wins
/// over `AAE_UI`.
pub fn explicit_choice(env: Option<&str>, args: &[String]) -> Option<UiChoice> {
    let named = |v: &str| match v.trim().to_ascii_lowercase().as_str() {
        "native" => Some(UiChoice::Native),
        "web" => Some(UiChoice::Web),
        _ => None,
    };
    args.iter()
        .rev()
        .find_map(|a| a.strip_prefix("--ui=").and_then(named))
        .or_else(|| env.and_then(named))
}

/// What was asked for. A `--ui=` argument wins over `AAE_UI`; anything else is the web interface.
pub fn choice_from(env: Option<&str>, args: &[String]) -> UiChoice {
    explicit_choice(env, args).unwrap_or(UiChoice::Web)
}

/// The choice with the setting counted in: an argument or `AAE_UI` wins (so `--ui=web` is always a
/// way back), then the experimental setting, then the web interface.
pub fn resolve(env: Option<&str>, args: &[String], setting_native: bool) -> UiChoice {
    explicit_choice(env, args).unwrap_or(if setting_native {
        UiChoice::Native
    } else {
        UiChoice::Web
    })
}

/// The preference the experimental switch in Edit > Settings > General keeps.
pub const PREF_KEY: &str = "experimental.native-ui";

/// The per-user config area as the system names it (the same place Tauri's `config_dir` gives),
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

/// Is the experimental switch on in the preferences saved in `dir`?
pub fn setting_native(dir: &Path) -> bool {
    crate::session::preferences::load_preferences(dir)
        .get(PREF_KEY)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

/// Where the native window should write its playback log: set when the playback log is switched
/// on in the saved settings, so one switch covers both interfaces.
pub fn video_log_for(dir: &Path) -> Option<PathBuf> {
    crate::session::preferences::load_preferences(dir)
        .get("app.settings")
        .and_then(|s| s.get("videoLog"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
        .then(|| dir.join("video-playback.log"))
}

/// Turns the experimental switch on or off in the preferences saved in `dir`, keeping every other
/// saved preference as it is.
pub fn set_setting_native(dir: &Path, on: bool) -> Result<(), String> {
    let mut values = crate::session::preferences::load_preferences(dir);
    values.insert(PREF_KEY.to_string(), serde_json::Value::Bool(on));
    crate::session::preferences::save_preferences(dir, values).map_err(|e| e.to_string())
}

/// What to hand the native interface from this program's arguments: each file given to open (as
/// File Explorer does) becomes `--session` for a session file and `--file` for an audio file.
/// Options such as `--ui=native` are not passed.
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

/// True when this build has the native interface in it.
pub const BUILT_IN: bool = cfg!(feature = "native-ui");

/// Opens the native interface in this process and stays in it until its window closes.
#[cfg(feature = "native-ui")]
fn run_native(args: &[String]) -> Result<(), String> {
    let log = settings_dir().and_then(|d| video_log_for(&d));
    aae_native_ui::window::run_or_say(&native_args(args), log.as_deref())
}

#[cfg(not(feature = "native-ui"))]
fn run_native(_args: &[String]) -> Result<(), String> {
    Err("this build does not have it".into())
}

/// Opens a second window of this same program with the native interface, to compare the two.
pub fn open_beside() -> Result<(), String> {
    if !BUILT_IN {
        return Err("this build does not have it".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe)
        .arg("--ui=native")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Called first thing at start-up. Returns true when the native interface ran and has closed.
pub fn native_took_over() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = std::env::var("AAE_UI").ok();
    // The saved setting is read only when nothing was asked for outright.
    let setting = explicit_choice(env.as_deref(), &args).is_none()
        && settings_dir().is_some_and(|d| setting_native(&d));
    if resolve(env.as_deref(), &args, setting) != UiChoice::Native {
        return false;
    }
    match run_native(&args) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("The native interface did not start ({e}); starting the web interface.");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_web_interface_is_the_default() {
        assert_eq!(choice_from(None, &[]), UiChoice::Web);
        assert_eq!(
            choice_from(Some(""), &args(&["song.altaudio"])),
            UiChoice::Web
        );
        assert_eq!(
            choice_from(Some("banana"), &args(&["--ui=banana"])),
            UiChoice::Web
        );
    }

    #[test]
    fn native_is_chosen_only_when_asked() {
        assert_eq!(choice_from(Some("native"), &[]), UiChoice::Native);
        assert_eq!(choice_from(Some(" Native "), &[]), UiChoice::Native);
        assert_eq!(choice_from(None, &args(&["--ui=native"])), UiChoice::Native);
    }

    #[test]
    fn the_argument_wins_over_the_environment() {
        assert_eq!(
            choice_from(Some("native"), &args(&["--ui=web"])),
            UiChoice::Web
        );
        assert_eq!(
            choice_from(Some("web"), &args(&["--ui=native"])),
            UiChoice::Native
        );
        // The last of several arguments counts.
        assert_eq!(
            choice_from(None, &args(&["--ui=native", "--ui=web"])),
            UiChoice::Web
        );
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
    fn the_setting_is_kept_with_the_other_preferences() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!setting_native(dir.path()));
        let mut v = crate::session::preferences::load_preferences(dir.path());
        v.insert(
            "drive-manager.folder".into(),
            serde_json::Value::from("C:\\Shows"),
        );
        crate::session::preferences::save_preferences(dir.path(), v).unwrap();
        set_setting_native(dir.path(), true).unwrap();
        assert!(setting_native(dir.path()));
        let kept = crate::session::preferences::load_preferences(dir.path());
        assert_eq!(
            kept.get("drive-manager.folder").and_then(|v| v.as_str()),
            Some("C:\\Shows")
        );
        set_setting_native(dir.path(), false).unwrap();
        assert!(!setting_native(dir.path()));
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
    #[cfg(not(feature = "native-ui"))]
    fn a_build_without_it_says_so() {
        assert!(run_native(&[]).is_err());
        assert!(open_beside().is_err());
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
