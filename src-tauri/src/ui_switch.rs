// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The start-up switch between the web interface (the default) and the native interface.
//!
//! Nothing happens unless it is asked for: with no `--ui=native` argument and no `AAE_UI=native`
//! in the environment the web interface starts exactly as before. Asking for the native one
//! starts the native program that sits beside this one (`aae-native`, built from `native-ui/`)
//! and, if that starts, ends this start-up. If the program is not there or cannot start, the web
//! interface starts as usual, so the old interface is always the fallback. `--ui=web` (or
//! `AAE_UI=web`) asks for the web interface plainly, and wins over the environment.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiChoice {
    Web,
    Native,
}

/// What was asked for. A `--ui=` argument wins over `AAE_UI`; anything else is the web interface.
pub fn choice_from(env: Option<&str>, args: &[String]) -> UiChoice {
    let named = |v: &str| match v.trim().to_ascii_lowercase().as_str() {
        "native" => Some(UiChoice::Native),
        "web" => Some(UiChoice::Web),
        _ => None,
    };
    args.iter()
        .rev()
        .find_map(|a| a.strip_prefix("--ui=").and_then(named))
        .or_else(|| env.and_then(named))
        .unwrap_or(UiChoice::Web)
}

/// Where the native program is expected: beside this program.
pub fn native_program(exe_dir: &Path) -> PathBuf {
    exe_dir.join(if cfg!(windows) {
        "aae-native.exe"
    } else {
        "aae-native"
    })
}

/// Starts the native program. `Ok` means it is running and this start-up should end.
pub fn launch_native() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no program folder")?;
    let program = native_program(dir);
    if !program.exists() {
        return Err(format!("{} is not there", program.display()));
    }
    std::process::Command::new(&program)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{} did not start: {e}", program.display()))
}

/// Called first thing at start-up. Returns true when the native interface took over.
pub fn native_took_over() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = std::env::var("AAE_UI").ok();
    if choice_from(env.as_deref(), &args) != UiChoice::Native {
        return false;
    }
    match launch_native() {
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
    fn the_native_program_sits_beside_this_one() {
        let p = native_program(Path::new("app"));
        assert!(p.starts_with("app"));
        assert!(p
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("aae-native"));
    }

    #[test]
    fn a_missing_program_is_an_error_not_a_crash() {
        // No native program is built next to the test program.
        assert!(launch_native().is_err());
    }
}
