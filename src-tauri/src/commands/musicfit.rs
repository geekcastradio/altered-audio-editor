// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Fit Music to Length: plans where to cut or repeat a music
//! clip so it plays for an exact time. The interface turns the plan into
//! clips with crossfades, so the result stays editable and undoable.

use std::path::PathBuf;

use tauri::async_runtime::spawn_blocking;

use crate::dsp::musicfit::FitPlan;

/// Plans `target` seconds from the part of `path` between `start` and
/// `end` seconds: up to three plans, best first, joining in different
/// places. Segment times come back in seconds into the file.
#[tauri::command]
pub async fn music_fit(
    path: PathBuf,
    start: f64,
    end: f64,
    target: f64,
    xfade: f64,
) -> Result<Vec<FitPlan>, String> {
    spawn_blocking(move || crate::fit_plan::plan(&path, None, start, end, target, xfade))
        .await
        .map_err(|e| e.to_string())?
}
