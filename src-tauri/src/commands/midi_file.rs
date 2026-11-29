// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Import and export of Standard MIDI Files. The reading and writing is in `crate::midi_file`;
//! these commands only ask for the path and move the bytes.

use std::path::PathBuf;

use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::midi_file::{self, MidiFile};

/// Asks which `.mid` file to import. None when the dialog was cancelled.
#[tauri::command]
pub async fn midi_pick_open(app: AppHandle) -> Result<Option<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Import MIDI File")
            .add_filter("MIDI file (.mid)", &["mid", "midi"]);
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        d.blocking_pick_file()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
    })
    .await
    .map_err(|e| e.to_string())
}

/// Asks where to save a `.mid` file. None when the dialog was cancelled.
#[tauri::command]
pub async fn midi_pick_save(app: AppHandle, name: String) -> Result<Option<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Export MIDI File")
            .set_file_name(format!("{name}.mid"))
            .add_filter("MIDI file (.mid)", &["mid"]);
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        d.blocking_save_file()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
            .map(|p| {
                if p.extension().is_none() {
                    p.with_extension("mid")
                } else {
                    p
                }
            })
    })
    .await
    .map_err(|e| e.to_string())
}

/// Reads a `.mid` file into notes in beats, one entry per track and channel.
#[tauri::command]
pub async fn midi_read(path: PathBuf) -> Result<MidiFile, String> {
    spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        midi_file::parse(&bytes).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Writes the given tracks and tempo to the path the user picked.
#[tauri::command]
pub async fn midi_write(path: PathBuf, file: MidiFile) -> Result<(), String> {
    spawn_blocking(move || {
        std::fs::write(&path, midi_file::write(&file)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
