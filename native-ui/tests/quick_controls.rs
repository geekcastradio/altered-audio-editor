// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Controls that act where they stand, pressed where they are drawn.
#![cfg(feature = "media")]

use aae_native_ui::audio::Audio;
use aae_native_ui::quick_controls::level_box;
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::pos2;

const W: f32 = 1897.0;
const H: f32 = 1029.0;

fn open(names: &[&str]) -> View {
    let mut v = View::demo(Scene::Waveform);
    v.size = (W, H);
    for n in names {
        let tone = vec![0.25f32; 48_000 * 2];
        v.add_file(wave_data(n, &tone, 48_000, 2));
        let wave = v.wave.clone();
        v.open_audio(&wave, Audio::from(tone), 48_000);
    }
    v
}

#[test]
fn the_row_over_the_tracks_adds_them() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    // The demo's clips play no file.
    v.tracks.iter_mut().for_each(|t| t.clips.clear());
    let e = layout(W, H).editor;
    let press = |v: &mut View, x: f32| {
        v.click(W, H, pos2(e.min.x + x, e.min.y + 37.0));
        v.released();
    };
    let (tracks, buses) = (v.tracks.len(), v.master.buses.len());
    press(&mut v, 30.0);
    press(&mut v, 80.0);
    assert_eq!(v.tracks.len(), tracks + 2);
    press(&mut v, 170.0);
    assert_eq!(v.master.buses.len(), buses + 1, "{:?}", v.chosen);
}

#[test]
fn the_level_box_turns_the_file_down_as_one_step() {
    let mut v = open(&["a"]);
    let b = level_box(layout(W, H).editor).center();
    v.click(W, H, b);
    v.pointer_dragged(W, H, b - egui::vec2(60.0, 0.0));
    v.released();
    let loud = |v: &View| v.wave_doc.as_ref().unwrap().render_all()[1000];
    assert!((loud(&v) - 0.25 * 10f32.powf(-6.0 / 20.0)).abs() < 1e-3);
    v.choose("Edit > Undo", W, H);
    assert!((loud(&v) - 0.25).abs() < 1e-6);
    // Hidden, there is nothing to press.
    v.choose("View > Hide HUD", W, H);
    v.click(W, H, b);
    assert!(v.quick.level.is_none());
}

#[test]
fn the_files_search_lists_what_matches_and_a_press_picks_the_right_one() {
    let mut v = open(&["Intro music", "Host voice", "Guest voice"]);
    let l = layout(W, H).files;
    v.click(W, H, pos2(l.min.x + 180.0, l.min.y + 38.0));
    v.type_text("guest");
    assert_eq!(v.shown_files(), [2]);
    v.click(W, H, pos2(l.min.x + 60.0, l.min.y + 102.0));
    assert_eq!(v.selected_file, Some(2));
    v.choose("Edit > Find...", W, H);
    assert!(v.small.typing.is_some());
}

#[test]
fn the_average_level_is_worked_out() {
    let mut v = open(&["a"]);
    v.choose("View > Show Average Level (RMS)", W, H);
    while v.poll_averages() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let shot = aae_native_ui::render_view(W as usize, H as usize, 1.0, &v).to_rgba();
    v.choose("View > Show Average Level (RMS)", W, H);
    let plain = aae_native_ui::render_view(W as usize, H as usize, 1.0, &v).to_rgba();
    assert_ne!(shot, plain);
}

#[test]
fn the_phase_wheel_draws_dots_and_its_pickers_open() {
    let mut v = open(&["a"]);
    // The same sound on both sides: every dot is straight up, at "in phase".
    let mut n = 1u32;
    let noise: Vec<f32> = (0..48_000)
        .flat_map(|_| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            [((n >> 16) as f32 / 65_536.0 - 0.5) * 0.5; 2]
        })
        .collect();
    v.add_file(wave_data("noise", &noise, 48_000, 2));
    let wave = v.wave.clone();
    v.open_audio(&wave, Audio::from(noise), 48_000);
    v.playhead = 0.5;
    v.show_panel("phase-wheel");
    let b = v.dock.rect(W, H, "phase-wheel");
    let shot = aae_native_ui::render_view(W as usize, H as usize, 1.0, &v).to_rgba();
    let colourful = |x: f32, y: f32| {
        let i = (y as usize * W as usize + x as usize) * 4;
        let c = &shot[i..i + 3];
        c.iter().max().unwrap() - c.iter().min().unwrap() > 90
    };
    let mid = b.center().x;
    let count = |x: f32| {
        (b.min.y as usize + 50..b.max.y as usize - 120)
            .filter(|y| colourful(x, *y as f32))
            .count()
    };
    assert!(count(mid) > 20, "{}", count(mid));
    assert!(count(mid + 25.0) < 8);
    v.click(W, H, pos2(b.min.x + 90.0, b.max.y - 40.0));
    assert!(v.small.list.is_some());
}
