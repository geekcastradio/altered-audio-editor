// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Save in the Waveform editor: the open file is written over as it was, after the questions that
//! Settings and the session ask for.
#![cfg(feature = "media")]

use aae_native_ui::codecs::probe;
use aae_native_ui::shell::{Scene, View};
use std::path::{Path, PathBuf};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Four seconds of a tone at 44.1 kHz, mono, 24-bit.
fn wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..44_100 * 4 {
        let s = (i as f32 * 0.03).sin() * 0.3;
        w.write_sample((s * 8_388_607.0) as i32).unwrap();
    }
    w.finalize().unwrap();
}

/// A window with the file open in the Waveform editor, and its folder.
fn setup(name: &str, settings: serde_json::Value) -> (PathBuf, PathBuf, View) {
    let dir = std::env::temp_dir().join(format!("aae-over-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("talk.wav");
    wav(&path);
    let mut v = View::empty();
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    v.save_value("app.settings", settings);
    open(&mut v, &path);
    (dir, path, v)
}

fn open(v: &mut View, path: &Path) {
    let wave = aae_native_ui::media::wave_data(path).unwrap();
    let pcm = aae_native_ui::sound::decode(path, 48_000).unwrap();
    v.add_file(wave);
    let i = v.files.len() - 1;
    v.files[i].path = Some(path.to_path_buf());
    let open = v.wave.clone();
    v.open_audio(&open, pcm, 48_000);
    v.files[i].path = Some(path.to_path_buf());
    v.selected_file = Some(i);
    assert!(v.scene == Scene::Waveform);
}

/// Takes the first second out.
fn cut(v: &mut View) {
    v.selection = Some((0.0, 44_100.0));
    v.choose("Edit > Delete", W, H);
}

fn save(v: &mut View) {
    v.choose("File > Save Audio", W, H);
    work(v);
}

fn work(v: &mut View) {
    for _ in 0..4000 {
        if !v.modal_tick() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the save did not end");
}

fn asked(v: &View) -> String {
    v.dialog.clone().unwrap_or_default()
}

#[test]
fn a_file_is_written_over_as_it_was() {
    let (dir, path, mut v) = setup("plain", serde_json::json!({}));
    cut(&mut v);
    save(&mut v);
    assert!(
        v.chosen.as_deref().unwrap().starts_with("Saved talk.wav"),
        "{:?}",
        v.chosen
    );
    let now = probe(&path).unwrap();
    assert_eq!(
        (now.sample_rate, now.channels, now.bit_depth),
        (44_100, 1, Some(24))
    );
    assert!(now.length.abs_diff(44_100 * 3) < 8, "{}", now.length);
    assert!(!v.file_dirty(0));
    // The edit can still be undone and saved again.
    assert!(v.undo().is_some());
    save(&mut v);
    assert!(probe(&path).unwrap().length.abs_diff(44_100 * 4) < 8);
    let left = std::fs::read_dir(&dir).unwrap().flatten();
    let odd = left.filter(|e| e.file_name().to_string_lossy().contains(".saving"));
    assert_eq!(odd.count(), 0, "nothing is left beside it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_can_ask_first_and_cancel_writes_nothing() {
    let (dir, path, mut v) = setup("ask", serde_json::json!({ "askBeforeSave": true }));
    let before = std::fs::read(&path).unwrap();
    cut(&mut v);
    save(&mut v);
    assert!(
        asked(&v).starts_with("ask:save-over:Original"),
        "{}",
        asked(&v)
    );
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join("save-over.png"), png).unwrap();
    }
    v.save_answer("Cancel");
    work(&mut v);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    save(&mut v);
    v.save_answer("Save");
    work(&mut v);
    assert_ne!(std::fs::read(&path).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clips_that_play_the_file_are_asked_about_and_play_what_was_saved() {
    let (dir, path, mut v) = setup("clips", serde_json::json!({}));
    v.choose("View > Multitrack Editor", W, H);
    v.new_session("Show").unwrap();
    v.add_track();
    v.selected_track = Some(0);
    let i = v
        .files
        .iter()
        .position(|f| f.path.as_deref() == Some(path.as_path()))
        .unwrap();
    v.pick_files(&[i]);
    v.context_act("insert:here", W, H);
    assert_eq!(v.tracks[0].clips.len(), 1, "{:?}", v.chosen);
    v.selected_file = Some(i);
    v.open_file(i);
    cut(&mut v);
    save(&mut v);
    assert!(
        asked(&v).starts_with("ask:save-over:Clips"),
        "{}",
        asked(&v)
    );
    v.save_answer("Save");
    work(&mut v);
    let m = v.tracks[0].clips[0].media.unwrap();
    let long = v.media[m].as_ref().unwrap().length;
    assert!(long.abs_diff(44_100 * 3) < 8, "{long}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_written_as_it_was_goes_to_save_as() {
    let (dir, path, mut v) = setup("odd", serde_json::json!({}));
    let other = dir.join("talk.ogg");
    std::fs::rename(&path, &other).unwrap();
    v.files[0].path = Some(other);
    v.choose("File > Save Audio", W, H);
    assert!(v.export_box().is_some(), "{:?}", v.chosen);
    let _ = std::fs::remove_dir_all(&dir);
}
