// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Multitrack editor's rows: heights, folding, hiding, buses, and the menus' third level.
#![cfg(feature = "media")]

use aae_native_ui::multitrack::{hit, Hit};
use aae_native_ui::shell::{layout, Scene, View};
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v
}

/// The demo's tracks with a tone behind each clip, so the session can be made.
fn sounding() -> View {
    let mut v = view();
    v.tracks.clear();
    for _ in 0..2 {
        let tone = vec![0.1f32; 48_000 * 2 * 8];
        let wave = aae_native_ui::waveedit::wave_data("a.wav", &tone, 48_000, 2);
        v.playhead = 0.0;
        assert!(v.insert_audio(true, wave, Some((tone.into(), 48_000))));
    }
    for t in &mut v.tracks {
        t.row.height = 96.0;
    }
    v
}

/// A point `x`, `y` into the row that starts `top` pixels down.
fn at(top: f32, x: f32, y: f32) -> egui::Pos2 {
    let e = layout(W, H).editor;
    pos2(e.min.x + x, e.min.y + 96.0 + top + y)
}

#[test]
fn a_track_folds_grows_and_hides_and_undo_takes_each_back() {
    let mut v = view();
    // The arrow folds it to its name; the next track moves up.
    v.click(W, H, at(0.0, 22.0, 12.0));
    v.released();
    assert!(v.tracks[0].row.folded);
    let e = layout(W, H).editor;
    let next = hit(e, &v.tracks, &[], v.timeline(), at(30.0, 100.0, 80.0));
    assert_eq!(next, Hit::Header(1));
    v.undo();
    assert!(!v.tracks[0].row.folded);
    // Its lower edge is dragged down.
    v.click(W, H, at(0.0, 60.0, 92.0));
    v.pointer_dragged(W, H, at(0.0, 60.0, 132.0));
    v.released();
    assert_eq!(v.tracks[0].row.height, 136.0);
    assert_eq!(
        v.history.snapshot().undo_label.as_deref(),
        Some("Track Height")
    );
    // Taller, it has room for its output and automation lists.
    v.click(W, H, at(0.0, 60.0, 98.0));
    assert!(v.small.list.as_ref().is_some_and(|l| l.2.len() == 5));
    v.small_cancel();
    v.undo();
    assert_eq!(v.tracks[0].row.height, 96.0);
    v.selected_track = Some(1);
    v.choose(
        "Multitrack > Tracks > Track Visibility > Hide Selected Track",
        W,
        H,
    );
    assert!(v.tracks[1].row.hidden);
    let e = layout(W, H).editor;
    assert_eq!(
        hit(e, &v.tracks, &[], v.timeline(), at(96.0, 100.0, 80.0)),
        Hit::Header(2)
    );
    v.choose(
        "Multitrack > Tracks > Track Visibility > Show All Tracks",
        W,
        H,
    );
    assert!(!v.tracks[1].row.hidden);
}

#[test]
fn a_bus_is_added_routed_to_muted_and_saved() {
    let mut v = sounding();
    v.choose("Multitrack > Tracks > Add Track > Bus Track", W, H);
    assert_eq!(v.master.buses.len(), 1, "{:?}", v.chosen);
    assert_eq!(v.master.buses[0].name, "Bus 1");
    let id = v.master.buses[0].id.clone();
    v.choose("View > Zoom > Zoom In Vertically", W, H);
    assert_eq!(v.tracks[0].row.height, 120.0);
    // The track's output list names the bus.
    v.click(W, H, at(0.0, 60.0, 78.0));
    let rows = v.small.list.as_ref().expect("the output list").2.clone();
    let names: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names, ["Master", "None", "Bus 1"]);
    let from = v.small.list.as_ref().unwrap().1;
    v.click(W, H, pos2(from.min.x + 10.0, from.max.y + 2.0 + 2.5 * 20.0));
    assert_eq!(v.tracks[0].row.output, id, "{:?}", v.chosen);
    // Its M button.
    v.click(W, H, at(240.0, 150.0, 12.0));
    assert!(v.master.buses[0].muted, "{:?}", v.chosen);
    let s = v.session_now().unwrap();
    assert!(s.buses[0].muted);
    let out = serde_json::to_value(s.tracks[0].output).unwrap();
    assert_eq!(out["bus_id"], id.as_str());
    v.undo();
    assert!(!v.master.buses[0].muted);
}

#[test]
fn automation_follows_a_cut_and_goes_back_in_the_file() {
    let mut v = sounding();
    let c = &mut v.tracks[0].clips[0];
    c.more.volume = vec![(0.0, 0.0), (4.0, -12.0)];
    let start = c.start;
    v.selected_clip = Some((0, 0));
    v.playhead = start + 2.0;
    v.split_at_playhead();
    let (a, b) = (&v.tracks[0].clips[0], &v.tracks[0].clips[1]);
    assert_eq!(a.more.volume.last(), Some(&(2.0, -6.0)));
    assert_eq!(b.more.volume[0], (0.0, -6.0));
    assert!((b.more.volume[1].0 - 2.0).abs() < 1e-4);
    let s = v.session_now().unwrap();
    let p = &s.tracks[0].clips[1].envelopes[0].points;
    assert_eq!((p[0].position, p[0].value), (0, -6.0));
    assert_eq!(p[1].position, 96_000);
}

#[test]
fn go_to_and_adjust_selection_move_as_the_page_does() {
    let mut v = view();
    v.end = 20.0;
    v.playhead = 3.0;
    let go = |v: &mut View, what: &str| {
        v.choose(
            &format!("Multitrack > Playback and Recording > Go To > {what}"),
            W,
            H,
        );
    };
    go(&mut v, "Next Marker, Clip or Selection Edge");
    assert!(v.playhead > 3.0);
    go(&mut v, "Start");
    assert_eq!(v.playhead, 0.0);
    go(&mut v, "Step Right");
    assert!((v.playhead - 1.0 / v.mt_view.pps).abs() < 1e-3);
    v.mt_selection = Some((2.0, 5.0));
    go(&mut v, "Selection End (Out Point)");
    assert_eq!(v.playhead, 5.0);
    v.choose("Edit > Select > Adjust Selection > Move Start Right", W, H);
    let (a, b) = v.mt_selection.unwrap();
    assert!(a > 2.0 && a < 2.1 && b == 5.0);
    go(&mut v, "Time...");
    v.dialog_texts.clear();
    v.type_text("0:07.500");
    let d = aae_native_ui::dialogs::dialog_for(v.scene, v.dialog.as_deref().unwrap()).unwrap();
    let ok = d.ops.iter().find_map(|o| match o {
        aae_native_ui::dialogs::Op::Button {
            x, y, w, h, label, ..
        } if label == "OK" => Some(pos2(x + w / 2.0, y + h / 2.0)),
        _ => None,
    });
    v.click(W, H, ok.unwrap());
    assert!((v.playhead - 7.5).abs() < 1e-3, "{:?}", v.chosen);
}
