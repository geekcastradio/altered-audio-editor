// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

use std::io::{stdin, stdout, BufReader};
use std::path::PathBuf;

const HELP: &str = "altered-audio-mcp: lets an assistant that speaks the Model Context Protocol work with a running Altered Audio Editor.

Start it from the assistant's own settings; it talks over standard input and output.
In the editor, turn on Settings, MCP and Tools first. Nothing leaves this computer from here.

Options:
  --config-dir PATH   The editor's settings folder, if it is not in the usual place.
  --version           Print the version.
  --help              Print this text.
";

fn main() {
    let mut dir: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return;
            }
            "--version" | "-V" => {
                println!("altered-audio-mcp {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--config-dir" => match args.next() {
                Some(p) => dir = Some(PathBuf::from(p)),
                None => {
                    eprintln!("--config-dir needs a folder.");
                    std::process::exit(2);
                }
            },
            other => {
                eprintln!("Unknown option {other}. Try --help.");
                std::process::exit(2);
            }
        }
    }
    let dir = dir.unwrap_or_else(altered_audio_mcp::default_config_dir);
    let mut link = altered_audio_mcp::PipeLink::new(dir);
    let mut out = stdout().lock();
    if let Err(e) = altered_audio_mcp::run(BufReader::new(stdin().lock()), &mut out, &mut link) {
        eprintln!("altered-audio-mcp: {e}");
        std::process::exit(1);
    }
}
