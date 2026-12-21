// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native interface, in progress. Panels are drawn with egui and checked against the web
//! interface by pictures made on the processor (`raster`), so they can be compared on any
//! computer. Nothing here is part of the app build, and nothing in the app calls it.

mod icon_data;
pub mod icons;
pub mod menus;
pub mod model;
pub mod multitrack;
pub mod panels;
pub mod raster;
pub mod shell;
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
