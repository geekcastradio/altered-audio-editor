// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Markers panel: its table, what is typed in it, and the open file's markers.
#![cfg(feature = "media")]

use aae_native_ui::audio::Audio;
use aae_native_ui::multitrack::{DemoMarker, MarkKind};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, Pos2, Rect};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn mark(n: usize, kind: MarkKind, position: f32, duration: f32) -> DemoMarker {
    DemoMarker {
        id: format!("m{n}"),
        name: format!("Marker {n}"),
        kind,
        position,
        duration,
        ..Default::default()
    }
}

fn session() -> View {
    let mut v = View::empty();
    v.size = (W, H);
    v.new_session("Show").unwrap();
    v.master.markers = vec![
        mark(1, MarkKind::Cue, 3.0, 0.0),
        mark(2, MarkKind::Chapter, 10.0, 0.0),
        mark(3, MarkKind::AdSlot, 20.0, 40.0),
        mark(4, MarkKind::Cue, 70.0, 0.0),
    ];
    v.end = 100.0;
    v.show_panel("markers");
    v
}

fn rect(v: &View) -> Rect {
    v.dock.rect(W, H, "markers")
}

fn place(v: &View, act: &str) -> Pos2 {
    let b = v.small_form("markers", rect(v)).hits_of(act);
    let b = b.unwrap_or_else(|| panic!("nothing does {act}"));
    // Part of the table can be past the panel's edge.
    pos2(b.min.x + (b.width() / 2.0).min(20.0), b.center().y)
}

/// Moves the table across until what does `act` shows.
fn reveal(v: &mut View, act: &str) {
    v.shift = true;
    v.wheel(W, H, rect(v).center(), 1000.0);
    for _ in 0..200 {
        if place(v, act).x + 24.0 < rect(v).max.x {
            break;
        }
        v.wheel(W, H, rect(v).center(), -3.0);
    }
    v.shift = false;
}

fn press(v: &mut View, act: &str) {
    if !(v.ctrl || v.shift) {
        reveal(v, act);
    }
    let at = place(v, act);
    v.click(W, H, at);
    v.released();
}

fn write(v: &mut View, act: &str, text: &str) {
    press(v, act);
    assert!(v.editing_text(), "{act}");
    v.type_text(text);
    v.small_commit();
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join(name), png).unwrap();
    }
}

#[test]
fn a_press_picks_and_goes_there_and_ctrl_and_shift_pick_more() {
    let mut v = session();
    press(&mut v, "name:m3");
    assert_eq!(v.playhead, 20.0);
    assert_eq!(v.mt_selection, Some((20.0, 60.0)), "all of a range");
    press(&mut v, "name:m1");
    assert_eq!(v.mt_selection, None);
    v.shift = true;
    press(&mut v, "name:m3");
    v.shift = false;
    assert_eq!(v.picked_markers, ["m1", "m2", "m3"]);
    assert_eq!(v.playhead, 3.0, "picking more goes nowhere");
    v.ctrl = true;
    press(&mut v, "name:m2");
    v.ctrl = false;
    assert_eq!(v.picked_markers, ["m1", "m3"]);
    press(&mut v, "delete:picked");
    assert_eq!(v.listed_markers(), ["Marker 2", "Marker 4"]);
    assert_eq!(v.undo().as_deref(), Some("Delete 2 Markers"));
}

#[test]
fn what_is_typed_and_picked_is_saved_with_the_session() {
    let mut v = session();
    v.dock.show("markers");
    // A column is sized by its edge.
    let edge = place(&v, "edge:0");
    v.click(W, H, edge);
    v.pointer_dragged(W, H, pos2(edge.x - 500.0, edge.y));
    v.released();
    assert!(place(&v, "edge:0").x < edge.x - 50.0);
    write(&mut v, "words:description:m1", "Cold open");
    write(&mut v, "words:url:m2", "example.com");
    assert!(v.chosen.as_deref().unwrap().contains("http://"));
    assert_eq!(v.master.markers[1].url, "");
    write(&mut v, "words:url:m2", "https://thegcrn.com");
    write(&mut v, "words:image:m2", "https://thegcrn.com/a.png");
    let s = v.session_now().unwrap();
    assert_eq!(s.markers[0].description, "Cold open");
    let c = s.markers[1].chapter.as_ref().unwrap();
    assert_eq!(c.url.as_deref(), Some("https://thegcrn.com"));
    assert_eq!(c.image.as_deref(), Some("https://thegcrn.com/a.png"));
    shot(&v, "markers.png");
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.master.markers[1].image, "");

    // An ad slot keeps the length agreed for it; another type has none.
    v.wheel(W, H, rect(&v).center(), 100.0);
    let pick = |v: &mut View, act: &str, n: f32| {
        press(v, act);
        let from = v.small.list.as_ref().unwrap().1;
        v.click(W, H, pos2(from.min.x + 10.0, from.max.y + 2.0 + 20.0 * n));
    };
    pick(&mut v, "list:kind:m4", 3.5);
    assert_eq!(v.master.markers[3].kind, MarkKind::AdSlot);
    let s = v.session_now().unwrap();
    assert_eq!(
        s.markers[3].contracted_duration,
        Some(30 * u64::from(s.sample_rate))
    );
    pick(&mut v, "list:kind:m4", 0.5);
    assert_eq!(
        v.session_now().unwrap().markers[3].contracted_duration,
        None
    );
}

#[test]
fn a_marker_gets_its_own_colour_and_the_types_again() {
    let mut v = session();
    let pick = |v: &mut View, n: f32| {
        press(v, "list:colour:m1");
        let from = v.small.list.as_ref().unwrap().1;
        v.click(W, H, pos2(from.min.x + 4.0, from.max.y + 2.0 + 20.0 * n));
    };
    pick(&mut v, 1.5);
    let s = v.session_now().unwrap();
    assert_eq!(s.markers[0].color.as_deref(), Some("#d0453e"));
    pick(&mut v, 0.5);
    assert_eq!(v.session_now().unwrap().markers[0].color, None);
}

#[test]
fn a_marker_picked_elsewhere_scrolls_into_view() {
    let mut v = session();
    v.master.markers = (1..60)
        .map(|n| mark(n, MarkKind::Cue, n as f32, 0.0))
        .collect();
    v.tick(0.01);
    v.picked_markers = vec!["m50".into()];
    v.tick(0.01);
    let at = place(&v, "name:m50");
    assert!(rect(&v).contains(at), "{at:?}");
}

#[test]
fn the_open_files_markers_are_listed_and_changed() {
    let mut v = session();
    let tone = vec![0.2f32; 96_000 * 4];
    let wave = wave_data("talk", &tone, 48_000, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 48_000);
    assert!(v.scene == Scene::Waveform);
    v.playhead = 1.0;
    v.choose("Edit > Markers > Add Cue Marker", W, H);
    v.playhead = 2.0;
    v.choose("Edit > Markers > Add Cue Marker", W, H);
    assert_eq!(v.listed_markers().len(), 2);
    press(&mut v, "name:cue:0");
    assert_eq!(v.playhead, 1.0);
    v.choose("Edit > Markers > Rename Selected Marker...", W, H);
    v.type_text("Intro");
    v.small_commit();
    assert_eq!(v.listed_markers()[0], "Intro");
    shot(&v, "markers-file.png");
    press(&mut v, "delete:one:cue:1");
    assert_eq!(v.listed_markers(), ["Intro"]);
    // The session's are untouched.
    v.choose("View > Multitrack Editor", W, H);
    assert_eq!(v.listed_markers().len(), 4);
}
