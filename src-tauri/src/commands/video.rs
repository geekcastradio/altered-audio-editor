// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Video pictures for the reference lane and the video panel. The decoding is
//! in `os-video/` (the decoders built into the OS); this file only keeps the
//! open readers and hands pictures to the page as raw bytes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use altered_os_video::{VideoInfo, VideoReader};
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// What the page needs to know about a video file.
#[derive(Debug, Clone, Serialize)]
pub struct VideoMeta {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration: f64,
    pub has_audio: bool,
    /// The picture codec by its common name, or empty when unknown.
    pub codec: String,
}

/// How pictures have been coming, for the Video panel's details line.
#[derive(Debug, Clone, Serialize)]
pub struct VideoStats {
    pub frames: u64,
    /// Pictures that took longer than one frame of the video to get.
    pub slow: u64,
    pub average_ms: f64,
    pub max_ms: f64,
    /// True when a hardware decoder was asked for and the system accepted it.
    pub hardware: bool,
    /// Pictures reached by a seek, and the mean time of one.
    pub seeks: u64,
    pub seek_ms: f64,
    /// Pictures reached by reading on, the mean frames read for one, and the mean time of one.
    pub reads: u64,
    pub read_frames: f64,
    pub read_ms: f64,
    /// Mean time to turn and shrink one picture.
    pub scale_ms: f64,
}

impl From<&VideoInfo> for VideoMeta {
    fn from(i: &VideoInfo) -> Self {
        Self {
            width: i.width,
            height: i.height,
            fps: i.fps,
            duration: i.duration,
            has_audio: i.has_audio,
            codec: i.codec.clone(),
        }
    }
}

/// Answer to `video_open`: a handle for later frame requests, and the facts.
#[derive(Debug, Clone, Serialize)]
pub struct VideoOpened {
    pub id: u32,
    pub meta: VideoMeta,
}

/// The open readers, by handle.
#[derive(Default)]
pub struct Videos {
    next: Mutex<u32>,
    /// Readers are shared so a picture can be decoded without holding this lock. A decode
    /// can take seconds, and the page's own calls must never wait behind it.
    open: Mutex<HashMap<u32, Arc<VideoReader>>>,
}

/// The open reader for a handle. The lock is held only for the lookup.
fn reader_for(app: &AppHandle, id: u32) -> Result<Arc<VideoReader>, String> {
    let state = app.state::<Videos>();
    let map = state.open.lock().map_err(|_| "Video: busy.".to_string())?;
    map.get(&id)
        .cloned()
        .ok_or_else(|| "Video: that file is not open.".to_string())
}

/// Whether this build can show video pictures, and the reason when it can't.
#[tauri::command]
pub fn video_support() -> Result<(), String> {
    if altered_os_video::AVAILABLE {
        Ok(())
    } else {
        Err(altered_os_video::UNAVAILABLE.to_string())
    }
}

/// Shows the Open Video dialog. Resolves to None on cancel.
#[tauri::command]
pub async fn video_pick(app: AppHandle) -> Result<Option<PathBuf>, String> {
    let parent: Option<WebviewWindow> = app.get_webview_window("main");
    spawn_blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Open Video Reference")
            .add_filter("Video files", &["mp4", "m4v", "mov", "wmv", "avi", "mkv"])
            .add_filter("All files", &["*"]);
        if let Some(w) = parent.as_ref() {
            dialog = dialog.set_parent(w);
        }
        dialog
            .blocking_pick_file()
            .and_then(|f| f.as_path().map(Path::to_path_buf))
    })
    .await
    .map_err(|e| e.to_string())
}

/// Looks at a file without keeping it open: its size, rate, length, and
/// whether it carries sound. Err when it has no picture or can't be read.
#[tauri::command]
pub async fn video_probe(path: String) -> Result<VideoMeta, String> {
    spawn_blocking(move || altered_os_video::probe(Path::new(&path)).map(|i| VideoMeta::from(&i)))
        .await
        .map_err(|e| e.to_string())?
}

/// File types the web view's own video player is let open. Anything else stays with the frame decoder.
const PLAYER_TYPES: [&str; 6] = ["mp4", "m4v", "mov", "webm", "mkv", "ogv"];

