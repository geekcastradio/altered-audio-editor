// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Edit Clip Part, Insert Session as Clip, Save on a file this window made, and mixes of a
//! session whose rate is not the output's.
#![cfg(feature = "media")]

use aae_native_ui::audio::MediaSrc;
use aae_native_ui::session::model::{ChannelLayout, EffectChain, Fade, MediaRef, Session, Track};
use aae_native_ui::shell::{Scene, View};
use std::path::{Path, PathBuf};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aae-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Ten seconds of a steady 0.25 at 44.1 kHz, mono.
fn wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    (0..441_000).for_each(|_| w.write_sample(0.25f32).unwrap());
    w.finalize().unwrap();
}

fn wait(v: &mut View) {
    while v.poll_part_work() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// A window with the file on a track, and that session's place in `dir`.
fn setup(dir: &Path) -> View {
    let path = dir.join("take.wav");
    wav(&path);
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.save_to = Some(dir.join("show.altaudio"));
    let wave = aae_native_ui::media::wave_data(&path).unwrap();
    let pcm = aae_native_ui::sound::decode(&path, 48_000).unwrap();
    v.pending_src = Some(MediaSrc::File(path));
    v.insert_audio(false, wave, Some((pcm, 48_000)));
    v
}

#[test]
fn a_clips_part_is_copied_edited_and_saved_back() {
    let dir = folder("part");
    let mut v = setup(&dir);
    let t = v.selected_track.unwrap();
    v.tracks[t].clips[0].offset = 4.0;
    v.tracks[t].clips[0].length = 2.0;
    v.choose("Edit > Select > Select All", W, H);
    v.choose("Clip > Edit Clip Part in Waveform Editor", W, H);
    wait(&mut v);
    let part = dir.join("Clip Parts/take.wav Part.wav");
    assert!(part.is_file(), "{:?}", v.chosen);
    assert_eq!(
        hound::WavReader::open(&part).unwrap().duration(),
        4 * 44_100
    );
    assert!(v.scene == Scene::Waveform);
    let (a, b) = v.selection.unwrap();
    assert!((a - 44_100.0).abs() < 2.0 && (b - 3.0 * 44_100.0).abs() < 2.0);
    let clip = v.tracks[t].clips[0].clone();
    assert!((clip.offset - 1.0).abs() < 1e-3 && (clip.length - 2.0).abs() < 1e-3);
    // Take the clip's own stretch out and save: the session has the shorter file.
    let before = v.wave_doc.as_ref().unwrap().length();
    v.choose("Edit > Delete", W, H);
    assert_ne!(
        v.wave_doc.as_ref().unwrap().length(),
        before,
        "an edit was made"
    );
    let left = v.wave_doc.as_ref().unwrap().length();
    v.choose("File > Save Audio", W, H);
    wait(&mut v);
    assert_eq!(v.chosen.as_deref(), Some("Saved take.wav Part.wav"));
    let r = hound::WavReader::open(&part).unwrap();
    assert_eq!((r.spec().channels, r.spec().sample_rate), (1, 44_100));
    let want = left as f64 * 44_100.0 / 48_000.0;
    assert!((f64::from(r.duration()) - want).abs() < 4.0, "{want}");
    let s = v.session_on_disk(48_000).unwrap();
    let used = s.media.iter().find(|m| m.path == part).unwrap();
    assert_eq!(used.length, u64::from(r.duration()));
    // The first file was not touched, and Save there asks for a place.
    assert_eq!(
        hound::WavReader::open(dir.join("take.wav"))
            .unwrap()
            .duration(),
        441_000
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A saved 44.1 kHz session with the file twice over: 20 seconds.
fn saved(dir: &Path) -> PathBuf {
    let path = dir.join("take.wav");
    wav(&path);
    let mut s = Session::new("Bed", 44_100);
    let media = MediaRef {
        id: aae_native_ui::session::model::new_id(),
        path,
        relative_path: None,
        sample_rate: 44_100,
        channels: 1,
        length: 441_000,
        stream: None,
    };
    let mut t = Track::new("One", ChannelLayout::Stereo);
    for i in 0..2 {
        let fade = serde_json::to_value(Fade::default()).unwrap();
        let clip = serde_json::json!({
            "id": aae_native_ui::session::model::new_id(), "name": "take", "media_id": media.id,
            "start": i * 441_000, "source_in": 0, "source_out": 441_000, "gain_db": 0.0,
            "muted": false, "locked": false, "color": null, "fade_in": fade, "fade_out": fade,
            "envelopes": [], "group": null, "looped": null, "stretch": null,
            "effects": serde_json::to_value(EffectChain::default()).unwrap(),
        });
        t.clips.push(serde_json::from_value(clip).unwrap());
    }
    s.media.push(media);
    s.tracks.push(t);
    let out = dir.join("Bed.altaudio");
    aae_native_ui::session::file::save(&s, &out, &[]).unwrap();
    out
}

#[test]
fn a_session_goes_in_as_one_clip() {
    let dir = folder("insert");
    let mut v = setup(&dir);
    let t = v.selected_track.unwrap();
    v.playhead = 3.0;
    let path = saved(&dir);
    v.insert_session(&path);
    wait(&mut v);
    let c = v.tracks[t].clips.last().unwrap();
    assert_eq!(c.name, "Bed Mix", "{:?}", v.chosen);
    assert!((c.start - 3.0).abs() < 1e-3 && (c.length - 20.0).abs() < 0.01);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_merge_in_a_session_at_another_rate_keeps_its_length() {
    let dir = folder("rate");
    let path = saved(&dir);
    let text = std::fs::read_to_string(&path).unwrap();
    let loaded = aae_native_ui::model::parse(&text).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.tracks = loaded.tracks;
    v.master = loaded.master;
    v.session_source = Some((path, text));
    let take = dir.join("take.wav");
    let wave = std::sync::Arc::new(aae_native_ui::media::wave_data(&take).unwrap());
    v.media = vec![Some(wave.clone())];
    v.set_pcm(&wave, aae_native_ui::sound::decode(&take, 48_000).unwrap());
    v.choose("Edit > Select > Select All", W, H);
    v.choose("Clip > Merge Clips", W, H);
    v.wait_bounce();
    let c = &v.tracks[0].clips[0];
    assert!(
        (c.length - 20.0).abs() < 0.01,
        "{} {:?}",
        c.length,
        v.chosen
    );
    // Its sound is at the output's rate, like all sound the window holds.
    let Some((_, MediaSrc::Audio(a, _))) = v.media_src.last() else {
        panic!("the merged sound is kept")
    };
    assert!(
        (a.frames() as f64 - 960_000.0).abs() < 8.0,
        "{}",
        a.frames()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
