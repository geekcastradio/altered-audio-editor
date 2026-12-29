// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The program that is this interface and nothing else (`app/`): no web view is built in, so there
//! is nothing to fall back on and nothing to go back to.

use std::sync::atomic::{AtomicBool, Ordering};

static ALONE: AtomicBool = AtomicBool::new(false);

/// Whether this program has no other interface.
pub fn is() -> bool {
    ALONE.load(Ordering::Relaxed)
}

/// Runs the program until its window closes and gives its exit code. `args` are the words after
/// the program's name: the files to open.
pub fn run(args: &[String]) -> i32 {
    ALONE.store(true, Ordering::Relaxed);
    // Settings and backups from older versions move to their folder before anything reads one.
    let sys = crate::paths::SystemDirs::from_system();
    crate::paths::migrate_settings(&sys);
    crate::paths::migrate_documents(&sys);
    let log = crate::ui_switch::settings_dir().and_then(|d| crate::ui_switch::video_log_for(&d));
    // Where the program was started with options of its own (`--demo`), they go along.
    let mut given = crate::ui_switch::native_args(args);
    given.extend(args.iter().filter(|a| a.starts_with("--")).cloned());
    match crate::window::run_or_say(&given, log.as_deref()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            #[cfg(feature = "sound")]
            let _ = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Altered Audio Editor")
                .set_description(format!(
                    "The window could not be opened: {e}\n\nOn Windows, updating the graphics driver usually fixes this."
                ))
                .show();
            1
        }
    }
}
