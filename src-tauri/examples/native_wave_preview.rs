// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Writes pictures of what the native Waveform surface draws, with no window and no graphics
//! card, so they can be opened on any computer.
//!
//! Run: `cargo run --example native_wave_preview -- out-folder` (the folder is made if it is
//! missing; the default is `native-wave-preview`). It writes `mono.png`, `stereo.png` and
//! `zoomed-out.png`. See `src/native_wave_preview.rs` for what the pictures do and do not show.

use altered_audio_editor_lib::native_wave_preview::{encode_png, render, Scene};
use std::path::PathBuf;

/// A speech-like envelope: bursts of voice with quiet gaps, as columns of `[min, max]`.
fn voice(width: u32, channels: u32, seed: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    for x in 0..width {
        for ch in 0..channels {
            let t = x as f32 / width as f32;
            let burst = ((t * 9.0 + seed).sin() * 0.5 + 0.5).powf(1.5);
            let detail = ((x as f32 * 0.7 + ch as f32 * 2.0).sin() * 0.5 + 0.5) * 0.35 + 0.65;
            let a = (burst * detail * 0.85).min(1.0);
            out.push([-a * 0.9, a]);
        }
    }
    out
}

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "native-wave-preview".into()),
    );
    std::fs::create_dir_all(&dir)?;
    let levels = vec![0.707, 0.5, 0.25, 0.126, 0.063];
    let times: Vec<f32> = (1..8).map(|i| i as f32 * 120.0).collect();
    let scenes = [
        (
            "mono",
            Scene {
                width: 900,
                height: 220,
                cols: 900,
                sel: (300.0, 520.0),
                playhead: 410.0,
                levels: levels.clone(),
                times: times.clone(),
                ..Scene::default()
            },
        ),
        (
            "stereo",
            Scene {
                width: 900,
                height: 320,
                channels: 2,
                cols: 900,
                sel: (150.0, 330.0),
                playhead: 600.0,
                scale: 1.5,
                levels,
                times,
                ..Scene::default()
            },
        ),
        (
            "zoomed-out",
            Scene {
                width: 900,
                height: 220,
                cols: 640,
                playhead: 120.0,
                ..Scene::default()
            },
        ),
    ];
    for (name, scene) in scenes {
        let cols = voice(scene.cols, scene.channels, name.len() as f32);
        let png = encode_png(scene.width, scene.height, &render(&scene, &cols));
        let path = dir.join(format!("{name}.png"));
        std::fs::write(&path, png)?;
        println!("wrote {}", path.display());
    }
    Ok(())
}
