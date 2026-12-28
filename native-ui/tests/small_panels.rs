// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Soundboard, Playlist, Review and Properties panels, and the header knobs.

use aae_native_ui::multitrack::{DemoMarker, MarkKind};
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::small_panels::Settings;
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn open(id: &str) -> View {
    let mut v = View::demo(Scene::Multitrack);
    let _ = layout(W, H);
    v.show_panel(id);
    v
}

/// Presses the thing of panel `id` that does `act`.
fn press(v: &mut View, id: &str, act: &str) {
    v.show_panel(id);
    let rect = v.dock.rect(W, H, id);
    let f = v.small_form(id, rect);
    let mut y = rect.min.y + 25.0;
    while y < rect.max.y {
        let mut x = rect.min.x + 2.0;
        while x < rect.max.x {
            if f.hit(pos2(x, y)).as_deref() == Some(act) {
                v.click(W, H, pos2(x, y));
                v.released();
                return;
            }
            x += 3.0;
        }
        y += 3.0;
    }
    panic!("{id} has nothing that does {act}");
}

/// Picks row `n` of the open list.
fn pick(v: &mut View, n: usize) {
    let (_, from, rows) = v.small.list.clone().expect("a list is open");
    assert!(n < rows.len());
    let high = rows.len() as f32 * 20.0 + 4.0;
    let top = if from.max.y + high > H {
        from.min.y - high
    } else {
        from.max.y
    };
    v.click(W, H, pos2(from.min.x + 8.0, top + 12.0 + n as f32 * 20.0));
    v.released();
}

fn mark(id: &str, name: &str, position: f32, duration: f32) -> DemoMarker {
    DemoMarker {
        id: id.into(),
        name: name.into(),
        kind: MarkKind::Cue,
        position,
        duration,
        ..Default::default()
    }
}

#[test]
fn an_empty_pad_asks_for_a_file_and_a_full_one_plays_it() {
    let mut v = open("soundboard");
    press(&mut v, "soundboard", "pad:4");
    assert_eq!(v.small.want_pad.take(), Some(4));
    v.set_pad(4, Some("/sounds/Rim shot.wav"));
    assert!(v.small.pads_changed);
    assert_eq!(v.small.pads[4].label, "Rim shot");
    press(&mut v, "soundboard", "pad:4");
    assert_eq!(
        v.small.play_pad.take(),
        Some(std::path::PathBuf::from("/sounds/Rim shot.wav"))
    );
    let saved = v.pads_json();
    let mut other = open("soundboard");
    other.load_pads(&saved);
    assert_eq!(other.small.pads, v.small.pads);
    press(&mut v, "soundboard", "clear:4");
    assert_eq!(v.small.pads[4].path, None);
}

#[test]
fn a_pad_played_while_it_runs_is_heard_at_once_and_kept_for_after() {
    let mut v = open("soundboard");
    v.set_pad(0, Some("/sounds/Sting.wav"));
    let tracks = v.tracks.len();
    v.playing = true;
    v.playhead = 2.0;
    press(&mut v, "soundboard", "pad:0");
    v.playhead = 3.0;
    press(&mut v, "soundboard", "pad:0");
    assert_eq!(v.small.play_pad, None);
    assert_eq!(v.small.sound_pads.len(), 2);
    assert!(v.land_pads().is_none(), "still playing");
    v.playing = false;
    let (id, files) = v.land_pads().expect("played pads land after the stop");
    assert_eq!(files, [std::path::PathBuf::from("/sounds/Sting.wav")]);
    assert!(v.land_pads().is_none(), "once");
    // A file that cannot be read says so and changes nothing.
    v.landed(id, 0, None);
    v.finish_landings();
    assert_eq!(v.tracks.len(), tracks);
    assert!(v
        .chosen
        .as_deref()
        .is_some_and(|c| c.contains("could not be read")));
}

#[test]
fn a_playlist_is_built_ordered_and_undone() {
    let mut v = open("playlist");
    v.master.markers = vec![
        mark("a", "Intro", 1.0, 2.0),
        mark("p", "A point", 2.0, 0.0),
        mark("b", "Joke", 8.0, 3.0),
    ];
    press(&mut v, "playlist", "list:add");
    pick(&mut v, 0);
    assert_eq!(v.master.playlist, ["a", "b"]);
    press(&mut v, "playlist", "down:a");
    assert_eq!(v.master.playlist, ["b", "a"]);
    press(&mut v, "playlist", "out:b");
    assert_eq!(v.master.playlist, ["a"]);
    v.undo();
    v.undo();
    assert_eq!(v.master.playlist, ["a", "b"]);
}

