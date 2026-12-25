// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A long session with thousands of cuts is still drawn in few steps, so the window keeps up while it plays.

use aae_native_ui::shell::{draw_view, layout, Scene, View};
use egui::{vec2, Rect};
use std::time::Instant;

const W: f32 = 1920.0;
const H: f32 = 1080.0;

/// Sixteen tracks of 250 cuts each: a two hour episode.
fn busy() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    let model = v.tracks[0].clone();
    v.tracks.clear();
    for t in 0..16 {
        let mut track = model.clone();
        track.name = format!("Track {}", t + 1);
        track.origin = None;
        let clip = track.clips[0].clone();
        track.clips = (0..250)
            .map(|c| {
                let mut one = clip.clone();
                one.origin = None;
                one.start = c as f32 * 28.0 + t as f32;
                one.length = 20.0;
                one
            })
            .collect();
        v.tracks.push(track);
    }
    v.end = 7200.0;
    v
}

#[test]
fn a_busy_session_takes_few_drawing_steps() {
    let mut v = busy();
    let ctx = egui::Context::default();
    aae_native_ui::theme::install_fonts(&ctx);
    let steps = |v: &View| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(W, H))),
            ..Default::default()
        };
        let t = Instant::now();
        let out = ctx.run_ui(input, |ui| draw_view(ui.ctx(), W, H, v));
        let n = ctx.tessellate(out.shapes, out.pixels_per_point).len();
        println!("{n} steps, {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        n
    };
    // All of it in view, then a minute and a half. Each step is a call to the graphics card.
    let editor = layout(W, H).editor;
    v.mt_view.pps = editor.width() / v.end;
    assert!(steps(&v) < 400);
    v.mt_view.pps = 20.0;
    v.mt_view.start = 3000.0;
    assert!(steps(&v) < 400);
    // The other editors, of the same session.
    for scene in [Scene::Mixer, Scene::Waveform] {
        let mut v = busy();
        v.scene = scene;
        assert!(steps(&v) < 400);
    }
}
