// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Pressing, dragging and turning the wheel in the Waveform editor, and the wheel over the
//! Multitrack.
#![cfg(feature = "media")]

use aae_native_ui::multitrack::HEADER_W;
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, CursorIcon, Pos2};
use std::sync::Arc;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Ten seconds of a file, all in view.
fn view() -> View {
    let mut v = View::demo(Scene::Waveform);
    v.size = (W, H);
    let pcm: Vec<f32> = (0..480_000)
        .flat_map(|i| [(i as f32 * 0.05).sin() * 0.2; 2])
        .collect();
    let wave = wave_data("talk", &pcm, 48_000, 2);
    v.wave = Arc::new(wave);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(pcm), 48_000);
    v
}

/// The pixel at `t` seconds, `down` pixels under the top of the lanes.
fn at(t: f32, down: f32) -> Pos2 {
    let e = layout(W, H).editor;
    let wide = (e.max.x - 46.0 - e.min.x - 1.0).floor();
    pos2(e.min.x + 1.0 + t / 10.0 * wide, e.min.y + 72.0 + down)
}

fn seconds(v: &View) -> (f32, f32) {
    let (a, b) = v.selection.expect("a selection");
    ((a / 48_000.0) as f32, (b / 48_000.0) as f32)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.02
}

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, from);
    v.pointer_dragged(W, H, to);
    v.released();
}

#[test]
fn a_drag_selects_a_border_moves_and_shift_reaches_further() {
    let mut v = view();
    drag(&mut v, at(6.0, 100.0), at(4.0, 100.0));
    let (a, b) = seconds(&v);
    assert!(near(a, 4.0) && near(b, 6.0), "{a} {b}");
    assert!(near(v.playhead, 4.0), "the playhead is where it starts");
    assert_eq!(
        v.pointer_shape(W, H, at(6.0, 100.0)),
        Some(CursorIcon::ResizeHorizontal)
    );
    // A border picked up and let go changes nothing; dragged, the other one stays.
    v.click(W, H, at(6.0, 100.0));
    v.released();
    assert!(near(seconds(&v).1, 6.0));
    drag(&mut v, at(6.0, 100.0), at(7.0, 100.0));
    let (a, b) = seconds(&v);
    assert!(near(a, 4.0) && near(b, 7.0), "{a} {b}");
    v.shift = true;
    v.click(W, H, at(9.0, 100.0));
    v.released();
    v.shift = false;
    assert!(near(seconds(&v).1, 9.0));
    v.click(W, H, at(2.0, 100.0));
    v.released();
    assert!(v.selection.is_none() && near(v.playhead, 2.0));
}

#[test]
fn the_wheel_zooms_and_the_view_slides() {
    let mut v = view();
    v.wheel(W, H, at(5.0, 100.0), 1.0);
    let (_, one) = v.zoom.expect("closer");
    assert!((480_000.0 / 1009.0 / one - 1.25).abs() < 0.05);
    for _ in 0..4 {
        v.wheel(W, H, at(5.0, 100.0), 1.0);
    }
    let (from, spp) = v.zoom.unwrap();
    // The hand at the top of the ruler, the middle button and the scroll bar.
    let hand = at(5.0, -20.0);
    drag(&mut v, hand, hand - egui::vec2(100.0, 0.0));
    let (to, _) = v.zoom.unwrap();
    assert!((to - from - 100.0 * spp).abs() < spp, "{from} {to}");
    v.middle_pressed(W, H, at(5.0, 100.0));
    v.middle_dragged(at(5.0, 100.0) + egui::vec2(100.0, 0.0));
    v.middle_released();
    assert!((v.zoom.unwrap().0 - from).abs() < 2.0 * spp);
    let bar = pos2(at(9.5, 0.0).x, layout(W, H).editor.max.y - 40.0);
    v.click(W, H, bar);
    v.released();
    let (end, spp) = v.zoom.unwrap();
    assert!(end > 280_000.0, "{end} {spp}");
}

#[test]
fn small_turns_of_the_wheel_make_whole_notches() {
    let mut v = view();
    let parts: Vec<i32> = [0.25; 9].iter().map(|x| v.notches(*x)).collect();
    assert_eq!(parts.iter().sum::<i32>(), 2);
    assert_eq!(v.notches(-1.0), -1, "turning back starts over");
    assert_eq!(v.notches(3.0), 3);
}

#[test]
fn over_the_headers_the_wheel_sizes_the_tracks_as_one_step() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    let e = layout(W, H).editor;
    let head = pos2(e.min.x + 60.0, e.min.y + 140.0);
    let was = v.tracks[0].row.height;
    v.wheel(W, H, head, 1.0);
    v.wheel(W, H, head, 1.0);
    let now = v.tracks[1].row.height;
    assert!(now > was * 1.2, "{was} {now}");
    assert_eq!(v.tracks[0].row.height, now);
    v.undo();
    assert_eq!(v.tracks[0].row.height, was);
    // Alt over a lane: only that track.
    let lane = pos2(e.min.x + HEADER_W + 300.0, e.min.y + 140.0);
    v.alt = true;
    v.wheel(W, H, lane, 1.0);
    v.alt = false;
    assert!(v.tracks[0].row.height > was && v.tracks[1].row.height == was);
    // Ctrl over a lane zooms in time.
    let pps = v.mt_view.pps;
    v.ctrl = true;
    v.wheel(W, H, lane, 1.0);
    assert!(v.mt_view.pps > pps * 1.2);
}
