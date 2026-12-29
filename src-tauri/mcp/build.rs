// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The name, version and maker Windows shows for this program file.

include!("../../packaging/about.rs");

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    about(
        "altered-audio-mcp",
        "Altered Audio Editor assistant companion",
        "..",
        None,
    );
}
