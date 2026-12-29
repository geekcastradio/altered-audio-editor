// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A session shows at once with a stand-in for each file, and what is read takes its place.
#![cfg(feature = "media")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aae_native_ui::session_reading::{stand_in, Reading, Waits};
use aae_native_ui::shell::{Scene, View};

fn tone(path: &Path) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for n in 0..44_100 * 3 {
        let x = ((n as f32 * 0.05).sin() * 9_000.0) as i16;
        w.write_sample(x).unwrap();
        w.write_sample(x).unwrap();
    }
    w.finalize().unwrap();
}

fn until(v: &mut View, done: impl Fn(&View) -> bool) {
    let begun = Instant::now();
    while !done(v) {
        assert!(begun.elapsed() < Duration::from_secs(20), "it never came");
        v.session_files_read();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A view that plays `paths`, each behind a stand-in, as just after opening.
fn opened(paths: &[PathBuf]) -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.files.clear();
    v.media.clear();
    let mut files = Vec::new();
    for p in paths {
        let w = Arc::new(stand_in(p, (44_100, 2, 44_100 * 3)));
        v.waits.push(Waits {
            wave: Arc::downgrade(&w),
            path: p.clone(),
            share: 0.0,
        });
        files.push((p.clone(), None, Arc::downgrade(&w)));
        v.media.push(Some(w));
    }
    let names: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    v.list_session_files(&names);
    v.readings.push(Reading::start(files, Some(48_000), || {}));
    v
}

#[test]
fn files_come_in_behind_the_session() {
    let dir = std::env::temp_dir().join(format!("aae-reading-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b, bad) = (dir.join("a.wav"), dir.join("b.wav"), dir.join("bad.wav"));
    tone(&a);
    tone(&b);
    std::fs::write(&bad, b"this is no sound").unwrap();
    let mut v = opened(&[a.clone(), b, bad]);
    assert!(v.media.iter().flatten().all(|w| w.is_stand_in()));
    assert_eq!(v.files.len(), 3);
    until(&mut v, |v| v.waits.is_empty());
    assert_eq!(v.media.iter().flatten().count(), 2, "one cannot be read");
    assert!(v
        .media
        .iter()
        .flatten()
        .all(|w| !w.is_stand_in() && w.length == 132_300));
    let ready = v
        .files
        .iter()
        .filter(|f| f.error.is_none() && f.doc.is_some());
    assert_eq!(ready.count(), 2);
    assert!(v
        .files
        .iter()
        .any(|f| f.name == "bad.wav" && f.error.is_some()));
    // The rows and the clips share one waveform.
    let row = v
        .files
        .iter()
        .find(|f| f.path.as_ref() == Some(&a))
        .unwrap();
    assert!(Arc::ptr_eq(&row.wave, v.media[0].as_ref().unwrap()));

    // One that is opened too early opens when it is there.
    let mut v = opened(std::slice::from_ref(&a));
    v.open_file(0);
    if v.scene != Scene::Waveform {
        assert!(v.chosen.clone().unwrap().contains("still being read"));
    }
    until(&mut v, |v| v.scene == Scene::Waveform);
    assert!(v.wave_doc.is_some());

    // Stopped: what has no waveform yet is listed as not read.
    let mut v = opened(std::slice::from_ref(&a));
    v.readings.clear();
    assert_eq!(v.stop_session_files(), 1);
    assert!(v.media[0].is_none() && v.files[0].error.is_some());

    // The other missing files are looked for beside the one that was found.
    let gone = PathBuf::from("/nowhere/b.wav");
    v.list_unread(&gone, None, true);
    assert_eq!(v.missing_beside(&a), [(gone, dir.join("b.wav"))]);
    std::fs::remove_dir_all(&dir).unwrap();
}
