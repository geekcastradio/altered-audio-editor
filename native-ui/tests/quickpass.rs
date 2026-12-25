// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The QuickPass panel, pressed as a person would press it.
#![cfg(feature = "media")]

use aae_native_ui::audio::MediaSrc;
use aae_native_ui::quickpass::{ID, PRESETS_KEY};
use aae_native_ui::shell::{Scene, View};
use std::path::{Path, PathBuf};

const W: f32 = 1600.0;
const H: f32 = 1400.0;
const RATE: u32 = 48_000;

/// A second of tone, two of near silence with a click in them, and a second of tone.
fn wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..RATE * 4 {
        let tone = (i as f32 * 0.05).sin() * 12_000.0;
        let v = match i {
            100_000 => 20_000.0,
            48_000..144_000 => 0.0,
            _ => tone,
        };
        w.write_sample(v as i16).unwrap();
    }
    w.finalize().unwrap();
}

fn setup(name: &str) -> (PathBuf, View) {
    let dir = std::env::temp_dir().join(format!("aae-qp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("talk.wav");
    wav(&file);
    let mut v = View::empty();
    v.settings_dir = Some(dir.clone());
    v.size = (W, H);
    v.new_session("Show").unwrap();
    v.save_to = Some(dir.join("Show.altaudio"));
    v.scene = Scene::Multitrack;
    let wave = aae_native_ui::media::wave_data(&file).unwrap();
    let pcm = aae_native_ui::sound::decode(&file, RATE).unwrap();
    v.pending_src = Some(MediaSrc::File(file));
    v.insert_audio(false, wave, Some((pcm, RATE)));
    v.show_panel(ID);
    (dir, v)
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(W as usize, H as usize, 1.0, v);
        let png = aae_native_ui::encode_png(W as u32, H as u32, &c.to_rgba());
        std::fs::write(Path::new(&to).join(name), png).unwrap();
    }
}

fn press(v: &mut View, act: &str) {
    let form = v.small_form(ID, v.dock.rect(W, H, ID));
    let at = form.hits_of(act).unwrap_or_else(|| panic!("no {act}"));
    v.click(W, H, at.center());
}

fn pick(v: &mut View, list: &str, act: &str) {
    press(v, &format!("list:qp-{list}"));
    let (_, from, rows) = v.small.list.clone().expect("a list");
    let n = rows.iter().position(|r| r.1 == act).expect(act);
    let b = aae_native_ui::small_panels::list_box(from, rows.len(), H);
    v.click(
        W,
        H,
        egui::pos2(b.center().x, b.min.y + 4.0 + 20.0 * n as f32 + 6.0),
    );
}

fn scan(v: &mut View) {
    press(v, "scan:");
    assert!(v.quickpass.busy());
    v.quickpass_wait();
}

fn track(v: &View) -> usize {
    v.tracks.iter().position(|t| !t.clips.is_empty()).unwrap()
}

#[test]
fn a_silence_is_found_stripped_and_comes_back_with_undo() {
    let (dir, mut v) = setup("strip");
    // The click is shorter than a sound has to be, so it goes with the silence around it.
    scan(&mut v);
    assert_eq!(v.quickpass.found.len(), 1, "{:?}", v.quickpass.found);
    let t = track(&v);
    press(&mut v, "fix-all:");
    let clips = &v.tracks[t].clips;
    assert_eq!(clips.len(), 2);
    let gap = clips[1].start - (clips[0].start + clips[0].length);
    let keep = v.quickpass.s().keep_ms as f32 / 1000.0;
    assert!((gap - (2.0 - keep)).abs() < 0.05, "{gap}");
    assert_eq!(v.quickpass.done.values().next(), Some(&"Removed"));
    assert_eq!(v.undo().as_deref(), Some("Strip Silence"));
    assert_eq!(v.tracks[t].clips.len(), 1);
    // The list is as it was before the fix, ready to be fixed again.
    v.quickpass_follow();
    assert!(v.quickpass.done.is_empty());
    press(&mut v, "fix-all:");
    assert_eq!(v.tracks[t].clips.len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn turning_down_splitting_and_marking() {
    let (dir, mut v) = setup("ways");
    let t = track(&v);
    scan(&mut v);
    pick(&mut v, "fixes", "action:duck");
    press(&mut v, "fix-all:");
    assert_eq!(v.tracks[t].clips.len(), 1);
    assert_eq!(v.undo().as_deref(), Some("Turn Down Silence"));
    v.quickpass_follow();
    pick(&mut v, "fixes", "action:split");
    press(&mut v, "fix-all:");
    assert_eq!(v.tracks[t].clips.len(), 3);
    assert_eq!(v.chosen_clips(), [(t, 1)]);
    v.undo();
    v.quickpass_follow();
    pick(&mut v, "fixes", "action:mark");
    // One is picked first: the playhead goes there.
    let id = v.quickpass.found[0].id.clone();
    press(&mut v, &format!("row:{id}"));
    assert!((v.playhead - 1.0).abs() < 0.05, "{}", v.playhead);
    press(&mut v, "fix:");
    assert_eq!(v.master.markers[0].name, "Silence 1");
    assert!((v.master.markers[0].duration - 2.0).abs() < 0.05);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_click_is_repaired_in_a_copy() {
    let (dir, mut v) = setup("click");
    let t = track(&v);
    let before = v.tracks[t].clips[0].clone();
    pick(&mut v, "scan", "scan-for:clicks");
    assert_eq!(v.quickpass.preset, "Remove Clicks");
    scan(&mut v);
    let near = |f: &&aae_native_ui::quickpass_scan::Finding| (f.start - 100_000.0).abs() < 100.0;
    let id = v
        .quickpass
        .found
        .iter()
        .find(near)
        .expect("the click")
        .id
        .clone();
    press(&mut v, &format!("row:{id}"));
    shot(&v, "qp-list.png");
    press(&mut v, "fix:");
    while v.poll_part_work() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        v.quickpass.done.get(&id),
        Some(&"Repaired"),
        "{:?}",
        v.chosen
    );
    let made = dir.join("Repaired/talk Repaired.wav");
    let kept: Vec<f32> = hound::WavReader::open(&made)
        .unwrap()
        .samples::<f32>()
        .map(Result::unwrap)
        .collect();
    assert_eq!(kept.len(), RATE as usize * 4);
    let left = kept[99_900..100_100]
        .iter()
        .fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(left < 0.1, "the click is still {left}");
    assert_ne!(v.tracks[t].clips[0].media, before.media);
    assert_eq!(v.undo().as_deref(), Some("Repair Click"));
    assert_eq!(v.tracks[t].clips[0].media, before.media);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn settings_are_typed_and_presets_kept() {
    let (dir, mut v) = setup("presets");
    press(&mut v, "view:1");
    shot(&v, "qp-settings.png");
    press(&mut v, "number:minQuietSec");
    v.small.typing.as_mut().unwrap().2 = "750".into();
    v.small_commit();
    assert_eq!(v.quickpass.s().min_quiet_sec, 0.75);
    press(&mut v, "levels:");
    v.quickpass_wait();
    press(&mut v, "save:");
    assert!(v.dialog.is_some());
    v.quickpass_named("My Pauses");
    v.dialog = None;
    let kept = v.quickpass.s().clone();
    let mut again = View::empty();
    again.settings_dir = Some(dir.clone());
    again.quickpass_kept();
    assert_eq!(again.quickpass.preset, "My Pauses");
    assert_eq!(again.quickpass.s(), &kept);
    // Its own name cannot be taken, and a saved one can be thrown away.
    v.quickpass_named("Default");
    assert_eq!(v.quickpass.mine.len(), 1);
    press(&mut v, "forget:");
    assert!(v.quickpass.mine.is_empty());
    let all = aae_native_ui::session::preferences::load_preferences(&dir);
    assert_eq!(all[PRESETS_KEY], serde_json::json!([]));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_open_file_is_scanned_in_the_waveform_editor() {
    let (dir, mut v) = setup("file");
    let file = dir.join("talk.wav");
    v.add_file(aae_native_ui::media::wave_data(&file).unwrap());
    let open = v.wave.clone();
    let pcm = aae_native_ui::sound::decode(&file, RATE).unwrap();
    v.open_audio(&open, pcm, RATE);
    v.scene = Scene::Waveform;
    assert_eq!(v.scene, Scene::Waveform);
    v.show_panel(ID);
    scan(&mut v);
    assert_eq!(v.quickpass.found.len(), 1);
    pick(&mut v, "fixes", "action:mark");
    press(&mut v, "fix-all:");
    assert_eq!(v.wave_doc.as_ref().unwrap().cues().len(), 1);
    v.undo();
    v.quickpass_follow();
    pick(&mut v, "fixes", "action:remove");
    pick(&mut v, "gaps", "ripple:track");
    press(&mut v, "fix-all:");
    let long = v.wave_doc.as_ref().unwrap().length() as f32 / RATE as f32;
    assert!(long < 2.5, "{long}");
    let _ = std::fs::remove_dir_all(dir);
}

/// A track left out stays the one left out when the tracks are put in another order.
#[test]
fn a_track_left_out_is_known_by_its_name() {
    let mut v = View::demo(Scene::Multitrack);
    let all = v.quickpass_clips();
    v.tracks[1].name = "Guest".into();
    v.quickpass.skipped.insert(v.called(1));
    assert!(v.quickpass_clips().len() < all.len());
    v.tracks.swap(0, 1);
    assert!(v.quickpass_clips().iter().all(|(t, _)| *t != 0));
    assert!(v.quickpass_clips().iter().any(|(t, _)| *t == 1));
}