/// Lets the web view's video player read this one file, so the Video panel can play it
/// with the system's own decoder. Nothing else on disk becomes readable, and the file is
/// read locally, never over a network.
#[tauri::command]
pub fn video_allow_player(path: String, app: AppHandle) -> Result<(), String> {
    let p = Path::new(&path);
    let kind = p
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !PLAYER_TYPES.contains(&kind.as_str()) {
        return Err("The video player does not open this type of file.".into());
    }
    if !p.is_file() {
        return Err("The video file was not found.".into());
    }
    app.asset_protocol_scope()
        .allow_file(p)
        .map_err(|e| e.to_string())
}

/// Opens a video for frame requests.
#[tauri::command]
pub async fn video_open(path: String, app: AppHandle) -> Result<VideoOpened, String> {
    spawn_blocking(move || -> Result<VideoOpened, String> {
        let reader = VideoReader::open(Path::new(&path))?;
        let meta = VideoMeta::from(reader.info());
        let state = app.state::<Videos>();
        let id = {
            let mut n = state.next.lock().map_err(|_| "Video: busy.".to_string())?;
            *n += 1;
            *n
        };
        state
            .open
            .lock()
            .map_err(|_| "Video: busy.".to_string())?
            .insert(id, Arc::new(reader));
        Ok(VideoOpened { id, meta })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The picture shown at `seconds`, no wider than `max_width`. The bytes are
/// 16 header bytes (width u32, height u32, time f64, little-endian) and then
/// width x height RGBA.
#[tauri::command]
pub async fn video_frame(
    id: u32,
    seconds: f64,
    max_width: u32,
    app: AppHandle,
) -> Result<Response, String> {
    spawn_blocking(move || frame_bytes(&app, id, seconds, max_width).map(Response::new))
        .await
        .map_err(|e| e.to_string())?
}

/// The picture bytes both routes send (see `video_frame`).
fn frame_bytes(app: &AppHandle, id: u32, seconds: f64, max_width: u32) -> Result<Vec<u8>, String> {
    let reader = reader_for(app, id)?;
    let f = reader.frame_at(seconds, max_width.clamp(16, 4096))?;
    let mut out = Vec::with_capacity(16 + f.rgba.len());
    out.extend_from_slice(&f.width.to_le_bytes());
    out.extend_from_slice(&f.height.to_le_bytes());
    out.extend_from_slice(&f.time.to_le_bytes());
    out.extend_from_slice(&f.rgba);
    Ok(out)
}

/// Name of the picture route that skips the command layer (`altvideo` in the web view).
pub const FRAME_SCHEME: &str = "altvideo";

/// Reads `id`, `t` and `w` from a picture request's query: `altvideo://localhost/frame?id=1&t=2.5&w=640`.
pub fn parse_frame_query(query: &str) -> Option<(u32, f64, u32)> {
    let (mut id, mut t, mut w) = (None, None, None);
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        match k {
            "id" => id = v.parse::<u32>().ok(),
            "t" => t = v.parse::<f64>().ok().filter(|t| t.is_finite()),
            "w" => w = v.parse::<u32>().ok(),
            _ => {}
        }
    }
    Some((id?, t?, w?))
}

/// Answers one picture request on the `altvideo` scheme. Same bytes as `video_frame`, but the web
/// view fetches them directly, without the command routing and permission layer. Nothing leaves
/// the computer: the request is answered inside the app.
pub fn serve_frame(
    app: AppHandle,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let query = request.uri().query().unwrap_or("").to_string();
    // The work runs on its own; the handle is not needed.
    drop(spawn_blocking(move || {
        let built = parse_frame_query(&query)
            .ok_or_else(|| "Bad picture request.".to_string())
            .and_then(|(id, t, w)| frame_bytes(&app, id, t, w));
        let response = match built {
            Ok(bytes) => tauri::http::Response::builder()
                .status(200)
                .header("Content-Type", "application/octet-stream")
                .header("Access-Control-Allow-Origin", "*")
                .header("Cache-Control", "no-store")
                .body(bytes),
            Err(e) => tauri::http::Response::builder()
                .status(500)
                .header("Content-Type", "text/plain; charset=utf-8")
                .header("Access-Control-Allow-Origin", "*")
                .body(e.into_bytes()),
        };
        responder.respond(
            response.unwrap_or_else(|_| tauri::http::Response::new(b"Could not answer.".to_vec())),
        );
    }));
}

/// How long pictures have taken for an open video.
#[tauri::command]
pub fn video_stats(id: u32, app: AppHandle) -> Result<VideoStats, String> {
    let reader = reader_for(&app, id)?;
    let s = reader.stats();
    Ok(VideoStats {
        frames: s.frames,
        slow: s.slow,
        average_ms: s.average_ms(),
        max_ms: s.max_ms,
        hardware: reader.hardware(),
        seeks: s.seeks,
        seek_ms: mean(s.seek_ms, s.seeks),
        reads: s.reads,
        read_frames: mean(s.read_frames as f64, s.reads),
        read_ms: mean(s.read_ms, s.reads),
        scale_ms: mean(s.scale_ms, s.seeks + s.reads),
    })
}

fn mean(total: f64, n: u64) -> f64 {
    if n == 0 {
        0.0
    } else {
        total / n as f64
    }
}

/// Whether videos opened from now on ask for a hardware decoder first.
#[tauri::command]
pub fn video_set_hardware(on: bool) {
    altered_os_video::set_prefer_hardware(on);
}

/// Whether videos opened from now on try the built-in decoder first. Off unless Settings turns it
/// on; a file it cannot read still opens with the system decoder.
/// The file the playback log is written to, in the settings folder.
fn video_log_file(app: &AppHandle) -> Result<PathBuf, String> {
    let sys = crate::paths::SystemDirs::from_tauri(app);
    Ok(crate::paths::config_dir(&sys)?.join("video-playback.log"))
}

/// Where the playback log is (it may not exist yet).
#[tauri::command]
pub fn video_log_path(app: AppHandle) -> Result<String, String> {
    Ok(video_log_file(&app)?.to_string_lossy().into_owned())
}

/// Turns the playback log on or off. Turning it on starts a fresh file. The log stays on this computer.
#[tauri::command]
pub fn video_set_log(on: bool, app: AppHandle) -> Result<(), String> {
    if !on {
        return altered_os_video::set_log(None);
    }
    let path = video_log_file(&app)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(&path);
    altered_os_video::set_log(Some(&path))
}

/// Lines the page measured for pictures (get, paint, gap), added to the playback log when it is on.
#[tauri::command]
pub fn video_log_page(lines: Vec<String>) {
    altered_os_video::log_page(&lines);
}

#[tauri::command]
pub fn video_set_built_in(on: bool) {
    altered_os_video::set_prefer_built_in(on);
}

/// Whether this build has the built-in video decoder at all.
#[tauri::command]
pub fn video_built_in_available() -> bool {
    altered_os_video::BUILT_IN
}

/// Lets go of a video. Letting go waits for the decoder's thread, so it happens off the
/// window's thread.
#[tauri::command]
pub async fn video_close(id: u32, app: AppHandle) {
    let _ = spawn_blocking(move || {
        let gone = app
            .state::<Videos>()
            .open
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&id));
        drop(gone);
    })
    .await;
}

#[cfg(test)]
mod frame_query_tests {
    use super::parse_frame_query;

    #[test]
    fn reads_a_picture_request() {
        assert_eq!(parse_frame_query("id=3&t=12.5&w=640"), Some((3, 12.5, 640)));
        assert_eq!(parse_frame_query("w=320&id=1&t=0"), Some((1, 0.0, 320)));
    }

    #[test]
    fn refuses_a_broken_one() {
        assert_eq!(parse_frame_query(""), None);
        assert_eq!(parse_frame_query("id=1&t=abc&w=3"), None);
        assert_eq!(parse_frame_query("id=1&t=NaN&w=3"), None);
        assert_eq!(parse_frame_query("id=1&w=3"), None);
        assert_eq!(parse_frame_query("id=x&t=1&w=3"), None);
    }
}
