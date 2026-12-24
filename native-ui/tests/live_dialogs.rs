// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The dialogs with results of their own: what they measure, list and change.
#![cfg(feature = "media")]

use aae_native_ui::modal::Kind;
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Two tracks of tones, 20 dB apart.
fn two_tones() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.tracks.clear();
    for (i, level) in [0.4f32, 0.04].iter().enumerate() {
        let tone: Vec<f32> = (0..48_000 * 4)
            .flat_map(|n| {
                let s = (n as f32 * 1000.0 * std::f32::consts::TAU / 48_000.0).sin() * level;
                [s, s]
            })
            .collect();
        let name = format!("tone{i}.wav");
        let wave = aae_native_ui::waveedit::wave_data(&name, &tone, 48_000, 2);
        v.playhead = 0.0;
        assert!(v.insert_audio(true, wave, Some((tone.into(), 48_000))));
    }
    v.selected_clip = None;
    v.mt_selection = None;
    v
}

fn wait(v: &mut View) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while v.modal_tick() {
        assert!(std::time::Instant::now() < end, "it never ended");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn press(v: &mut View, label: &str) {
    let p = v.modal_placed(W, H).expect("a dialog");
    let (_, _, b) = p
        .feet
        .buttons()
        .into_iter()
        .chain(p.body.buttons())
        .find(|b| b.0 == label)
        .unwrap_or_else(|| panic!("no {label} button"));
    v.click(W, H, b.center());
}

fn words(v: &View) -> String {
    let p = v.modal_placed(W, H).expect("a dialog");
    p.body.words().join(" | ")
}

#[test]
fn loudness_match_brings_every_track_to_the_target_in_one_go() {
    let mut v = two_tones();
    v.choose("Effects > Loudness Match...", W, H);
    wait(&mut v);
    let Some(Kind::Match(m)) = v.modal.as_ref().map(|m| &m.kind) else {
        panic!("not open: {:?}", v.chosen)
    };
    let rows = m.rows.as_ref().unwrap_or_else(|| panic!("{:?}", v.chosen));
    assert_eq!(rows.len(), 2);
    let gap = rows[0].measured - rows[1].measured;
    assert!((gap - 20.0).abs() < 0.2, "20 dB apart, not {gap}");
    press(&mut v, "Apply to 2 items");
    wait(&mut v);
    let Some(Kind::Match(m)) = v.modal.as_ref().map(|m| &m.kind) else {
        panic!("it stays open")
    };
    for r in m.rows.as_ref().expect("measured again") {
        assert!((r.measured + 16.0).abs() < 0.6, "{}", r.measured);
        assert_eq!(r.change, 0.0);
    }
    let said = v.chosen.clone().unwrap_or_default();
    assert!(said.contains("Clip gain changed on 2 clips"), "{said}");
    press(&mut v, "Close");
    assert!(v.modal.is_none());
}

#[test]
fn analysis_measures_and_each_page_shows_it() {
    let mut v = two_tones();
    v.choose("Analysis > Amplitude Statistics...", W, H);
    wait(&mut v);
    let t = words(&v);
    assert!(t.contains("RMS (average power)"), "{t}");
    assert!(t.contains("0:04 at 48000 Hz"), "{t}");
    for (tab, says) in [
        (0, "Average level at each frequency"),
        (2, "samples are exactly zero"),
        (3, "No clicks found."),
    ] {
        v.modal_act(&format!("tab:{tab}"));
        let t = words(&v);
        assert!(t.contains(says), "{tab}: {t}");
    }
    // Part of it only, when time is selected.
    v.modal_act("close");
    v.mt_selection = Some((1.0, 3.0));
    v.choose("Analysis > Frequency Analysis...", W, H);
    wait(&mut v);
    assert!(words(&v).contains("Measuring the time selection."));
}
