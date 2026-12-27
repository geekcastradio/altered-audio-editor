// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Right-click menus: their rows are on or off as things stand, and every one of them does
//! something.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::context::Item;
use aae_native_ui::multitrack::Slot;
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Two clips on a track, a bus, a marker, an effect and a time selection.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm: Vec<f32> = (0..192_000)
        .flat_map(|i| [(i as f32 * 0.05).sin() * 0.2; 2])
        .collect();
    let wave = wave_data("talk", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "talk".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    let mut second = v.tracks[0].clips[0].clone();
    second.start = 6.0;
    v.tracks[0].clips.push(second);
    v.choose("Multitrack > Tracks > Add Track > Bus Track", W, H);
    v.scene = Scene::Multitrack;
    v.choose("Edit > Markers > Add Cue Marker", W, H);
    v.tracks[0].chain.push(Slot {
        effect: "altaudio.gain".into(),
        ..Default::default()
    });
    v.mt_selection = Some((1.0, 2.0));
    v.selected_bus = None;
    v.selected_track = Some(0);
    v.choose_clips(&[(0, 0), (0, 1)]);
    v.playhead = 1.5;
    v
}

fn open(v: &mut View, target: &str) -> Vec<Item> {
    if target == "voice-slot" {
        v.chain_slot = Some(0);
        v.selected_clip = None;
    }
    if target == "bus" {
        v.selected_bus = Some(0);
    }
    if target.starts_with("marker") {
        v.picked_markers = vec![v.master.markers[0].id.clone()];
    }
    v.open_context(target, pos2(500.0, 100.0));
    v.context.as_ref().expect(target).rows.clone()
}

/// Every row that does something, with the names of the menus it is in.
fn all(rows: &[Item], under: &str, out: &mut Vec<(String, Item)>) {
    for i in rows.iter().filter(|i| !i.label.is_empty()) {
        let name = format!("{under} > {}", i.label);
        if i.sub.is_empty() {
            out.push((name, i.clone()));
        } else {
            all(&i.sub, &name, out);
        }
    }
}

const MENUS: [&str; 10] = [
    "clip",
    "track-header",
    "bus",
    "lane",
    "ruler",
    "marker",
    "marker-row",
    "files",
    "files-blank",
    "voice-slot",
];

#[test]
fn every_row_of_the_right_click_menus_does_something() {
    let mut dead = Vec::new();
    for target in MENUS {
        let mut rows = Vec::new();
        all(&open(&mut view(), target), target, &mut rows);
        assert!(!rows.is_empty(), "{target}");
        for (name, item) in rows {
            assert!(item.off || !item.act.is_empty(), "{name}");
            // A row that names a command of the menu bar must name one that is there.
            if item.off || item.act.starts_with("slot:use:") || item.is_search() {
                continue;
            }
            let mut v = view();
            open(&mut v, target);
            v.missing = None;
            v.chosen = None;
            let row = v.context.as_ref().unwrap().row_named(&item.label, W, H);
            if let Some(b) = row {
                v.click(W, H, b.center());
                assert!(v.context.is_none(), "{name} stayed open");
            }
            if let Some(m) = v.missing {
                dead.push(format!("{name}: {m}"));
            }
        }
    }
    assert!(dead.is_empty(), "{dead:#?}");
}

#[test]
fn rows_follow_the_session() {
    let label = |rows: &[Item], l: &str| rows.iter().find(|i| i.label == l).cloned();
    let mut v = view();
    let rows = open(&mut v, "clip");
    assert!(!label(&rows, "Group Clips").unwrap().off);
    assert!(!label(&rows, "Delete 2 Clips").unwrap().off);
    let b = v.context.as_ref().unwrap().row_named("Reverse", W, H);
    v.click(W, H, b.unwrap().center());
    assert!(v.tracks[0].clips.iter().all(|c| c.more.reversed));
    let rows = open(&mut v, "clip");
    assert!(label(&rows, "Play Clip Forwards").is_some());
    v.context = None;
    v.undo();
    assert!(!v.tracks[0].clips[0].more.reversed);
    // The track's role is checked once it is picked.
    open(&mut v, "track-header");
    let role = v.context.as_ref().unwrap().row_named("Mix Role", W, H);
    let role = role.unwrap().center();
    v.pointer_moved(role);
    if let Ok(dir) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(format!("{dir}/context.png"), png).unwrap();
    }
    let b = v.context.as_ref().unwrap().row_named("Ducked", W, H);
    v.click(W, H, b.unwrap().center());
    let rows = open(&mut v, "track-header");
    let roles = label(&rows, "Mix Role").unwrap().sub;
    assert!(label(&roles, "Ducked").unwrap().checked);
    assert!(!label(&roles, "None").unwrap().checked);
}

#[test]
fn a_right_press_keeps_several_picked_clips() {
    let mut v = view();
    let e = layout(W, H).editor;
    let at = pos2(e.min.x + 214.0 + 30.0, e.min.y + 96.0 + 60.0);
    v.right_click(W, H, at);
    assert_eq!(v.context.as_ref().unwrap().target, "clip");
    assert_eq!(v.chosen_clips().len(), 2);
}

#[test]
fn the_arrow_of_a_slot_opens_its_menu_and_takes_nothing_out() {
    let mut v = view();
    v.selected_clip = None;
    let rows = open(&mut v, "voice-slot");
    let names: Vec<_> = rows.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(names[..2], ["Edit Effect", "Remove Effect"]);
    assert!(
        names.contains(&"VST3 and CLAP") && names.len() > 6,
        "{names:?}"
    );
    let b = v.context.as_ref().unwrap().row_named("Remove Effect", W, H);
    v.click(W, H, b.unwrap().center());
    assert!(v.tracks[0].chain.is_empty());
}
