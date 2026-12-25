// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Files panel's list: picking, sorting, its preview, and dragging files to the timeline.
#![cfg(feature = "media")]

use aae_native_ui::keys::Press;
use aae_native_ui::multitrack::HEADER_W;
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, vec2, Pos2};
use std::path::PathBuf;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// A new session with one empty track, and four files of 2, 4, 1 and 3 seconds.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    for (name, seconds) in [("take 10", 2), ("take 9", 4), ("bed", 1), ("intro", 3)] {
        let pcm = vec![0.1f32; seconds * 96_000];
        v.add_file(wave_data(name, &pcm, 48_000, 2));
        let last = v.files.len() - 1;
        v.files[last].path = Some(PathBuf::from(format!("/audio/{name}.wav")));
    }
    v.choose("View > Multitrack Editor", W, H);
    v.selected_track = None;
    v.add_track();
    v.choices.snap = false;
    v.pick_files(&[]);
    v
}

fn row(n: usize) -> Pos2 {
    layout(W, H).files.min + vec2(40.0, 92.0 + n as f32 * 20.0 + 10.0)
}

fn click(v: &mut View, at: Pos2) {
    v.click(W, H, at);
    v.pointer_dragged(W, H, at);
    v.released();
}

fn key(v: &mut View, key: &str, shift: bool) {
    let press = Press {
        key: key.into(),
        shift,
        ..Default::default()
    };
    v.key_pressed(&press, W, H);
}

fn picked(v: &View) -> Vec<usize> {
    let mut all = v.picked_files();
    all.sort_unstable();
    all
}

#[test]
fn files_are_picked_by_the_list_rules() {
    let mut v = view();
    click(&mut v, row(1));
    assert_eq!(picked(&v), [1]);
    v.shift = true;
    click(&mut v, row(3));
    v.shift = false;
    assert_eq!(picked(&v), [1, 2, 3]);
    v.ctrl = true;
    click(&mut v, row(2));
    v.ctrl = false;
    assert_eq!(picked(&v), [1, 3]);
    // A click on one of several, let go in place, leaves only that one.
    click(&mut v, row(3));
    assert_eq!(picked(&v), [3]);
    key(&mut v, "ArrowUp", false);
    assert_eq!(picked(&v), [2]);
    key(&mut v, "Home", true);
    assert_eq!(picked(&v), [0, 1, 2]);
    // Delete closes them, and the timeline is left alone.
    v.pick_files(&[0, 1]);
    key(&mut v, "Delete", false);
    assert_eq!(v.files.len(), 2);
    assert_eq!(v.tracks.len(), 1);
    // A box from the empty space under the rows.
    let from = row(4);
    v.click(W, H, from);
    v.pointer_dragged(W, H, row(1));
    v.released();
    assert_eq!(picked(&v), [1]);
}

#[test]
fn the_headings_sort_and_size_the_columns() {
    let mut v = view();
    let head = layout(W, H).files.min + vec2(40.0, 60.0);
    click(&mut v, head);
    let names = |v: &View| -> Vec<String> {
        let all = v.shown_files();
        all.iter().map(|i| v.files[*i].name.clone()).collect()
    };
    assert_eq!(names(&v), ["bed", "intro", "take 9", "take 10"]);
    click(&mut v, head);
    assert_eq!(names(&v)[0], "take 10");
    click(&mut v, head);
    assert_eq!(names(&v), ["take 10", "take 9", "bed", "intro"]);
}

