// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The system's own sound settings, shared by both interfaces.

/// Starts the system's sound settings app. Local only: nothing on the web.
pub fn open() -> Result<(), String> {
    use std::process::Command;
    #[cfg(target_os = "windows")]
    let tries: &[(&str, &[&str])] = &[
        ("explorer", &["ms-settings:sound"]),
        ("control", &["mmsys.cpl"]),
    ];
    #[cfg(target_os = "macos")]
    let tries: &[(&str, &[&str])] = &[(
        "open",
        &["x-apple.systempreferences:com.apple.preference.sound"],
    )];
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let tries: &[(&str, &[&str])] = &[
        ("pavucontrol", &[]),
        ("gnome-control-center", &["sound"]),
        ("systemsettings", &["kcm_pulseaudio"]),
    ];
    for (cmd, args) in tries {
        if Command::new(cmd).args(*args).spawn().is_ok() {
            return Ok(());
        }
    }
    Err("Could not open the system's sound settings.".into())
}
