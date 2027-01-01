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
    v.double_click(w, h, stage.center());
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

/// Which video a session shows can be changed from its bar, from a clip and from the Files panel,
/// and it lines up with the clip of its own sound (issue 493).
#[test]
fn another_video_of_the_session_can_be_shown() {
    use aae_native_ui::context::Item;
    fn act(rows: &[Item], label: &str) -> String {
        let all = rows.iter().chain(rows.iter().flat_map(|r| &r.sub));
        let mut found = all.filter(|r| r.label == label);
        let row = found.next().unwrap_or_else(|| panic!("no {label}"));
        assert!(!row.off, "{label} is off");
        row.act.clone()
    }
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    v.scene = Scene::Multitrack;
    let (one, two) = (PathBuf::from("one.mp4"), PathBuf::from("two.mkv"));
    // Two files of the session are videos, and a clip plays the second from 1.5 seconds in.
    for path in [&one, &two] {
        v.list_read(Some(path), aae_native_ui::waveform::demo(), None, 48_000);
    }
    let first = v.files.iter().position(|f| f.path.as_ref() == Some(&one));
    let wave = v.files.last().unwrap().wave.clone();
    v.media = vec![Some(wave)];
    v.tracks[0].clips[0].media = Some(0);
    v.tracks[0].clips[0].offset = 1.5;
    assert!(v.set_video(one.clone()));
    let starts = f64::from(v.tracks[0].clips[0].start) - 1.5;
    let shows = |v: &View| v.master.video.clone().map(|s| (s.path, s.offset));
    let near = |v: &View, path: &PathBuf, at: f64| {
        let (p, o) = shows(v).unwrap();
        assert_eq!(&p, path);
        assert!((o - at).abs() < 0.002, "{o} for {at}");
    };
    let menu = |v: &mut View, target: &str| {
        v.open_context(target, egui::pos2(700.0, 200.0));
        v.context.take().unwrap().rows
    };
    // From the bar.
    let rows = menu(&mut v, "video-bar");
    v.context_act(&act(&rows, "two.mkv"), w, h);
    near(&v, &two, starts);
    v.undo();
    near(&v, &one, 0.0);
    // From the clip.
    (v.selected_track, v.selected_clip) = (Some(0), Some((0, 0)));
    let rows = menu(&mut v, "clip");
    v.context_act(&act(&rows, "Show This Clip's Video"), w, h);
    near(&v, &two, starts);
    // Its sound deleted, the picture goes too, as one step.
    let clips = v.tracks[0].clips.len();
    v.delete_selected();
    assert!(shows(&v).is_none());
    assert_eq!(v.tracks[0].clips.len(), clips - 1);
    v.undo();
    near(&v, &two, starts);
    assert_eq!(v.tracks[0].clips.len(), clips);
    v.redo();
    assert!(shows(&v).is_none());
    v.undo();
    // So it does with its track, but not while another piece of the sound is left.
    v.selected_track = Some(0);
    v.delete_track();
    assert!(shows(&v).is_none());
    v.undo();
    let mut piece = v.tracks[0].clips[0].clone();
    piece.start += 100.0;
    v.tracks[0].clips.push(piece);
    (v.selected_track, v.selected_clip) = (Some(0), Some((0, 0)));
    v.delete_selected();
    assert!(shows(&v).is_some());
    v.undo();
    v.tracks[0].clips.pop();
    // From the Files panel. No clip plays this one, so it starts where the other did.
    v.selected_file = first;
    let rows = menu(&mut v, "file");
    v.context_act(&act(&rows, "Use as the Session's Video"), w, h);
    near(&v, &one, starts);
    assert!(v.plays_file(&one), "its sound comes with it");
    // And away.
    let rows = menu(&mut v, "video-bar");
    v.context_act(&act(&rows, "Remove Video"), w, h);
    assert!(shows(&v).is_none());
    assert!(!v.plays_file(&one), "its sound goes with it");
    assert!(v.plays_file(&two), "another video's sound stays");
    v.undo();
    assert!(shows(&v).is_some() && v.plays_file(&one));
    v.redo();
    // With no bar left, the ruler and the lanes have the way to a video.
    for target in ["ruler", "lane"] {
        let rows = menu(&mut v, target);
        v.context_act(&act(&rows, "one.mp4"), w, h);
        assert_eq!(shows(&v).unwrap().0, one, "{target}");
        assert!(v.plays_file(&one));
        let rows = menu(&mut v, target);
        assert!(rows.iter().all(|r| r.label != "Add Video"));
        let rows = menu(&mut v, "video-bar");
        v.context_act(&act(&rows, "Remove Video"), w, h);
        assert!(shows(&v).is_none());
    }
    // Put down again from the Files panel, its picture comes with it, as one step.
    v.selected_file = first;
    v.choose("Multitrack > Insert Selected Files as Tracks", w, h);
    near(&v, &one, 0.0);
    v.undo();
    assert!(shows(&v).is_none() && !v.plays_file(&one));
    assert!(v.insert_listed(true, &one, None));
    near(&v, &one, 0.0);
}

/// Opened full screen, one Escape or double click goes back to the program. A window that was
/// there first stays (issue 493).
#[cfg(feature = "video")]
#[test]
fn leaving_the_full_screen_goes_back_to_where_it_came_from() {
    use aae_native_ui::video_window::Asked;
    let escape = Asked {
        escape: true,
        ..Asked::default()
    };
    let fill = Asked {
        fill: true,
        ..Asked::default()
    };
    let mut v = View::demo(Scene::Multitrack);
    for leave in [escape, fill] {
        (v.video_large, v.video_full, v.video_straight) = (true, true, true);
        v.video_window_does(leave);
        assert!(!v.video_large && !v.video_full);
        (v.video_large, v.video_full, v.video_straight) = (true, false, false);
        v.video_window_does(fill);
        assert!(v.video_large && v.video_full);
        v.video_window_does(leave);
        assert!(v.video_large && !v.video_full);
    }
    v.video_window_does(escape);
    assert!(!v.video_large);
}
