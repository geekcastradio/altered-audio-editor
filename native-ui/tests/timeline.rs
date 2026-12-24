// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Zooming and scrolling the Multitrack lanes moves what a click lands on.

use aae_native_ui::multitrack::{hit, lane_width, time_at, Hit};
use aae_native_ui::shell::{layout, Scene, View, WaveKey};

#[test]
fn the_wheel_and_keys_zoom_and_scroll() {
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    let l = layout(w, h);
    let lane = l.editor.min.x + 214.0;
    let at = egui::pos2(lane + 300.0, l.editor.min.y + 120.0);
    let held = time_at(l.editor, v.mt_view, at.x);
    v.wheel(w, h, at, 1.0);
    assert!(v.mt_view.pps > 46.875);
    assert!((time_at(l.editor, v.mt_view, at.x) - held).abs() < 1e-3);

    v.wheel_sideways(w, h, at, -200.0);
    let ruler = egui::pos2(lane + 1.0, l.editor.min.y + 80.0);
    match hit(l.editor, &v.tracks, v.mt_view, ruler) {
        Hit::Ruler(t) => assert!(t > 3.0, "{t}"),
        other => panic!("{other:?}"),
    }

    v.wave_key(w, h, WaveKey::Start);
    assert_eq!((v.mt_view.start, v.playhead), (0.0, 0.0));
    v.end = 1000.0;
    v.choose("View > Zoom > Zoom Out Full", w, h);
    assert!((v.mt_view.pps * 1000.0 - lane_width(l.editor)).abs() < 1.0);
}
