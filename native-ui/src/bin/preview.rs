// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Writes pictures of the native interface, drawn on the processor.
//!
//! Run: `cargo run --release --bin preview -- out-folder` (default `native-ui-pictures`). It
//! writes `default-1600x900.png`, `default-1366x768.png` and `default-1280x720.png`, the same
//! sizes as the web interface's pictures, so each pair can be compared.

use aae_native_ui::{encode_png, render, shell::Scene};
use std::path::PathBuf;

/// One picture, as PNG bytes.
fn picture(w: usize, h: usize, scene: Scene) -> Vec<u8> {
    let gamma = std::env::var("TEXT_GAMMA")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.6);
    encode_png(w as u32, h as u32, &render(w, h, gamma, scene).to_rgba())
}

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "native-ui-pictures".into()),
    );
    std::fs::create_dir_all(&dir)?;
    for (name, scene) in [
        ("default", Scene::Empty),
        ("waveform", Scene::Waveform),
        ("multitrack", Scene::Multitrack),
        ("mixer", Scene::Mixer),
    ] {
        for (w, h) in [(1600, 900), (1366, 768), (1280, 720)] {
            let path = dir.join(format!("{name}-{w}x{h}.png"));
            std::fs::write(&path, picture(w, h, scene))?;
            println!("wrote {}", path.display());
        }
    }
    Ok(())
}
