// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Saving and loading a custom color theme as a small file
//! (`.altheme`). The interface builds and checks the text; this only
//! shows the dialogs and moves the bytes.

use std::path::PathBuf;

use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// A theme file is a few hundred bytes. Anything bigger is not one.
const MAX_BYTES: u64 = 64 * 1024;

/// Asks where to save a theme and writes `text` there. Returns the path, or
/// None when cancelled.
#[tauri::command]
pub async fn theme_save(app: AppHandle, text: String) -> Result<Option<PathBuf>, String> {
    let parent: Option<WebviewWindow> = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Export Theme")
            .set_file_name("My Theme.altheme")
            .add_filter("Altered Audio theme", &["altheme"]);
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        let Some(path) = d
            .blocking_save_file()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
        else {
            return Ok(None);
        };
        std::fs::write(&path, text).map_err(|e| e.to_string())?;
        Ok(Some(path))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Asks for a theme file and returns its text, or None when cancelled.
#[tauri::command]
pub async fn theme_open(app: AppHandle) -> Result<Option<String>, String> {
    let parent: Option<WebviewWindow> = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Import Theme")
            .add_filter("Altered Audio theme", &["altheme", "json"]);
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        let Some(path) = d
            .blocking_pick_file()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
        else {
            return Ok(None);
        };
        let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if size > MAX_BYTES {
            return Err("This file is too big to be a theme.".into());
        }
        std::fs::read_to_string(&path)
            .map(Some)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
