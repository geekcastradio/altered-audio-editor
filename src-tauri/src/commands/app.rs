// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

use serde::Serialize;

use crate::session::{Document, Session};

/// The system's folders as the window names them.
pub fn system_dirs(app: &tauri::AppHandle) -> crate::paths::SystemDirs {
    use tauri::Manager;
    let p = app.path();
    crate::paths::SystemDirs {
        config: p.config_dir().ok(),
        app_config: p.app_config_dir().ok(),
        app_data: p.app_data_dir().ok(),
        documents: p.document_dir().ok(),
    }
}

/// Basic facts about the running core, shown in the status bar.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub session_schema_version: u32,
}

/// Builds the app info without needing a running Tauri app.
pub fn current_app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        session_schema_version: Session::CURRENT_VERSION,
    }
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    current_app_info()
}

/// Files the app was started with (File Explorer's Open or Open with),
/// handed to the interface once, when it is ready.
#[derive(Default)]
pub struct LaunchPaths(pub std::sync::Mutex<Vec<String>>);

/// Set once the interface has asked for the launch paths. Files the system hands over before that
/// (macOS tells a running or starting app about a Finder "Open With" after it has started) wait in
/// `LaunchPaths`; after it they go straight to the window.
#[derive(Default)]
pub struct LaunchTaken(pub std::sync::atomic::AtomicBool);

/// The existing files among `urls` (what macOS hands over for Finder's Open With), as paths.
pub fn file_urls(urls: &[url::Url]) -> Vec<String> {
    urls.iter()
        .filter(|u| u.scheme() == "file")
        .filter_map(|u| u.to_file_path().ok())
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// Gives files the system asked the app to open to the interface: held for its first request when
/// it has not made one yet, else sent to the window, which comes to the front.
pub fn deliver_opened(app: &tauri::AppHandle, paths: Vec<String>) {
    use crate::events::EventSinkExt;
    use std::sync::atomic::Ordering;
    use tauri::Manager;
    if paths.is_empty() {
        return;
    }
    if !app.state::<LaunchTaken>().0.load(Ordering::SeqCst) {
        app.state::<LaunchPaths>()
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(paths);
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    let _ = app.emit_event("open-paths", paths);
}

/// The arguments that name existing files, relative ones taken from `cwd`.
pub fn file_args<I: IntoIterator<Item = String>>(args: I, cwd: &std::path::Path) -> Vec<String> {
    args.into_iter()
        .filter(|a| !a.starts_with('-'))
        .map(|a| cwd.join(a))
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// The files the app was started with; empty after the first call.
#[tauri::command]
pub fn launch_paths(
    state: tauri::State<'_, LaunchPaths>,
    taken: tauri::State<'_, LaunchTaken>,
) -> Vec<String> {
    // Marked inside the lock, so a file arriving now is either in this list or sent to the window.
    let mut held = state.0.lock().unwrap_or_else(|e| e.into_inner());
    taken.0.store(true, std::sync::atomic::Ordering::SeqCst);
    std::mem::take(&mut *held)
}

/// The interface reports its own startup stages (mounted, first paint) so the log covers the whole launch.
#[tauri::command]
pub fn startup_mark(stage: String) {
    crate::startup::mark(&format!("ui: {stage}"));
}

/// The startup timing log so far, one line per stage.
#[tauri::command]
pub fn startup_timing() -> String {
    crate::startup::text()
}

/// Free space, in bytes, on the drive that holds `path` (or the Documents folder when none is given).
/// None when the drive cannot be asked, so the status bar just leaves the figure out.
#[tauri::command]
pub fn disk_free(app: tauri::AppHandle, path: Option<String>) -> Option<u64> {
    use tauri::Manager;
    let mut dir = path
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| app.path().document_dir().ok())?;
    // A file or a folder that is gone still lives on some drive: walk up to one that exists.
    while !dir.is_dir() {
        if !dir.pop() {
            return None;
        }
    }
    fs4::available_space(&dir).ok()
}

/// Minimizes the main window. Called from Window > Minimize.
#[tauri::command]
pub fn app_minimize(window: tauri::WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

/// Quits the app. Called from File > Exit.
#[tauri::command]
pub fn app_exit(app: tauri::AppHandle) {
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_package_version_and_schema_version() {
        let info = current_app_info();
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.session_schema_version, Session::CURRENT_VERSION);
    }

    #[test]
    fn only_arguments_naming_existing_files_are_taken() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Show.altaudio"), b"x").unwrap();
        let got = file_args(
            ["Show.altaudio", "--flag", "missing.altaudio"].map(String::from),
            dir.path(),
        );
        assert_eq!(got.len(), 1);
        assert!(got[0].ends_with("Show.altaudio"));
    }

    #[test]
    fn finder_urls_become_existing_paths() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("My Show.mp3");
        std::fs::write(&file, "x").unwrap();
        let urls = [
            url::Url::from_file_path(&file).unwrap(),
            url::Url::from_file_path(d.path().join("gone.mp3")).unwrap(),
            url::Url::parse("https://example.com/a.mp3").unwrap(),
        ];
        assert_eq!(file_urls(&urls), [file.to_string_lossy().into_owned()]);
    }

    #[test]
    fn launch_paths_are_handed_over_once() {
        let state = LaunchPaths(std::sync::Mutex::new(vec!["a".into()]));
        assert_eq!(std::mem::take(&mut *state.0.lock().unwrap()), ["a"]);
        assert!(state.0.lock().unwrap().is_empty());
    }

    #[test]
    fn serializes_as_camel_case_for_the_frontend() {
        let json = serde_json::to_value(current_app_info()).unwrap();
        assert!(json.get("sessionSchemaVersion").is_some());
    }
}

/// Sets the window title, for example "Ep 440 * - Altered Audio Editor".
#[tauri::command]
pub fn app_set_title(app: tauri::AppHandle, title: String) -> Result<(), String> {
    use tauri::Manager;
    match app.get_webview_window("main") {
        Some(w) => w.set_title(&title).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// How long the splash window stays up at least, so a fast start does not flash it.
const SPLASH_MIN_MS: u64 = 900;

static SPLASH_OPENED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Opens the small loading window. The main window starts hidden while it loads and puts
/// itself back where it was, so without this the person sees nothing for a moment.
pub fn open_splash(app: &tauri::AppHandle) {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    let _ = SPLASH_OPENED.set(std::time::Instant::now());
    let built = WebviewWindowBuilder::new(app, "splash", WebviewUrl::App("splash.html".into()))
        .title("Altered Audio Editor")
        .inner_size(480.0, 260.0)
        .decorations(false)
        .resizable(false)
        .center()
        .always_on_top(true)
        .skip_taskbar(true)
        .background_color(tauri::window::Color(20, 20, 22, 255))
        .build();
    if built.is_err() {
        crate::startup::mark("splash window could not open");
    }
}

/// Closes the loading window once the main window is showing, after the minimum time.
fn close_splash_after_minimum(app: tauri::AppHandle) {
    use tauri::Manager;
    let shown = SPLASH_OPENED
        .get()
        .map_or(0, |t| t.elapsed().as_millis() as u64);
    let wait = SPLASH_MIN_MS.saturating_sub(shown);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if let Some(w) = app.get_webview_window("splash") {
            let _ = w.close();
        }
    });
}

/// The interface calls this right after it shows the main window.
#[tauri::command]
pub fn splash_close(app: tauri::AppHandle) {
    close_splash_after_minimum(app);
}

/// Closes the splash on the same timer the main window uses to show itself if the interface never does.
pub fn splash_close_now(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("splash") {
        let _ = w.close();
    }
}
