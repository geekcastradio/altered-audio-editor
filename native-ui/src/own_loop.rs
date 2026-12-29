// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The window's event loop, run here and not inside eframe, for one reason: only the loop can make
//! pointers from pictures (`pointers::Own`). The system then draws them, so they keep up with the
//! hand however busy the window is.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use eframe::UserEvent;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{CustomCursor, Window, WindowId};

use crate::pointers::{Own, OWN};

/// The sizes the pictures are made in. The nearest to the screen's scale is used.
const SCALES: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 3.0];

static MADE: OnceLock<Vec<CustomCursor>> = OnceLock::new();
/// One of the program's own pointers is shown now.
static SHOWN: AtomicBool = AtomicBool::new(false);
static ERROR: Mutex<String> = Mutex::new(String::new());

/// Keeps the last error eframe logs: with a loop of our own it has no other way to say why there is
/// no window.
struct LastError;

impl log::Log for LastError {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Error
    }

    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) && r.target().starts_with("eframe") {
            if let Ok(mut e) = ERROR.lock() {
                *e = r.args().to_string();
            }
        }
    }

    fn flush(&self) {}
}

pub fn last_error() -> String {
    let said = ERROR.lock().map(|e| e.clone()).unwrap_or_default();
    match said.is_empty() {
        true => "no window could be opened".into(),
        false => said,
    }
}

struct Loop<'a>(eframe::EframeWinitApplication<'a>);

fn make(event_loop: &ActiveEventLoop) -> Vec<CustomCursor> {
    let mut all = Vec::new();
    for own in OWN {
        for scale in SCALES {
            let (rgba, side, (x, y)) = own.picture(scale);
            match CustomCursor::from_rgba(rgba, side, side, x, y) {
                Ok(c) => all.push(event_loop.create_custom_cursor(c)),
                Err(e) => {
                    eprintln!("The pointers could not be made: {e}");
                    return Vec::new();
                }
            }
        }
    }
    all
}

impl ApplicationHandler<UserEvent> for Loop<'_> {
    fn resumed(&mut self, l: &ActiveEventLoop) {
        MADE.get_or_init(|| make(l));
        self.0.resumed(l);
    }

    fn window_event(&mut self, l: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        self.0.window_event(l, id, e);
    }

    fn new_events(&mut self, l: &ActiveEventLoop, cause: StartCause) {
        self.0.new_events(l, cause);
    }

    fn user_event(&mut self, l: &ActiveEventLoop, e: UserEvent) {
        self.0.user_event(l, e);
    }

    fn device_event(&mut self, l: &ActiveEventLoop, id: DeviceId, e: DeviceEvent) {
        self.0.device_event(l, id, e);
    }

    fn about_to_wait(&mut self, l: &ActiveEventLoop) {
        self.0.about_to_wait(l);
    }

    fn suspended(&mut self, l: &ActiveEventLoop) {
        self.0.suspended(l);
    }

    fn exiting(&mut self, l: &ActiveEventLoop) {
        self.0.exiting(l);
    }

    fn memory_warning(&mut self, l: &ActiveEventLoop) {
        self.0.memory_warning(l);
    }
}

/// Opens the window and stays in it until it closes.
pub fn run(
    name: &str,
    options: eframe::NativeOptions,
    app: eframe::AppCreator<'_>,
) -> Result<(), String> {
    if log::set_logger(&LastError).is_ok() {
        log::set_max_level(log::LevelFilter::Error);
    }
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| e.to_string())?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut inner = Loop(eframe::create_native(name, options, app, &event_loop));
    event_loop.run_app(&mut inner).map_err(|e| e.to_string())
}

/// Puts `own` in place of the pointer egui has asked for. That one is set at the end of a frame
/// when it changes, so this one is set in every frame it is wanted, and once more after the first.
pub fn point(
    window: Option<&Window>,
    own: Option<Own>,
    asked: egui::CursorIcon,
    ctx: &egui::Context,
) {
    let was = SHOWN.swap(own.is_some(), Ordering::Relaxed);
    let Some(window) = window else { return };
    let Some(own) = own else {
        // egui sets nothing when what it asked for stays the same.
        let back = match asked {
            egui::CursorIcon::ResizeHorizontal => Some(winit::window::CursorIcon::EwResize),
            egui::CursorIcon::Crosshair => Some(winit::window::CursorIcon::Crosshair),
            _ => None,
        };
        if let Some(back) = back.filter(|_| was) {
            window.set_cursor(back);
        }
        return;
    };
    let scale = window.scale_factor() as f32;
    let far = |s: &f32| ((s - scale).abs() * 100.0) as u32;
    let size = (0..SCALES.len()).min_by_key(|i| far(&SCALES[*i]));
    let kind = OWN.iter().position(|o| *o == own);
    let made = MADE.get().zip(kind.zip(size));
    if let Some(c) = made.and_then(|(all, (k, s))| all.get(k * SCALES.len() + s)) {
        window.set_cursor(c.clone());
        if !was {
            ctx.request_repaint();
        }
    }
}
