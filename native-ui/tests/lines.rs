// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Dragging the level handle and the volume line of a clip in the Multitrack.

use aae_native_ui::multitrack::HEADER_W;
use aae_native_ui::shell::{layout, Scene, View};
use egui::{pos2, Pos2};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// The first clip of the first track, and a point near its left edge and middle height.
fn setup() -> (View, Pos2, Pos2) {
    let mut v = View::demo(Scene::Multitrack);
    v.choices.volume = true;
    v.choices.pan = false;
    let tl = v.timeline();
    let rect = layout(W, H).editor;
    let k = &v.tracks[0].clips[0];
    let x = tl.x(rect.min.x + HEADER_W, k.start);
    let top = rect.min.y + 96.0 + tl.head;
    let high =
        aae_native_ui::rows::places(&v.tracks, &v.master.buses)[0].high - aae_native_ui::rows::GAP;
    let body_top = top + 15.0;
    let body_high = high - 16.0;
    // 0 dB on the line: the range runs from +6 at the top to -60 at the bottom, or as the app has it.
    let range = aae_native_ui::envelope::range_of(aae_native_ui::envelope::EnvKind::Volume);
    let zero = aae_native_ui::envelope::value_to_y(
        0.0,
        f64::from(body_top) + 2.0,
        f64::from(body_high) - 4.0,
        range,
    ) as f32;
    let line = pos2(x + 60.0, zero);
    let handle = pos2(x + 11.0, top + high - 2.0 - 10.0);
    (v, line, handle)
}

#[test]
fn dragging_the_volume_line_adds_a_point_in_one_step() {
    let (mut v, line, _) = setup();
    v.click(W, H, line);
    v.pointer_dragged(W, H, line + egui::vec2(0.0, 12.0));
    v.released();
    let points = &v.tracks[0].clips[0].more.volume;
    assert_eq!(points.len(), 1);
    assert!(points[0].1 < 0.0, "{points:?}");
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Add Volume Point")
    );
    v.undo();
    assert!(v.tracks[0].clips[0].more.volume.is_empty());
}

#[test]
fn the_handle_raises_and_lowers_the_level() {
    let (mut v, _, handle) = setup();
    let before = v.tracks[0].clips[0].look.gain_db;
    v.click(W, H, handle);
    v.pointer_dragged(W, H, handle + egui::vec2(30.0, 0.0));
    v.released();
    assert!((v.tracks[0].clips[0].look.gain_db - before - 3.0).abs() < 0.05);
    v.double_click(W, H, handle);
    assert_eq!(v.tracks[0].clips[0].look.gain_db, 0.0);
}
