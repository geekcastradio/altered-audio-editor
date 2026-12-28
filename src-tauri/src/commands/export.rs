// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Mixdown commands: pick where to save, render with progress, cancel.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::app_core::AppCore;
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::session::OpenSession;
use crate::export::analysis::{self, AnalysisReport};
use crate::export::encode::FormatKind;
use crate::export::loudness::{self, LoudnessReport};
use crate::export::mixdown::{self, MixdownRequest, MixdownResult};
use crate::export::region;

/// Set to stop the running export.
#[derive(Default)]
pub struct ExportCancel(pub Arc<AtomicBool>);

#[derive(Clone, Serialize)]
struct Progress {
    done: u64,
    total: u64,
}

/// Save dialog for a mixdown. `ext` is "wav" (default), "flac" or "mp3".
/// `all` also offers the other formats. `folder` is where it opens, when known.
#[tauri::command]
pub async fn export_pick_path(
    app: AppHandle,
    name: String,
    folder: Option<PathBuf>,
    title: Option<String>,
    ext: Option<String>,
    all: Option<bool>,
) -> Result<Option<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    let kind = ext
        .as_deref()
        .and_then(FormatKind::from_extension)
        .unwrap_or_default();
    let ext = kind.extension();
    let label = |k: FormatKind| match k {
        FormatKind::Wav => "WAV audio",
        FormatKind::Flac => "FLAC audio",
        FormatKind::Aiff => "AIFF audio",
        FormatKind::Caf => "CAF audio",
        FormatKind::Mp3 => "MP3 audio",
        FormatKind::M4a => "AAC audio (M4A)",
        FormatKind::Aac => "Raw AAC audio",
        FormatKind::Ogg => "Ogg Vorbis audio",
        FormatKind::Opus => "Opus audio",
    };
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title(title.unwrap_or_else(|| "Export Mixdown".into()))
            .set_file_name(format!("{name}.{ext}"))
            .add_filter(label(kind), &[ext]);
        if all == Some(true) {
            for k in [
                FormatKind::Wav,
                FormatKind::Flac,
                FormatKind::Mp3,
                FormatKind::M4a,
                FormatKind::Aac,
                FormatKind::Ogg,
                FormatKind::Opus,
            ] {
                if k != kind {
                    d = d.add_filter(label(k), &[k.extension()]);
                }
            }
        }
        if let Some(f) = folder.filter(|f| f.is_dir()) {
            d = d.set_directory(f);
        }
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        d.blocking_save_file()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
            .map(|p| {
                if p.extension().is_none() {
                    p.with_extension(ext)
                } else {
                    p
                }
            })
    })
    .await
    .map_err(|e| e.to_string())
}

/// Asks where to save a text file (chapters, marker lists) and writes it.
/// Only the path the user picked is written. Returns it, or None when the
/// dialog was cancelled.
#[tauri::command]
pub async fn export_text(
    app: AppHandle,
    name: String,
    folder: Option<PathBuf>,
    title: String,
    filter: String,
    ext: String,
    content: String,
) -> Result<Option<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    let ext: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if ext.is_empty() {
        return Err("No file type given.".into());
    }
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title(title)
            .set_file_name(format!("{name}.{ext}"))
            .add_filter(filter, &[ext.as_str()]);
        if let Some(f) = folder.filter(|f| f.is_dir()) {
            d = d.set_directory(f);
        }
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        let Some(path) = d
            .blocking_save_file()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
        else {
            return Ok(None);
        };
        let path = if path.extension().is_none() {
            path.with_extension(&ext)
        } else {
            path
        };
        std::fs::write(&path, content.as_bytes())
            .map_err(|e| format!("Could not write the file: {e}"))?;
        Ok(Some(path))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Folder dialog for track stems. `folder` is where it opens, when known.
