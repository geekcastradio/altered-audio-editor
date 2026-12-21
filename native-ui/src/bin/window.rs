// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native interface in a window: the same drawing as the pictures, live. Built with
//! `--features window`. It is a preview of the native interface for checking panels on a real
//! screen; it opens no session and plays no sound yet.
//!
//! Keys: `W` shows the Waveform editor, `M` the Multitrack editor, `X` the Mixer, `E` the empty workspace, `Esc` closes the window.

use aae_native_ui::{shell, shell::Scene, theme};

struct App {
    scene: Scene,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(egui::Key::W)) {
            self.scene = Scene::Waveform;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::M)) {
            self.scene = Scene::Multitrack;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::X)) {
            self.scene = Scene::Mixer;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::E)) {
            self.scene = Scene::Empty;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let size = ctx.content_rect().size();
        shell::draw(&ctx, size.x, size.y, self.scene);
    }
}

fn main() -> eframe::Result {
    let scene = if std::env::args().any(|a| a == "--empty") {
        Scene::Empty
    } else {
        Scene::Waveform
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Altered Audio Editor (native interface preview)")
            .with_inner_size([1600.0, 900.0])
            .with_min_inner_size([1000.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Altered Audio Editor (native)",
        options,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            Ok(Box::new(App { scene }))
        }),
    )
}
