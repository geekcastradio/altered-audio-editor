// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Cut, Copy and Paste of clips in the multitrack view, and the five clipboards.

use aae_native_ui::shell::{Scene, View};

fn clips(v: &View) -> usize {
    v.tracks.iter().map(|t| t.clips.len()).sum()
}

fn demo() -> View {
    let mut v = View::demo(Scene::Multitrack);
    let at = v
        .tracks
        .iter()
        .position(|t| !t.clips.is_empty())
        .expect("the demo has clips");
    v.choose_clips(&[(at, 0)]);
    v.selected_track = Some(at);
    v
}

#[test]
fn copy_paste_and_cut_move_clips() {
    let mut v = demo();
    let before = clips(&v);
    let (i, j) = v.chosen_clips()[0];
    let name = v.tracks[i].clips[j].name.clone();
    v.choose("Edit > Copy", 1600.0, 900.0);
    v.playhead = 500.0;
    v.choose("Edit > Paste", 1600.0, 900.0);
    assert_eq!(clips(&v), before + 1);
    let (t, c) = v.chosen_clips()[0];
    assert_eq!(t, i);
    assert_eq!(v.tracks[t].clips[c].name, name);
    assert!((v.tracks[t].clips[c].start - 500.0).abs() < 0.001);
    v.choose("Edit > Cut", 1600.0, 900.0);
    assert_eq!(clips(&v), before);
    v.choose("Edit > Undo", 1600.0, 900.0);
    assert_eq!(clips(&v), before + 1);
}

#[test]
fn each_clipboard_holds_its_own_clips() {
    let mut v = demo();
    let before = clips(&v);
    v.choose("Edit > Copy", 1600.0, 900.0);
    v.choose("Edit > Set Current Clipboard > Clipboard 2", 1600.0, 900.0);
    v.choose("Edit > Paste", 1600.0, 900.0);
    assert_eq!(clips(&v), before);
    v.choose("Edit > Set Current Clipboard > Clipboard 1", 1600.0, 900.0);
    v.choose("Edit > Paste", 1600.0, 900.0);
    assert_eq!(clips(&v), before + 1);
}

#[test]
fn clips_to_the_start_and_end_of_the_session() {
    let mut v = demo();
    let all = clips(&v);
    v.choose_clips(&[]);
    v.selected_clip = None;
    v.playhead = 0.0;
    v.choose("Edit > Select > Clips to End of Session", 1600.0, 900.0);
    assert_eq!(v.chosen_clips().len(), all);
    v.selected_clip = None;
    v.playhead = 1.0e6;
    v.choose("Edit > Select > Clips to Start of Session", 1600.0, 900.0);
    assert_eq!(v.chosen_clips().len(), all);
}
