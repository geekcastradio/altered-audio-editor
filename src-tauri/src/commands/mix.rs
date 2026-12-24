// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Auto Mic Mix and Talk Time for the interface. The work is in `mic_tools`.

use tauri::async_runtime::spawn_blocking;
use tauri::State;

use super::session::OpenSession;
use crate::mic_tools::{analyze, MixAnalysis, MixOptions};
use crate::session::model::Id;

/// Works out the mix and the talk time for these tracks (two or more).
#[tauri::command]
pub async fn mix_analyze(
    open: State<'_, OpenSession>,
    tracks: Vec<Id>,
    options: Option<MixOptions>,
) -> Result<MixAnalysis, String> {
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    spawn_blocking(move || analyze(&session, &tracks, options.unwrap_or_default(), |_| {}))
        .await
        .map_err(|e| e.to_string())?
}
