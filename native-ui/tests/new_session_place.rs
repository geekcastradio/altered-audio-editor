// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A new session is made in a temporary folder. Once it is saved, nothing of it may be kept there:
//! the system empties that folder.
#![cfg(feature = "media")]

use aae_native_ui::audio::MediaSrc;
use aae_native_ui::session::file;
use aae_native_ui::session_save::{save, MediaUse};
use aae_native_ui::shell::{Scene, View};
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aae-place-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..4_800 {
        w.write_sample((i % 200) as i16 * 50).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn takes_go_beside_a_new_session_once_it_is_saved() {
    let dir = folder("takes");
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.join("settings"));
    v.new_session("Episode 12").unwrap();
    let made = v.session_source.clone().unwrap().0;
    let passing = made.parent().unwrap().to_path_buf();
    let before = v.take_dir().unwrap();
    assert!(!before.starts_with(&passing), "{before:?}");
    // As the window does after Save has a place and wrote it.
    v.save_to = Some(dir.join("show/Episode 12.altaudio"));
    v.unsaved_new = false;
    assert_eq!(v.take_dir().unwrap(), dir.join("show/Recordings"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_save_brings_in_what_an_older_version_left_in_the_temporary_folder() {
    let dir = folder("rescue");
    let mut v = View::demo(Scene::Multitrack);
    v.new_session("Episode 13").unwrap();
    let made = v.session_source.clone().unwrap().0;
    let take = made.parent().unwrap().join("Recordings/Host take 1.wav");
    wav(&take);
    let wave = aae_native_ui::media::wave_data(&take).unwrap();
    let pcm = aae_native_ui::sound::decode(&take, 48_000).unwrap();
    v.pending_src = Some(MediaSrc::File(take.clone()));
    v.insert_audio(true, wave, Some((pcm, 48_000)));
    let target = dir.join("Episode 13.altaudio");
    for _ in 0..2 {
        let used = MediaUse {
            added: &v.media_src,
            rate: 48_000,
        };
        let problems = save(
            &made,
            &target,
            &v.tracks,
            &v.master,
            &used,
            Default::default(),
        )
        .unwrap()
        .problems;
        assert!(problems.is_empty(), "{problems:?}");
    }
    std::fs::remove_file(&take).unwrap();
    let back = file::open(&target).unwrap();
    assert!(back.missing.is_empty());
    let kept = dir.join("Episode 13 media");
    assert_eq!(back.session.media[0].path, kept.join("Host take 1.wav"));
    let files = std::fs::read_dir(&kept).unwrap().count();
    assert_eq!(files, 1, "a second save uses the same copy");
    let _ = std::fs::remove_dir_all(dir);
}
