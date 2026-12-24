// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Dragging the playhead along a ruler, with and without sound.

use aae_native_ui::shell::{layout, Scene, View};

fn drag(v: &mut View) -> (bool, f32) {
    let (w, h) = (1600.0, 900.0);
    let l = layout(w, h);
    let y = l.editor.min.y + 85.0;
    v.click(w, h, egui::pos2(l.editor.min.x + 500.0, y));
    let started = v.playing;
    v.pointer_dragged(w, h, egui::pos2(l.editor.min.x + 700.0, y));
    let at = v.playhead;
    v.released();
    (started, at)
}

#[test]
fn a_ruler_drag_plays_only_when_the_setting_is_on() {
    let mut v = View::demo(Scene::Multitrack);
    let (started, at) = drag(&mut v);
    assert!(!started && !v.playing);
    assert_eq!(v.playhead, at);

    let mut v = View::demo(Scene::Multitrack);
    v.scrub_audio = true;
    let (started, at) = drag(&mut v);
    assert!(started, "the sound starts with the drag");
    assert!(!v.playing, "and stops when the button is let go");
    assert_eq!(v.playhead, at);
}