#[test]
fn files_are_dragged_to_a_track_and_to_new_ones() {
    let mut v = view();
    let e = layout(W, H).editor;
    let lane = |t: f32, y: f32| pos2(e.min.x + HEADER_W + t * 46.875, e.min.y + y);
    v.pick_files(&[1, 0]);
    v.click(W, H, row(0));
    v.pointer_dragged(W, H, lane(1.0, 140.0));
    v.pointer_dragged(W, H, lane(2.0, 140.0));
    if let Ok(dir) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(format!("{dir}/files_drag.png"), png).unwrap();
    }
    v.released();
    // Side by side, as the setting says at first: a track each, starting together.
    assert_eq!(v.tracks.len(), 2);
    assert_eq!(v.tracks[0].clips[0].name, "take 10");
    assert_eq!(v.tracks[1].clips[0].name, "take 9");
    assert!((v.tracks[1].clips[0].start - 2.0).abs() < 0.02);
    let undo = v.history.snapshot().undo_label;
    assert_eq!(undo.as_deref(), Some("Add 2 Clips"));
    v.undo();
    assert_eq!(v.tracks.len(), 1);
    // From the menu, one after another at the playhead.
    v.playhead = 5.0;
    v.selected_track = Some(0);
    v.pick_files(&[0, 1]);
    v.open_context("file", pos2(100.0, 200.0));
    let sub = |v: &View, l: &str| v.context.as_ref().unwrap().row_named(l, W, H).unwrap();
    v.pointer_moved(sub(&v, "Insert into Multitrack").center());
    let at = sub(&v, "One After Another on the Selected Track").center();
    v.click(W, H, at);
    let starts: Vec<f32> = v.tracks[0].clips.iter().map(|c| c.start).collect();
    assert_eq!(starts, [5.0, 7.0]);
    // The session is written with both files, where they are.
    let s = v.session_now().unwrap();
    assert!(s.media.iter().any(|m| m.path.ends_with("take 9.wav")));
}

#[test]
fn a_file_is_heard_from_the_strip_and_from_any_spot() {
    let mut v = view();
    let f = layout(W, H).files;
    let button = |k: f32| pos2(f.min.x + 16.0 + k * 24.0, f.max.y - 32.0);
    click(&mut v, row(1));
    click(&mut v, button(0.0));
    let want = v.drive.want_preview.take().unwrap().unwrap();
    assert_eq!(want, (PathBuf::from("/audio/take 9.wav"), 0.0));
    // The window plays it, and it ends.
    v.drive.playing = Some(want.0.clone());
    v.tick(0.01);
    v.drive.playing = None;
    v.tick(0.01);
    assert!(v.drive.want_preview.is_none());
    // Half way along the bar is two seconds in.
    let bar = (f.min.x + 84.0, f.max.x - 10.0);
    click(&mut v, pos2((bar.0 + bar.1) / 2.0, f.max.y - 32.0));
    let (_, at) = v.drive.want_preview.take().unwrap().unwrap();
    assert!((at - 2.0).abs() < 0.05, "{at}");
    // Auto-Play follows the row that is picked.
    click(&mut v, button(2.0));
    v.drive.want_preview = None;
    click(&mut v, row(3));
    let (path, _) = v.drive.want_preview.take().unwrap().unwrap();
    assert!(path.ends_with("intro.wav"));
}

/// Files from outside are read first. Then they land together, in the order they came, where they
/// were let go, and never on audio that is already there.
#[test]
fn files_from_outside_land_together_once_they_are_read() {
    let mut v = view();
    v.add_track();
    v.add_track();
    v.tracks[1].clips = vec![];
    // Something plays on the second track at the start.
    v.playhead = 0.0;
    v.selected_track = Some(1);
    let bed = wave_data("bed", &[0.1f32; 96_000], 48_000, 2);
    assert!(v.insert_audio(false, bed, None));
    let e = layout(W, H).editor;
    let lane = pos2(e.min.x + HEADER_W, e.min.y + 140.0);
    let path = |v: &View, i: usize| v.files[i].path.clone();
    v.land_later(W, H, lane, 3);
    let (first, second) = (path(&v, 0), path(&v, 1));
    v.landed(0, 1, second);
    v.finish_landings();
    assert!(v.tracks[0].clips.is_empty(), "the others are still read");
    v.landed(0, 0, first);
    v.landed(0, 2, None);
    v.finish_landings();
    let names = |v: &View, t: usize| -> Vec<String> {
        v.tracks[t].clips.iter().map(|c| c.name.clone()).collect()
    };
    assert_eq!(names(&v, 0), ["take 10"]);
    assert_eq!(
        names(&v, 1),
        ["bed"],
        "the track that is in use is passed over"
    );
    assert_eq!(names(&v, 2), ["take 9"]);
    assert_eq!(v.tracks.len(), 3);
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Add 2 Clips")
    );
    // Under the last track, with none free, a new one is made for the file.
    v.land_later(W, H, pos2(e.min.x + HEADER_W, e.max.y - 40.0), 1);
    let third = path(&v, 3);
    v.landed(0, 0, third);
    v.finish_landings();
    assert_eq!(v.tracks.len(), 4);
    assert_eq!(v.tracks[3].name, "Track 4");
}
