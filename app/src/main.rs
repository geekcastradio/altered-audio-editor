// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Altered Audio Editor without the web view: the Rust interface, the plug-in host and the
//! updater, in one program. Releases still ship `src-tauri`, which has both interfaces; this
//! takes its place when the web view is retired. Same name, same settings, same installer.

// Hide the extra console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Started again as a plug-in host or scanner: see the plughost crate.
    if let Some(code) = altered_plughost::main_with_args(&args) {
        std::process::exit(code);
    }
    // Started again by its own window to check for an update, or to install one.
    if let Some(job) = altered_updater::asked() {
        std::process::exit(altered_updater::run(job, env!("CARGO_PKG_VERSION")));
    }
    std::process::exit(aae_native_ui::alone::run(&args[1..]));
}
