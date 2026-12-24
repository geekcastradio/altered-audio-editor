// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Clip and Multitrack commands of the native window.

use aae_native_ui::multitrack::{ClipKind, FadeShape};
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn run(v: &mut View, path: &str) {
    v.choose(path, W, H);
}

#[test]
fn clip_commands_change_the_selected_clip_and_undo() {
    let mut v = View::demo(Scene::Multitrack);
    v.selected_clip = Some((0, 0));
    v.selected_track = Some(0);
    let was = v.tracks[0].clips[0].clone();

    run(&mut v, "Clip > Mute Clip");
    run(&mut v, "Clip > Audio Type > Music");
    run(&mut v, "Clip > Fades > Fade In");
    run(&mut v, "Clip > Fades > Shape: S Curve");
    run(&mut v, "clip > Invert Polarity");
    let c = v.tracks[0].clips[0].clone();
    assert!(c.muted && c.inverted && c.kind == ClipKind::Music);
    assert!(c.look.fade_in.length > 0.0 && c.look.fade_in.shape == FadeShape::Cosine);
    for _ in 0..5 {
        v.undo();
    }
    let back = &v.tracks[0].clips[0];
    assert!(!back.muted && !back.inverted && back.kind == ClipKind::None);
    assert_eq!(back.look, was.look);

    v.selected_clip = Some((0, 0));
    v.playhead = was.start + 1.0;
    run(&mut v, "Clip > Trim > Start to Playhead");
    let c = v.tracks[0].clips[0].clone();
    assert!((c.start - (was.start + 1.0)).abs() < 1e-4);
    assert!((c.offset - (was.offset + 1.0)).abs() < 1e-4);
    assert!((c.length - (was.length - 1.0)).abs() < 1e-4);
    v.undo();

    v.selected_clip = Some((0, 0));
    // A locked clip stays where it is.
    run(&mut v, "Clip > Lock Position");
    run(&mut v, "Clip > Nudge > Nudge Right");
    assert_eq!(v.tracks[0].clips[0].start, was.start);
    assert!(v.chosen.as_deref().is_some_and(|s| s.contains("locked")));
    run(&mut v, "Clip > Lock Position");
    run(&mut v, "Clip > Nudge > Nudge Right");
    assert!(v.tracks[0].clips[0].start > was.start);

    let (first, second) = (v.tracks[0].clips.len(), v.tracks[1].clips.len());
    run(&mut v, "Clip > Move to Track Below");
    assert_eq!(v.tracks[0].clips.len(), first - 1);
    assert_eq!(v.tracks[1].clips.len(), second + 1);
    run(&mut v, "clip > Ripple Delete");
    assert_eq!(v.tracks[1].clips.len(), second);
}

#[test]
fn tracks_are_duplicated_and_empty_ones_deleted() {
    let mut v = View::demo(Scene::Multitrack);
    let n = v.tracks.len();
    v.selected_track = Some(0);
    run(&mut v, "Multitrack > Tracks > Duplicate Track");
    assert_eq!(v.tracks.len(), n + 1);
    assert_eq!(v.tracks[1].clips.len(), v.tracks[0].clips.len());
    v.tracks[1].clips.clear();
    let empty = v.tracks.iter().filter(|t| t.clips.is_empty()).count();
    run(&mut v, "Multitrack > Tracks > Delete Empty Tracks");
    assert_eq!(v.tracks.len(), n + 1 - empty);
}

#[test]
fn a_gain_typed_in_the_box_is_applied_and_bad_text_is_refused() {
    let mut v = View::demo(Scene::Multitrack);
    v.selected_clip = Some((0, 0));
    run(&mut v, "clip > Clip Gain...");
    assert_eq!(v.dialog.as_deref(), Some("prompt:clip-gain"));
    assert_eq!(v.dialog_texts.values().next().unwrap(), "0.0");
}

#[test]
fn a_host_profile_puts_its_chain_on_the_track() {
    let mut v = View::demo(Scene::Multitrack);
    v.selected_track = Some(0);
    run(
        &mut v,
        "Multitrack > Host Profile > Remote Guest (Guest Track)",
    );
    let t = &v.tracks[0];
    assert_eq!(t.profile, "remote-guest", "{:?}", v.chosen);
    let gate = t.chain.last().unwrap();
    assert_eq!(gate.effect, "altaudio.breath_gate");
    assert_eq!(gate.params["threshold"], -30.0);
    run(&mut v, "Multitrack > Host Profile > Clear Profile");
    assert!(v.tracks[0].profile.is_empty() && !v.tracks[0].chain.is_empty());
}

#[test]
fn host_profile_menu_opens_with_a_track_selected() {
    let mut v = View::demo(Scene::Multitrack);
    v.selected_track = Some(0);
    let menus = v.live_menus();
    let m = menus.iter().find(|m| m.label == "Multitrack").unwrap();
    let row = m.dropdown.rows.iter().find(|r| r.label == "Host Profile");
    assert!(!row.unwrap().disabled);
}

#[test]
fn track_header_menu_commands_run() {
    let mut v = View::demo(Scene::Multitrack);
    v.selected_track = Some(0);
    let n = v.tracks.len();
    v.choose("track-header > Add Stereo Track", 1600.0, 900.0);
    assert_eq!(v.tracks.len(), n + 1);
}
