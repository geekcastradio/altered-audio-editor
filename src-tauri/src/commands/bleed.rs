// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reduce Bleed for the interface, which points the clip at the cleaned copy, so undo brings the
//! original back. The work is in `mic_tools`.

use std::path::PathBuf;

use tauri::async_runtime::spawn_blocking;
use tauri::State;

use super::session::OpenSession;
use crate::mic_tools::{clean_clip, BleedCopy, BleedSettings};
use crate::session::model::Id;

/// Copies the clip's audio to a new file in `folder` and takes the reference track's sound out
/// of it.
#[tauri::command]
pub async fn bleed_reduce_copy(
    open: State<'_, OpenSession>,
    clip_id: Id,
    reference_track: Id,
    folder: PathBuf,
    name: String,
    settings: BleedSettings,
) -> Result<BleedCopy, String> {
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    spawn_blocking(move || {
        clean_clip(
            &session,
            clip_id,
            reference_track,
            &folder,
            &name,
            &settings,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
