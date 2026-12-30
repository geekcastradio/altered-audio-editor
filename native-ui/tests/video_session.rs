// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The session's video in the native window: attach, move, remove, undo, save and reopen.
#![cfg(feature = "media")]

use aae_native_ui::session::file;
use aae_native_ui::session::model::{ChannelLayout, Session, Track};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::videoops::{timecode, video_time};
use std::path::{Path, PathBuf};

#[test]
fn the_video_is_kept_with_the_session() {
    let dir = std::env::temp_dir().join(format!("aae-video-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new("Episode", 48_000);
    s.tracks.push(Track::new("Host", ChannelLayout::Stereo));
    let original = dir.join("ep.altaudio");
    file::save(&s, &original, &[]).unwrap();

    let loaded = aae_native_ui::model::load(&original).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.tracks = loaded.tracks;
    v.master = loaded.master;
    v.history.clear(Some("Open"));
    v.session_source = Some((original.clone(), String::new()));
    assert!(v.master.video.is_none());

    let clip = dir.join("interview.mp4");
    assert!(v.set_video(clip.clone()));
    assert!(!v.set_video(clip.clone()), "the same video changes nothing");
    v.set_video_start("2.5");
    v.set_video_start("soon");
    assert_eq!(v.master.video.as_ref().unwrap().offset, 2.5);
    v.undo();
    assert_eq!(v.master.video.as_ref().unwrap().offset, 0.0);
    v.redo();
    // The tab shows where it starts and removes it.
    let (w, h) = (1600.0, 900.0);
    let id = aae_native_ui::videoops::ID;
    v.show_panel(id);
    let form = v.small_form(id, v.dock.rect(w, h, id));
    assert_eq!(form.field_text("number:starts"), "2.5");
    let stage = v.video_stage(v.dock.rect(w, h, id)).unwrap();
    v.click(w, h, stage.center());
    assert!(v.video_large);
    v.video_large = false;
    v.click(w, h, form.hits_of("video:remove").unwrap().center());
    assert!(v.master.video.is_none());
    v.undo();

    let target = dir.join("ep two.altaudio");
    let used = aae_native_ui::session_save::MediaUse {
        added: &v.media_src,
        rate: 48_000,
    };
    aae_native_ui::session_save::save(
        &original,
        &target,
        &v.tracks,
        &v.master,
        &used,
        Default::default(),
    )
    .unwrap();
    let back = aae_native_ui::model::load(&target).unwrap();
    let video = back.master.video.unwrap();
    assert_eq!((video.path, video.offset), (clip, 2.5));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_picture_follows_the_start_time() {
    assert_eq!(video_time(1.0, 2.0, 10.0), None);
    assert_eq!(video_time(3.0, 2.0, 10.0), Some(1.0));
    assert_eq!(video_time(13.0, 2.0, 10.0), None);
    // An unknown length never ends.
    assert_eq!(video_time(13.0, 2.0, 0.0), Some(11.0));
    assert_eq!(timecode(3661.5, 24.0), "01:01:01:12");
}

#[test]
fn a_video_mix_never_overwrites_its_video() {
    let a = PathBuf::from("a.mp4");
    assert!(aae_native_ui::video_mix::refuse(&a, 0.0, &a).is_some());
    assert!(aae_native_ui::video_mix::refuse(&a, -1.0, Path::new("b.mp4")).is_some());
    assert!(aae_native_ui::video_mix::refuse(&a, 0.0, Path::new("b.mp4")).is_none());
}
