// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The tools over the Multitrack lanes: the Razor, slipping, selecting time, the box, copies with
//! Alt, several clips over tracks, the space between clips, and bending a fade.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::lane_tools::{MOVE, RAZOR, SLIP, TIME};
use aae_native_ui::multitrack::HEADER_W;
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, vec2, CursorIcon, Pos2};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Three tracks. The first has a clip from 1 to 5 seconds and one from 7 to 9, cut from 10 seconds
/// of sound; the second has one from 1 to 5; the third is empty.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm: Vec<f32> = (0..480_000)
        .flat_map(|i| [(i as f32 * 0.05).sin() * 0.2; 2])
        .collect();
    let wave = wave_data("talk", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "talk".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    let mut a = v.tracks[0].clips[0].clone();
    (a.start, a.offset, a.length) = (1.0, 2.0, 4.0);
    let mut b = a.clone();
    (b.start, b.offset, b.length) = (7.0, 6.0, 2.0);
    let mut empty = v.tracks[0].clone();
    empty.clips.clear();
    let mut second = empty.clone();
    second.clips = vec![a.clone()];
    v.tracks[0].clips = vec![a, b];
    v.tracks.truncate(1);
    v.tracks.push(second);
    v.tracks.push(empty);
    v.choices.snap = false;
    v.choices.crossfade = false;
    v.selected_clip = None;
    v.playhead = 0.0;
    v
}

/// The middle of track `i`'s lane at `t` seconds, away from the lines and handles.
fn spot(v: &View, i: usize, t: f32) -> Pos2 {
    let rect = layout(W, H).editor;
    let tl = v.timeline();
    let place = aae_native_ui::rows::places(&v.tracks, &v.master.buses)[i];
    pos2(
        tl.x(rect.min.x + HEADER_W, t),
        rect.min.y + 96.0 + tl.head + place.top + 60.0,
    )
}

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, from);
    v.pointer_dragged(W, H, from + (to - from) * 0.5);
    v.pointer_dragged(W, H, to);
    v.released();
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.03
}

fn done(v: &View) -> String {
    v.history.snapshot().undo_label.unwrap_or_default()
}

fn starts(v: &View, i: usize) -> Vec<f32> {
    v.tracks[i].clips.iter().map(|c| c.start).collect()
}

#[test]
fn a_click_moves_nothing_even_near_a_snap_target() {
    let mut v = view();
    v.choices.snap = true;
    v.playhead = 1.1;
    for x in [1.02, 3.0, 4.97] {
        let at = spot(&v, 0, x);
        drag(&mut v, at, at + vec2(1.0, 0.0));
        assert_eq!(starts(&v, 0), [1.0, 7.0]);
        assert_eq!(v.tracks[0].clips[0].length, 4.0);
    }
}

#[test]
fn the_razor_cuts_one_clip_or_all() {
    let mut v = view();
    v.tool = RAZOR;
    let at = spot(&v, 0, 3.0);
    v.click(W, H, at);
    v.released();
    assert_eq!(v.tracks[0].clips.len(), 3);
    assert_eq!(v.tracks[1].clips.len(), 1);
    assert!(near(v.tracks[0].clips[1].start, 3.0));
    assert!(near(v.tracks[0].clips[1].offset, 4.0));
    assert_eq!(done(&v), "Razor Split");
    v.undo();
    v.shift = true;
    v.click(W, H, at);
    v.released();
    v.shift = false;
    assert_eq!(done(&v), "Split All Tracks");
    assert_eq!((v.tracks[0].clips.len(), v.tracks[1].clips.len()), (3, 2));
    assert_eq!(v.pointer_shape(W, H, at), Some(CursorIcon::Crosshair));
}

#[test]
fn slipping_moves_the_sound_and_not_the_clip() {
    let mut v = view();
    v.tool = SLIP;
    let (from, to) = (spot(&v, 0, 3.0), spot(&v, 0, 4.0));
    drag(&mut v, from, to);
    let k = &v.tracks[0].clips[0];
    assert!((k.start, k.length) == (1.0, 4.0) && near(k.offset, 1.0));
    assert_eq!(done(&v), "Slip Clip");
    // Never past the start of the file.
    let to = spot(&v, 0, 8.0);
    drag(&mut v, from, to);
    assert_eq!(v.tracks[0].clips[0].offset, 0.0);
}

#[test]
fn time_is_selected_over_clips_and_its_borders_move() {
    let mut v = view();
    v.tool = TIME;
    let (a, b, c) = (spot(&v, 0, 2.0), spot(&v, 0, 4.0), spot(&v, 0, 6.0));
    drag(&mut v, a, b);
    let (x, y) = v.mt_selection.unwrap();
    assert!(near(x, 2.0) && near(y, 4.0));
    assert_eq!(starts(&v, 0), [1.0, 7.0]);
    drag(&mut v, b, c);
    let (x, y) = v.mt_selection.unwrap();
    assert!(near(x, 2.0) && near(y, 6.0), "{x} {y}");
    let at = spot(&v, 0, 3.0);
    v.click(W, H, at);
    v.released();
    assert!(v.mt_selection.is_none() && near(v.playhead, 3.0));
}

