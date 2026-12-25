// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Remove Music: one clip's audio, copied, split into voice and music by the separator
//! program, and the part to keep saved as a new file. The original file is never changed. The
//! interface points the clip at the copy, so undo brings it back.

use std::path::PathBuf;

use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use super::session::OpenSession;
use crate::app_core::AppCore;
use crate::export::encode::FormatKind;
use crate::music_remover::{
    check_model_file, check_onnx_file, model_is_bundled, model_path, separator_path, Engine,
};
pub use crate::remover_run::RemoverJob;
use crate::remover_run::{split_clip, split_files, RemoverFiles, Say, Tools};
use crate::session::model::Id;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoverStatus {
    /// This build has the separator program next to it.
    pub separator: bool,
    /// The Demucs model file is in place.
    pub model: bool,
    /// The MDX-Net model file is in place (built in, or one the person added).
    pub mdx_model: bool,
    /// The MDX-Net model ships inside this installer.
    pub mdx_bundled: bool,
    /// Where the model file is kept, to show the user.
    pub model_folder: PathBuf,
}

#[derive(Clone, Serialize)]
struct RemoverProgress {
    progress: Option<f64>,
    status: Option<String>,
    /// Which file of a list is being split (counting from 0); none for a single clip.
    file: Option<usize>,
    /// A step that has no percentage of its own: `preparing` (the recording is being read and
    /// copied for the separator, which takes minutes on a long file) or `saving` (the result is
    /// being written in the chosen format).
    stage: Option<String>,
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
        model: model_path(Engine::Demucs, &dir).is_some(),
        mdx_model: model_path(Engine::Mdx, &dir).is_some(),
        mdx_bundled: model_is_bundled(Engine::Mdx),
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
    engine: Option<String>,
) -> Result<Option<RemoverStatus>, String> {
    let engine = Engine::from_id(engine.as_deref())?;
    let dir = models_dir(&core)?;
    let parent: Option<WebviewWindow> = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Choose the downloaded model file")
            .add_filter(
                "Model files",
                match engine {
                    Engine::Demucs => &["safetensors"],
                    Engine::Mdx => &["onnx"],
                },
            );
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        let Some(picked) = d
            .blocking_pick_file()
            .and_then(|f| f.as_path().map(PathBuf::from))
        else {
            return Ok(None);
        };
        match engine {
            Engine::Demucs => check_model_file(&picked)?,
            Engine::Mdx => check_onnx_file(&picked)?,
        }
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        let name = engine.file_name();
        let dest = dir.join(name);
        let partial = dir.join(format!("{name}.part"));
        std::fs::copy(&picked, &partial).map_err(|e| format!("Could not copy the model: {e}"))?;
        std::fs::rename(&partial, &dest).map_err(|e| format!("Could not keep the model: {e}"))?;
        Ok(Some(RemoverStatus {
            separator: separator_path().is_some(),
            model: model_path(Engine::Demucs, &dir).is_some(),
            mdx_model: model_path(Engine::Mdx, &dir).is_some(),
            mdx_bundled: model_is_bundled(Engine::Mdx),
            model_folder: dir,
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ends the running separation.
#[tauri::command]
pub fn music_remover_cancel(job: State<'_, RemoverJob>) {
    job.cancel();
}

/// Passes on how far the work is.
fn teller(app: AppHandle) -> impl Fn(Option<usize>, Say) {
    move |file, say| {
        let (progress, status, stage) = match say {
            Say::Progress(p) => (Some(p), None, None),
            Say::Status(s) => (None, Some(s), None),
            Say::Stage(s) => (None, None, Some(s.to_string())),
        };
        let _ = app.emit(
            "music-remover-progress",
            RemoverProgress {
                progress,
                status,
                file,
                stage,
            },
        );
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
    engine: Option<String>,
) -> Result<RemoverCopy, String> {
    let engine = Engine::from_id(engine.as_deref())?;
    let models = models_dir(&core)?;
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let job = job.inner().clone();
    spawn_blocking(move || {
        let tools = Tools::find(engine, &models, &keep)?;
        let tell = teller(app);
        split_clip(
            &session, clip_id, &folder, &name, &keep, &tools, &job, &tell,
        )
        .map(|path| RemoverCopy { path })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Asks for the audio files to split. Empty when the dialog was cancelled.
#[tauri::command]
pub async fn music_remover_pick_files(app: AppHandle) -> Result<Vec<PathBuf>, String> {
    let parent: Option<WebviewWindow> = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Choose the recordings to split")
            .add_filter("Audio files", crate::codecs::SUPPORTED_EXTENSIONS);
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

/// Splits whole audio files, one after another, and saves the part to keep (`voice` or `music`) as
/// a new file in `folder`, named after the file, in `format` (`wav`, `flac`, `mp3` or `m4a`; WAV
/// when none is given). The originals are never changed. A file that fails is reported and the
/// rest carry on; Cancel ends the list.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn music_remover_files(
    app: AppHandle,
    core: State<'_, AppCore>,
    job: State<'_, RemoverJob>,
    paths: Vec<PathBuf>,
    folder: PathBuf,
    keep: String,
    format: Option<String>,
    engine: Option<String>,
) -> Result<RemoverFiles, String> {
    let engine = Engine::from_id(engine.as_deref())?;
    let kind = match format.as_deref() {
        None | Some("") => FormatKind::Wav,
        Some(f) => FormatKind::from_extension(f)
            .filter(|k| *k != FormatKind::Aac)
            .ok_or("Choose WAV, FLAC, MP3 or M4A for the new files.")?,
    };
    let models = models_dir(&core)?;
    let job = job.inner().clone();
    spawn_blocking(move || {
        let tools = Tools::find(engine, &models, &keep)?;
        split_files(&paths, &folder, &keep, kind, &tools, &job, &teller(app))
    })
    .await
    .map_err(|e| e.to_string())?
}
