// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Remove Music: one clip's audio, copied, split into voice and music by the separator
//! program, and the part to keep saved as a new file. The original file is never changed. The
//! interface points the clip at the copy, so undo brings it back.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use super::session::OpenSession;
use crate::app_core::AppCore;
use crate::codecs::probe;
use crate::export::convert::convert_file;
use crate::export::encode::{FormatKind, OutputFormat};
use crate::export::{mixdown, region};
use crate::music_remover::{
    check_model_file, check_onnx_file, model_is_bundled, model_path, parse_line, separator_path,
    Engine, Line,
};
use crate::session::model::Id;

/// The running separator, so Cancel can end it.
#[derive(Default)]
pub struct RemoverJob(pub Arc<Mutex<Option<Child>>>, pub Arc<AtomicBool>);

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

/// Starts the separator on `input` and waits for it. Progress goes to the interface; `file` is the
/// position in a list of files, when there is one. Returns the voice and music files it wrote
/// under `out`.
#[allow(clippy::too_many_arguments)]
fn run_separator(
    app: &AppHandle,
    slot: &Mutex<Option<Child>>,
    separator: &Path,
    engine: Engine,
    model: &Path,
    input: &Path,
    out: &Path,
    file: Option<usize>,
) -> Result<(PathBuf, PathBuf), String> {
    let mut cmd = Command::new(separator);
    cmd.arg("--arch")
        .arg(engine.arch())
        .arg("--model")
        .arg(model)
        .arg("--input")
        .arg(input)
        .arg("--out")
        .arg(out)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    // The separator is a console program. Without this flag Windows opens a black console window
    // on top of the editor for the whole run.
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd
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
                        file,
                        status: None,
                        stage: None,
                    },
                );
            }
            Some(Line::Status(s)) => {
                let _ = app.emit(
                    "music-remover-progress",
                    RemoverProgress {
                        progress: None,
                        file,
                        status: Some(s),
                        stage: None,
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
    Ok((voice, music))
}

/// True when `path` is a WAV file the separator can read as it is: mono or stereo, with audio in
/// it. Anything else (other formats, more channels, a damaged header) is copied to a plain WAV first.
fn plain_wav(path: &Path) -> bool {
    let is_wav = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
    is_wav
        && hound::WavReader::open(path)
            .is_ok_and(|r| (1..=2).contains(&r.spec().channels) && r.duration() > 0)
}

/// Ends the running separation.
#[tauri::command]
pub fn music_remover_cancel(job: State<'_, RemoverJob>) {
    job.1.store(true, Ordering::SeqCst);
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
    engine: Option<String>,
) -> Result<RemoverCopy, String> {
    let engine = Engine::from_id(engine.as_deref())?;
    let model = model_path(engine, &models_dir(&core)?);
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let slot = job.0.clone();
    spawn_blocking(move || {
        let separator = separator_path().ok_or(
            "This build of the editor has no separator program, so Remove Music is not available in it.",
        )?;
        let model = model.ok_or("The model file has not been added yet.")?;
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
            let (voice, music) = run_separator(&app, &slot, &separator, engine, &model, &input, &work.join("out"), None)?;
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

/// What happened to the files of a list.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoverFiles {
    /// The new files, in the order they were made.
    pub done: Vec<PathBuf>,
    /// Files that could not be split, with the reason.
    pub failed: Vec<RemoverFailure>,
    /// Cancel ended the list early; the files after it were not tried.
    pub stopped: bool,
}

#[derive(Serialize)]
pub struct RemoverFailure {
    pub name: String,
    pub reason: String,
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

/// Tells the interface which step with no percentage is running.
fn emit_stage(app: &AppHandle, file: Option<usize>, stage: &str) {
    let _ = app.emit(
        "music-remover-progress",
        RemoverProgress {
            progress: None,
            file,
            status: None,
            stage: Some(stage.to_string()),
        },
    );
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
    let model = model_path(engine, &models_dir(&core)?);
    let slot = job.0.clone();
    let cancelled = job.1.clone();
    cancelled.store(false, Ordering::SeqCst);
    spawn_blocking(move || {
        let separator = separator_path().ok_or(
            "This build of the editor has no separator program, so Remove Music is not available in it.",
        )?;
        let model = model.ok_or("The model file has not been added yet.")?;
        if keep != "voice" && keep != "music" {
            return Err("Choose what to keep: the voice or the music.".to_string());
        }
        std::fs::create_dir_all(&folder)
            .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
        let mut out = RemoverFiles {
            done: Vec::new(),
            failed: Vec::new(),
            stopped: false,
        };
        for (n, path) in paths.iter().enumerate() {
            if cancelled.load(Ordering::SeqCst) {
                out.stopped = true;
                break;
            }
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let work = std::env::temp_dir().join(format!(
                "altered-separator-{}-file-{n}",
                std::process::id()
            ));
            let result = (|| {
                std::fs::create_dir_all(&work)
                    .map_err(|e| format!("Could not make a work folder: {e}"))?;
                let info = probe(path).map_err(|e| e.to_string())?;
                // A plain WAV the separator can read itself goes in as it is: no copy of the whole
                // recording (over a gigabyte for a long episode) and no wait for it.
                let input = if plain_wav(path) {
                    path.clone()
                } else {
                    let copy = work.join("input.wav");
                    emit_stage(&app, Some(n), "preparing");
                    region::copy_region(path, 0, info.length, &copy).map_err(|e| e.to_string())?;
                    copy
                };
                let (voice, music) =
                    run_separator(
                        &app,
                        &slot,
                        &separator,
                        engine,
                        &model,
                        &input,
                        &work.join("out"),
                        Some(n),
                    )?;
                let src = if keep == "voice" { voice } else { music };
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Recording".to_string());
                let label = if keep == "voice" { "Voice Only" } else { "Music Only" };
                let dest =
                    mixdown::unique_path(&folder, &format!("{stem} {label}"), kind.extension());
                if kind == FormatKind::Wav {
                    if std::fs::rename(&src, &dest).is_err() {
                        std::fs::copy(&src, &dest)
                            .map_err(|e| format!("Could not save {}: {e}", dest.display()))?;
                    }
                } else {
                    emit_stage(&app, Some(n), "saving");
                    let fmt = OutputFormat {
                        kind,
                        ..OutputFormat::default()
                    };
                    convert_file(&src, &dest, &fmt, false, &cancelled, |_, _| {}).map_err(
                        |e| format!("Could not save {} as {}: {e}", name, kind.extension()),
                    )?;
                }
                Ok(dest)
            })();
            let _ = std::fs::remove_dir_all(&work);
            match result {
                Ok(dest) => out.done.push(dest),
                Err(reason) => {
                    if cancelled.load(Ordering::SeqCst) {
                        out.stopped = true;
                        break;
                    }
                    out.failed.push(RemoverFailure { name, reason });
                }
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("altered-remover-{}-{name}", std::process::id()))
    }

    fn wav(path: &Path, channels: u16, frames: usize) {
        let spec = hound::WavSpec {
            channels,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for _ in 0..frames * usize::from(channels) {
            w.write_sample(100i16).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn a_stereo_or_mono_wav_goes_in_as_it_is() {
        let (s, m) = (temp("s.WAV"), temp("m.wav"));
        wav(&s, 2, 10);
        wav(&m, 1, 10);
        assert!(plain_wav(&s));
        assert!(plain_wav(&m));
        let _ = std::fs::remove_file(s);
        let _ = std::fs::remove_file(m);
    }

    #[test]
    fn other_files_are_copied_first() {
        let (six, empty, mp3, missing) = (
            temp("6.wav"),
            temp("e.wav"),
            temp("x.mp3"),
            temp("none.wav"),
        );
        wav(&six, 6, 10);
        wav(&empty, 2, 0);
        std::fs::write(&mp3, b"not audio").unwrap();
        assert!(!plain_wav(&six));
        assert!(!plain_wav(&empty));
        assert!(!plain_wav(&mp3));
        assert!(!plain_wav(&missing));
        for p in [six, empty, mp3] {
            let _ = std::fs::remove_file(p);
        }
    }
}
