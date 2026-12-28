// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Tab reaches what a mouse does, Enter and Space press it, and all of it has a name for a screen
//! reader.
#![cfg(feature = "media")]

use aae_native_ui::keys::Press;
use aae_native_ui::menus::{menus_for, Kind};
use aae_native_ui::reach::{Reach, Role};
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn key(v: &mut View, key: &str, shift: bool) -> bool {
    let press = Press {
        key: key.into(),
        shift,
        ..Default::default()
    };
    v.reach_key(&press, W, H)
}

/// Every command of `scene`'s menus the web interface has switched on.
fn commands(scene: Scene) -> Vec<String> {
    let mut out = Vec::new();
    for m in menus_for(scene) {
        let on = |k: &Kind, off: bool| *k == Kind::Item && !off;
        for row in &m.dropdown.rows {
            if on(&row.kind, row.disabled) {
                out.push(format!("{} > {}", m.label, row.label));
            }
        }
        for (k, sub) in &m.subs {
            let parent = m.sub_path(k);
            for row in &sub.rows {
                if on(&row.kind, row.disabled) {
                    out.push(format!("{} > {parent} > {}", m.label, row.label));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn nameless(all: &[Reach]) -> Vec<String> {
    let bare = all.iter().filter(|r| r.name.trim().is_empty());
    bare.map(|r| format!("{:?} {:?} {:?}", r.role, r.act, r.rect))
        .collect()
}

#[test]
fn everything_in_the_window_has_a_name() {
    let mut bad = Vec::new();
    for scene in [Scene::Multitrack, Scene::Waveform, Scene::Mixer] {
        for id in aae_native_ui::small_panels::BUILT {
            let mut v = View::demo(scene);
            v.size = (W, H);
            v.selected_track = Some(0);
            v.show_panel(id);
            let all = v.reachable(W, H);
            assert!(all.len() > 40, "{scene:?} {id}: {}", all.len());
            bad.extend(nameless(&all).into_iter().map(|b| format!("{id}: {b}")));
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn everything_in_every_dialog_has_a_name() {
    let mut bad = Vec::new();
    for scene in [Scene::Multitrack, Scene::Waveform] {
        for (at, path) in commands(scene).into_iter().enumerate() {
            let mut v = View::demo(scene);
            v.size = (W, H);
            v.selected_track = Some(0);
            v.selected_clip = (scene == Scene::Multitrack).then_some((0, 0));
            v.choose(&path, W, H);
            if v.dialog.is_none() && v.modal.is_none() {
                continue;
            }
            let all = v.reachable(W, H);
            assert!(!all.is_empty(), "{at} {path}");
            bad.extend(nameless(&all).into_iter().map(|b| format!("{path}: {b}")));
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} {bad:#?}", bad.len());
}

#[test]
fn tab_goes_round_a_dialog_and_enter_presses() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.choose("Edit > Settings > Multitrack", W, H);
    assert!(v.dialog.is_some(), "{:?}", v.chosen);
    let stops = v.reachable(W, H);
    let n = stops
        .iter()
        .filter(|r| r.on && r.role != Role::Words)
        .count();
    let mut names = Vec::new();
    for _ in 0..n {
        assert!(key(&mut v, "Tab", false));
        let now = v
            .reach_now(W, H)
            .unwrap_or_else(|| panic!("{:?} {:?} {:#?}", v.reach_at, v.text_focus, names));
        assert!(now.seen, "{now:?} came into view");
        names.push((now.name, now.rect.min.x as i32));
    }
    let first = names[0].clone();
    assert!(key(&mut v, "Tab", false));
    assert_eq!(v.reach_now(W, H).unwrap().name, first.0, "round again");
    assert!(key(&mut v, "Tab", true));
    assert_eq!(v.reach_now(W, H).unwrap().name, names[n - 1].0, "and back");
    // A tick box is ticked with Space.
    let at = |v: &View| {
        v.reach_now(W, H)
            .unwrap_or_else(|| panic!("{:?}", v.reach_at))
    };
    while !matches!(at(&v).role, Role::Check(_)) {
        key(&mut v, "Tab", false);
    }
    let was = v.reach_now(W, H).unwrap().role;
    assert!(key(&mut v, "Space", false));
    assert_ne!(v.reach_now(W, H).unwrap().role, was);
    // Cancel closes it, and the keyboard is at nothing.
    while v.reach_now(W, H).unwrap().name != "Cancel" {
        key(&mut v, "Tab", false);
    }
    assert!(key(&mut v, "Enter", false));
    assert!(v.dialog.is_none() && v.reach_at.is_none());
}

#[test]
fn a_track_is_muted_without_a_mouse_and_space_still_plays() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    assert!(!key(&mut v, "Space", false), "nothing reached: it plays");
    let was = v.tracks[1].muted;
    let name = format!("Mute {}", v.tracks[1].name);
    for _ in 0..200 {
        key(&mut v, "Tab", false);
        if v.reach_now(W, H).is_some_and(|r| r.name == name) {
            break;
        }
    }
    assert_eq!(v.reach_now(W, H).unwrap().role, Role::Check(was));
    assert!(key(&mut v, "Space", false));
    assert_eq!(v.tracks[1].muted, !was);
    assert_eq!(v.reach_now(W, H).unwrap().role, Role::Check(!was));
    // The mouse takes over again.
    v.click(W, H, egui::pos2(900.0, 700.0));
    assert!(v.reach_at.is_none());
}

#[test]
fn the_list_is_made_quickly() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    // The quickest of them: the others also count what the other tests do beside this one.
    let each = (0..20)
        .map(|_| {
            let began = std::time::Instant::now();
            assert!(v.reachable(W, H).len() > 40);
            began.elapsed().as_secs_f64() * 1000.0
        })
        .fold(f64::MAX, f64::min);
    println!("{each:.2} ms");
    assert!(each < 30.0, "{each} ms");
}
