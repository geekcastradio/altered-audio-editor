// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A session saved from the native window opens in the app: made with the app's own types, changed
//! in the window (a clip cut and moved, a clip run through an effect, a file added on a new track,
//! a take dropped on a track), saved, and read back with the app's own loader and checks.
#![cfg(feature = "media")]

use aae_native_ui::audio::MediaSrc;
use aae_native_ui::session::file;
use aae_native_ui::session::model::{ChannelLayout, MediaRef, Session, Track};
use aae_native_ui::shell::{Scene, View};
use std::path::Path;
use std::sync::Arc;

struct Out;
impl aae_native_ui::sound::Sink for Out {
    fn rate(&self) -> u32 {
        48_000
    }
    fn play(&mut self, _: Vec<aae_native_ui::sound::Source>, _: u64) {}
    fn stop(&mut self) {}
    fn position(&self) -> Option<u64> {
        None
    }
}

fn write_tone(path: &Path, seconds: u32, hz: f32) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..48_000u64 * u64::from(seconds) {
        let v = ((i as f32 * hz * std::f32::consts::TAU / 48_000.0).sin() * 8000.0) as i16;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn a_session_saved_from_the_window_opens_in_the_app() {
    let dir = std::env::temp_dir().join(format!("aae-roundtrip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.wav"), dir.join("b.wav"));
    write_tone(&a, 8, 60.0);
    write_tone(&b, 4, 440.0);

    // A session as the app writes it: one track, one clip of a.wav.
    let mut s = Session::new("Episode", 48_000);
    let media = aae_native_ui::session::model::new_id();
    s.media.push(MediaRef {
        id: media,
        path: a.clone(),
        relative_path: None,
        sample_rate: 48_000,
        channels: 2,
        length: 8 * 48_000,
        stream: None,
    });
    let mut host = Track::new("Host", ChannelLayout::Stereo);
    let mut clip = aae_native_ui::session_save::new_clip(media, "a").unwrap();
    clip.source_out = 8 * 48_000;
    host.clips.push(clip);
    s.tracks.push(host);
    let original = dir.join("ep.altaudio");
    file::save(&s, &original, &[]).unwrap();
    let before = std::fs::read(&original).unwrap();

    // Open it the way the window does.
    let loaded = aae_native_ui::model::load(&original).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.sink = Some(Box::new(Out));
    v.tracks = loaded.tracks;
    v.selected_track = Some(0);
    v.end = loaded.end;
    v.session_source = Some((original.clone(), String::new()));
    for p in &loaded.media_paths {
        let wave = Arc::new(aae_native_ui::media::wave_data(Path::new(p)).unwrap());
        let audio = aae_native_ui::sound::decode(Path::new(p), 48_000).unwrap();
        v.set_pcm(&wave, audio);
        v.media.push(Some(wave));
    }

    // Cut the clip at 3 s and move the second part to 10 s.
    v.playhead = 3.0;
    v.selected_clip = Some((0, 0));
    v.split_at_playhead();
    assert_eq!(v.tracks[0].clips.len(), 2);
    v.selected_clip = Some((0, 1));
    v.tracks[0].clips[1].start = 10.0;
    // Run the first part through Hum Cut.
    v.selected_clip = Some((0, 0));
    v.choose("Effects > EQ and Filters > Hum Cut", 1600.0, 900.0);
    let apply = {
        let d = aae_native_ui::dialogs::dialog_for(v.scene, v.dialog.as_deref().unwrap()).unwrap();
        d.ops
            .iter()
            .find_map(|o| match o {
                aae_native_ui::dialogs::Op::Button {
                    x, y, w, h, label, ..
                } if label == "Apply" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
                _ => None,
            })
            .unwrap()
    };
    v.click(1600.0, 900.0, apply);
    assert!(
        v.tracks[0].clips[0].media != Some(0),
        "the clip plays the processed audio now"
    );
    // A file on a new track, and a take (audio with no file) on the first track.
    let wave_b = aae_native_ui::media::wave_data(&b).unwrap();
    let audio_b = aae_native_ui::sound::decode(&b, 48_000).unwrap();
    v.pending_src = Some(MediaSrc::File(b.clone()));
    assert!(v.insert_audio(true, wave_b, Some((audio_b, 48_000))));
    let take = aae_native_ui::media_less_wave("Recording 1.wav", 48_000, 48_000 * 2);
    v.selected_track = Some(0);
    v.playhead = 20.0;
    assert!(v.insert_audio(false, take, Some((vec![0.1f32; 48_000 * 4].into(), 48_000))));

    // Give the Host track a Voice Chain: Hum Cut with a setting changed, and Limiter.
    v.tracks[0].chain = vec![
        aae_native_ui::multitrack::Slot {
            effect: "altaudio.hum_cut".into(),
            enabled: true,
            params: [("frequency".to_string(), 50.0)].into_iter().collect(),
        },
        aae_native_ui::multitrack::Slot {
            effect: "altaudio.limiter".into(),
            enabled: false,
            params: Default::default(),
        },
    ];

    v.tracks[0].levels = aae_native_ui::multitrack::Levels {
        input_db: 2.0,
        output_db: -3.0,
        mix: 0.8,
    };

    // The master gets a Voice Chain too.
    let preset = aae_native_ui::presets::named("Podcast Voice").unwrap();
    v.set_chain(aae_native_ui::multitrack::MASTER, preset.slots.clone());
    v.set_levels(
        aae_native_ui::multitrack::MASTER,
        aae_native_ui::multitrack::Levels {
            input_db: 1.0,
            output_db: -2.0,
            mix: 0.9,
        },
    );

    // Markers: one at the playhead and a chapter, kept in the file.
    v.playhead = 12.5;
    v.choose("Edit > Markers > Add Cue Marker", 1600.0, 900.0);
    v.choose("Edit > Markers > Add Chapter Marker", 1600.0, 900.0);

    // Save, then read it back with the app's own loader and checks.
    v.save_session();
    let req = v.session_save.take().expect("a save request");
    let used = aae_native_ui::session_save::MediaUse {
        added: &req.added,
        rate: req.rate,
    };
    let problems = aae_native_ui::session_save::save(
        &req.original,
        &req.target,
        &req.tracks,
        &req.master,
        &used,
    )
    .unwrap();
    assert!(problems.is_empty(), "the app's check found: {problems:?}");
    let back = file::open(&req.target).unwrap();
    assert!(
        back.missing.is_empty(),
        "every file is found: {:?}",
        back.missing
    );
    let s2 = back.session;
    assert_eq!(s2.master.effects.slots.len(), preset.slots.len());
    assert!((s2.master.effects.output_gain_db + 2.0).abs() < 1e-6);
    assert_eq!(s2.markers.len(), 2);
    assert_eq!(s2.markers[0].name, "Marker 1");
    assert_eq!(s2.markers[0].position, 12 * 48_000 + 24_000);
    assert_eq!(
        s2.markers[1].kind,
        aae_native_ui::session::model::MarkerKind::Chapter
    );
    let reread = aae_native_ui::model::load(&req.target).unwrap();
    assert_eq!(reread.master.markers.len(), 2);
    assert_eq!(reread.master.markers[1].name, "Chapter 2");
    assert_eq!(reread.master.chain.len(), preset.slots.len());
    assert!((reread.master.levels.mix - 0.9).abs() < 1e-6);
    assert_eq!(s2.tracks.len(), 2, "the new track is there");
    let host = &s2.tracks[0];
    assert_eq!(host.clips.len(), 3, "two halves and the take");
    let ids: std::collections::HashSet<_> = host.clips.iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), 3, "every clip has its own id");
    let first = host.clips.iter().find(|c| c.start == 0).unwrap();
    let second = host.clips.iter().find(|c| c.start == 10 * 48_000).unwrap();
    assert_eq!((first.source_in, first.source_out), (0, 3 * 48_000));
    assert_eq!(
        (second.source_in, second.source_out),
        (3 * 48_000, 8 * 48_000)
    );
    assert_eq!(
        second.media_id, media,
        "the unchanged half still plays the original file"
    );
    assert_ne!(
        first.media_id, media,
        "the processed half plays its own file"
    );
    let processed = s2.media.iter().find(|m| m.id == first.media_id).unwrap();
    assert!(
        processed.path.is_file(),
        "the processed audio was written: {:?}",
        processed.path
    );
    let take_clip = host.clips.iter().find(|c| c.start == 20 * 48_000).unwrap();
    assert!(s2
        .media
        .iter()
        .find(|m| m.id == take_clip.media_id)
        .unwrap()
        .path
        .is_file());
    let new_track = &s2.tracks[1];
    assert_eq!(new_track.clips.len(), 1);
    let m = s2
        .media
        .iter()
        .find(|m| m.id == new_track.clips[0].media_id)
        .unwrap();
    assert_eq!(m.path, b, "a dropped file is a pointer to it, not a copy");
    // The original was never written over, and the native loader reads the copy too.
    assert_eq!(std::fs::read(&original).unwrap(), before);
    assert_ne!(req.target, original);
    let again = aae_native_ui::model::load(&req.target).unwrap();
    assert_eq!(again.tracks.len(), 2);
    // The Voice Chain came through the app's saver and loader, and the native loader reads it too.
    let slots = &s2.tracks[0].effects.slots;
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].effect, "altaudio.hum_cut");
    assert_eq!(slots[0].params.get("frequency"), Some(&50.0));
    assert!(!slots[1].enabled);
    assert_eq!(s2.tracks[0].effects.input_gain_db, 2.0);
    assert_eq!(s2.tracks[0].effects.output_gain_db, -3.0);
    assert!((s2.tracks[0].effects.mix - 0.8).abs() < 1e-6);
    assert_eq!(again.tracks[0].levels.output_db, -3.0);
    assert_eq!(again.tracks[0].chain.len(), 2);
    assert_eq!(again.tracks[0].chain[0].effect, "altaudio.hum_cut");
    assert!(!again.tracks[0].chain[1].enabled);
    std::fs::remove_dir_all(&dir).ok();
}

