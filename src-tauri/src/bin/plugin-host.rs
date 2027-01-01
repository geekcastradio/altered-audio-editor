// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The plug-in host by itself, for this crate's own tests. The program in `app/` starts itself again
//! to do this work.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    std::process::exit(altered_plughost::main_with_args(&args).unwrap_or(2));
}
