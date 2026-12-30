// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native interface, in progress. Panels are drawn with egui and checked against the web
//! interface by pictures made on the processor (`raster`), so they can be compared on any
//! computer. The app builds it in with its `native-ui` feature and opens it from the Experimental
//! switch (`src-tauri/src/ui_switch.rs`).

// The app's default settings are one long JSON literal.
#![recursion_limit = "512"]

#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/timeline.rs"]
pub mod app_timeline;
#[cfg(all(feature = "media", not(test)))]
pub mod arrange;
pub mod audio;
#[cfg(all(feature = "media", not(test)))]
pub mod audio_page;
#[cfg(all(feature = "media", not(test)))]
pub mod autosave;
#[cfg(all(feature = "media", not(test)))]
#[path = "../../src-tauri/src/backup.rs"]
pub mod backup;
pub mod batch;
#[cfg(all(feature = "media", not(test)))]
pub mod batch_output;
#[cfg(all(feature = "media", not(test)))]
pub mod batch_run;
#[cfg(all(feature = "media", not(test)))]
pub mod bounce;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/breath_detect.rs"]
pub mod breath_detect;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/browse.rs"]
pub mod browse;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/cache_clean.rs"]
pub mod cache_clean;
#[cfg(all(feature = "media", not(test)))]
pub mod chain;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/chain_actions.rs"]
pub mod chain_actions;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/chain.rs"]
pub mod chain_file;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/chain_range.rs"]
pub mod chain_range;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/chain_run_notes.rs"]
pub mod chain_run_notes;
#[cfg(all(feature = "media", not(test)))]
pub mod chapters_export;
pub mod choices;
pub mod clip_board;
#[path = "../../src-tauri/src/clip_layers.rs"]
pub mod clip_layers;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/clip_mask.rs"]
pub mod clip_mask;
#[cfg(all(feature = "media", not(test)))]
pub mod clip_rows;
pub mod clipops;
pub mod context;
pub mod context_rows;
#[cfg(all(feature = "media", not(test)))]
pub mod convert_dialog;
#[cfg(feature = "sound")]
pub mod device;
pub mod dialog_lang;
pub mod dialogs;
pub mod dials;
pub mod doc;
pub mod dock;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/docking.rs"]
pub mod docking;
pub mod drive_panel;
#[cfg(all(feature = "media", not(test)))]
pub mod duck;
pub mod edits;
#[cfg(all(feature = "sound", not(test)))]
pub mod engine_audio;
#[cfg(all(feature = "media", not(test)))]
pub mod export_box;
#[cfg(all(feature = "media", not(test)))]
pub mod export_many;
#[cfg(all(feature = "media", not(test)))]
pub mod export_run;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/favorites.rs"]
pub mod favorites;
#[cfg(all(feature = "media", not(test)))]
pub mod file_rows;
#[cfg(all(feature = "media", not(test)))]
pub mod find_music;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/fit_plan.rs"]
pub mod fit_plan;
pub mod follow;
#[cfg(all(feature = "media", not(test)))]
pub mod format_fields;
pub mod history_panel;
mod icon_data;
pub mod icons;
pub mod kept;
pub mod keys;
pub mod lanes_look;
pub mod lang;
#[cfg(all(feature = "media", not(test)))]
pub mod late_box;
pub mod layers;
pub mod levels_panel;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/library/mod.rs"]
pub mod library;
pub mod libs;
pub(crate) mod libs_art;
pub mod libs_form;
#[cfg(all(feature = "media", not(test)))]
pub mod live;
#[cfg(all(feature = "media", not(test)))]
pub mod live_pages;
pub mod loudness;
#[cfg(all(feature = "media", not(test)))]
pub mod loudness_box;
pub mod marker_clips;
pub mod markers_panel;
#[cfg(all(feature = "media", not(test)))]
pub mod media;
pub mod menu_keys;
pub mod menu_state;
pub mod menus;
pub mod meters;
pub mod mics;
#[cfg(all(feature = "media", not(test)))]
pub mod missing_box;
pub mod mixer;
#[cfg(all(feature = "media", not(test)))]
pub mod modal;
#[cfg(all(feature = "media", not(test)))]
pub mod modal_add;
#[cfg(all(feature = "media", not(test)))]
pub mod modal_analysis;
#[cfg(all(feature = "media", not(test)))]
pub mod modal_help;
#[cfg(all(feature = "media", not(test)))]
pub mod modal_match;
#[cfg(all(feature = "media", not(test)))]
pub mod modal_mics;
#[cfg(all(feature = "media", not(test)))]
pub mod modal_start;
pub mod model;
pub mod multitrack;
#[path = "../../src-tauri/src/music_fit.rs"]
pub mod music_fit;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/music_midi_rules.rs"]
pub mod music_midi_rules;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/music_remover.rs"]
pub mod music_remover;
#[path = "../../src-tauri/src/network_updates.rs"]
pub mod network_updates;
#[cfg(all(feature = "media", not(test)))]
pub mod notice;
#[cfg(all(feature = "media", not(test)))]
pub mod opened;
#[cfg(all(feature = "window", not(test)))]
pub mod own_loop;
#[cfg(all(feature = "media", not(test)))]
pub mod package;
pub mod panel_tabs;
pub mod panels;
#[cfg(all(feature = "media", not(test)))]
pub mod pieces;
pub mod pointers;
pub mod presets;
pub mod profiles;
#[cfg(all(feature = "media", not(test)))]
pub mod publish_box;
#[cfg(all(feature = "media", not(test)))]
pub mod quick_box;
pub mod ram;
pub mod raster;
pub mod reach;
#[cfg(all(feature = "window", not(test)))]
mod read_out;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/remover_run.rs"]
pub mod remover_run;
#[cfg(all(feature = "media", not(test)))]
pub mod restore;
#[cfg(all(feature = "media", not(test)))]
pub mod ripple;
#[cfg(all(feature = "media", not(test)))]
pub mod save_over;
pub mod saving;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/session_backups.rs"]
pub mod session_backups;
#[cfg(all(feature = "media", not(test)))]
pub mod session_media;
#[cfg(all(feature = "media", not(test)))]
pub mod session_mix;
#[cfg(all(feature = "media", not(test)))]
pub mod session_reading;
#[cfg(all(feature = "media", not(test)))]
pub mod session_save;
pub mod sessions;
pub mod shell;
pub mod skin;
pub mod sound;
#[cfg(all(feature = "media", not(test)))]
pub mod source_channels;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/space_ui.rs"]
pub mod space_ui;
pub mod status_bar;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/system_decode.rs"]
pub mod system_decode;
/// The system's sound settings, from the app's own source.
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/system_sound.rs"]
pub mod system_sound;
#[path = "../../src-tauri/src/text_rules.rs"]
pub mod text_rules;
pub mod theme;
pub mod time_panel;
pub mod timeline;
pub mod transport_bar;
pub mod typing;
#[cfg(all(feature = "video", not(test)))]
pub mod video;
#[cfg(all(feature = "video", feature = "window"))]
pub mod video_gpu;
#[cfg(all(feature = "media", not(test)))]
pub mod video_mix;
#[cfg(all(feature = "video", not(test)))]
pub mod video_window;
pub mod videoops;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/voice_chain.rs"]
pub mod voice_chain;
pub mod waveedit;
pub mod waveform;
#[cfg(all(feature = "window", not(test)))]
pub mod window;
pub mod window_commands;
#[cfg(all(feature = "media", not(test)))]
pub mod workspaces;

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
    #[path = "../../../src-tauri/src/dsp/binaural.rs"]
    pub mod binaural;
    #[path = "../../../src-tauri/src/dsp/channels.rs"]
    pub mod channels;
    #[path = "../../../src-tauri/src/dsp/diffuse.rs"]
    pub mod diffuse;
    #[path = "../../../src-tauri/src/dsp/roomtone.rs"]
    pub mod roomtone;
    #[path = "../../../src-tauri/src/dsp/space.rs"]
    pub mod space;
    #[path = "../../../src-tauri/src/dsp/spectral.rs"]
    pub mod spectral;
    // The Voice Chain's effects, the app's own source.
    #[path = "../../../src-tauri/src/dsp/align.rs"]
    pub mod align;
    #[path = "../../../src-tauri/src/dsp/automix.rs"]
    pub mod automix;
    #[path = "../../../src-tauri/src/dsp/biquad.rs"]
    pub mod biquad;
    #[path = "../../../src-tauri/src/dsp/bleed.rs"]
    pub mod bleed;
    #[path = "../../../src-tauri/src/dsp/convolve.rs"]
    pub mod convolve;
    #[path = "../../../src-tauri/src/dsp/effects/mod.rs"]
    pub mod effects;
    #[path = "../../../src-tauri/src/dsp/elliptic.rs"]
    pub mod elliptic;
    #[path = "../../../src-tauri/src/dsp/find_music.rs"]
    pub mod find_music;
    #[path = "../../../src-tauri/src/dsp/meters.rs"]
    pub mod meters;
    #[path = "../../../src-tauri/src/dsp/musicfit.rs"]
    pub mod musicfit;
    #[path = "../../../src-tauri/src/dsp/nam.rs"]
    pub mod nam;
    #[path = "../../../src-tauri/src/dsp/pitchedit.rs"]
    pub mod pitchedit;
    #[path = "../../../src-tauri/src/dsp/stft.rs"]
    pub mod stft;
    #[path = "../../../src-tauri/src/dsp/stretch.rs"]
    pub mod stretch;
    #[path = "../../../src-tauri/src/dsp/sync.rs"]
    pub mod sync;
}

