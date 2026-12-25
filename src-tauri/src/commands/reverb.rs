// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The Audiform contributors.
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor, adapted from Audiform.

//! The Convolution Reverb's window: picking an impulse response file and
//! describing it (length, channels, and its shape over time for drawing).
//! The interface saves the new slot data as one undoable edit.

use std::path::{Path, PathBuf};

use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::dsp::effects::reverb::{describe, ReverbIr};

/// Shows an Open dialog for an impulse response.
#[tauri::command]
pub async fn reverb_pick(app: AppHandle) -> Result<Option<PathBuf>, String> {
    let parent: Option<WebviewWindow> = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Load Impulse Response")
            .add_filter(
                "Impulse responses (audio files)",
                &[
                    "wav", "aif", "aiff", "flac", "mp3", "ogg", "opus", "m4a", "aac",
                ],
            );
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        d.blocking_pick_file()
            .and_then(|f| f.as_path().map(Path::to_path_buf))
    })
    .await
    .map_err(|e| e.to_string())
}

/// Reads a response file (checking it plays) and describes it.
#[tauri::command]
pub async fn reverb_load(path: PathBuf) -> Result<ReverbIr, String> {
    spawn_blocking(move || describe(&path))
        .await
        .map_err(|e| e.to_string())?
}
