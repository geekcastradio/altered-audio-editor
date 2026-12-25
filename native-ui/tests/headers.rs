// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The track headers: making them wider, moving tracks and buses by them, Invert Polarity, a bus's
//! automation mode and picking the Master.
#![cfg(feature = "media")]

use aae_native_ui::multitrack::{header_w, hit, Hit, HEADER_MOST, HEADER_W, MASTER};
use aae_native_ui::rows::{places, What};
use aae_native_ui::shell::{layout, Scene, View};
use egui::{pos2, Pos2};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Three tracks, and a bus under them.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.choose("View > Multitrack Editor", W, H);
    while v.tracks.len() < 3 {
        v.selected_track = None;
        v.add_track();
    }
    for (t, name) in v.tracks.iter_mut().zip(["One", "Two", "Three"]) {
        t.name = name.into();
    }
    v.choose("Multitrack > Tracks > Add Track > Bus Track", W, H);
    assert_eq!(v.master.buses.len(), 1, "{:?}", v.chosen);
    v
}

/// The first place in the editor where a press lands on `want`.
fn find(v: &View, want: Hit) -> Pos2 {
    let e = layout(W, H).editor;
    let mut y = e.min.y + 96.0;
    while y < e.max.y {
        let mut x = e.min.x;
        while x < e.max.x {
            let at = pos2(x, y);
            if hit(e, &v.tracks, &v.master.buses, v.timeline(), at) == want {
                return at + egui::vec2(1.0, 1.0);
            }
            x += 2.0;
        }
        y += 2.0;
    }
    panic!("no {want:?}");
}

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, from.lerp(to, 0.5));
    v.pointer_dragged(W, H, to);
    v.released();
}

fn click(v: &mut View, at: Pos2) {
    v.click(W, H, at);
    v.released();
}

fn names(v: &View) -> Vec<&str> {
    v.tracks.iter().map(|t| t.name.as_str()).collect()
}

/// The top of a row on the screen.
fn top(v: &View, what: What) -> f32 {
    let all = places(&v.tracks, &v.master.buses);
    let p = all.iter().find(|p| p.what == what).unwrap();
    layout(W, H).editor.min.y + 96.0 + p.top
}

#[test]
fn the_headers_are_made_wider_and_everything_in_them_follows() {
    let mut v = view();
    let mute = find(&v, Hit::Button(0, 0));
    let grip = find(&v, Hit::Grip);
    drag(&mut v, grip, grip + egui::vec2(100.0, 30.0));
    assert_eq!(header_w(), HEADER_W + 100.0);
    assert_eq!(find(&v, Hit::Button(0, 0)), mute + egui::vec2(100.0, 0.0));
    let grip = find(&v, Hit::Grip);
    drag(&mut v, grip, grip + egui::vec2(900.0, 0.0));
    assert_eq!(header_w(), HEADER_MOST);
    let grip = find(&v, Hit::Grip);
    drag(&mut v, grip, grip - egui::vec2(900.0, 0.0));
    assert_eq!(header_w(), HEADER_W);
}