/// The session data model the effects read their settings from, the app's own source.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
pub mod session {
    #[path = "../../../src-tauri/src/session/collect.rs"]
    pub mod collect;
    #[path = "../../../src-tauri/src/session/document.rs"]
    pub mod document;
    #[path = "../../../src-tauri/src/session/file.rs"]
    pub mod file;
    #[path = "../../../src-tauri/src/session/keymap.rs"]
    pub mod keymap;
    #[path = "../../../src-tauri/src/session/late_starts.rs"]
    pub mod late_starts;
    #[path = "../../../src-tauri/src/session/model.rs"]
    pub mod model;
    #[path = "../../../src-tauri/src/session/ops.rs"]
    pub mod ops;
    #[path = "../../../src-tauri/src/session/preferences.rs"]
    pub mod preferences;
    #[path = "../../../src-tauri/src/session/routing.rs"]
    pub mod routing;
    #[path = "../../../src-tauri/src/session/validate.rs"]
    pub mod validate;
}

/// What the engine takes from the app's commands.
#[cfg(all(feature = "media", not(test)))]
pub mod commands {
    pub mod wave_fx {
        pub use crate::chain_range::chain_over_range;
    }
    pub mod plugins {
        pub fn playing_plugin_slots(
            _session: &crate::session::model::Session,
        ) -> Vec<crate::session::model::EffectSlot> {
            Vec::new()
        }
    }
}

