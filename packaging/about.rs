// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// What Windows shows about a program file: its name, version, maker and icon. Each build.rs of a
// program we ship includes this file. The version is the editor's own, whichever program it is, so
// every file of a release carries the same one.

fn about(binary: &str, what: &str, src_tauri: &str, manifest: Option<&str>) {
    let conf = format!("{src_tauri}/tauri.conf.json");
    let icon = format!("{src_tauri}/icons/icon.ico");
    for f in [&conf, &icon] {
        println!("cargo:rerun-if-changed={f}");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let conf = std::fs::read_to_string(conf).unwrap_or_default();
    let version = conf
        .split_once("\"version\": \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .expect("the version in tauri.conf.json")
        .0;
    let number = version
        .split('.')
        .fold(0u64, |n, part| (n << 16) | part.parse::<u64>().unwrap_or(0))
        << 16;
    let mut r = winresource::WindowsResource::new();
    r.set_icon(&icon)
        .set("ProductName", "Altered Audio Editor")
        .set("FileDescription", what)
        .set("CompanyName", "The GeekCast Radio Network, LLC")
        .set(
            "LegalCopyright",
            "Copyright (c) The GeekCast Radio Network, LLC. Licensed under GPL-3.0-or-later.",
        )
        .set("OriginalFilename", &format!("{binary}.exe"))
        .set("InternalName", binary)
        .set("ProductVersion", version)
        .set("FileVersion", version)
        .set_version_info(winresource::VersionInfo::PRODUCTVERSION, number)
        .set_version_info(winresource::VersionInfo::FILEVERSION, number);
    if let Some(m) = manifest {
        r.set_manifest(m);
    }
    r.compile_for(binary).expect("the program's details");
}
