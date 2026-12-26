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
    for r in m.rows.as_ref().unwrap_or_else(|| panic!("{:?}", v.chosen)) {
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

/// Noise that is the same every time.
fn noise(seed: u32, frames: usize) -> Vec<f32> {
    let mut x = seed;
    (0..frames)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x as f32 / u32::MAX as f32 - 0.5) * 0.5
        })
        .collect()
}

/// Two mics: each person talks for two seconds in turn.
fn two_mics() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.tracks.clear();
    for who in 0..2 {
        let voice = noise(7 + who as u32, 48_000 * 8);
        let pcm: Vec<f32> = voice
            .iter()
            .enumerate()
            .flat_map(|(n, s)| {
                let talks = (n / 96_000) % 2 == who;
                let s = s * if talks { 1.0 } else { 0.01 };
                [s, s]
            })
            .collect();
        let wave = aae_native_ui::waveedit::wave_data(&format!("mic{who}.wav"), &pcm, 48_000, 2);
        v.playhead = 0.0;
        assert!(v.insert_audio(true, wave, Some((pcm.into(), 48_000))));
    }
    v.selected_clip = None;
    v.mt_selection = None;
    v
}

#[test]
fn auto_mic_mix_writes_a_volume_lane_for_each_mic_and_undo_takes_them_back() {
    let mut v = two_mics();
    v.choose("Multitrack > Auto Mic Mix and Talk Time...", W, H);
    press(&mut v, "Measure");
    wait(&mut v);
    let t = words(&v);
    assert!(t.contains("0:04 (50%)") || t.contains("(5"), "{t}");
    press(&mut v, "Write Volume Lanes");
    assert!(v.modal.is_none(), "{:?}", v.chosen);
    let s = v.session_now().unwrap();
    for t in &s.tracks {
        let e = t.envelopes.first().expect("a lane");
        assert!(e.points.iter().any(|p| p.value < -10.0), "turned down");
        assert!(e.points.iter().any(|p| p.value > -0.5), "and up");
    }
    v.undo();
    assert!(v.session_now().unwrap().tracks[0].envelopes.is_empty());
}

#[test]
fn match_eq_moves_a_dull_voice_toward_a_bright_one() {
    let mut v = View::demo(Scene::Multitrack);
    v.tracks.clear();
    for dull in [true, false] {
        let mut last = 0.0;
        let pcm: Vec<f32> = noise(9, 48_000 * 4)
            .into_iter()
            .flat_map(|s| {
                last += (s - last) * if dull { 0.25 } else { 1.0 };
                [last, last]
            })
            .collect();
        let wave = aae_native_ui::waveedit::wave_data("v.wav", &pcm, 48_000, 2);
        v.playhead = 0.0;
        assert!(v.insert_audio(true, wave, Some((pcm.into(), 48_000))));
    }
    v.selected_track = Some(0);
    v.mt_selection = None;
    v.choose("Effects > Match EQ...", W, H);
    press(&mut v, "Match");
    wait(&mut v);
    let t = words(&v);
    assert!(t.contains("The tone differed by"), "{t}");
    press(&mut v, "Add EQ to Track");
    let s = v.session_now().unwrap();
    let chain = &s.tracks[0].effects;
    assert_eq!(chain.slots[0].effect, "altaudio.parametric_eq");
    assert!(chain.slots[0].params["hs_gain"] > 1.0, "more treble");
}

#[test]
fn isolated_clips_are_found_and_only_the_ticked_ones_go() {
    let mut v = View::demo(Scene::Multitrack);
    v.tracks.clear();
    let pcm = vec![0.1f32; 48_000];
    let wave = aae_native_ui::waveedit::wave_data("bump.wav", &pcm, 48_000, 2);
    v.playhead = 5.0;
    assert!(v.insert_audio(true, wave, Some((pcm.into(), 48_000))));
    v.choose("Multitrack > Find Isolated Short Clips...", W, H);
    press(&mut v, "Search");
    assert!(words(&v).contains("0.50 s"), "{}", words(&v));
    v.modal_act("one:0");
    press(&mut v, "Remove Checked (1)");
    assert!(v.tracks[0].clips.is_empty());
    assert!(words(&v).contains("No isolated short clips found"));
    v.undo();
    assert_eq!(v.tracks[0].clips.len(), 1);
}