#[test]
fn a_box_picks_clips_and_a_double_click_picks_the_space_between_two() {
    let mut v = view();
    v.tool = MOVE;
    let (from, to) = (spot(&v, 0, 5.5), spot(&v, 1, 3.0));
    v.click(W, H, from);
    v.pointer_dragged(W, H, to);
    if let Ok(dir) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(format!("{dir}/lane_box.png"), png).unwrap();
    }
    v.released();
    let mut picked = v.chosen_clips();
    picked.sort_unstable();
    assert_eq!(picked, [(0, 0), (1, 0)]);
    let at = spot(&v, 0, 6.0);
    v.click(W, H, at);
    v.released();
    assert!(v.chosen_clips().is_empty() && near(v.playhead, 6.0));
    assert!(v.lane.gap.is_none(), "one click is for the track");
    assert_eq!(v.selected_track, Some(0));
    v.click(W, H, at);
    v.double_click(W, H, at);
    v.released();
    assert!(v.lane.gap.is_some());
    v.delete_selected();
    assert_eq!(done(&v), "Close Gap");
    assert!(near(v.tracks[0].clips[1].start, 5.0));
}

#[test]
fn several_clips_go_to_other_tracks_together_and_alt_copies() {
    let mut v = view();
    v.choose_clips(&[(0, 0), (1, 0)]);
    let (from, to) = (spot(&v, 0, 3.0), spot(&v, 1, 4.0));
    drag(&mut v, from, to);
    assert_eq!(starts(&v, 0), [7.0]);
    assert!(near(starts(&v, 1)[0], 2.0) && near(starts(&v, 2)[0], 2.0));
    assert_eq!(done(&v), "Move 2 Clips");
    assert_eq!(v.chosen_clips(), [(1, 0), (2, 0)]);
    v.undo();
    assert_eq!((starts(&v, 0), starts(&v, 1)), (vec![1.0, 7.0], vec![1.0]));
    // Alt leaves the clip and drops a copy.
    v.choose_clips(&[(0, 0)]);
    let to = spot(&v, 2, 3.0);
    v.click(W, H, from);
    v.alt = true;
    v.pointer_dragged(W, H, to);
    v.released();
    v.alt = false;
    assert_eq!(done(&v), "Copy Clip", "{:?}", v.chosen);
    assert_eq!(starts(&v, 0), [1.0, 7.0]);
    assert_eq!(starts(&v, 2), [1.0]);
    assert_eq!(v.chosen_clips(), [(2, 0)]);
}

#[test]
fn the_edges_of_picked_clips_meet_the_one_that_is_dragged() {
    let mut v = view();
    v.choose_clips(&[(0, 0), (1, 0)]);
    let (from, to) = (spot(&v, 0, 5.0), spot(&v, 0, 4.0));
    drag(&mut v, from, to);
    assert_eq!(done(&v), "Trim 2 Clips");
    assert!(near(v.tracks[0].clips[0].length, 3.0));
    assert!(near(v.tracks[1].clips[0].length, 3.0));
}

#[test]
fn a_clip_dropped_over_another_is_on_top_and_takes_the_press() {
    let mut v = view();
    let (from, to) = (spot(&v, 0, 2.0), spot(&v, 0, 8.0));
    drag(&mut v, from, to);
    assert!(near(v.tracks[0].clips[1].start, 7.0), "{:?}", starts(&v, 0));
    assert_eq!(v.chosen_clips(), [(0, 1)]);
}

#[test]
fn a_fade_bends_with_the_pointer() {
    let mut v = view();
    v.tracks[0].clips[0].look.fade_in.length = 1.0;
    let rect = layout(W, H).editor;
    let top = rect.min.y + 96.0 + v.timeline().head;
    let from = pos2(spot(&v, 0, 2.0).x + 9.0, top + 24.0);
    drag(&mut v, from, from - vec2(0.0, 40.0));
    let fade = v.tracks[0].clips[0].look.fade_in;
    assert!((fade.curve - 0.5).abs() < 0.01 && near(fade.length, 1.0));
    assert_eq!(done(&v), "Fade In");
}

#[test]
fn a_drag_at_the_end_of_the_lanes_slides_them() {
    let mut v = view();
    let from = spot(&v, 0, 3.0);
    v.click(W, H, from);
    let end = pos2(layout(W, H).editor.max.x - 20.0, from.y);
    v.pointer_dragged(W, H, end);
    assert!(v.edge_scroll(W, H, end, 0.03));
    let before = v.tracks[0].clips[0].start;
    v.pointer_dragged(W, H, end);
    assert!(v.tracks[0].clips[0].start > before);
    v.released();
    assert!(!v.edge_scroll(W, H, end, 0.03));
}
