// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Settings > Session Media: the session's audio is kept in the folder beside it.
#![cfg(feature = "media")]

use aae_native_ui::audio::MediaSrc;
use aae_native_ui::shell::{Scene, View};
use serde_json::json;
use std::path::{Path, PathBuf};

fn wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    (0..48_000).for_each(|_| w.write_sample(900i16).unwrap());
    w.finalize().unwrap();
}

/// A session kept in `show/`, with a clip of a file outside that folder.
fn setup(name: &str, settings: serde_json::Value) -> (PathBuf, View) {
    let dir = std::env::temp_dir().join(format!("aae-media-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("show")).unwrap();
    let file = dir.join("take.wav");
    wav(&file);
    let mut v = View::empty();
    v.settings_dir = Some(dir.clone());
    v.save_value("app.settings", settings);
    v.load_settings();
    v.new_session("Show").unwrap();
    v.save_to = Some(dir.join("show/Show.altaudio"));
    v.scene = Scene::Multitrack;
    let wave = aae_native_ui::media::wave_data(&file).unwrap();
    let pcm = aae_native_ui::sound::decode(&file, 48_000).unwrap();
    v.pending_src = Some(MediaSrc::File(file));
    v.insert_audio(false, wave, Some((pcm, 48_000)));
    (dir, v)
}

#[test]
fn a_save_copies_in_what_is_outside_when_settings_say_so() {
    let (dir, mut v) = setup(
        "on",
        json!({ "copyMedia": "always", "mediaFolder": "Sound" }),
    );
    let outside = v.media_outside(&[dir.join("take.wav"), dir.join("show/own.wav")]);
    assert_eq!(outside, [dir.join("take.wav")]);
    assert!(v.save_session());
    assert!(v.session_save.is_none(), "the copies come first");
    while v.poll_collect() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let copy = dir.join("show/Sound/take.wav");
    assert!(copy.is_file());
    assert!(dir.join("take.wav").is_file(), "the original stays");
    assert!(
        v.session_save.is_some(),
        "then it is saved, with no sound output too"
    );
    assert_eq!(v.session_now().unwrap().media[0].path, copy);
    // The next save has nothing to copy.
    v.session_save = None;
    assert!(v.save_session());
    assert!(v.session_save.is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn nothing_is_copied_otherwise() {
    for off in [
        json!({}),
        json!({ "copyMedia": "always", "collectOnSave": false }),
    ] {
        let (dir, mut v) = setup("off", off);
        assert!(v.save_session());
        assert!(v.session_save.is_some());
        assert!(!dir.join("show/Audio").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Settings > Cache: a recording still in the cache becomes a checked FLAC when it is saved.
#[test]
fn a_save_writes_recordings_in_the_cache_as_flac_when_settings_say_so() {
    let (dir, mut v) = setup("flac", json!({ "compressCache": true }));
    let cache = dir.join("cache");
    std::fs::create_dir_all(cache.join("recordings")).unwrap();
    std::fs::write(
        dir.join("cache-folder.txt"),
        cache.to_string_lossy().as_ref(),
    )
    .unwrap();
    let file = cache.join("recordings/take 1.wav");
    wav(&file);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let open = std::fs::File::options().write(true).open(&file).unwrap();
    open.set_modified(old).unwrap();
    drop(open);
    let wave = aae_native_ui::media::wave_data(&file).unwrap();
    let pcm = aae_native_ui::sound::decode(&file, 48_000).unwrap();
    v.pending_src = Some(MediaSrc::File(file.clone()));
    v.insert_audio(false, wave, Some((pcm, 48_000)));
    assert!(v.save_session());
    assert!(v.session_save.is_none(), "the FLAC comes first");
    while v.poll_collect() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(v.session_save.is_some());
    let flac = file.with_extension("flac");
    assert!(flac.is_file() && file.is_file(), "the WAV stays for Undo");
    let s = v.session_now().unwrap();
    assert!(s.media.iter().any(|m| m.path == flac));
    assert!(s.media.iter().all(|m| m.path != file));
    assert!(s.media.iter().any(|m| m.path == dir.join("take.wav")));
    let _ = std::fs::remove_dir_all(dir);
}
