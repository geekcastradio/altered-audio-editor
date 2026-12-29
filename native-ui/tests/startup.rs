// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Starting: work left behind by a run that did not end well is offered back, and files opened
//! from outside go to the window that is open.
#![cfg(feature = "media")]

use aae_native_ui::session::file;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::startup::{files_in, only_one};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aae-start-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Unsaved work of another run, whose program is gone.
fn left_behind(dir: &Path, name: &str, original: Option<&Path>) {
    let s = aae_native_ui::session_start::fresh_session(name.into(), 48_000);
    let autosaves = dir.join("autosave");
    let made = file::autosave(&autosaves, &s, original, &[]).unwrap();
    let note = made.with_extension("json");
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("owner_pid");
    std::fs::write(&note, v.to_string()).unwrap();
}

fn says(v: &View) -> String {
    let p = v.modal_placed(1600.0, 900.0).expect("a question");
    p.body.words().join(" ")
}

#[test]
fn unsaved_work_is_offered_and_opened_as_not_saved() {
    let dir = folder("recover");
    let show = dir.join("Show.altaudio");
    left_behind(&dir, "Show", Some(&show));
    let mut v = View::empty();
    v.settings_dir = Some(dir.clone());
    assert!(v.offer_recovery());
    assert!(
        says(&v).contains("\"Show\" has unsaved work"),
        "{}",
        says(&v)
    );
    v.modal_act("recover");
    let (path, new) = v.take_wanted_session().expect("a session to open");
    assert!(new && path.is_file());
    // The window has read it.
    v.set_aside();
    v.scene = Scene::Multitrack;
    v.name = "Show".into();
    v.session_source = Some((path.clone(), std::fs::read_to_string(&path).unwrap()));
    v.recovered_opened(&path);
    assert!(v.session_dirty(), "it is not saved yet");
    assert_eq!(v.window_title(), "Show * - Altered Audio Editor");
    // Save puts it back in the session it was made from, which is kept as a backup first.
    let to = v.save_to.clone().unwrap();
    assert_eq!(to, dir.join("Show.altaudio"));
    // The copy it came from is gone, and it has one of its own.
    let left: Vec<_> = std::fs::read_dir(dir.join("autosave"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "altaudio"))
        .collect();
    assert_eq!(left.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn work_that_is_discarded_is_gone_and_the_next_is_asked_about() {
    let dir = folder("discard");
    left_behind(&dir, "One", None);
    std::thread::sleep(Duration::from_millis(5));
    left_behind(&dir, "Two", None);
    let mut v = View::empty();
    v.settings_dir = Some(dir.clone());
    v.save_value("app.settings", serde_json::json!({ "welcomeRev": 1000 }));
    assert!(v.offer_recovery());
    assert!(says(&v).contains("Two"), "the newest first");
    v.modal_act("discard");
    assert!(says(&v).contains("One"));
    v.modal_act("discard");
    assert!(v.modal.is_none());
    assert!(!v.offer_recovery());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_second_window_hands_its_files_to_the_first() {
    let dir = folder("only");
    let first = only_one(&dir, &[], || {})
        .unwrap()
        .expect("it is the first");
    let file = dir.join("a talk.wav");
    assert!(only_one(&dir, std::slice::from_ref(&file), || {})
        .unwrap()
        .is_none());
    let wait = Duration::from_secs(10);
    assert_eq!(first.asked.recv_timeout(wait).unwrap(), [file]);
    // Asked with nothing to open, it only comes to the front.
    assert!(only_one(&dir, &[], || {}).unwrap().is_none());
    assert!(first.asked.recv_timeout(wait).unwrap().is_empty());
    drop(first);
    assert!(only_one(&dir, &[], || {}).unwrap().is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn every_file_given_at_the_start_is_opened() {
    let args = [
        "--file",
        "/a/b c.wav",
        "--demo",
        "--session",
        "/a/d.altaudio",
    ];
    let args = args.map(String::from);
    let want = ["/a/b c.wav", "/a/d.altaudio"].map(PathBuf::from);
    assert_eq!(files_in(&args), want);
}

/// Quiet for its first half and loud for its second, so forwards and backwards sound different.
fn quiet_then_loud(path: &Path) {
    use aae_native_ui::export::encode::{OutputFormat, Writer};
    let fmt = OutputFormat {
        bit_depth: Some(24),
        ..Default::default()
    };
    let fmt = fmt.resolve(48_000, 1, 24).unwrap();
    let mut w = Writer::create(path, &fmt, 48_000, 1).unwrap();
    w.write(&vec![0.1; 24_000]).unwrap();
    w.write(&vec![0.5; 24_000]).unwrap();
    w.finish().unwrap();
}

#[test]
fn a_backwards_clip_is_mixed_backwards() {
    use aae_native_ui::export::mixdown::{mixdown, MixdownRequest};
    use aae_native_ui::session::model::{
        ChannelLayout, EffectChain, Fade, MediaRef, Session, Track,
    };
    let dir = folder("backwards");
    aae_native_ui::startup::use_cache(&dir.join("Cache"));
    let path = dir.join("a.wav");
    quiet_then_loud(&path);
    let id = uuid::Uuid::new_v4();
    let mut s = Session::new("Show", 48_000);
    s.media.push(MediaRef {
        id,
        path,
        relative_path: None,
        sample_rate: 48_000,
        channels: 1,
        length: 48_000,
        stream: None,
    });
    let mut t = Track::new("T", ChannelLayout::Mono);
    t.clips.push(
        serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::new_v4(), "name": "c", "media_id": id, "start": 0,
            "source_in": 0, "source_out": 48_000, "gain_db": 0.0, "muted": false,
            "locked": false, "color": null, "envelopes": [], "effects": EffectChain::default(),
            "fade_in": Fade::default(),
            "fade_out": Fade::default(), "reversed": true,
        }))
        .unwrap(),
    );
    s.tracks.push(t);
    let out = dir.join("mix.wav");
    let ask = MixdownRequest {
        bit_depth: Some(24),
        clip_only: true,
        channels: Some(1),
        ..Default::default()
    };
    let stop = std::sync::atomic::AtomicBool::new(false);
    mixdown(&s, &ask, &out, &stop, |_, _| {}).unwrap();
    let mut r = aae_native_ui::codecs::AudioReader::open(&out, 1, None).unwrap();
    let mut got = Vec::new();
    while r.read_into(&mut got).unwrap() {}
    let (first, last) = (got[6_000], got[42_000]);
    assert!(first > last * 3.0, "loud first: {first} then {last}");
}

#[test]
fn a_start_backs_up_the_settings_and_clears_half_written_exports() {
    let dir = folder("look-after");
    std::fs::write(
        dir.join("preferences.alprefs"),
        r#"{"format":"altaudio.preferences","schema_version":1,"values":{"a":1}}"#,
    )
    .unwrap();
    let half = dir.join("Episode.mp3.part");
    std::fs::write(&half, b"x").unwrap();
    std::fs::write(
        dir.join("export-parts.txt"),
        half.to_string_lossy().as_bytes(),
    )
    .unwrap();
    aae_native_ui::startup::look_after(&dir, "1.2.3");
    assert!(!half.exists());
    let backups = aae_native_ui::startup::backups_of(&dir).unwrap();
    assert_eq!(backups, dir.join("Backups"));
    assert!(std::fs::read_dir(&backups).unwrap().count() > 0);
    let said = std::fs::read_to_string(dir.join("last-version.txt")).unwrap();
    assert_eq!(said, "1.2.3");
}

#[test]
fn what_did_not_open_is_said_in_the_middle_of_the_window() {
    let mut v = View::empty();
    v.say_wrong("Could not open Show.altaudio: it is damaged".into());
    let said = v.notice.as_ref().expect("a message over the window");
    assert!(said.text.contains("Show.altaudio"));
    assert_eq!(v.chosen.as_deref(), Some(said.text.as_str()));
}
