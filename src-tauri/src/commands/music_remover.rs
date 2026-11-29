// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Remove Music: one clip's audio, copied, split into voice and music by the separator
//! program, and the part to keep saved as a new file. The original file is never changed. The
//! interface points the clip at the copy, so undo brings it back.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use super::session::OpenSession;
use crate::app_core::AppCore;
use crate::export::{mixdown, region};
use crate::music_remover::{check_model_file, parse_line, separator_path, Line, MODEL_FILE};
use crate::session::model::Id;

/// The running separator, so Cancel can end it.
#[derive(Default)]
pub struct RemoverJob(pub Arc<Mutex<Option<Child>>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoverStatus {
    /// This build has the separator program next to it.
    pub separator: bool,
    /// The model file is in place.
    pub model: bool,
    /// Where the model file is kept, to show the user.
    pub model_folder: PathBuf,
}

#[derive(Clone, Serialize)]
struct RemoverProgress {
    progress: Option<f64>,
    status: Option<String>,
}

#[derive(Serialize)]
pub struct RemoverCopy {
    pub path: PathBuf,
}

fn models_dir(core: &AppCore) -> Result<PathBuf, String> {
    Ok(core.config_dir()?.join("models"))
}

#[tauri::command]
pub async fn music_remover_status(core: State<'_, AppCore>) -> Result<RemoverStatus, String> {
    let dir = models_dir(&core)?;
    spawn_blocking(move || RemoverStatus {
        separator: separator_path().is_some(),
        model: dir.join(MODEL_FILE).is_file(),
        model_folder: dir,
    })
    .await
    .map_err(|e| e.to_string())
}

/// Asks for the downloaded model file, checks it and keeps a copy in the models folder.
/// None when the dialog was cancelled.
#[tauri::command]
pub async fn music_remover_pick_model(
    app: AppHandle,
    core: State<'_, AppCore>,
) -> Result<Option<RemoverStatus>, String> {
    let dir = models_dir(&core)?;
    let parent: Option<WebviewWindow> = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Choose the downloaded model file")
            .add_filter("Model files", &["safetensors"]);
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        let Some(picked) = d
            .blocking_pick_file()
            .and_then(|f| f.as_path().map(PathBuf::from))
        else {
            return Ok(None);
        };
        check_model_file(&picked)?;
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        let dest = dir.join(MODEL_FILE);
        let partial = dir.join(format!("{MODEL_FILE}.part"));
        std::fs::copy(&picked, &partial).map_err(|e| format!("Could not copy the model: {e}"))?;
        std::fs::rename(&partial, &dest).map_err(|e| format!("Could not keep the model: {e}"))?;
        Ok(Some(RemoverStatus {
            separator: separator_path().is_some(),
            model: true,
            model_folder: dir,
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ends the running separation.
#[tauri::command]
pub fn music_remover_cancel(job: State<'_, RemoverJob>) {
    if let Ok(mut g) = job.0.lock() {
        if let Some(child) = g.as_mut() {
            let _ = child.kill();
        }
    }
}

/// Splits the clip's audio and saves the part to keep (`voice` or `music`) as a new file in
/// `folder`. The clip must play its file at normal speed.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn music_remover_run(
    app: AppHandle,
    core: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    job: State<'_, RemoverJob>,
    clip_id: Id,
    folder: PathBuf,
    name: String,
    keep: String,
) -> Result<RemoverCopy, String> {
    let model = models_dir(&core)?.join(MODEL_FILE);
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let slot = job.0.clone();
    spawn_blocking(move || {
        let separator = separator_path().ok_or(
            "This build of the editor has no separator program, so Remove Music is not available in it.",
        )?;
        if !model.is_file() {
            return Err("The model file has not been added yet.".to_string());
        }
        if keep != "voice" && keep != "music" {
            return Err("Choose what to keep: the voice or the music.".to_string());
        }
        let clip = session
            .tracks
            .iter()
            .find_map(|t| t.clips.iter().find(|c| c.id == clip_id))
            .ok_or("The clip is gone.")?;
        if clip.looped.is_some() || clip.stretch.is_some() {
            return Err(format!(
                "\"{}\" is looped or stretched. Remove Music needs a clip that plays its file at normal speed.",
                clip.name
            ));
        }
        let media = session
            .media
            .iter()
            .find(|m| m.id == clip.media_id)
            .ok_or("The file for this clip is missing from the session.")?;

        let work = std::env::temp_dir().join(format!(
            "altered-separator-{}-{}",
            std::process::id(),
            clip.id
        ));
        let result = (|| {
            std::fs::create_dir_all(&work)
                .map_err(|e| format!("Could not make a work folder: {e}"))?;
            let input = work.join("input.wav");
            region::copy_region(&media.path, clip.source_in, clip.source_out, &input)
                .map_err(|e| e.to_string())?;
            let out = work.join("out");
            let mut child = Command::new(&separator)
                .arg("--model")
                .arg(&model)
                .arg("--input")
                .arg(&input)
                .arg("--out")
                .arg(&out)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .stdin(Stdio::null())
                .spawn()
                .map_err(|e| format!("Could not start the separator: {e}"))?;
            let stdout = child.stdout.take().ok_or("The separator gave no output.")?;
            *slot.lock().map_err(|e| e.to_string())? = Some(child);

            let mut finished = None;
            let mut failure = None;
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                match parse_line(&line) {
                    Some(Line::Progress(p)) => {
                        let _ = app.emit(
                            "music-remover-progress",
                            RemoverProgress {
                                progress: Some(p),
                                status: None,
                            },
                        );
                    }
                    Some(Line::Status(s)) => {
                        let _ = app.emit(
                            "music-remover-progress",
                            RemoverProgress {
                                progress: None,
                                status: Some(s),
                            },
                        );
                    }
                    Some(Line::Done { voice, music }) => finished = Some((voice, music)),
                    Some(Line::Error(e)) => failure = Some(e),
                    None => {}
                }
            }
            let ended = slot
                .lock()
                .map_err(|e| e.to_string())?
                .take()
                .map(|mut c| c.wait());
            if let Some(e) = failure {
                return Err(e);
            }
            let Some((voice, music)) = finished else {
                return Err(match ended {
                    Some(Ok(s)) if !s.success() => {
                        "Remove Music was cancelled, or the separator stopped (a graphics driver problem can do that).".to_string()
                    }
                    _ => "The separator did not finish.".to_string(),
                });
            };
            std::fs::create_dir_all(&folder)
                .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
            let src = if keep == "voice" { voice } else { music };
            let dest = mixdown::unique_path(&folder, &name, "wav");
            if std::fs::rename(&src, &dest).is_err() {
                std::fs::copy(&src, &dest)
                    .map_err(|e| format!("Could not save {}: {e}", dest.display()))?;
            }
            Ok(RemoverCopy { path: dest })
        })();
        let _ = std::fs::remove_dir_all(&work);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