// The app's own playback engine, from its source (spike).
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
pub mod engine {
    #[path = "../../../src-tauri/src/engine/automation.rs"]
    pub mod automation;
    #[path = "../../../src-tauri/src/engine/clip_mask.rs"]
    pub mod clip_mask;
    #[path = "../../../src-tauri/src/engine/fx.rs"]
    pub mod fx;
    #[path = "../../../src-tauri/src/engine/graph.rs"]
    pub mod graph;
    #[cfg(feature = "sound")]
    #[path = "../../../src-tauri/src/engine/host.rs"]
    pub mod host;
    #[path = "../../../src-tauri/src/engine/metronome.rs"]
    pub mod metronome;
    #[cfg(feature = "sound")]
    #[path = "../../../src-tauri/src/engine/output.rs"]
    pub mod output;
    #[path = "../../../src-tauri/src/engine/plan.rs"]
    pub mod plan;
    #[path = "../../../src-tauri/src/engine/render.rs"]
    pub mod render;
    #[path = "../../../src-tauri/src/engine/reverse.rs"]
    pub mod reverse;
    #[path = "../../../src-tauri/src/engine/scope.rs"]
    pub mod scope;

    /// Without sound there is no device: the usual rate stands in for its own.
    #[cfg(not(feature = "sound"))]
    pub mod output {
        pub fn device_rate() -> u32 {
            48_000
        }
    }
    /// What the piano roll's notes are played through; without sound nothing is.
    #[cfg(not(feature = "sound"))]
    pub mod preview {
        pub type Fill = Box<dyn FnMut(&mut Vec<f32>) -> bool + Send>;
        pub type MakeFill = Box<dyn FnOnce(usize, u32) -> Result<Fill, String> + Send>;
    }
    #[cfg(all(feature = "sound", not(test)))]
    #[path = "../../../src-tauri/src/engine/keys.rs"]
    pub mod keys;
    #[cfg(feature = "sound")]
    #[path = "../../../src-tauri/src/engine/monitor.rs"]
    pub mod monitor;
    #[cfg(feature = "sound")]
    #[path = "../../../src-tauri/src/engine/pads.rs"]
    pub mod pads;
    #[cfg(feature = "sound")]
    #[path = "../../../src-tauri/src/engine/preview.rs"]
    pub mod preview;
    #[cfg(feature = "sound")]
    #[path = "../../../src-tauri/src/engine/record.rs"]
    pub mod record;
    #[cfg(feature = "sound")]
    #[path = "../../../src-tauri/src/engine/speed.rs"]
    pub mod speed;
    #[cfg(feature = "sound")]
    #[path = "../../../src-tauri/src/engine/transport.rs"]
    pub mod transport;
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
#[path = "../../src-tauri/src/app_text.rs"]
pub mod app_text;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/audio_looks.rs"]
pub mod audio_looks;
pub mod clip_draw;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/dead_space.rs"]
pub mod dead_space;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/dial_input.rs"]
pub mod dial_input;
#[cfg(all(feature = "media", not(test)))]
#[path = "../../src-tauri/src/edit_ops.rs"]
pub mod edit_ops;
#[cfg(all(feature = "media", not(test)))]
#[path = "../../src-tauri/src/editor_rules.rs"]
pub mod editor_rules;
pub mod files_list;
pub mod form;
pub mod fx_line;
#[cfg(all(feature = "media", not(test)))]
pub mod fx_menu;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/dsp/generate.rs"]
pub mod generate;
pub mod go_commands;
pub mod guide_art;
pub mod head_fx;
pub mod hints;
pub mod histories;
pub mod lane_tools;
pub mod line_edit;
pub mod looks_panel;
pub mod metadata_panel;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/metadata_rules.rs"]
pub mod metadata_rules;
#[path = "../../src-tauri/src/open_rules.rs"]
pub mod open_rules;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/pads_bins.rs"]
pub mod pads_bins;
#[path = "../../src-tauri/src/panel_nav.rs"]
pub mod panel_nav;
pub mod picked;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/playlist.rs"]
pub mod playlist;
pub mod punch;
#[cfg(all(feature = "sound", not(test)))]
pub mod recorder;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/review.rs"]
pub mod review;
pub mod row_press;
pub mod rows;
pub mod scroll_bars;
pub mod scrub;
#[path = "../../src-tauri/src/scrubber.rs"]
pub mod scrubber;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/session_rules.rs"]
pub mod session_rules;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/settings_clean.rs"]
pub mod settings_clean;
pub mod settings_pages;
pub mod shortcuts;
pub mod small_panels;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/sound_types.rs"]
pub mod sound_types;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/split_channels.rs"]
pub mod split_channels;
#[cfg(all(feature = "media", not(test)))]
#[path = "../../src-tauri/src/stretch_mix.rs"]
pub mod stretch_mix;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/tags.rs"]
pub mod tags;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/takes.rs"]
pub mod takes;
pub mod takes_panel;
pub mod taking;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/time_input.rs"]
pub mod time_input;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/ui_switch.rs"]
pub mod ui_switch;

/// The app's own folders, and moving what older versions left elsewhere, from its source.
#[cfg(all(feature = "window", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/paths.rs"]
pub mod paths;

#[cfg(all(feature = "window", not(test)))]
pub mod alone;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/update_notes.rs"]
pub mod update_notes;
pub mod wave_tools;
pub mod wheel;
pub mod whynot;

// The app's own session model and edits, from its source: the data model and the operations that
// change it, and the Waveform editor edits that build those operations. Native edits are these.
#[allow(dead_code)]
#[path = "../../src-tauri/src/align.rs"]
pub mod align_note;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/analysis.rs"]
pub mod analysis;
#[cfg(all(feature = "media", not(test)))]
pub mod assistant;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/assistant_change.rs"]
pub mod assistant_change;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/assistant_read.rs"]
pub mod assistant_read;
#[cfg(all(feature = "media", not(test)))]
pub mod auto_acts;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/auto_lanes.rs"]
pub mod auto_lanes;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/auto_record.rs"]
pub mod auto_record;
pub mod auto_rows;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/auto_take.rs"]
pub mod auto_take;
#[cfg(all(feature = "media", not(test)))]
pub mod auto_taking;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/automation.rs"]
pub mod automation;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/band_split.rs"]
pub mod band_split;
#[cfg(all(feature = "media", not(test)))]
pub mod bands;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/bar_ruler.rs"]
pub mod bar_ruler;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/batch_carry.rs"]
pub mod batch_carry;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/bleed_copy.rs"]
pub mod bleed_copy;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/bug_info.rs"]
pub mod bug_info;
#[cfg(all(feature = "media", not(test)))]
pub mod chain_edit;
pub mod chain_json;
pub mod chain_panel;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/channel_rules.rs"]
pub mod channel_rules;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/chord.rs"]
pub mod chord;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/clip_edit.rs"]
pub mod clip_edit;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/clip_gain.rs"]
pub mod clip_gain;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/clip_math.rs"]
pub mod clip_math;
#[cfg(all(feature = "media", not(test)))]
pub mod color_pair;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/colors.rs"]
pub mod colors;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/controller_engine.rs"]
pub mod controller_engine;
#[allow(dead_code)]
#[path = "../../src-tauri/src/controller_map.rs"]
pub mod controller_map;
#[cfg(all(feature = "sound", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/controllers.rs"]
pub mod controllers;
pub mod corner;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/envelope.rs"]
pub mod envelope;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/events.rs"]
pub mod events;
pub mod exact;
#[path = "../../src-tauri/src/fader.rs"]
pub mod fader;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/guide.rs"]
pub mod guide;
pub mod inline;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/isolated_clips.rs"]
pub mod isolated_clips;
#[path = "../../src-tauri/src/js_compat.rs"]
pub mod js_compat;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/keymap_state.rs"]
pub mod keymap_state;
pub mod keys_in;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/library_view.rs"]
pub mod library_view;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/loudness_match.rs"]
pub mod loudness_match;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/markers.rs"]
pub mod markers;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/match_eq.rs"]
pub mod match_eq;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/mcp_bridge.rs"]
pub mod mcp_bridge;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/menu_model.rs"]
pub mod menu_model;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/mic_tools.rs"]
pub mod mic_tools;
#[cfg(all(feature = "media", not(test)))]
pub mod midi_acts;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/midi_edit.rs"]
pub mod midi_edit;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/midi_file.rs"]
pub mod midi_file;
pub mod midi_lane;
#[allow(dead_code)]
#[path = "../../src-tauri/src/midi_take.rs"]
pub mod midi_take;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/mix_routing.rs"]
pub mod mix_routing;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/perf_log.rs"]
pub mod perf_log;
#[cfg(all(feature = "media", not(test)))]
pub mod piano_roll;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/playhead_keys.rs"]
pub mod playhead_keys;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/prerender.rs"]
pub mod prerender;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/preset_menu.rs"]
pub mod preset_menu;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/preset_pack.rs"]
pub mod preset_pack;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/publish.rs"]
pub mod publish;
pub mod quick_controls;
pub mod quickpass;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/quickpass_edit.rs"]
pub mod quickpass_edit;
#[cfg(all(feature = "media", not(test)))]
pub mod quickpass_run;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/quickpass_scan.rs"]
pub mod quickpass_scan;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/rack_import.rs"]
pub mod rack_import;
#[cfg(all(feature = "media", not(test)))]
pub mod recent;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/recording.rs"]
#[allow(warnings, clippy::all)]
pub mod recording;
#[cfg(all(feature = "media", not(test)))]
#[path = "../../src-tauri/src/roseus_lut.rs"]
pub mod roseus_lut;
#[path = "../../src-tauri/src/rows.rs"]
pub mod row_order;
#[cfg(all(feature = "media", not(test)))]
#[path = "../../src-tauri/src/session_start.rs"]
#[allow(warnings, clippy::all)]
pub mod session_start;
#[cfg(all(feature = "media", not(test)))]
pub mod shared_box;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/shortcut_import.rs"]
pub mod shortcut_import;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/speaker_balance.rs"]
pub mod speaker_balance;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/spectrum_box.rs"]
pub mod spectrum_box;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/spectrum_view.rs"]
pub mod spectrum_view;
pub mod start_screen;
#[cfg(all(feature = "media", not(test)))]
pub mod startup;
#[cfg(all(feature = "media", not(test)))]
pub mod surface;
#[cfg(all(feature = "sound", not(test)))]
pub mod surface_wire;
#[cfg(all(feature = "media", not(test)))]
#[path = "../../src-tauri/src/commands/template_starters.rs"]
#[allow(warnings, clippy::all)]
pub mod template_starters;
#[cfg(all(feature = "media", not(test)))]
pub mod tempo_acts;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/tempo_map.rs"]
pub mod tempo_map;
pub mod tempo_rows;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/track_names.rs"]
pub mod track_names;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/visibility.rs"]
pub mod visibility;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/wave_edit.rs"]
pub mod wave_edit;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/welcome.rs"]
pub mod welcome;
#[cfg(all(feature = "media", not(test)))]
pub mod welcome_box;
#[cfg(feature = "window")]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/window_bounds.rs"]
pub mod window_bounds;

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

// The output format rules, and the note about ad reads, from the app's source.
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/ad_read.rs"]
pub mod ad_read;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/delivery.rs"]
pub mod delivery;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/output_format.rs"]
pub mod output_format;

#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/aaf_import.rs"]
pub mod aaf_import;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/aup_import.rs"]
pub mod aup_import;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/dawproject_import.rs"]
pub mod dawproject_import;
#[cfg(all(feature = "media", not(test)))]
pub mod edit_lists_box;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/fcpxml_import.rs"]
pub mod fcpxml_import;
#[cfg(all(feature = "media", not(test)))]
pub mod open_others;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/otio_import.rs"]
pub mod otio_import;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/ptx_import.rs"]
pub mod ptx_import;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/rpp.rs"]
pub mod rpp;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/rpp_import.rs"]
pub mod rpp_import;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/ses_import.rs"]
pub mod ses_import;
/// The app's own readers of other programs' sessions, and its writer of .sesx ones.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/sesx/mod.rs"]
pub mod sesx;
pub mod unread;
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/xmeml_import.rs"]
pub mod xmeml_import;

/// The app's own VST3 plug-in host: every plug-in runs in a process of its own, this program
/// started again.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/plugins/mod.rs"]
pub mod plugins;

/// The app's own file writers (WAV, AIFF, CAF, FLAC, MP3 and AAC with dither and resampling), from
/// its source.
#[cfg(all(feature = "media", not(test)))]
#[allow(warnings, clippy::all)]
pub mod export {
    #[path = "../../../src-tauri/src/export/aac.rs"]
    pub mod aac;
    #[cfg(feature = "pure-aac")]
    #[path = "../../../src-tauri/src/export/aac_pure.rs"]
    pub mod aac_pure;
    #[path = "../../../src-tauri/src/export/aaf.rs"]
    pub mod aaf;
    #[path = "../../../src-tauri/src/export/adpcm.rs"]
    pub mod adpcm;
    #[path = "../../../src-tauri/src/export/aiff.rs"]
    pub mod aiff;
    #[path = "../../../src-tauri/src/export/analysis.rs"]
    pub mod analysis;
    #[path = "../../../src-tauri/src/export/cache_flac.rs"]
    pub mod cache_flac;
    #[path = "../../../src-tauri/src/export/caf.rs"]
    pub mod caf;
    #[path = "../../../src-tauri/src/export/chapters.rs"]
    pub mod chapters;
    #[path = "../../../src-tauri/src/export/convert.rs"]
    pub mod convert;
    #[path = "../../../src-tauri/src/export/cover.rs"]
    pub mod cover;
    #[path = "../../../src-tauri/src/export/dawproject.rs"]
    pub mod dawproject;
    #[path = "../../../src-tauri/src/export/edit_lists.rs"]
    pub mod edit_lists;
    #[path = "../../../src-tauri/src/export/edl.rs"]
    pub mod edl;
    #[path = "../../../src-tauri/src/export/encode.rs"]
    pub mod encode;
    #[path = "../../../src-tauri/src/export/fcpxml.rs"]
    pub mod fcpxml;
    #[path = "../../../src-tauri/src/export/interchange.rs"]
    pub mod interchange;
    #[path = "../../../src-tauri/src/export/kept.rs"]
    pub mod kept;
    #[path = "../../../src-tauri/src/export/loudness.rs"]
    pub mod loudness;
    #[path = "../../../src-tauri/src/export/m4a_tags.rs"]
    pub mod m4a_tags;
    #[path = "../../../src-tauri/src/export/mixdown.rs"]
    pub mod mixdown;
    #[path = "../../../src-tauri/src/export/mp4mux.rs"]
    pub mod mp4mux;
    #[path = "../../../src-tauri/src/export/ogg.rs"]
    pub mod ogg;
    #[path = "../../../src-tauri/src/export/otio.rs"]
    pub mod otio;
    #[path = "../../../src-tauri/src/export/parts.rs"]
    pub mod parts;
    #[path = "../../../src-tauri/src/export/region.rs"]
    pub mod region;
    #[path = "../../../src-tauri/src/export/tags.rs"]
    pub mod tags;
    #[path = "../../../src-tauri/src/export/timecode.rs"]
    pub mod timecode;
    #[path = "../../../src-tauri/src/export/verify.rs"]
    pub mod verify;
    #[path = "../../../src-tauri/src/export/wav_multi.rs"]
    pub mod wav_multi;
    #[path = "../../../src-tauri/src/export/xmeml.rs"]
    pub mod xmeml;
}
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/batch_recipes.rs"]
pub mod batch_recipes;
#[allow(warnings, clippy::all)]
#[path = "../../src-tauri/src/batch_rules.rs"]
pub mod batch_rules;
#[cfg(all(feature = "media", not(test)))]
pub mod chain_runs;
#[cfg(all(feature = "media", not(test)))]
pub mod chain_wave;
#[cfg(all(feature = "media", not(test)))]
pub mod clip_parts;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/dynamics_curve.rs"]
pub mod dynamics_curve;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/effect_presets.rs"]
pub mod effect_presets;
#[allow(dead_code)]
#[path = "../../src-tauri/src/effect_ui.rs"]
pub mod effect_ui;
#[cfg(all(feature = "media", not(test)))]
pub mod favs;
#[cfg(all(feature = "media", not(test)))]
pub mod file_tags;
#[cfg(all(feature = "media", not(test)))]
mod fx_acts;
#[cfg(all(feature = "media", not(test)))]
pub mod fx_dressed;
#[cfg(all(feature = "media", not(test)))]
pub mod fx_faces;
#[cfg(all(feature = "media", not(test)))]
pub mod fx_files;
#[cfg(all(feature = "media", not(test)))]
pub mod fx_graphs;
#[cfg(all(feature = "media", not(test)))]
pub mod fx_noise;
#[cfg(all(feature = "media", not(test)))]
pub mod fx_window;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/graph.rs"]
pub mod graph;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/knob.rs"]
pub mod knob;
#[cfg(all(feature = "media", not(test)))]
pub mod mask;
#[cfg(all(feature = "media", not(test)))]
pub mod music_split;
#[cfg(all(feature = "media", not(test)))]
pub mod noise_and_sesx;
#[cfg(all(feature = "media", not(test)))]
#[allow(dead_code)]
#[path = "../../src-tauri/src/phase_curve_ui.rs"]
pub mod phase_curve_ui;
#[cfg(all(feature = "media", not(test)))]
pub mod phase_wheel;
#[cfg(all(feature = "media", not(test)))]
pub mod pitch_box;
#[cfg(all(feature = "media", not(test)))]
#[path = "../../src-tauri/src/pitch_edit.rs"]
pub mod pitch_edit;
#[cfg(all(feature = "media", not(test)))]
pub mod plug;
#[cfg(all(feature = "media", not(test)))]
pub mod remix;
#[cfg(all(feature = "media", not(test)))]
pub mod space_panel;
#[cfg(all(feature = "media", not(test)))]
pub mod spectral_work;
#[cfg(all(feature = "media", not(test)))]
pub mod spectrum;
#[cfg(all(feature = "media", not(test)))]
pub mod updates;
#[cfg(all(feature = "media", not(test)))]
pub mod wave_fill;
#[cfg(all(feature = "media", not(test)))]
pub mod wave_paste;
#[cfg(all(feature = "media", not(test)))]
pub mod wave_sides;
#[cfg(all(feature = "media", not(test)))]
pub mod wave_work;
