// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Record and stop. Takes go in a Recordings folder next to the saved
//! session, or in the app's cache folder until the session is saved.

use std::path::PathBuf;

use crate::app_core::AppCore;
use tauri::State;

use super::session::OpenSession;
use crate::engine::{PreviewPlayer, RecordStatus, RecordTarget, Recorder, Take};

fn take_dir(core: &AppCore, open: &State<'_, OpenSession>) -> Result<PathBuf, String> {
    let saved = open.0.lock().map_err(|e| e.to_string())?.path.clone();
    match saved.as_ref().and_then(|p| p.parent()) {
        Some(dir) => Ok(dir.join("Recordings")),
        None => Ok(core.cache_root()?.join("recordings")),
    }
}

/// Starts recording `targets`. Playback, if any, is started by the
/// interface right after, so the take lines up with what plays.
#[tauri::command]
pub fn record_start(
    app: State<'_, AppCore>,
    recorder: State<'_, Recorder>,
    preview: State<'_, PreviewPlayer>,
    open: State<'_, OpenSession>,
    targets: Vec<RecordTarget>,
) -> Result<PathBuf, String> {
    preview.stop();
    let dir = take_dir(&app, &open)?;
    recorder.start(targets, Some(dir.clone()))?;
    Ok(dir)
}

/// Opens the armed tracks' inputs for their meters, without recording.
/// An empty list closes them.
#[tauri::command]
pub fn record_monitor(
    recorder: State<'_, Recorder>,
    targets: Vec<RecordTarget>,
) -> Result<(), String> {
    if targets.is_empty() {
        recorder.stop_monitor();
        return Ok(());
    }
    recorder.start(targets, None)
}

/// The Voice Chains of monitored tracks changed: what the player hears follows.
#[tauri::command]
pub fn record_chains(recorder: State<'_, Recorder>, targets: Vec<RecordTarget>) {
    recorder.follow(&targets);
}

/// Stops recording and returns the takes.
#[tauri::command]
pub async fn record_stop(recorder: State<'_, Recorder>) -> Result<Vec<Take>, String> {
    // Async, so it runs off the window's thread: finishing a long take waits for the files to be written,
    // and a plain command here froze the whole window until it was done.
    recorder.stop()
}

#[tauri::command]
pub fn record_status(recorder: State<'_, Recorder>) -> RecordStatus {
    recorder.status()
}