#[tauri::command]
pub async fn export_pick_folder(
    app: AppHandle,
    folder: Option<PathBuf>,
    title: Option<String>,
) -> Result<Option<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title(title.unwrap_or_else(|| "Export Track Stems To".into()));
        if let Some(f) = folder.filter(|f| f.is_dir()) {
            d = d.set_directory(f);
        }
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        d.blocking_pick_folder()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
    })
    .await
    .map_err(|e| e.to_string())
}

/// Which of `paths` already exist, so the app can ask before overwriting.
#[tauri::command]
pub fn paths_exist(paths: Vec<PathBuf>) -> Vec<bool> {
    paths.iter().map(|p| p.exists()).collect()
}

/// Renders the open session to `path`. Emits `export-progress`.
#[tauri::command]
pub async fn export_mixdown(
    app: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    cancel: State<'_, ExportCancel>,
    path: PathBuf,
    request: MixdownRequest,
) -> Result<MixdownResult, String> {
    let app = app.inner().clone();
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    spawn_blocking(move || {
        let mut last = 0u64;
        mixdown::mixdown(&session, &request, &path, &flag, |done, total| {
            // About 100 updates per export is plenty for a progress bar.
            if done == total || done - last >= total / 100 {
                last = done;
                let _ = app.emit("export-progress", Progress { done, total });
            }
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoMixResult {
    pub peak: f32,
    pub video_samples: u32,
    pub audio_samples: u32,
    pub dropped_audio_tracks: usize,
    pub shifted_seconds: f64,
}

/// Save dialog for a video written by Mixdown Into Video.
#[tauri::command]
pub async fn export_pick_video_path(
    app: AppHandle,
    name: String,
    folder: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    let parent = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Mixdown Into Video")
            .set_file_name(format!("{name}.mp4"))
            .add_filter("Video (MP4)", &["mp4"]);
        if let Some(f) = folder.filter(|f| f.is_dir()) {
            d = d.set_directory(f);
        }
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        d.blocking_save_file()
            .and_then(|f| f.as_path().map(|p| p.to_path_buf()))
            .map(|p| {
                if p.extension().is_none() {
                    p.with_extension("mp4")
                } else {
                    p
                }
            })
    })
    .await
    .map_err(|e| e.to_string())
}

/// Mixes the session from the video's first picture onward to AAC, then writes a copy of the
/// video with that sound in place of its own. `request.format` must be M4A. Emits
/// `export-progress`. None when cancelled.
#[tauri::command]
pub async fn export_mix_into_video(
    app: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    cancel: State<'_, ExportCancel>,
    path: PathBuf,
    request: MixdownRequest,
) -> Result<Option<VideoMixResult>, String> {
    let app = app.inner().clone();
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let video = session.video.clone().ok_or("This session has no video.")?;
    if video.offset < 0.0 {
        return Err("The session starts partway into the video. Move the video so its first picture plays at or after the start of the session, then try again.".into());
    }
    if path == video.path {
        return Err("Pick a new file name. The video cannot be replaced by its own copy.".into());
    }
    if !matches!(
        request.format.as_ref().map(|f| f.kind),
        Some(FormatKind::M4a)
    ) {
        return Err("The sound for a video is written as AAC (M4A).".into());
    }
    let start = (video.offset * f64::from(session.sample_rate)).round() as u64;
    let end = mixdown::session_end(&session);
    if end <= start {
        return Err("Nothing in the session plays after the video's first picture.".into());
    }
    let mut request = request;
    request.range = Some((start, end));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "video".into());
    let temp = path.with_file_name(format!("{stem}.audio-tmp.m4a"));
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    spawn_blocking(move || {
        let mut last = 0u64;
        let done = mixdown::mixdown(&session, &request, &temp, &flag, |done, total| {
            if done == total || done - last >= total / 100 {
                last = done;
                let _ = app.emit("export-progress", Progress { done, total });
            }
        });
        let result = match done {
            Ok(r) if r.cancelled => {
                let _ = std::fs::remove_file(&temp);
                return Ok(None);
            }
            Ok(r) => r,
            Err(e) => {
                let _ = std::fs::remove_file(&temp);
                return Err(e.to_string());
            }
        };
        let muxed = crate::export::mp4mux::mux(&video.path, &temp, &path);
        let _ = std::fs::remove_file(&temp);
        let m = muxed.map_err(|e| e.to_string())?;
        Ok(Some(VideoMixResult {
            peak: result.peak,
            video_samples: m.video_samples,
            audio_samples: m.audio_samples,
            dropped_audio_tracks: m.dropped_audio_tracks,
            shifted_seconds: m.shifted_seconds,
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub struct MergeResult {
    pub path: PathBuf,
    #[serde(flatten)]
    pub result: MixdownResult,
}

/// Merge Clips: renders the requested clips with only their own
/// settings to a new 32-bit float WAV in `folder` (created if needed),
/// named after `name` without overwriting anything. Emits
/// `export-progress` and stops on `export_cancel`.
#[tauri::command]
pub async fn export_merge(
    app: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    cancel: State<'_, ExportCancel>,
    folder: PathBuf,
    name: String,
    mut request: MixdownRequest,
) -> Result<MergeResult, String> {
    let app = app.inner().clone();
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    request.clip_only = true;
    request.bit_depth = Some(32);
    spawn_blocking(move || {
        std::fs::create_dir_all(&folder)
            .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
        let path = mixdown::unique_path(&folder, &name, "wav");
        let mut last = 0u64;
        let result = mixdown::mixdown(&session, &request, &path, &flag, |done, total| {
            if done == total || done - last >= total / 100 {
                last = done;
                let _ = app.emit("export-progress", Progress { done, total });
            }
        })
        .map_err(|e| e.to_string())?;
        Ok(MergeResult { path, result })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Make Unique Copy: copies source frames `from..to` of `source`,
/// untouched, to a new 32-bit float WAV in `folder` (created if needed)
/// named after `name`. Returns the new file's path.
#[tauri::command]
pub async fn export_region_copy(
    source: PathBuf,
    from: u64,
    to: u64,
    folder: PathBuf,
    name: String,
    stream: Option<u32>,
) -> Result<PathBuf, String> {
    spawn_blocking(move || {
        std::fs::create_dir_all(&folder)
            .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
        let path = mixdown::unique_path(&folder, &name, "wav");
        region::copy_region_stream(&source, stream, from, to, &path).map_err(|e| e.to_string())?;
        Ok(path)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Measures the loudness of the open session's mix. Emits `export-progress`
/// and stops on `export_cancel`, like a mixdown.
#[tauri::command]
pub async fn loudness_check(
    app: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    cancel: State<'_, ExportCancel>,
    request: MixdownRequest,
) -> Result<LoudnessReport, String> {
    let app = app.inner().clone();
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    spawn_blocking(move || {
        let mut last = 0u64;
        loudness::measure(&session, &request, &flag, |done, total| {
            if done == total || done - last >= total / 100 {
                last = done;
                let _ = app.emit("export-progress", Progress { done, total });
            }
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Analyzes the open session's mix: spectrum, statistics and histogram.
/// Emits `export-progress` and stops on `export_cancel`.
#[tauri::command]
pub async fn analyze_audio(
    app: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    cancel: State<'_, ExportCancel>,
    request: MixdownRequest,
) -> Result<AnalysisReport, String> {
    let app = app.inner().clone();
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    spawn_blocking(move || {
        let mut last = 0u64;
        analysis::analyze(&session, &request, &flag, |done, total| {
            if done == total || done - last >= total / 100 {
                last = done;
                let _ = app.emit("export-progress", Progress { done, total });
            }
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn export_cancel(cancel: State<'_, ExportCancel>) {
    cancel.0.store(true, Ordering::Relaxed);
}

/// One text file of a Publish Package.
#[derive(serde::Deserialize)]
pub struct PackageText {
    pub name: String,
    pub content: String,
}

/// Writes the text files of a Publish Package into `folder`, which is made
/// if it is not there. Names are plain file names; nothing leaves the folder.
#[tauri::command]
pub async fn publish_write_files(
    folder: PathBuf,
    files: Vec<PackageText>,
) -> Result<Vec<PathBuf>, String> {
    spawn_blocking(move || write_package(&folder, files))
        .await
        .map_err(|e| e.to_string())?
}

fn write_package(
    folder: &std::path::Path,
    files: Vec<PackageText>,
) -> Result<Vec<PathBuf>, String> {
    for f in &files {
        let n = f.name.as_str();
        if n.is_empty()
            || n.starts_with('.')
            || !n
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_. ".contains(c))
        {
            return Err(format!("{n:?} is not a file name the package can use."));
        }
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("Could not make the folder: {e}"))?;
    let mut out = Vec::new();
    for f in files {
        let path = folder.join(&f.name);
        std::fs::write(&path, f.content.as_bytes())
            .map_err(|e| format!("Could not write {}: {e}", f.name))?;
        out.push(path);
    }
    Ok(out)
}

/// Reads a file just exported back and checks it against what the export
/// should have made: it opens, decodes end to end, is the right length,
/// and has its chapters.
#[tauri::command]
pub async fn export_verify(
    path: PathBuf,
    expect: crate::export::verify::Expect,
) -> Result<crate::export::verify::Report, String> {
    spawn_blocking(move || crate::export::verify::verify(&path, &expect))
        .await
        .map_err(|e| e.to_string())
}

/// Writes chapter markers into an exported MP3 or raw AAC (ID3 chapters), FLAC
/// (Vorbis comments), WAV (cue points) or M4A (chapter list). Other formats are left as they are.
#[tauri::command]
pub async fn export_embed_chapters(
    path: PathBuf,
    chapters: Vec<crate::export::chapters::Chapter>,
    total_ms: u64,
) -> Result<bool, String> {
    spawn_blocking(move || {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let r = match ext.as_str() {
            "mp3" | "aac" => {
                crate::export::chapters::embed_mp3(&path, &chapters, total_ms).map(|_| true)
            }
            "flac" => crate::export::chapters::embed_flac(&path, &chapters).map(|_| true),
            "wav" => crate::export::chapters::embed_wav(&path, &chapters).map(|_| true),
            _ => crate::export::chapters::embed_chapters(&path, &chapters),
        };
        r.map_err(|e| format!("Could not add chapters: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Writes every marker (not only chapters) into an exported WAV as cue points with
/// labels and range lengths, or into a FLAC as a cue sheet. Returns how many were written;
/// other formats get none.
#[tauri::command]
pub async fn export_embed_markers(
    path: PathBuf,
    markers: Vec<crate::export::chapters::Marker>,
) -> Result<usize, String> {
    spawn_blocking(move || {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let r = match ext.as_str() {
            "wav" => {
                crate::export::chapters::embed_wav_markers(&path, &markers).map(|_| markers.len())
            }
            "flac" => crate::export::chapters::embed_flac_cuesheet(&path, &markers),
            _ => Ok(0),
        };
        r.map_err(|e| format!("Could not add markers: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The title, artist and other tags in an audio file. Files that can't be read give none.
#[tauri::command]
pub async fn tags_read(path: PathBuf) -> Result<crate::export::tags::Tags, String> {
    spawn_blocking(move || crate::export::tags::read_tags(&path))
        .await
        .map_err(|e| e.to_string())
}

/// Writes tags into a WAV, FLAC, MP3 or M4A file. Only fields that are filled in are
/// written; the rest of the file, chapters included, stays as it is. False when the
/// format has no tag support here.
#[tauri::command]
pub async fn tags_write(path: PathBuf, tags: crate::export::tags::Tags) -> Result<bool, String> {
    spawn_blocking(move || {
        crate::export::tags::write_tags(&path, &tags)
            .map_err(|e| format!("Could not write the tags: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The cover art of an MP3 as a data URL the page can show, or None.
#[tauri::command]
pub async fn cover_read(path: PathBuf) -> Result<Option<String>, String> {
    spawn_blocking(move || {
        crate::export::cover::read_cover(&path)
            .map(|(mime, img)| format!("data:{mime};base64,{}", crate::export::cover::base64(&img)))
    })
    .await
    .map_err(|e| e.to_string())
}

/// Puts the JPEG or PNG at `picked` in the MP3 at `path` as its cover art. Returns the picture
/// as a data URL; None when the file is not an MP3.
fn set_cover(path: &std::path::Path, picked: &std::path::Path) -> Result<Option<String>, String> {
    let size = std::fs::metadata(picked).map(|m| m.len()).unwrap_or(0);
    if size as usize > crate::export::cover::COVER_MAX {
        return Err("The picture is larger than 8 MB.".to_string());
    }
    let img = std::fs::read(picked).map_err(|e| format!("Could not read the picture: {e}"))?;
    let done = crate::export::cover::write_cover(path, Some(&img))
        .map_err(|e| format!("Could not write the cover art: {e}"))?;
    Ok(done.then(|| {
        let mime = crate::export::cover::image_mime(&img).unwrap_or("image/jpeg");
        format!("data:{mime};base64,{}", crate::export::cover::base64(&img))
    }))
}

/// Uses a picture that is already on disk (dragged in from a library) as an MP3's cover art.
#[tauri::command]
pub async fn cover_set(path: PathBuf, picture: PathBuf) -> Result<Option<String>, String> {
    spawn_blocking(move || set_cover(&path, &picture))
        .await
        .map_err(|e| e.to_string())?
}

/// Asks for a JPEG or PNG and puts it in an MP3 as its cover art. Returns the new
/// picture as a data URL; None when the dialog was cancelled or the file is not an MP3.
#[tauri::command]
pub async fn cover_choose(app: AppHandle, path: PathBuf) -> Result<Option<String>, String> {
    let parent = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title("Choose Cover Art")
            .add_filter("Pictures", &["jpg", "jpeg", "png"]);
        if let Some(w) = parent.as_ref() {
            d = d.set_parent(w);
        }
        let Some(picked) = d
            .blocking_pick_file()
            .and_then(|f| f.as_path().map(PathBuf::from))
        else {
            return Ok(None);
        };
        set_cover(&path, &picked)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Removes the cover art from an MP3. False when the file is not an MP3.
#[tauri::command]
pub async fn cover_clear(path: PathBuf) -> Result<bool, String> {
    spawn_blocking(move || {
        crate::export::cover::write_cover(&path, None)
            .map_err(|e| format!("Could not remove the cover art: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Makes the reversed copy a reversed clip of `path` plays from (once; it
/// is kept in the working files folder). The file itself is not changed.
#[tauri::command]
pub async fn clip_reverse_prepare(path: PathBuf, stream: Option<u32>) -> Result<(), String> {
    spawn_blocking(move || crate::engine::reverse::prepare(&path, stream).map(|_| ()))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_writes_plain_names_into_its_folder_only() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("ep");
        let file = |n: &str| PackageText {
            name: n.into(),
            content: "x".into(),
        };
        assert!(write_package(&folder, vec![file("../x.txt")]).is_err());
        assert!(write_package(&folder, vec![file("a/b.txt")]).is_err());
        assert!(write_package(&folder, vec![file(".hidden")]).is_err());
        assert!(!folder.exists(), "nothing is made when a name is refused");
        let done = write_package(&folder, vec![file("episode.json"), file("README.txt")]).unwrap();
        assert_eq!(done.len(), 2);
        assert!(folder.join("episode.json").is_file());
    }
}
