// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Libraries panel commands. The interface edits a whole `Library`
//! value and saves it back; files are copied in by `library_import`.

use std::path::PathBuf;

use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::library::network;
use crate::library::store::{self, Skipped};
use crate::library::{Library, LibraryItem};

/// Where new libraries go by default: Documents/Altered Audio/Libraries.
#[tauri::command]
pub fn library_default_root(
    core: tauri::State<'_, crate::app_core::AppCore>,
) -> Result<PathBuf, String> {
    core.libraries_root()
}

#[tauri::command]
pub async fn library_create(dir: PathBuf, name: String) -> Result<Library, String> {
    spawn_blocking(move || store::create(&dir, &name).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn library_open(dir: PathBuf) -> Result<Library, String> {
    spawn_blocking(move || store::open(&dir).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn library_save(dir: PathBuf, library: Library) -> Result<(), String> {
    spawn_blocking(move || store::save(&dir, &library).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub items: Vec<LibraryItem>,
    pub skipped: Vec<Skipped>,
}

/// Measures files and copies them into the library folder (or links
/// them when `copy` is false). Does not change `library.json`.
#[tauri::command]
pub async fn library_import(
    dir: PathBuf,
    paths: Vec<PathBuf>,
    copy: bool,
) -> Result<ImportResult, String> {
    spawn_blocking(move || {
        let expanded = crate::codecs::expand_paths(&paths);
        store::import(&dir, &expanded, copy)
            .map(|(items, skipped)| ImportResult { items, skipped })
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Deletes copied audio files no item uses any more. Returns the count.
/// With `dry_run`, only counts them, so the interface can ask first.
#[tauri::command]
pub async fn library_clean_up(
    dir: PathBuf,
    library: Library,
    dry_run: bool,
) -> Result<usize, String> {
    spawn_blocking(move || store::clean_up(&dir, &library, dry_run).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// Asks for a folder that holds a library.
#[tauri::command]
pub async fn library_pick_folder(app: AppHandle, title: String) -> Result<Option<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut dialog = app.dialog().file().set_title(title);
        if let Some(w) = parent.as_ref() {
            dialog = dialog.set_parent(w);
        }
        dialog
            .blocking_pick_folder()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
    })
    .await
    .map_err(|e| e.to_string())
}

/// A picture from a library as a data URL, for thumbnails. Only JPEG and PNG files under
/// 8 MB are read.
#[tauri::command]
pub async fn library_image_data(path: PathBuf) -> Result<String, String> {
    spawn_blocking(move || {
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if meta.len() as usize > crate::export::cover::COVER_MAX {
            return Err("That picture is larger than 8 MB.".to_string());
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let mime = crate::export::cover::image_mime(&bytes).ok_or("Not a JPEG or PNG picture.")?;
        Ok(format!(
            "data:{mime};base64,{}",
            crate::export::cover::base64(&bytes)
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Shows the Add Pictures dialog. Returns an empty list on cancel.
#[tauri::command]
pub async fn library_pick_pictures(app: AppHandle) -> Result<Vec<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Add Pictures")
            .add_filter("Pictures", &["jpg", "jpeg", "png"]);
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        d.blocking_pick_files()
            .unwrap_or_default()
            .iter()
            .filter_map(|f| f.as_path().map(PathBuf::from))
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Creates a network library in a shared folder (an external drive, a NAS, or a folder a sync program carries).
#[tauri::command]
pub async fn network_library_create(dir: PathBuf, name: String) -> Result<Library, String> {
    spawn_blocking(move || network::create(&dir, &name).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// Reads the shared folder: the library, and anything in it that could not be used.
/// A folder that is not there gives an error the panel shows as "Not connected".
#[tauri::command]
pub async fn network_library_scan(dir: PathBuf) -> Result<network::Scan, String> {
    spawn_blocking(move || network::scan(&dir).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// Copies items into the shared folder as new items. `files` pairs each item with the
/// absolute path of its audio. Items whose audio is already there are skipped and named.
#[tauri::command]
pub async fn network_library_add(
    dir: PathBuf,
    files: Vec<(PathBuf, crate::library::LibraryItem)>,
) -> Result<network::Added, String> {
    spawn_blocking(move || network::add_items(&dir, &files).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// Fetches the Network Library audio a sync program only lists. What happened, in words.
#[tauri::command]
pub async fn network_library_download(dir: PathBuf) -> Result<String, String> {
    spawn_blocking(move || {
        network::download(&dir, |_, _| {})
            .map(|(got, failed)| network::downloaded_words(got, &failed))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Writes the whole Network Library, every version of every item, to one zip file.
/// Progress arrives as `export-progress` events.
#[tauri::command]
pub async fn network_library_export(
    app: tauri::AppHandle,
    dir: PathBuf,
    dest: PathBuf,
) -> Result<network::Exported, String> {
    use tauri::Emitter;
    #[derive(Clone, serde::Serialize)]
    struct Progress {
        done: u64,
        total: u64,
    }
    spawn_blocking(move || {
        network::export(&dir, &dest, |done, total| {
            let _ = app.emit("export-progress", Progress { done, total });
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Restores a Network Library export (`.aaelib`) into an empty folder, or merges it into the same
/// library's folder. Nothing existing is overwritten. Progress arrives as `export-progress` events.
#[tauri::command]
pub async fn network_library_import(
    app: tauri::AppHandle,
    file: PathBuf,
    dest: PathBuf,
) -> Result<network::Imported, String> {
    use tauri::Emitter;
    #[derive(Clone, serde::Serialize)]
    struct Progress {
        done: u64,
        total: u64,
    }
    spawn_blocking(move || {
        network::import(&file, &dest, |done, total| {
            let _ = app.emit("export-progress", Progress { done, total });
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Asks for a Network Library export file (`.aaelib`). None on cancel.
#[tauri::command]
pub async fn network_library_pick_export(app: AppHandle) -> Result<Option<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Choose a Network Library export")
            .add_filter("Network Library export", &["aaelib"]);
        if let Some(w) = parent.as_ref() {
            dialog = dialog.set_parent(w);
        }
        dialog
            .blocking_pick_file()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
    })
    .await
    .map_err(|e| e.to_string())
}