#[test]
fn the_width_is_kept_between_runs() {
    let dir = std::env::temp_dir().join(format!("aae-headers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = view();
    v.settings_dir = Some(dir.clone());
    let grip = find(&v, Hit::Grip);
    drag(&mut v, grip, grip + egui::vec2(60.0, 0.0));
    aae_native_ui::multitrack::set_header_w(0.0);
    v.load_choices(&dir);
    assert_eq!(header_w(), HEADER_W + 60.0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_track_is_dragged_to_another_place() {
    let mut v = view();
    let colours: Vec<_> = v
        .tracks
        .iter()
        .map(|t| (t.name.clone(), t.colour))
        .collect();
    let from = find(&v, Hit::Header(0));
    let under = top(&v, What::Track(2)) + 80.0;
    drag(&mut v, from, pos2(from.x, under));
    assert_eq!(names(&v), ["Two", "Three", "One"]);
    assert_eq!(v.selected_track, Some(2));
    for t in &v.tracks {
        assert!(
            colours.contains(&(t.name.clone(), t.colour)),
            "{} changed color",
            t.name
        );
    }
    assert_eq!(v.undo().as_deref(), Some("Move Track"));
    assert_eq!(names(&v), ["One", "Two", "Three"]);
    // Let go where it was, nothing is done.
    let from = find(&v, Hit::Header(1));
    drag(&mut v, from, from + egui::vec2(0.0, 12.0));
    assert_eq!(names(&v), ["One", "Two", "Three"]);
}

#[test]
fn a_bus_is_dragged_among_the_tracks_and_stays_there() {
    let mut v = view();
    let from = find(&v, Hit::Bus(0));
    let over = top(&v, What::Track(1)) + 10.0;
    drag(&mut v, from, pos2(from.x, over));
    assert_eq!(v.master.buses[0].position, Some(1));
    // Moving a track past it leaves it where it is.
    let from = find(&v, Hit::Header(2));
    let first = top(&v, What::Track(0)) + 4.0;
    drag(&mut v, from, pos2(from.x, first));
    assert_eq!(names(&v), ["Three", "One", "Two"]);
    let order: Vec<What> = places(&v.tracks, &v.master.buses)
        .iter()
        .map(|p| p.what)
        .collect();
    let above = order.iter().position(|w| *w == What::Bus(0)).unwrap();
    assert_eq!(above, 2, "{order:?}");
}

#[test]
fn a_3d_session_has_a_button_in_place_of_the_pan() {
    let mut v = view();
    let e = layout(W, H).editor;
    let at = pos2(e.min.x + 105.0, top(&v, What::Track(1)) + 35.0);
    let up = |v: &View| v.dock.rect(W, H, "space").width() > 100.0;
    v.choose("Multitrack > 3D Space...", W, H);
    let rect = v.dock.rect(W, H, "space");
    v.click(W, H, rect.min + egui::vec2(60.0, 195.0));
    v.released();
    assert!(v.session_now().unwrap().space.is_some(), "{:?}", v.chosen);
    v.choose("Window > 3D Space", W, H);
    assert!(!up(&v), "{:?}", v.chosen);
    let pan = v.tracks[1].pan;
    drag(&mut v, at, at - egui::vec2(0.0, 30.0));
    assert_eq!((v.selected_track, v.tracks[1].pan), (Some(1), pan));
    assert!(up(&v), "the panel did not come up");
}

#[test]
fn polarity_the_bus_mode_and_the_master_are_pressed() {
    let mut v = view();
    let at = find(&v, Hit::Button(1, 6));
    click(&mut v, at);
    assert!(v.tracks[1].row.inverted);
    assert_eq!(v.undo().as_deref(), Some("Invert Polarity"));
    assert!(!v.tracks[1].row.inverted);
    // The mode list is there once there is room for it.
    aae_native_ui::multitrack::set_header_w(330.0);
    let at = find(&v, Hit::BusPick(0, 1));
    click(&mut v, at);
    let (_, from, rows) = v.small.list.clone().unwrap();
    let latch = rows.iter().position(|r| r.0 == "Latch").unwrap();
    click(
        &mut v,
        from.left_bottom() + egui::vec2(20.0, 8.0 + latch as f32 * 20.0),
    );
    assert_eq!(v.master.buses[0].auto, "latch", "{rows:?}");
    let at = find(&v, Hit::Master);
    click(&mut v, at);
    assert_eq!((v.selected_track, v.selected_bus), (Some(MASTER), None));
    if let Ok(dir) = std::env::var("SHOT") {
        let from = find(&v, Hit::Header(0));
        v.click(W, H, from);
        v.pointer_dragged(W, H, from + egui::vec2(0.0, 150.0));
        for (w, name) in [(330.0, "wide"), (214.0, "narrow")] {
            aae_native_ui::multitrack::set_header_w(w);
            let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
            let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
            std::fs::write(format!("{dir}/headers-{name}.png"), png).unwrap();
        }
    }
}
