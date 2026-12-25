// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Export > Edit Lists: writes the open session's clips and markers for another editor.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use tauri::async_runtime::spawn_blocking;
use tauri::State;

use crate::commands::export::ExportCancel;
use crate::commands::session::OpenSession;
use crate::export::edit_lists::{write_edit_lists, InterchangeRequest, InterchangeResult};

/// Writes the chosen interchange file(s) for the open session into `folder`.
#[tauri::command]
pub async fn export_interchange(
    open: State<'_, OpenSession>,
    cancel: State<'_, ExportCancel>,
    folder: PathBuf,
    request: InterchangeRequest,
) -> Result<InterchangeResult, String> {
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    spawn_blocking(move || write_edit_lists(&session, &folder, &request, &flag, |_, _| {}))
        .await
        .map_err(|e| e.to_string())?
}