#[test]
fn reduce_bleed_cleans_into_copies_beside_the_session() {
    let dir = std::env::temp_dir().join(format!("aae-bleed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.tracks.clear();
    let (own, other) = (noise(3, 48_000 * 6), noise(4, 48_000 * 6));
    // The other voice is heard on this mic too, a little later and quieter.
    let mixes = [
        own.iter()
            .enumerate()
            .map(|(n, s)| s * 0.02 + if n > 100 { other[n - 100] * 0.4 } else { 0.0 })
            .collect::<Vec<f32>>(),
        other.clone(),
    ];
    for m in mixes {
        let pcm: Vec<f32> = m.into_iter().flat_map(|s| [s, s]).collect();
        let wave = aae_native_ui::waveedit::wave_data("m.wav", &pcm, 48_000, 2);
        v.playhead = 0.0;
        assert!(v.insert_audio(true, wave, Some((pcm.into(), 48_000))));
    }
    v.selected_track = Some(0);
    let path = "Multitrack > Reduce Bleed...";
    v.choose(path, W, H);
    press(&mut v, "Reduce Bleed");
    wait(&mut v);
    assert!(
        words(&v).contains("Save the session first"),
        "{}",
        words(&v)
    );
    v.modal_act("close");
    let show = dir.join("show.altaudio");
    let empty = aae_native_ui::session::model::Session::new("show", 48_000);
    aae_native_ui::session::file::save(&empty, &show, &[]).unwrap();
    v.session_source = Some((show, String::new()));
    let before = v.tracks[0].clips[0].media;
    v.choose(path, W, H);
    press(&mut v, "Reduce Bleed");
    wait(&mut v);
    let t = words(&v);
    assert!(t.contains("Cleaned 1 clip"), "{t}");
    assert_ne!(v.tracks[0].clips[0].media, before);
    let made = std::fs::read_dir(dir.join("Bleed Reduced"))
        .unwrap()
        .count();
    assert_eq!(made, 1);
    v.undo();
    assert_eq!(v.tracks[0].clips[0].media, before);
    let _ = std::fs::remove_dir_all(&dir);
}

fn key(v: &mut View, ctrl: bool, shift: bool, key: &str) -> bool {
    v.catch_keys(&aae_native_ui::keys::Press {
        ctrl,
        alt: false,
        shift,
        key: key.into(),
    })
}

#[test]
fn a_shortcut_is_changed_moved_and_kept_for_the_next_start() {
    let dir = std::env::temp_dir().join(format!("aae-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.clone());
    v.choose("Help > Keyboard Shortcuts", W, H);
    v.type_text("new session");
    assert!(words(&v).contains("File > New Session"));
    assert!(!words(&v).contains("Edit > Undo"));
    press(&mut v, "Change");
    assert!(key(&mut v, true, true, "F9"));
    assert!(words(&v).contains("Ctrl+Shift+F9"));
    // Keys another command holds are moved only when asked.
    press(&mut v, "Change");
    assert!(key(&mut v, true, false, "S"));
    assert!(words(&v).contains("Ctrl+S is used by File > Save"));
    press(&mut v, "Move");
    assert!(words(&v).contains("Ctrl+S was removed from File > Save"));
    let mut next = View::demo(Scene::Multitrack);
    next.settings_dir = Some(dir.clone());
    next.load_shortcuts();
    let press_s = aae_native_ui::keys::Press {
        ctrl: true,
        alt: false,
        shift: false,
        key: "S".into(),
    };
    let how = next.command_for(&press_s);
    assert_eq!(how.as_deref(), Some("File > New Session..."));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_guide_is_searched_and_read() {
    let mut v = View::demo(Scene::Multitrack);
    v.choose("Help > User Guide", W, H);
    assert!(words(&v).contains("Start here"));
    v.type_text("soundboard");
    assert!(words(&v).contains("Soundboard"));
    v.modal_act("close");
    v.choose("Help > About Altered Audio Editor", W, H);
    press(&mut v, "Open source notices");
    assert!(words(&v).contains("roxmltree"));
    v.modal_act("close");
    v.went_wrong("The disk is full");
    v.choose("Help > Show Log...", W, H);
    assert!(words(&v).contains("The disk is full"));
    press(&mut v, "Copy");
    assert!(v.want_copy.is_some_and(|t| t.contains("The disk is full")));
}
