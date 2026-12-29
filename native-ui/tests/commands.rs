// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The window's own commands: playing, stopping, closing with the Save question, new sessions.

use aae_native_ui::shell::{Scene, Transport, View};
use aae_native_ui::window_commands::After;

const W: f32 = 1600.0;
const H: f32 = 900.0;

#[test]
fn stop_goes_back_to_where_playing_began_in_the_multitrack_only() {
    let mut v = View::demo(Scene::Multitrack);
    v.playhead = 3.0;
    v.choose("Multitrack > Playback and Recording > Play / Stop", W, H);
    assert!(v.playing);
    v.playhead = 6.0;
    v.choose("Multitrack > Playback and Recording > Play / Stop", W, H);
    assert_eq!((v.playing, v.playhead), (false, 6.0), "a pause");
    v.playhead = 3.0;
    v.press(Transport::Play);
    v.playhead = 6.0;
    v.choose("Multitrack > Playback and Recording > Stop", W, H);
    assert_eq!((v.playing, v.playhead), (false, 3.0));

    v.choose(
        "Multitrack > Playback and Recording > Return to Start on Stop",
        W,
        H,
    );
    v.press(Transport::Play);
    v.playhead = 6.0;
    v.choose("Multitrack > Playback and Recording > Stop", W, H);
    assert_eq!(v.playhead, 6.0);

    let mut v = View::demo(Scene::Waveform);
    v.playhead = 1.0;
    v.press(Transport::Play);
    v.playhead = 2.0;
    v.press(Transport::Play);
    assert_eq!(v.playhead, 2.0);
}

#[test]
fn playing_stops_at_the_end_of_the_time_selection() {
    let mut v = View::demo(Scene::Multitrack);
    v.mt_selection = Some((2.0, 4.0));
    v.playhead = 2.0;
    v.press(Transport::Play);
    v.tick(1.0);
    assert!(v.playing);
    v.tick(1.5);
    assert_eq!((v.playing, v.playhead), (false, 2.0));
}

#[test]
fn closing_asks_only_when_something_changed() {
    let mut v = View::demo(Scene::Multitrack);
    v.history.clear(Some("Open"));
    v.choose("File > Exit", W, H);
    assert!(v.want_exit && v.dialog.is_none());

    let mut v = View::demo(Scene::Multitrack);
    v.history.clear(Some("Open"));
    v.add_track();
    v.choose("File > Exit", W, H);
    assert!(!v.want_exit);
    assert!(v.dialog.as_deref().unwrap().starts_with("ask:close"));
    assert_eq!(v.leaving, Some(After::Exit));
}

#[test]
fn a_closed_session_leaves_nothing_for_the_next_one() {
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    assert!(v.tracks.is_empty() && v.media.is_empty() && v.media_src.is_empty());
    assert!(v.session_source.is_none());
    assert_eq!((v.playhead, v.end), (0.0, 0.0));
    v.history.clear(None);
    v.choose("File > Close All", W, H);
    #[cfg(not(feature = "media"))]
    assert_eq!(v.scene, Scene::Empty);
    #[cfg(feature = "media")]
    {
        // An empty session waits behind the start buttons, as when the program opens.
        assert_eq!((v.scene, v.tracks.len()), (Scene::Multitrack, 6));
        assert!(v.tracks.iter().all(|t| t.clips.is_empty()));
    }
}

#[cfg(feature = "media")]
#[test]
fn a_new_session_can_be_edited_and_asks_where_to_be_saved() {
    let mut v = View::demo(Scene::Empty);
    v.history.clear(None);
    v.choose("File > New Session...", W, H);
    assert!(v.modal.is_some(), "the New Session dialog is open");
    v.close_modal();
    v.new_session("Episode 12").unwrap();
    assert_eq!(
        (v.scene, v.name.as_str()),
        (Scene::Multitrack, "Episode 12")
    );
    assert!(v.tracks.is_empty() && v.unsaved_new);
    assert!(v.add_track());

    let dir = std::env::temp_dir().join(format!("aae-commands-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("episode.altaudio");
    let original = v.session_source.clone().unwrap().0;
    let used = aae_native_ui::session_save::MediaUse {
        added: &v.media_src,
        rate: 48_000,
    };
    let bad = aae_native_ui::session_save::save(
        &original,
        &target,
        &v.tracks,
        &v.master,
        &used,
        Default::default(),
    )
    .unwrap()
    .problems;
    assert!(bad.is_empty(), "{bad:?}");
    let back = aae_native_ui::session::file::open(&target).unwrap().session;
    assert_eq!((back.name.as_str(), back.tracks.len()), ("Episode 12", 1));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_program_opens_with_nothing_of_the_demo_in_it() {
    let v = View::empty();
    assert_eq!(v.scene, Scene::Empty);
    assert!(v.tracks.is_empty() && v.files.is_empty() && v.master.markers.is_empty());
    assert_eq!((v.playhead, v.end), (0.0, 0.0));
    assert!(!v.history.snapshot().dirty);
}
