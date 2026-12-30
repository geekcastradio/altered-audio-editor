// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The spectrum in the Waveform editor, worked by pointer and menu as a person would.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};
use aae_native_ui::spectrum::{BOX, BRUSH, LASSO, SPOT};
use aae_native_ui::spectrum_view::SpectralShape;
use aae_native_ui::{audio::Audio, render_view, waveedit::wave_data};
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;
const RATE: u32 = 48_000;

/// A second of a low tone on the left and right, with a high one over it.
fn tones() -> Vec<f32> {
    (0..RATE)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32 * std::f32::consts::TAU;
            let v = 0.3 * (t * 300.0).sin() + 0.3 * (t * 6000.0).sin();
            [v, v]
        })
        .collect()
}

fn open() -> View {
    let mut v = View::demo(Scene::Waveform);
    v.size = (W, H);
    let pcm = tones();
    v.add_file(wave_data("Tones", &pcm, RATE, 2));
    let wave = v.wave.clone();
    v.open_audio(&wave, Audio::from(pcm), RATE);
    v.choose("View > Show Spectrum", W, H);
    v.poll_spectrum();
    v
}

fn drag(v: &mut View, from: (f32, f32), to: (f32, f32)) {
    v.click(W, H, pos2(from.0, from.1));
    v.pointer_dragged(W, H, pos2((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
    v.pointer_dragged(W, H, pos2(to.0, to.1));
    v.released();
}

/// How loud a tone of `hz` is around the middle of the file, on one side.
fn level(v: &View, hz: f32, side: usize) -> f32 {
    let pcm = v.wave_doc.as_ref().unwrap().render_all();
    let (mut re, mut im) = (0.0, 0.0);
    let span = 20_000..28_000;
    for i in span.clone() {
        let t = i as f32 / RATE as f32 * std::f32::consts::TAU * hz;
        re += pcm[i * 2 + side] * t.cos();
        im += pcm[i * 2 + side] * t.sin();
    }
    2.0 * (re * re + im * im).sqrt() / span.len() as f32
}

/// A box over the whole second, from `low` to `high` hertz.
fn select(v: &mut View, low: f64, high: f64) {
    use aae_native_ui::spectrum_view::frac_of;
    v.spectrum.shapes = vec![SpectralShape::Box {
        start: 0.0,
        end: f64::from(RATE),
        bottom: frac_of(low, 24_000.0),
        top: frac_of(high, 24_000.0),
    }];
}

#[test]
fn removing_an_area_takes_that_sound_only_and_undo_brings_it_back() {
    let mut v = open();
    select(&mut v, 3000.0, 12_000.0);
    v.choose("Effects > Spectrum > Remove Selected Area", W, H);
    v.settle_spectrum();
    assert!(level(&v, 6000.0, 0) < 0.003, "{}", level(&v, 6000.0, 0));
    assert!((level(&v, 300.0, 0) - 0.3).abs() < 0.01);
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), u64::from(RATE));
    v.choose("Edit > Undo", W, H);
    assert!((level(&v, 6000.0, 0) - 0.3).abs() < 0.01);
}

#[test]
fn reducing_turns_it_down_by_what_it_says() {
    let mut v = open();
    select(&mut v, 3000.0, 12_000.0);
    v.choose("Effects > Spectrum > Reduce Selected Area 12 dB", W, H);
    v.settle_spectrum();
    let want = 0.3 * 10f32.powf(-12.0 / 20.0);
    assert!((level(&v, 6000.0, 1) - want).abs() < 0.004);
}

#[test]
fn an_area_drawn_on_the_upper_of_two_views_changes_the_left_side() {
    let mut v = open();
    v.choose("View > Stack Left and Right Spectrum", W, H);
    select(&mut v, 3000.0, 12_000.0);
    v.spectrum.owner = Some(0);
    v.choose("Effects > Spectrum > Remove Selected Area", W, H);
    v.settle_spectrum();
    assert!(level(&v, 6000.0, 0) < 0.003);
    assert!((level(&v, 6000.0, 1) - 0.3).abs() < 0.01);
}

#[test]
fn with_nothing_selected_it_says_what_to_do() {
    let mut v = open();
    v.choose("Effects > Spectrum > Remove Selected Area", W, H);
    assert!(v.chosen.as_deref().unwrap().contains("drag a rectangle"));
}

#[test]
fn each_tool_draws_its_own_shape() {
    let mut v = open();
    for (tool, path) in [
        (BOX, "Edit > Tool > Box Select (Spectrum)"),
        (LASSO, "Edit > Tool > Lasso Select (Spectrum)"),
        (BRUSH, "Edit > Tool > Brush Select (Spectrum)"),
    ] {
        v.spectrum.shapes.clear();
        v.choose(path, W, H);
        assert_eq!(v.tool, tool);
        drag(&mut v, (700.0, 560.0), (900.0, 640.0));
        let got = v.spectrum.shapes.first().expect("a shape");
        assert!(match tool {
            BOX => matches!(got, SpectralShape::Box { .. }),
            LASSO => matches!(got, SpectralShape::Lasso { points } if points.len() >= 3),
            _ => matches!(got, SpectralShape::Brush { .. }),
        });
    }
    // Spot Repair works at once and keeps nothing.
    v.spectrum.shapes.clear();
    v.choose("Edit > Tool > Spot Repair (Spectrum)", W, H);
    assert_eq!(v.tool, SPOT);
    let before = v.wave_doc.as_ref().unwrap().render_all();
    drag(&mut v, (700.0, 560.0), (900.0, 640.0));
    assert!(v.spectrum.shapes.is_empty());
    v.settle_spectrum();
    assert_ne!(before, v.wave_doc.as_ref().unwrap().render_all());
}

#[test]
fn the_box_moves_when_it_is_dragged_by_its_inside() {
    let mut v = open();
    v.choose("Edit > Tool > Box Select (Spectrum)", W, H);
    drag(&mut v, (700.0, 560.0), (900.0, 640.0));
    let left = |v: &View| match v.spectrum.shapes[0] {
        SpectralShape::Box { start, end, .. } => (start, end - start),
        _ => panic!("a box"),
    };
    let (at, wide) = left(&v);
    drag(&mut v, (800.0, 600.0), (850.0, 600.0));
    let (now, still) = left(&v);
    assert!(now > at);
    assert_eq!(wide, still);
}

#[test]
fn an_edit_is_refused_when_the_file_changed_under_it() {
    let mut v = open();
    select(&mut v, 3000.0, 12_000.0);
    v.choose("Effects > Spectrum > Remove Selected Area", W, H);
    v.wave_doc.as_mut().unwrap().delete(0, 1000);
    v.settle_spectrum();
    assert!(v.chosen.as_deref().unwrap().contains("not applied"));
    assert_eq!(
        v.wave_doc.as_ref().unwrap().length(),
        u64::from(RATE) - 1000
    );
}

#[test]
fn play_makes_a_file_of_the_area_alone() {
    let mut v = open();
    select(&mut v, 3000.0, 12_000.0);
    v.choose("Effects > Spectrum > Play Selected Area", W, H);
    v.settle_spectrum();
    let (path, _) = v
        .drive
        .want_preview
        .clone()
        .flatten()
        .expect("a file to play");
    let mut r = hound::WavReader::open(path).unwrap();
    let pcm: Vec<f32> = r.samples::<f32>().map(|s| s.unwrap()).collect();
    let rms = (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt();
    // Just the high tone: 0.3 over the square root of two.
    assert!((rms - 0.212).abs() < 0.01, "{rms}");
}

#[test]
fn the_picture_is_bright_where_the_tones_are() {
    let mut v = open();
    render_view(W as usize, H as usize, 1.0, &v);
    v.settle_spectrum();
    let shot = render_view(W as usize, H as usize, 1.0, &v).to_rgba();
    let light = |y: usize| {
        let i = (y * W as usize + 800) * 4;
        let c = &shot[i..i + 3];
        u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])
    };
    let rows: Vec<u32> = (480..740).map(light).collect();
    let most = *rows.iter().max().unwrap();
    let least = *rows.iter().min().unwrap();
    assert!(most > least + 250, "{least} to {most}");
}