#[test]
fn review_steps_through_its_marks_and_filters_them() {
    let mut v = open("review");
    v.master.markers = vec![
        mark("1", "Cut this 1", 3.0, 0.0),
        mark("2", "Something else", 4.0, 0.0),
        mark("3", "Retake 1", 9.0, 0.0),
    ];
    v.playhead = 0.0;
    press(&mut v, "review", "next");
    assert_eq!(v.playhead, 3.0);
    press(&mut v, "review", "next");
    assert_eq!(v.playhead, 9.0);
    press(&mut v, "review", "list:filter");
    pick(&mut v, 1);
    let f = v.small_form("review", v.dock.rect(W, H, "review"));
    assert!(f.hit(pos2(0.0, 0.0)).is_none());
    press(&mut v, "review", "delete:1");
    assert_eq!(v.master.markers.len(), 2);
}

#[test]
fn properties_stretches_the_clip_and_its_fades_and_keeps_the_part_it_plays() {
    let mut v = open("properties");
    v.selected_clip = Some((0, 0));
    v.tracks[0].clips[0].look.fade_in.length = 1.0;
    let before = v.tracks[0].clips[0].clone();
    press(&mut v, "properties", "list:mode");
    pick(&mut v, 1);
    press(&mut v, "properties", "number:percent");
    v.type_text("120");
    v.small_commit();
    let mut s = Settings::of(&v.tracks[0].clips[0]);
    assert_eq!((s.mode, s.percent), (1, 120.0));
    assert!((v.tracks[0].clips[0].length - before.length * 1.2).abs() < 1e-3);
    s.percent = 150.0;
    let mut c = v.tracks[0].clips[0].clone();
    s.give(&mut c);
    assert!((c.length - before.length * 1.5).abs() < 1e-3);
    assert!((c.natural() - before.length).abs() < 1e-3);
    assert!((c.look.fade_in.length - 1.5).abs() < 1e-3);
    // A cut half way plays on from half way into the file's part.
    let at = c.start + c.length / 2.0;
    let (_, second) = aae_native_ui::edits::split(&c, at);
    assert!((second.offset - (before.offset + before.length / 2.0)).abs() < 1e-3);
    press(&mut v, "properties", "step:1");
    assert_eq!(Settings::of(&v.tracks[0].clips[0]).pitch, 1.0);
    v.choose("Clip > Remove Stretch", W, H);
    assert_eq!(v.tracks[0].clips[0].stretch, None);
}

#[test]
fn the_header_knobs_drag_type_reset_and_undo_as_one_step() {
    let mut v = View::demo(Scene::Multitrack);
    let e = layout(W, H).editor;
    let top = e.min.y + 96.0 + v.timeline().head;
    let pan = pos2(e.min.x + 113.0, top + 35.0);
    v.click(W, H, pan);
    v.pointer_dragged(W, H, pan + egui::vec2(20.0, -15.0));
    v.pointer_dragged(W, H, pan + egui::vec2(30.0, -15.0));
    v.released();
    assert_eq!(v.tracks[0].pan, 45.0);
    v.undo();
    assert_eq!(v.tracks[0].pan, 0.0);
    v.redo();
    v.double_click(W, H, pan);
    assert_eq!(v.tracks[0].pan, 0.0);
    let vol = pos2(e.min.x + 37.0, top + 35.0);
    v.click(W, H, vol);
    v.pointer_dragged(W, H, vol + egui::vec2(0.0, 30.0));
    v.released();
    assert!((v.tracks[0].volume_db + 3.0).abs() < 1e-4);
    v.click(W, H, pos2(e.min.x + 60.0, top + 35.0));
    let typed = v.small.typing.take().expect("typed where it stands");
    assert_eq!(
        (typed.1.as_str(), typed.2.as_str()),
        ("number:inline", "-3.0")
    );
    // The row under the last track is the master's.
    let master = vol + egui::vec2(0.0, 96.0 * v.tracks.len() as f32);
    v.click(W, H, master);
    v.pointer_dragged(W, H, master - egui::vec2(0.0, 20.0));
    v.released();
    assert!((v.master.volume_db - 2.0).abs() < 1e-4);
    v.click(W, H, pos2(e.min.x + 163.0, top + 35.0));
    assert!(v.tracks[0].mono);
}

