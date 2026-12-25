// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack > Run Process Chain.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Two seconds of a tone on each of two tracks: at 0, and at 12 seconds.
fn session() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    for at in [0.0f32, 12.0] {
        let pcm: Vec<f32> = (0..96_000)
            .flat_map(|i| [(i as f32 * 0.03).sin() * 0.05; 2])
            .collect();
        let wave = wave_data("talk", &pcm, 48_000, 2);
        let audio = Audio::from(pcm);
        v.pending_src = Some(MediaSrc::Audio(audio.clone(), "talk".into()));
        v.insert_audio(true, wave, Some((audio, 48_000)));
        v.tracks.last_mut().unwrap().clips[0].start = at;
    }
    v
}

fn run(v: &mut View, steps: &str) -> String {
    let n = std::thread::current().id();
    let path = std::env::temp_dir().join(format!("aae-chain-{}-{n:?}.json", std::process::id()));
    let text = format!(r#"{{"version":1,"name":"Test","steps":[{steps}]}}"#);
    std::fs::write(&path, text).unwrap();
    v.run_chain(&path);
    while v.poll_part_work() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = std::fs::remove_file(&path);
    v.chosen.clone().unwrap_or_default()
}

const TIGHTEN: &str = r#"{"action":"multitrack.close-dead-space","params":{"pause_seconds":0.5}}"#;

#[test]
fn steps_run_one_after_another_as_one_undo() {
    let mut v = session();
    let level = v.master.volume_db;
    let all = format!(
        r#"{{"action":"multitrack.auto-mic-mix","on_error":"skip"}},{TIGHTEN},
           {{"action":"multitrack.voice-chain-preset","params":{{"preset":"Podcast Voice"}}}},
           {{"action":"multitrack.loudness-target","params":{{"target":"podcast-stereo"}}}}"#
    );
    let said = run(&mut v, &all);
    assert!(said.starts_with("Chain \"Test\" ran"), "{said}");
    let start = v.tracks.last().unwrap().clips[0].start;
    assert!((start - 2.5).abs() < 0.02, "{start} {said}");
    assert!(v.tracks.iter().all(|t| !t.chain.is_empty()));
    assert!(v.master.volume_db != level, "{said}");
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.tracks.last().unwrap().clips[0].start, 12.0);
    assert!(v.tracks.iter().all(|t| t.chain.is_empty()));
}

#[test]
fn a_step_that_fails_changes_nothing() {
    let mut v = session();
    let bad = r#"{"action":"multitrack.voice-chain-preset","params":{"preset":"None Such"}}"#;
    let said = run(&mut v, &format!("{TIGHTEN},{bad}"));
    assert!(said.starts_with("Step 2 (Voice Chain Preset)"), "{said}");
    assert_eq!(v.tracks.last().unwrap().clips[0].start, 12.0);
    let said = run(&mut v, r#"{"action":"multitrack.make-coffee"}"#);
    assert!(said.contains("was not run"), "{said}");
}
