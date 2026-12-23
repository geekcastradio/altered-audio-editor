// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Gives the native window the app's version, and on Windows its program icon.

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
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = tauri_winres::WindowsResource::new();
        resource.set_icon("../src-tauri/icons/icon.ico");
        if let Err(e) = resource.compile() {
            println!("cargo:warning=The program icon was not added: {e}");
        }
    }
}