#[test]
fn several_clips_are_picked_moved_changed_and_deleted_together() {
    let mut v = View::demo(Scene::Multitrack);
    let l = layout(W, H).editor;
    let tl = v.timeline();
    let on = |v: &View, i: usize, j: usize| {
        let c = &v.tracks[i].clips[j];
        pos2(
            tl.x(l.min.x + 214.0, c.start + c.length / 2.0),
            l.min.y + 96.0 + tl.head + i as f32 * 96.0 + 60.0,
        )
    };
    v.click(W, H, on(&v, 0, 0));
    v.released();
    v.ctrl = true;
    v.click(W, H, on(&v, 1, 0));
    v.released();
    v.ctrl = false;
    assert_eq!(v.chosen_clips(), [(1, 0), (0, 0)]);
    let was: Vec<f32> = v.tracks.iter().map(|t| t.clips[0].start).collect();
    // A drag of one carries the other the same way, and is one undo step.
    let at = on(&v, 0, 0);
    v.click(W, H, at);
    v.shift = true;
    v.pointer_dragged(W, H, at + egui::vec2(94.0, 0.0));
    v.released();
    v.shift = false;
    // One that lands over others is on top of them, so it can be at another place in the list.
    let now = v.chosen_clips();
    assert_eq!((now[0].0, now[1].0), (0, 1));
    let start = |n: usize| v.tracks[now[n].0].clips[now[n].1].start;
    let by = start(0) - was[0];
    assert!(by > 1.0, "{by}");
    assert!((start(1) - was[1] - by).abs() < 1e-3);
    v.undo();
    assert_eq!(v.tracks[0].clips[0].start, was[0]);
    assert_eq!(v.tracks[1].clips[0].start, was[1]);
    v.choose_clips(&[(0, 0), (1, 0)]);
    v.choose("Clip > Mute Clip", W, H);
    assert!(v.tracks[0].clips[0].muted && v.tracks[1].clips[0].muted);
    v.delete_selected();
    assert_eq!((v.tracks[0].clips.len(), v.tracks[1].clips.len()), (1, 0));
    v.undo();
    assert_eq!((v.tracks[0].clips.len(), v.tracks[1].clips.len()), (2, 1));
}

#[test]
fn audio_fx_and_sound_types_write_effects_where_they_aim() {
    let mut v = open("sound-types");
    v.selected_track = Some(1);
    v.selected_clip = None;
    press(&mut v, "audio-fx", "look:clarity/1");
    let tags = |s: &[aae_native_ui::multitrack::Slot]| {
        let mut t: Vec<String> = s.iter().filter_map(|s| s.preset.clone()).collect();
        t.dedup();
        t
    };
    assert_eq!(tags(&v.tracks[1].chain), ["Audio FX: clarity/1"]);
    v.undo();
    assert!(v.tracks[1].chain.is_empty());
    // On a clip, and the other panel's effects make way for its own.
    v.selected_track = Some(0);
    v.selected_clip = Some((0, 0));
    press(&mut v, "audio-fx", "look:level/3");
    press(&mut v, "sound-types", "kind:music");
    let got = tags(&v.tracks[0].clips[0].chain);
    assert!(
        got.iter().all(|t| t.starts_with("Sound Types: music/")),
        "{got:?}"
    );
    assert!(v.tracks[0].chain.is_empty());
    press(&mut v, "sound-types", "part:limit");
    let fewer = tags(&v.tracks[0].clips[0].chain);
    assert_eq!(fewer.len() + 1, got.len());
    press(&mut v, "sound-types", "remove:");
    assert!(v.tracks[0].clips[0].chain.is_empty());
}

#[cfg(feature = "media")]
#[test]
fn the_history_follows_the_step_it_is_at() {
    let mut v = View::empty();
    v.size = (W, H);
    v.new_session("Show").unwrap();
    v.show_panel("history");
    for _ in 0..40 {
        v.choose("Edit > Markers > Add Cue Marker", W, H);
    }
    v.tick(0.01);
    let rect = v.dock.rect(W, H, "history");
    let on = |v: &View, act: &str| {
        v.small_form("history", rect)
            .hits_of(act)
            .map(|b| b.center())
    };
    let last = on(&v, "to:40").unwrap();
    assert!(
        rect.contains(last) && last.y < rect.max.y - 22.0,
        "{last:?}"
    );
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join("history.png"), png).unwrap();
    }
    // The buttons in its foot undo and do again; there is nothing to do again yet.
    assert!(on(&v, "redo:").is_none());
    let undo = on(&v, "undo:").unwrap();
    v.click(W, H, undo);
    assert_eq!(v.master.markers.len(), 39);
    let redo = on(&v, "redo:").unwrap();
    v.click(W, H, redo);
    assert_eq!(v.master.markers.len(), 40);
    // Beside the buttons nothing happens; a row goes to that step.
    v.click(W, H, egui::pos2(rect.min.x + 100.0, rect.max.y - 10.0));
    assert_eq!(v.master.markers.len(), 40);
    let row = on(&v, "to:35").unwrap();
    v.click(W, H, row);
    assert_eq!(v.master.markers.len(), 35);
    v.choose("Edit > Undo", W, H);
    v.tick(0.01);
}