#[test]
fn the_buttons_of_the_file_line_work() {
    let mut v = open();
    let e = aae_native_ui::shell::layout(W, H).editor;
    let press = |v: &mut View, back: f32| {
        v.click(W, H, pos2(e.max.x - back, e.min.y + 36.0));
        v.released();
    };
    press(&mut v, 145.0);
    assert!(!v.spectrum.show);
    let follow = (v.choices.follow, v.choices.smooth);
    press(&mut v, 210.0);
    assert_ne!((v.choices.follow, v.choices.smooth), follow);
    v.chosen = None;
    press(&mut v, 82.0);
    let said = v.chosen.clone().unwrap_or_default();
    assert!(!said.contains("not in the native"), "{said}");
    assert!(v.dialog.is_some() || v.modal.is_some());
    v.dialog = None;
    v.close_modal();
    let files = v.files.len();
    press(&mut v, 34.0);
    assert!(v.files.len() < files || v.dialog.is_some());
}

#[test]
fn with_one_side_on_an_edit_leaves_the_other() {
    let mut v = open();
    v.choose("Edit > Select > Activate Left Channel", W, H);
    if v.spectrum.sides == [true, true] {
        v.choose("Edit > Activate Left Channel", W, H);
    }
    assert_eq!(v.spectrum.sides, [true, false]);
    v.selection = Some((0.0, f64::from(RATE)));
    v.choose("Effects > Silence", W, H);
    assert!(level(&v, 300.0, 0) < 0.001, "{:?}", v.chosen);
    assert!((level(&v, 300.0, 1) - 0.3).abs() < 0.01);
    v.choose("Edit > Undo", W, H);
    assert!((level(&v, 300.0, 0) - 0.3).abs() < 0.01);
    // Delete keeps the file's length: that side goes silent.
    v.selection = Some((0.0, f64::from(RATE)));
    v.delete_range();
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), u64::from(RATE));
    assert!(level(&v, 300.0, 0) < 0.001);
    assert!((level(&v, 300.0, 1) - 0.3).abs() < 0.01);
    // The badges: R on again gives both.
    v.choose("Edit > Undo", W, H);
    assert!((level(&v, 300.0, 0) - 0.3).abs() < 0.01);
}

