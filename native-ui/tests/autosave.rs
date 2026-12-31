// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native window's crash-recovery copy, read back the way the app looks for one.
#![cfg(feature = "media")]

use aae_native_ui::autosave::Autosave;
use aae_native_ui::session::file;
use aae_native_ui::session::model::{ChannelLayout, Session, Track};
use aae_native_ui::shell::{Scene, View};

#[test]
fn unsaved_changes_are_copied_and_cleared() {
    let dir = std::env::temp_dir().join(format!("aae-autosave-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new("Episode", 48_000);
    s.tracks.push(Track::new("Host", ChannelLayout::Stereo));
    let original = dir.join("ep.altaudio");
    file::save(&s, &original, &[]).unwrap();
    let before = std::fs::read(&original).unwrap();

    let loaded = aae_native_ui::model::load(&original).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.tracks = loaded.tracks;
    v.master = loaded.master;
    v.history.clear(Some("Open"));
    v.session_source = Some((original.clone(), String::new()));
    let folder = dir.join("autosave");
    let mut a = Autosave::default();
    // Nothing changed yet.
    assert!(!a.write(&v, &folder).unwrap());

    v.selected_track = Some(0);
    v.choose(
        "Multitrack > Tracks > Add Track > Add Stereo Track",
        1600.0,
        900.0,
    );
    assert!(a.write(&v, &folder).unwrap(), "{:?}", v.chosen);
    // The window is this running test, so its own copy is not offered while it lives. Read the
    // files directly.
    let copy = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "altaudio"))
        .unwrap();
    let back = file::open(&copy).unwrap().session;
    assert_eq!(back.tracks.len(), v.tracks.len());
    assert_ne!(
        back.id, s.id,
        "never the app's own autosave of this session"
    );
    assert_eq!(std::fs::read(&original).unwrap(), before);

    // The drive with the session on it goes away: what is not saved is still kept.
    let away = dir.join("away.altaudio");
    std::fs::rename(&original, &away).unwrap();
    v.choose(
        "Multitrack > Tracks > Add Track > Add Stereo Track",
        1600.0,
        900.0,
    );
    assert!(a.write(&v, &folder).unwrap());
    let back = file::open(&copy).unwrap().session;
    assert_eq!(back.tracks.len(), v.tracks.len());
    // One that never saw it says so.
    assert!(Autosave::default().write(&v, &folder).is_err());
    std::fs::rename(&away, &original).unwrap();

    a.clear(v.session_source.as_ref().map(|s| s.0.as_path()), &folder);
    assert!(!copy.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
