// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Edit File Tags and Clear Cache.
#![cfg(feature = "media")]

use aae_native_ui::audio::MediaSrc;
use aae_native_ui::shell::{Scene, View};
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aae-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    (0..4_800).for_each(|i| w.write_sample((i % 100) as i16).unwrap());
    w.finalize().unwrap();
}

#[test]
fn tags_are_typed_saved_and_emptied() {
    let dir = folder("tags");
    let path = dir.join("show.wav");
    wav(&path);
    let mut v = View::demo(Scene::Multitrack);
    v.size = (1600.0, 900.0);
    let save = |v: &mut View, title: &str| {
        v.open_tags(&path);
        assert!(v.modal.is_some());
        v.modal_typed("words:title", title);
        v.modal_act("tags-save");
        assert_eq!(v.chosen.as_deref(), Some("Tags saved."));
    };
    let title = || aae_native_ui::export::tags::read_tags(&path).title;
    save(&mut v, "Episode 1");
    assert_eq!(title().as_deref(), Some("Episode 1"));
    save(&mut v, "");
    assert_eq!(title().unwrap_or_default(), "");
    assert_eq!(hound::WavReader::open(&path).unwrap().len(), 4_800);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clearing_the_cache_keeps_what_is_used() {
    let dir = folder("cache");
    let cache = dir.join("cache");
    let results = cache.join("wave-fx");
    std::fs::create_dir_all(&results).unwrap();
    std::fs::create_dir_all(cache.join("recordings")).unwrap();
    std::fs::write(
        dir.join("cache-folder.txt"),
        cache.to_string_lossy().as_bytes(),
    )
    .unwrap();
    let (used, spare, take) = (
        results.join("used.wav"),
        results.join("spare.wav"),
        cache.join("recordings/take.wav"),
    );
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    for p in [&used, &spare, &take] {
        wav(p);
        let f = std::fs::File::options().write(true).open(p).unwrap();
        f.set_modified(old).unwrap();
    }
    let mut v = View::demo(Scene::Multitrack);
    v.size = (1600.0, 900.0);
    v.settings_dir = Some(dir.clone());
    v.media_src.push((90, MediaSrc::File(used.clone())));
    v.choose("Edit > Clear Cache", 1600.0, 900.0);
    while v.poll_clearing() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(used.exists() && take.exists());
    assert!(!spare.exists(), "{:?}", v.chosen);
    let _ = std::fs::remove_dir_all(&dir);
}
