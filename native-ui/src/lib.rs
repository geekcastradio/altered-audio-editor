// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native interface, in progress. Panels are drawn with egui and checked against the web
//! interface by pictures made on the processor (`raster`), so they can be compared on any
//! computer. Nothing here is part of the app build, and nothing in the app calls it.

pub mod context;
#[cfg(feature = "sound")]
pub mod device;
pub mod dialogs;
pub mod edits;
mod icon_data;
pub mod icons;
pub mod keys;
#[cfg(all(feature = "media", not(test)))]
pub mod media;
pub mod menus;
pub mod model;
pub mod multitrack;
pub mod panels;
pub mod raster;
pub mod shell;
pub mod sound;
pub mod theme;
pub mod waveform;

/// The PNG writer shared with the main program's preview pictures.
#[path = "../../src-tauri/src/native_wave_preview.rs"]
#[allow(dead_code)]
mod png_source;
pub use png_source::encode_png;

use raster::Canvas;

/// One picture of the default workspace at this window size: runs egui for two frames (the first
/// makes the fonts) and paints the second, on the processor.
pub fn render(w: usize, h: usize, text_gamma: f32, scene: shell::Scene) -> Canvas {
    render_view(w, h, text_gamma, &shell::View::demo(scene))
}

/// Draws `view` (a scene with its tracks, selection and playhead) at the given size.
pub fn render_view(w: usize, h: usize, text_gamma: f32, view: &shell::View) -> Canvas {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let mut canvas = Canvas::new(w, h, [0x15, 0x15, 0x18]);
    canvas.text_gamma = text_gamma;
    for frame in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w as f32, h as f32),
            )),
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| {
            shell::draw_view(ui.ctx(), w as f32, h as f32, view)
        });
        canvas.update_textures(&out.textures_delta);
        if frame == 1 {
            let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
            canvas.paint(&prims, out.pixels_per_point);
        }
    }
    canvas
}

// The app's own audio decoder and peak builder, included from the app's source so a real file is
// read and summarised exactly as the app does it. Only with the `media` feature.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/codecs/mod.rs"]
pub mod codecs;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/peaks/mod.rs"]
pub mod peaks;
/// What the app's decoder takes from its `dsp` module: the channel mixer.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
pub mod dsp {
    pub mod channels {
        /// Sums interleaved `input` of `in_ch` channels into stereo by `gains`
        /// (one `[left, right]` per source channel), appending to `out`. A copy of the app's
        /// `dsp::channels::mix_into`.
        pub fn mix_into(input: &[f32], in_ch: usize, gains: &[[f32; 2]], out: &mut Vec<f32>) {
            if in_ch == 0 {
                return;
            }
            out.reserve(input.len() / in_ch * 2);
            for f in input.chunks_exact(in_ch) {
                let (mut l, mut r) = (0.0f32, 0.0f32);
                for (v, g) in f.iter().zip(gains) {
                    l += v * g[0];
                    r += v * g[1];
                }
                out.push(l);
                out.push(r);
            }
        }
    }
}

// The undo history's bookkeeping, from the app's own source: the entries, where we are in them,
// merging of quick edits and the saved mark. The same rules the web interface follows.
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/undo_history.rs"]
pub mod undo_history;
