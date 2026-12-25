// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The 3D Space panel: a session becomes one, and a dot that is dragged moves in the mix too.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, vec2, Pos2, Rect};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, to);
    v.released();
}

fn at(v: &View) -> aae_native_ui::session::model::SpacePos {
    v.session_now().unwrap().tracks[0].space.unwrap()
}

/// How loud the left and right of the mix are.
fn sides(v: &View) -> (f32, f32) {
    let s = v.session_on_disk(48_000).unwrap();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let (mut l, mut r) = (0.0f32, 0.0f32);
    let req = Default::default();
    aae_native_ui::export::mixdown::render_mix(
        &s,
        &req,
        &cancel,
        |_, _| {},
        |b| {
            for f in b.as_chunks::<2>().0 {
                (l, r) = (l + f[0] * f[0], r + f[1] * f[1]);
            }
            Ok(())
        },
    )
    .unwrap();
    (l.sqrt(), r.sqrt())
}

#[test]
fn a_track_is_placed_in_the_room() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm: Vec<f32> = (0..96_000)
        .flat_map(|i| [(i as f32 * 0.05).sin() * 0.2; 2])
        .collect();
    let wave = wave_data("talk", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "talk".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    v.tracks.truncate(1);
    v.tracks[0].mono = true;
    v.selected_track = Some(0);
    v.choose("Multitrack > 3D Space...", W, H);
    let rect = v.dock.rect(W, H, "space");
    assert!(rect.width() > 400.0, "{rect:?}");
    // The button that makes it a 3D Space session.
    v.click(W, H, rect.min + vec2(60.0, 195.0));
    let s = v.session_now().unwrap();
    assert!(s.space.is_some(), "{:?}", v.chosen);
    // The dot starts at the front, in the middle.
    let top = rect.min.y + 56.0;
    let size = (rect.width() - 200.0).min(rect.max.y - top);
    let x = rect.min.x + ((rect.width() - 200.0 - size) / 2.0).max(0.0);
    let room = Rect::from_min_size(pos2(x, top), vec2(size, size));
    let spot = |x: f32, y: f32| room.min + vec2((0.5 + x * 0.4) * size, (0.5 - y * 0.4) * size);
    drag(&mut v, spot(0.0, 1.0), spot(0.97, 0.98));
    // It snaps onto the right speaker, and is heard there.
    assert_eq!((at(&v).x, at(&v).y), (1.0, 1.0));
    let (l, r) = sides(&v);
    assert!(r > l * 3.0, "{l} {r}");
    // Alt places it freely.
    v.alt = true;
    drag(&mut v, spot(1.0, 1.0), spot(-0.97, 0.98));
    v.alt = false;
    assert!((at(&v).x + 0.97).abs() < 0.01);
    v.choose("Edit > Undo", W, H);
    assert_eq!(at(&v).x, 1.0);
    // The wheel raises it.
    v.wheel(W, H, spot(1.0, 1.0), 1.0);
    assert!((at(&v).z - 0.05).abs() < 1e-6);
    // The first fader is its height: pressed at the end of its slot, it is at the ceiling.
    v.click(W, H, pos2(rect.max.x - 11.0, top + 6.0 + 24.0 + 22.0));
    v.released();
    assert!(at(&v).z > 0.95, "{}", at(&v).z);
    // A stereo track is a pair: its side widens it, its arrow turns it.
    v.tracks[0].mono = false;
    drag(&mut v, spot(1.0, 1.0), spot(0.0, 0.0));
    assert_eq!((at(&v).x, at(&v).y), (0.0, 0.0));
    let u = (size * 0.014).max(6.0);
    drag(&mut v, spot(1.0, 0.0), spot(0.51, 0.0));
    assert_eq!(at(&v).width, 0.5);
    let up = spot(0.0, 0.0) - vec2(0.0, u * 3.4);
    drag(&mut v, up, spot(0.6, 0.62));
    assert_eq!(at(&v).rotation, 45.0);
    // A double press puts a fader back.
    v.double_click(W, H, pos2(rect.max.x - 60.0, top + 52.0));
    assert_eq!(at(&v).z, 0.0);
    // Every speaker has a meter in the Levels panel, the Mixer and the master's header.
    v.tick(0.01);
    let names = v.board.speakers.clone();
    assert_eq!((names.len(), names[4]), (12, "Lrs"));
    let loud = aae_native_ui::meters::Readings {
        bed: (0..12).map(|k| 0.05 + 0.1 * k as f32).collect(),
        ..Default::default()
    };
    let none = Default::default();
    v.board.feed(Some(&loud), &none, (1, 0), 0.03);
    assert_eq!(v.board.speakers.len(), 12);
    assert!(v.board.bed[11].over && !v.board.bed[8].over);
    let shot = |v: &View, name: &str| {
        if let Ok(p) = std::env::var("SHOT") {
            let c = aae_native_ui::render_view(1600, 900, 1.0, v);
            let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
            let p = std::path::Path::new(&p).with_file_name(name);
            std::fs::write(p, png).unwrap();
        }
    };
    v.scene = Scene::Multitrack;
    v.choose("View > Multitrack Editor", W, H);
    assert!(!v.dock.is_front("space"), "the editor covers it");
    shot(&v, "space-lanes.png");
    let before = at(&v);
    v.choose("Multitrack > 3D Space...", W, H);
    v.choose("Window > Mixer", W, H);
    assert!(v.scene == Scene::Mixer && !v.dock.is_front("space"));
    v.board.feed(Some(&loud), &none, (1, 0), 0.03);
    shot(&v, "space-mixer.png");
    assert_eq!(at(&v).x, before.x);
    if let Ok(p) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        std::fs::write(p, aae_native_ui::encode_png(1600, 900, &c.to_rgba())).unwrap();
    }
}
