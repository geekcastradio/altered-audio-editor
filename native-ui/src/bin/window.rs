// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native interface on its own, for quick work on it. The program people run has the same
//! interface built in (`src-tauri`, feature `native-ui`) and never needs this file.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let log = std::env::var_os(aae_native_ui::video::LOG_VARIABLE).map(std::path::PathBuf::from);
    if let Err(e) = aae_native_ui::window::run(&args, log.as_deref()) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