#[test]
fn a_copy_of_one_side_goes_over_the_other() {
    let mut v = open();
    // The right side silent, then the left copied onto it.
    v.spectrum.sides = [false, true];
    v.selection = Some((0.0, f64::from(RATE)));
    v.delete_range();
    assert!(level(&v, 300.0, 1) < 0.001);
    v.spectrum.sides = [true, false];
    v.selection = Some((0.0, f64::from(RATE)));
    assert!(v.copy_selection());
    v.spectrum.sides = [false, true];
    v.selection = None;
    v.playhead = 0.0;
    assert!(v.paste_at_playhead(), "{:?}", v.chosen);
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), u64::from(RATE));
    assert!((level(&v, 300.0, 1) - 0.3).abs() < 0.01);
    assert!((level(&v, 300.0, 0) - 0.3).abs() < 0.01);
}

#[test]
fn audio_pastes_from_one_file_into_another() {
    let mut v = open();
    v.selection = Some((0.0, 12_000.0));
    assert!(v.copy_selection());
    let quiet = vec![0.0f32; RATE as usize * 2];
    v.add_file(wave_data("Quiet", &quiet, RATE, 2));
    let wave = v.wave.clone();
    v.open_audio(&wave, Audio::from(quiet), RATE);
    v.playhead = 0.5;
    assert!(v.paste_at_playhead(), "{:?}", v.chosen);
    let doc = v.wave_doc.as_ref().unwrap();
    assert_eq!(doc.length(), u64::from(RATE) + 12_000);
    let pcm = doc.render_all();
    let loud = |a: usize, b: usize| pcm[a * 2..b * 2].iter().fold(0f32, |m, v| m.max(v.abs()));
    assert!(loud(0, 24_000) < 1e-6);
    assert!(loud(24_100, 35_900) > 0.5);
    assert!(loud(36_000, 60_000) < 1e-6);
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.wave_doc.as_ref().unwrap().length(), u64::from(RATE));
}

#[test]
fn the_bar_over_a_selection_is_one_row_and_its_details_are_in_the_panel() {
    let mut v = open();
    select(&mut v, 3000.0, 12_000.0);
    v.spectrum.shapes = vec![SpectralShape::Box {
        start: f64::from(RATE) * 0.3,
        end: f64::from(RATE) * 0.6,
        bottom: 0.35,
        top: 0.7,
    }];
    // Every place of it, by what it says it is for.
    let find = |v: &View, says: &str| {
        for y in (200..800).step_by(4) {
            for x in (300..1300).step_by(4) {
                let at = egui::pos2(x as f32, y as f32);
                if v.hint_at(W, H, at).is_some_and(|t| t.starts_with(says)) {
                    return at + egui::vec2(3.0, 3.0);
                }
            }
        }
        panic!("no {says}");
    };
    let shot = |v: &View, name: &str| {
        if let Ok(to) = std::env::var("SHOT") {
            let c = aae_native_ui::render_view(W as usize, H as usize, 1.0, v);
            let png = aae_native_ui::encode_png(W as u32, H as u32, &c.to_rgba());
            std::fs::write(std::path::Path::new(&to).join(name), png).unwrap();
        }
    };
    let (play, clear) = (find(&v, "Play the"), find(&v, "Clear the"));
    assert_eq!(play.y, clear.y, "one row");
    assert!(clear.x - play.x < 300.0);
    shot(&v, "bar.png");
    // The amount is picked from its list, used at once, and kept for the next press.
    v.click(W, H, find(&v, "Pick how far"));
    assert_eq!(v.context.as_ref().unwrap().rows.len(), 2);
    shot(&v, "bar-list.png");
    v.context = None;
    v.context_act("cut:24", W, H);
    v.settle_spectrum();
    assert!(v.spectrum.deep);
    // The dots bring the panel, with the box's numbers in it.
    v.click(W, H, find(&v, "Show its times"));
    shot(&v, "bar-panel.png");
    assert!(v.dock.is_open(aae_native_ui::spectrum::ID));
    v.click(W, H, find(&v, "Clear the"));
    assert!(v.spectrum.shapes.is_empty());
}
