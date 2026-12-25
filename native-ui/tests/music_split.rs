// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Remove Music, with a stand-in for the separator program.
#![cfg(all(feature = "media", unix))]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;
use std::os::unix::fs::PermissionsExt;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Whether the menu row can be used now.
fn on(v: &View, menu: &str, label: &str) -> bool {
    let menus = v.live_menus().to_vec();
    let m = menus.iter().find(|m| m.label == menu).unwrap();
    let mut rows = m.dropdown.rows.iter();
    let own = rows.find(|r| r.label == label);
    let row = own.or_else(|| {
        m.subs
            .values()
            .flat_map(|d| &d.rows)
            .find(|r| r.label == label)
    });
    !row.unwrap().disabled
}

fn wait(v: &mut View) {
    while v.modal_tick() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn a_clip_and_a_file_are_split() {
    let dir = std::env::temp_dir().join(format!("aae-split-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("models")).unwrap();
    std::fs::write(dir.join("models/UVR-MDX-NET-Voc_FT.onnx"), b"model").unwrap();
    // Beside the test program, where the app looks for its own. The voice is the recording as
    // it came.
    let exe = std::env::current_exe().unwrap();
    let separator = exe.with_file_name("altered-separator");
    std::fs::write(
        &separator,
        r##"#!/bin/sh
while [ $# -gt 0 ]; do
  case $1 in --input) in=$2;; --out) out=$2;; esac
  shift 2
done
mkdir -p "$out"
cp "$in" "$out/voice.wav"
cp "$in" "$out/music.wav"
echo '{"progress":0.5}'
echo "{\"done\":{\"voice\":\"$out/voice.wav\",\"music\":\"$out/music.wav\"}}"
"##,
    )
    .unwrap();
    std::fs::set_permissions(&separator, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm = vec![0.1f32; 48_000 * 4];
    let wave = wave_data("talk", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "talk".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    let t = v.selected_track.unwrap();
    v.tracks[t].clips[0].offset = 0.5;
    v.tracks[t].clips[0].length = 1.0;
    for row in [
        "Edit Clip Part in Waveform Editor",
        "Fit Music to Length...",
    ] {
        v.choose("Edit > Select > Deselect All", W, H);
        assert!(!on(&v, "Clip", row), "{row}");
        v.choose("Edit > Select > Select All", W, H);
        assert!(on(&v, "Clip", row), "{row}");
    }
    let was = v.tracks[t].clips[0].media;
    // It has no folder to keep the new audio in until the session is saved.
    v.save_to = None;
    v.unsaved_new = true;
    v.choose("Clip > Remove Music...", W, H);
    v.modal_act("split-go");
    assert!(v.modal.as_ref().unwrap().job.is_none());
    v.save_to = Some(dir.join("show.altaudio"));
    v.modal_act("split-go");
    wait(&mut v);
    let c = &v.tracks[t].clips[0];
    assert!(c.media != was && c.offset == 0.0 && c.length == 1.0);
    let made = dir.join("Music Removed/talk Voice Only.wav");
    assert_eq!(hound::WavReader::open(&made).unwrap().duration(), 48_000);
    v.modal_act("close");
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.tracks[t].clips[0].media, was);

    v.choose("Clip > Remove Music...", W, H);
    v.modal_act("split-source:1");
    v.modal_act("split-choose");
    assert!(std::mem::take(&mut v.want_split_files));
    v.split_files_picked(vec![made]);
    v.modal_act("split-go");
    assert!(std::mem::take(&mut v.want_split_folder));
    v.split_into(&dir.join("out"));
    wait(&mut v);
    assert!(dir.join("out/talk Voice Only Voice Only.flac").is_file());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&separator);
}
