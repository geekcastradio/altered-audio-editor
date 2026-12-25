// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Amp Model's window: picking a capture (`.nam`) or a cabinet
//! response (an audio file) and reading it into the slot's data. The
//! interface then saves the new data as one undoable edit.

use std::path::{Path, PathBuf};

use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::dsp::effects::amp::{load_ir, load_model};

/// Shows an Open dialog for a capture or a cabinet response.
#[tauri::command]
pub async fn amp_pick(app: AppHandle, kind: String) -> Result<Option<PathBuf>, String> {
    let parent: Option<WebviewWindow> = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app.dialog().file();
        d = if kind == "ir" {
            d.set_title("Load Cabinet")
                .add_filter("Impulse responses", &["wav", "aif", "aiff", "flac"])
        } else {
            d.set_title("Load Amp Capture")
                .add_filter("Amp captures", &["nam"])
        };
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        d.blocking_pick_file()
            .and_then(|f| f.as_path().map(Path::to_path_buf))
    })
    .await
    .map_err(|e| e.to_string())
}

/// Reads a capture file into the slot's data, replacing any capture there.
#[tauri::command]
pub async fn amp_load_model(path: PathBuf, data: Option<String>) -> Result<String, String> {
    spawn_blocking(move || load_model(&path, data.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}

/// Reads a cabinet response into the slot's data.
#[tauri::command]
pub async fn amp_load_ir(path: PathBuf, data: Option<String>) -> Result<String, String> {
    spawn_blocking(move || load_ir(&path, data.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}
