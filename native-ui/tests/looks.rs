// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Audio FX and Sound Types panels: what they put in a Voice Chain leaves the rest of it alone.

use aae_native_ui::multitrack::{Levels, Slot};
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// A chain with a plug-in in the fifth slot, set up in its own window.
fn session() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.selected_clip = None;
    v.selected_track = Some(0);
    v.tracks[0].chain = vec![Slot {
        effect: "vst3:warm".into(),
        state: Some("knobs".into()),
        data: Some("room".into()),
        at: Some(4),
        ..Default::default()
    }];
    v.tracks[0].levels = Levels {
        input_db: -3.0,
        ..Default::default()
    };
    v
}

fn plug(v: &View) -> Slot {
    let c = &v.tracks[0].chain;
    c.iter().find(|s| s.effect == "vst3:warm").unwrap().clone()
}

#[test]
fn a_plug_in_keeps_its_settings_when_a_look_goes_beside_it() {
    let mut v = session();
    let was = plug(&v);
    v.small_act("audio-fx", "look:level/2", W, H);
    assert!(v.tracks[0].chain.len() > 1, "{:?}", v.tracks[0].chain);
    assert_eq!(plug(&v), was);
    assert_eq!(v.tracks[0].levels.input_db, -3.0);
    // A few quick choices are one step, named after the panel.
    v.small_act("audio-fx", "look:polish/3", W, H);
    let h = v.history.snapshot();
    assert_eq!(h.undo_label.as_deref(), Some("Audio FX"));
    v.undo();
    assert_eq!(v.tracks[0].chain.len(), 1);
    assert_eq!(v.history.snapshot().undo_label, None);
    v.small_act("sound-types", "kind:music", W, H);
    assert_eq!(plug(&v), was);
    v.small_act("sound-types", "remove:", W, H);
    assert_eq!(v.tracks[0].chain, [was]);
}

#[test]
fn the_panels_work_from_the_mixer_too() {
    let mut v = session();
    v.scene = Scene::Mixer;
    assert_eq!(v.looks_aim().map(|a| a.track), Some(0));
}

#[cfg(feature = "media")]
#[test]
fn the_wheel_over_a_fader_writes_into_a_take() {
    use aae_native_ui::mixer::Who;
    let mut v = View::demo(Scene::Multitrack);
    v.new_session("Show").unwrap();
    v.add_track();
    v.scene = Scene::Mixer;
    v.tracks[0].row.auto = "touch".into();
    v.playhead = 1.0;
    v.playing = true;
    v.tick(0.0);
    let editor = aae_native_ui::shell::layout(W, H).editor;
    let at = v
        .mixer_places(editor, Who::Track(0))
        .unwrap()
        .fader
        .center();
    let was = v.history.snapshot().entries.len();
    v.wheel(W, H, at, 1.0);
    v.playhead = 1.5;
    v.wheel(W, H, at, 1.0);
    let h = v.history.snapshot();
    assert_eq!(h.entries.len(), was, "a step: {:?}", h.undo_label);
    v.playing = false;
    v.tick(0.0);
    let label = v.history.snapshot().undo_label;
    assert_eq!(label.as_deref(), Some("Record Automation"));
}
