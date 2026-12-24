// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Gives the native interface the app's version. No Windows resource is made here: this is built
//! into the program, which has its own, and two would not link.

fn main() {
    let manifest = "../src-tauri/Cargo.toml";
    println!("cargo:rerun-if-changed={manifest}");
    let text = std::fs::read_to_string(manifest).unwrap_or_default();
    let version = text
        .lines()
        .find_map(|l| l.strip_prefix("version = \""))
        .and_then(|l| l.split('"').next())
        .unwrap_or("unknown");
    println!("cargo:rustc-env=AAE_VERSION={version}");
}