/// What playback hands the app's engine: audio that only lives in memory is written where the
/// engine can read it, and the session holds the clip where the window shows it.
#[test]
fn a_window_session_with_no_file_behind_it_is_built_for_the_engine() {
    use aae_native_ui::audio::MediaSrc;
    use aae_native_ui::session::model::Session;
    use aae_native_ui::session_save::{build, media_ref, MediaUse};
    use std::sync::Arc;
    let dir = std::env::temp_dir().join(format!("aae-build-test-{}", std::process::id()));
    let mut track = aae_native_ui::model::new_track(0, "Host");
    track.clips.push(aae_native_ui::multitrack::DemoClip {
        muted: true,
        locked: true,
        inverted: true,
        kind: aae_native_ui::multitrack::ClipKind::Music,
        start: 1.5,
        length: 0.5,
        name: "take".into(),
        offset: 0.0,
        media: Some(0),
        origin: None,
        chain: Vec::new(),
        levels: Default::default(),
        look: Default::default(),
    });
    let pcm = Arc::new(vec![0.25f32; 2 * 24_000]);
    let added = vec![(0usize, MediaSrc::Audio(pcm.into(), "take.wav".into()))];
    let base = Session::new("Playback", 48_000);
    let media = MediaUse {
        added: &added,
        rate: 48_000,
    };
    let s = build(
        &base,
        &[track],
        &Default::default(),
        &media,
        &mut |_, src| media_ref(src, 48_000, &dir),
    )
    .unwrap();
    assert_eq!(s.tracks.len(), 1);
    let clip = &s.tracks[0].clips[0];
    assert_eq!(
        (clip.start, clip.source_in, clip.source_out),
        (72_000, 0, 24_000)
    );
    assert_eq!(s.media.len(), 1);
    assert!(s.media[0].path.is_file());
    assert_eq!(clip.media_id, s.media[0].id);
    assert!(clip.muted && clip.locked && clip.inverted);
    assert_eq!(
        clip.audio_type,
        Some(aae_native_ui::session::model::AudioType::Music)
    );
    let _ = std::fs::remove_dir_all(dir);
}
