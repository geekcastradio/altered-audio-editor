// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Hybrid step A1b spike: the airspace prototype inside a real Tauri window. The page is the
//! same as in `native-airspace-spike`. The native surface is a winit child window parented to
//! the Tauri window, drawn by wgpu on its own thread. Windows only; elsewhere it only opens
//! the page.

#[cfg(windows)]
mod native;

struct Link {
    #[cfg(windows)]
    tx: std::sync::Mutex<Option<native::Proxy>>,
}

#[tauri::command]
fn page(msg: String, link: tauri::State<'_, Link>) {
    #[cfg(windows)]
    if let Ok(g) = link.tx.lock() {
        if let Some(p) = g.as_ref() {
            p.send(msg);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (msg, link);
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Link {
            #[cfg(windows)]
            tx: std::sync::Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![page])
        .setup(|app| {
            #[cfg(windows)]
            {
                use tauri::Manager;
                let view = app.get_webview_window("main").expect("main window");
                let proxy = native::start(view);
                let link = app.state::<Link>();
                let mut guard = link.tx.lock().expect("link lock");
                *guard = Some(proxy);
                drop(guard);
            }
            #[cfg(not(windows))]
            let _ = app;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the spike");
}
