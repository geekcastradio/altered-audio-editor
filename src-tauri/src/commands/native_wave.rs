// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Commands for the native Waveform surface. Off the Windows build they do nothing
//! and say so, and the page keeps drawing the waveform itself.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Deserialize;
use tauri::AppHandle;
#[cfg(windows)]
use tauri::Manager;

use crate::native_wave::WaveView;

/// What the page sends for each draw, in CSS pixels of the lane box.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneArgs {
    pub path: PathBuf,
    pub stream: Option<u32>,
    pub frames_per_px: f64,
    pub scroll: f64,
    pub width: usize,
    pub channels: usize,
    pub amp: f32,
    pub selection: Option<(f32, f32)>,
    pub playhead: Option<f32>,
    pub bg: [f32; 4],
    pub wave: [f32; 4],
    pub selection_color: [f32; 4],
    pub playhead_color: [f32; 4],
    pub grid: [f32; 4],
}

impl SceneArgs {
    pub fn view(&self) -> WaveView {
        WaveView {
            frames_per_px: self.frames_per_px,
            scroll: self.scroll,
            width: self.width.min(16_384),
            channels: self.channels.clamp(1, 64),
            amp: self.amp.clamp(0.01, 1000.0),
        }
    }
}

/// The way to the surface thread, made on first use.
#[derive(Default)]
pub struct NativeWave {
    #[cfg(windows)]
    proxy: Mutex<Option<crate::native_wave_surface::Proxy>>,
    #[cfg(not(windows))]
    _none: Mutex<()>,
}

/// Whether this build has a native surface at all.
#[tauri::command]
pub fn native_wave_available() -> bool {
    cfg!(windows)
}

/// Starts the surface if it is not running. False when it cannot run here.
#[tauri::command]
pub fn native_wave_start(app: AppHandle, state: tauri::State<'_, NativeWave>) -> bool {
    #[cfg(windows)]
    {
        let mut guard = state.proxy.lock().expect("native wave lock");
        if guard.is_none() {
            let Some(view) = app.get_webview_window("main") else {
                return false;
            };
            *guard = crate::native_wave_surface::start(view);
        }
        guard.is_some()
    }
    #[cfg(not(windows))]
    {
        let _ = (&app, &state);
        false
    }
}

/// Where the lane box is on the page, and the page's scale.
#[tauri::command]
pub fn native_wave_rect(
    state: tauri::State<'_, NativeWave>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    dpr: f64,
) {
    #[cfg(windows)]
    if let Some(p) = state.proxy.lock().expect("native wave lock").as_ref() {
        p.rect(x, y, w.max(1.0), h.max(1.0), dpr.clamp(0.25, 8.0));
    }
    #[cfg(not(windows))]
    let _ = (&state, x, y, w, h, dpr);
}

/// What to draw now.
#[tauri::command]
pub fn native_wave_scene(state: tauri::State<'_, NativeWave>, scene: SceneArgs) {
    #[cfg(windows)]
    if let Some(p) = state.proxy.lock().expect("native wave lock").as_ref() {
        p.scene(crate::native_wave_surface::Scene {
            view: scene.view(),
            path: scene.path,
            stream: scene.stream,
            selection: scene.selection,
            playhead: scene.playhead,
            bg: scene.bg,
            wave: scene.wave,
            selection_color: scene.selection_color,
            playhead_color: scene.playhead_color,
            grid: scene.grid,
        });
    }
    #[cfg(not(windows))]
    let _ = (&state, scene);
}

/// Shows or hides the surface (hidden while a menu, dialog or floating panel is open).
#[tauri::command]
pub fn native_wave_visible(state: tauri::State<'_, NativeWave>, visible: bool) {
    #[cfg(windows)]
    if let Some(p) = state.proxy.lock().expect("native wave lock").as_ref() {
        p.visible(visible);
    }
    #[cfg(not(windows))]
    let _ = (&state, visible);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_view_is_kept_in_range() {
        let s = SceneArgs {
            path: PathBuf::from("a.wav"),
            stream: None,
            frames_per_px: 64.0,
            scroll: 0.0,
            width: 100_000,
            channels: 0,
            amp: 0.0,
            selection: None,
            playhead: None,
            bg: [0.0; 4],
            wave: [0.0; 4],
            selection_color: [0.0; 4],
            playhead_color: [0.0; 4],
            grid: [0.0; 4],
        };
        let v = s.view();
        assert_eq!(v.width, 16_384);
        assert_eq!(v.channels, 1);
        assert!(v.amp > 0.0);
    }
}
