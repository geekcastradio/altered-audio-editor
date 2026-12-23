// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native interface, in progress. Panels are drawn with egui and checked against the web
//! interface by pictures made on the processor (`raster`), so they can be compared on any
//! computer. Nothing here is part of the app build, and nothing in the app calls it.

pub mod audio;
#[cfg(all(feature = "media", not(test)))]
pub mod chain;
#[cfg(all(feature = "media", not(test)))]
pub mod chapters_export;
pub mod context;
#[cfg(feature = "sound")]
pub mod device;
pub mod dialogs;
pub mod edits;
mod icon_data;
pub mod icons;
pub mod keys;
#[cfg(all(feature = "media", not(test)))]
pub mod live;
pub mod loudness;
#[cfg(all(feature = "media", not(test)))]
pub mod media;
pub mod menus;
pub mod model;
pub mod multitrack;
#[cfg(all(feature = "media", not(test)))]
pub mod package;
pub mod panels;
pub mod presets;
pub mod raster;
#[cfg(all(feature = "media", not(test)))]
pub mod session_save;
pub mod shell;
pub mod sound;
pub mod theme;
#[cfg(all(feature = "video", not(test)))]
pub mod video;
pub mod waveedit;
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
    // The Voice Chain's effects, the app's own source.
    #[path = "../../../src-tauri/src/dsp/biquad.rs"]
    pub mod biquad;
    #[path = "../../../src-tauri/src/dsp/convolve.rs"]
    pub mod convolve;
    #[path = "../../../src-tauri/src/dsp/effects/mod.rs"]
    pub mod effects;
    #[path = "../../../src-tauri/src/dsp/elliptic.rs"]
    pub mod elliptic;
    #[path = "../../../src-tauri/src/dsp/meters.rs"]
    pub mod meters;
    #[path = "../../../src-tauri/src/dsp/nam.rs"]
    pub mod nam;
    #[path = "../../../src-tauri/src/dsp/stft.rs"]
    pub mod stft;
    #[path = "../../../src-tauri/src/dsp/stretch.rs"]
    pub mod stretch;
}

/// The session data model the effects read their settings from, the app's own source.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
pub mod session {
    #[path = "../../../src-tauri/src/session/document.rs"]
    pub mod document;
    #[path = "../../../src-tauri/src/session/file.rs"]
    pub mod file;
    #[path = "../../../src-tauri/src/session/model.rs"]
    pub mod model;
    #[path = "../../../src-tauri/src/session/preferences.rs"]
    pub mod preferences;
    #[path = "../../../src-tauri/src/session/validate.rs"]
    pub mod validate;
}

// The undo history's bookkeeping, from the app's own source: the entries, where we are in them,
// merging of quick edits and the saved mark. The same rules the web interface follows.
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/undo_history.rs"]
pub mod undo_history;

// The start-up switch between the web and native interfaces, from the app's own source: the
// native window reads and writes the same saved setting the web Settings page does.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/ui_switch.rs"]
pub mod ui_switch;

// The app's own session model and edits, from its source: the data model and the operations that
// change it, and the Waveform editor edits that build those operations. Native edits are these.
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/clip_edit.rs"]
pub mod clip_edit;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/clip_math.rs"]
pub mod clip_math;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/envelope.rs"]
pub mod envelope;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/js_compat.rs"]
pub mod js_compat;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/library_view.rs"]
pub mod library_view;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/markers.rs"]
pub mod markers;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/mix_routing.rs"]
pub mod mix_routing;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/publish.rs"]
pub mod publish;
pub mod quickpass;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/quickpass_edit.rs"]
pub mod quickpass_edit;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/quickpass_scan.rs"]
pub mod quickpass_scan;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/tempo_map.rs"]
pub mod tempo_map;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/wave_edit.rs"]
pub mod wave_edit;

// What Normalize measures: the app's own rules for the gain, and the measuring of the audio.
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/normalize.rs"]
pub mod normalize;

// The app's pitch-keeping time stretch, from its source.
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/dsp/stretch.rs"]
pub mod stretch;

/// A made up file of `length` frames of silence's peaks, for tests and previews.
pub fn media_less_wave(name: &str, rate: u32, length: u64) -> waveform::WaveData {
    waveedit::wave_data(name, &vec![0.0; length as usize * 2], rate, 2)
}

// The Check Loudness rules (targets, verdict and advice), from the app's source.
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/loudness_check.rs"]
pub mod loudness_check;

/// Stand-in for the app's VST3 plug-in host, which the native window does not have: there are no
/// plug-ins, so every effect id is a built-in one.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
pub mod plugins {
    pub fn is_plugin(_id: &str) -> bool {
        false
    }
    pub fn find(_id: &str) -> Option<()> {
        None
    }
    pub fn effect_info(_f: &()) -> crate::dsp::effects::EffectInfo {
        unreachable!("no plug-ins in the native window")
    }
    pub fn catalog() -> Vec<crate::dsp::effects::EffectInfo> {
        Vec::new()
    }
    pub mod instance {
        pub fn latency(_s: &crate::session::model::EffectSlot) -> usize {
            0
        }
        pub struct Plugin;
        impl crate::dsp::effects::Processor for Plugin {
            fn process(&mut self, _buf: &mut [f32]) {}
            fn reset(&mut self) {}
        }
        pub fn processor(_s: &crate::session::model::EffectSlot, _rate: u32) -> Option<Plugin> {
            None
        }
    }
}

/// The app's own file writers (WAV, AIFF, CAF, FLAC, MP3 and AAC with dither and resampling), from
/// its source.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
pub mod export {
    #[path = "../../../src-tauri/src/export/aac.rs"]
    pub mod aac;
    #[path = "../../../src-tauri/src/export/adpcm.rs"]
    pub mod adpcm;
    #[path = "../../../src-tauri/src/export/aiff.rs"]
    pub mod aiff;
    #[path = "../../../src-tauri/src/export/caf.rs"]
    pub mod caf;
    #[path = "../../../src-tauri/src/export/chapters.rs"]
    pub mod chapters;
    #[path = "../../../src-tauri/src/export/cover.rs"]
    pub mod cover;
    #[path = "../../../src-tauri/src/export/encode.rs"]
    pub mod encode;
    #[path = "../../../src-tauri/src/export/m4a_tags.rs"]
    pub mod m4a_tags;
    #[path = "../../../src-tauri/src/export/parts.rs"]
    pub mod parts;
    #[path = "../../../src-tauri/src/export/tags.rs"]
    pub mod tags;
    #[path = "../../../src-tauri/src/export/verify.rs"]
    pub mod verify;
}
