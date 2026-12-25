// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Tauri command handlers. Keep these thin: parse input, call into the
//! core modules, return plain data.

pub mod align;
pub mod amp;
pub mod app;
pub mod assistant;
pub mod backup;
pub mod batch;
pub mod bleed;
pub mod browse;
pub mod cache;
pub mod chain;
pub mod clip_mask;
pub mod controllers;
pub mod devices;
pub mod effects;
pub mod export;
pub mod generate;
pub mod interchange;
pub mod keymap;
pub mod library;
pub mod links;
pub mod media;
pub mod midi_file;
pub mod mix;
pub mod music_remover;
pub mod musicfit;
pub mod native_wave;
pub mod peaks;
pub mod plugins;
pub mod preferences;
pub mod quickpass;
pub mod record;
pub mod reverb;
pub mod session;
pub mod session_mix;
pub mod spectral;
pub mod template;
pub mod template_starters;
pub mod theme_file;
pub mod transport;
pub mod twins;
pub mod update;
pub mod video;
pub mod wave;
pub mod wave_fx;
pub mod workspace;

/// The web interface hears the core through its window.
impl crate::events::EventSink for tauri::AppHandle {
    fn emit_json(&self, name: &str, payload: serde_json::Value) -> Result<(), String> {
        tauri::Emitter::emit(self, name, payload).map_err(|e| e.to_string())
    }
}
