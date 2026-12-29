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
    // The first part plays audio made in the window (an effect's result, say).
    let made = aae_native_ui::audio::Audio::from(vec![0.2f32; 48_000 * 3 * 2]);
    let wave = Arc::new(aae_native_ui::media_less_wave(
        "made.wav",
        48_000,
        48_000 * 3,
    ));
    v.set_pcm(&wave, made.clone());
    v.media.push(Some(wave));
    let number = v.media.len() - 1;
    v.media_src
        .push((number, MediaSrc::Audio(made, "made.wav".into())));
    v.tracks[0].clips[0].media = Some(number);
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
            preset: None,
            ..Default::default()
        },
        aae_native_ui::multitrack::Slot {
            effect: "altaudio.limiter".into(),
            enabled: false,
            params: Default::default(),
            preset: None,
            at: Some(4),
            ..Default::default()
        },
    ];

    v.tracks[0].levels = aae_native_ui::multitrack::Levels {
        input_db: 2.0,
        output_db: -3.0,
        mix: 0.8,
        on: false,
        after: false,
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
            on: true,
            after: false,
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
        req.over,
    )
    .unwrap()
    .problems;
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
    // It is the session that was opened, which is kept as it was; the native loader reads it too.
    assert_eq!(req.target, original);
    let kept = aae_native_ui::session_backups::list(&original);
    assert_eq!(kept.len(), 1);
    assert_eq!(std::fs::read(&kept[0].path).unwrap(), before);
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
    // The chain's own power and an effect's numbered slot are kept.
    assert!(!s2.tracks[0].effects.enabled && !again.tracks[0].levels.on);
    assert_eq!(
        (slots[1].position, again.tracks[0].chain[1].at),
        (Some(4), Some(4))
    );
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
        more: Default::default(),
        muted: true,
        locked: true,
        inverted: true,
        kind: aae_native_ui::multitrack::ClipKind::Music,
        stretch: None,
        looped: None,
        take: None,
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

#[test]
fn stretch_loops_file_rates_and_pan_come_back_as_they_were() {
    use aae_native_ui::session::model::{ClipLoop, ClipStretch};
    let dir = std::env::temp_dir().join(format!("aae-stretch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new("Episode", 48_000);
    let media = aae_native_ui::session::model::new_id();
    // A file at 44.1 kHz in a 48 kHz session.
    s.media.push(MediaRef {
        id: media,
        path: dir.join("song.wav"),
        relative_path: None,
        sample_rate: 44_100,
        channels: 2,
        length: 60 * 44_100,
        stream: None,
    });
    let clip = |start: u64| {
        let mut c = aae_native_ui::session_save::new_clip(media, "song").unwrap();
        c.start = start;
        c.source_in = 44_101;
        c.source_out = 44_101 + 5 * 44_100 + 7;
        c
    };
    let mut t = Track::new("Music", ChannelLayout::Stereo);
    t.pan = -35.0;
    t.mono = true;
    let mut stretched = clip(480_013);
    stretched.stretch = Some(ClipStretch {
        ratio: 1.25,
        pitch: -2.0,
        ..Default::default()
    });
    let mut looped = clip(1_000_003);
    looped.looped = Some(ClipLoop {
        length: 960_001,
        phase: 22_050,
    });
    // An hour in, where seconds alone cannot hold every sample.
    t.clips = vec![clip(3), stretched, looped, clip(200_000_001)];
    s.tracks.push(t);
    s.master.volume_db = -2.5;
    let original = dir.join("ep.altaudio");
    file::save(&s, &original, &[]).unwrap();

    let l = aae_native_ui::model::load(&original).unwrap();
    let shown = &l.tracks[0].clips;
    assert_eq!(l.tracks[0].pan, -35.0);
    assert_eq!(l.master.volume_db, -2.5);
    assert!((shown[0].length - 5.0).abs() < 1e-3, "{}", shown[0].length);
    assert!((shown[0].offset - 1.0).abs() < 1e-3);
    assert!((shown[1].length - 6.25).abs() < 1e-3);
    assert!((shown[2].length - 20.0).abs() < 1e-3);
    let mut none = |_: usize, _: &MediaSrc| -> Result<MediaRef, String> { Err("none".into()) };
    let used = aae_native_ui::session_save::MediaUse {
        added: &[],
        rate: 48_000,
    };
    let base = file::open(&original).unwrap().session;
    let same =
        aae_native_ui::session_save::build(&base, &l.tracks, &l.master, &used, &mut none).unwrap();
    assert_eq!(same.tracks, base.tracks, "nothing changed, to the sample");

    // Cut the stretched clip and the loop in the window: the halves play on where the cut was.
    let mut tracks = l.tracks.clone();
    let (a, b) = aae_native_ui::edits::split(&tracks[0].clips[1], 12.5);
    let (c, d) = aae_native_ui::edits::split(&tracks[0].clips[2], 1_000_003.0 / 48_000.0 + 12.0);
    tracks[0].clips = vec![a, b, c, d];
    let cut =
        aae_native_ui::session_save::build(&base, &tracks, &l.master, &used, &mut none).unwrap();
    let k = &cut.tracks[0].clips;
    assert!(k[0].source_out.abs_diff(k[1].source_in) <= 2);
    assert_eq!(k[1].stretch.unwrap().ratio, 1.25);
    assert!(k[1].source_out.abs_diff(base.tracks[0].clips[1].source_out) <= 2);
    let l2 = k[3].looped.unwrap();
    // Half a second into the part, then twelve more over a part just past five seconds long.
    assert!(l2.phase.abs_diff((22_050 + 12 * 44_100) % 220_507) <= 3);
    assert_eq!(k[3].source_in, base.tracks[0].clips[2].source_in);
    assert!((k[2].looped.unwrap().length + l2.length).abs_diff(960_001) <= 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A view showing the session at `path`, with nothing behind its media but their lengths.
fn shown(path: &Path) -> View {
    let l = aae_native_ui::model::load(path).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.tracks = l.tracks;
    v.master = l.master;
    v.media.clear();
    for _ in &l.media_paths {
        v.media.push(Some(Arc::new(aae_native_ui::media_less_wave(
            "a", 48_000, 48_000,
        ))));
    }
    v.session_source = Some((path.to_path_buf(), String::new()));
    v
}

#[test]
fn takes_are_made_chosen_and_flattened_by_the_apps_own_rules() {
    let dir = std::env::temp_dir().join(format!("aae-takes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new("Episode", 48_000);
    let media = aae_native_ui::session::model::new_id();
    s.media.push(MediaRef {
        id: media,
        path: dir.join("a.wav"),
        relative_path: None,
        sample_rate: 48_000,
        channels: 2,
        length: 60 * 48_000,
        stream: None,
    });
    let mut t = Track::new("Host", ChannelLayout::Stereo);
    // Something the window does not show must still be there afterwards.
    t.pan = 12.0;
    for k in 0..3u64 {
        let mut c = aae_native_ui::session_save::new_clip(media, "a").unwrap();
        c.start = 48_000;
        c.source_in = k * 480_000;
        c.source_out = c.source_in + 480_000;
        t.clips.push(c);
    }
    s.tracks.push(t);
    let path = dir.join("ep.altaudio");
    file::save(&s, &path, &[]).unwrap();

    let mut v = shown(&path);
    v.choose_clips(&[(0, 0), (0, 1), (0, 2)]);
    v.choose("Clip > Make Takes from Selected Clips", 1600.0, 900.0);
    let sets = v.take_sets();
    assert_eq!(sets.len(), 1, "{:?}", v.chosen);
    let lanes = |v: &View| {
        v.take_sets()[0]
            .lanes
            .iter()
            .map(|l| (l.1 * 100.0).round() as i32)
            .collect::<Vec<_>>()
    };
    assert_eq!(lanes(&v), [100, 0, 0]);
    assert!(v.tracks[0].clips.iter().all(|c| c.media == Some(0)));

    // The second take over two to four seconds in.
    v.mt_selection = Some((3.0, 5.0));
    let id = sets[0].id.clone();
    let press = |v: &mut View, act: String| {
        v.show_panel("takes");
        let rect = v.dock.rect(1600.0, 900.0, "takes");
        let f = v.small_form("takes", rect);
        let at = (0..rect.height() as i32)
            .flat_map(|y| (0..rect.width() as i32).step_by(4).map(move |x| (x, y)))
            .map(|(x, y)| egui::pos2(rect.min.x + x as f32, rect.min.y + y as f32))
            .find(|p| f.hit(*p).as_deref() == Some(act.as_str()))
            .unwrap_or_else(|| panic!("nothing does {act}"));
        v.click(1600.0, 900.0, at);
        v.released();
    };
    press(&mut v, format!("use:2:{id}"));
    assert_eq!(lanes(&v), [80, 20, 0], "{:?}", v.chosen);
    v.undo();
    assert_eq!(lanes(&v), [100, 0, 0]);
    v.redo();
    press(&mut v, format!("flatten:{id}"));
    assert!(v.take_sets().is_empty());
    assert_eq!(v.tracks[0].clips.len(), 3, "before, the take, and after");

    // An ordinary edit on top, then the app reads all of it back.
    v.tracks[0].clips[0].look.gain_db = -3.0;
    let used = aae_native_ui::session_save::MediaUse {
        added: &v.media_src,
        rate: 48_000,
    };
    let target = dir.join("out.altaudio");
    let problems = aae_native_ui::session_save::save(
        &path,
        &target,
        &v.tracks,
        &v.master,
        &used,
        Default::default(),
    )
    .unwrap()
    .problems;
    assert!(problems.is_empty(), "{problems:?}");
    let back = file::open(&target).unwrap().session;
    assert_eq!(back.media.len(), 1);
    assert_eq!(back.tracks[0].pan, 12.0);
    let mut c = back.tracks[0].clips.clone();
    c.sort_by_key(|c| c.start);
    assert_eq!(
        c.iter().map(|c| c.start).collect::<Vec<_>>(),
        [48_000, 144_000, 240_000]
    );
    // Clips that start together are numbered by their ids, so any of them can be take 2. The middle
    // is another take than what is around it, at the same place in its recording.
    let take = |k: usize| c[k].source_in / 480_000;
    assert_eq!(c[1].source_in % 480_000, 96_000);
    assert_eq!(take(0), take(2));
    assert_ne!(take(0), take(1));
    assert_eq!(c.iter().filter(|c| c.gain_db == -3.0).count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tags_are_written_emptied_and_kept_as_a_set() {
    let dir = std::env::temp_dir().join(format!("aae-tags-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.wav"), dir.join("b.wav"));
    write_tone(&a, 1, 200.0);
    write_tone(&b, 1, 300.0);
    let mut v = View::demo(Scene::Multitrack);
    v.show_panel("metadata");
    v.add_tag_files(&[a.clone(), b.clone(), a.clone()]);
    assert_eq!(v.meta.files.len(), 2);
    let rect = v.dock.rect(1600.0, 900.0, "metadata");
    let press = |v: &mut View, act: &str| {
        for down in 0..60 {
            let f = v.small_form("metadata", rect);
            for y in 0..rect.height() as i32 {
                for x in (0..rect.width() as i32).step_by(4) {
                    let at = egui::pos2(rect.min.x + x as f32, rect.min.y + y as f32);
                    if f.hit(at).as_deref() == Some(act) {
                        v.click(1600.0, 900.0, at);
                        v.released();
                        return;
                    }
                }
            }
            v.small
                .scroll
                .insert("metadata".into(), (down + 1) as f32 * 20.0);
        }
        panic!("nothing does {act}");
    };
    press(&mut v, "number:title");
    v.type_text("Episode 12");
    press(&mut v, "number:artist");
    v.type_text("The GCRN");
    v.small.scroll.clear();
    press(&mut v, "save:");
    let tags = aae_native_ui::export::tags::read_tags(&a);
    assert_eq!(tags.title.as_deref(), Some("Episode 12"));
    assert_eq!(tags.artist.as_deref(), Some("The GCRN"), "{:?}", v.chosen);
    v.small.scroll.clear();
    press(&mut v, "number:title");
    v.backspace();
    v.small_commit();
    press(&mut v, "save:");
    assert_eq!(aae_native_ui::export::tags::read_tags(&a).title, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_open_files_voice_chain_is_heard_and_then_written_as_one_undo_step() {
    use aae_native_ui::multitrack::{Levels, Slot, WAVE};
    let mut v = View::demo(Scene::Waveform);
    let rate = 48_000;
    let tone: Vec<f32> = (0..rate as usize * 2)
        .flat_map(|i| {
            let s = (i as f32 * 200.0 * std::f32::consts::TAU / rate as f32).sin() * 0.2;
            [s, s]
        })
        .collect();
    let wave = aae_native_ui::waveedit::wave_data("a.wav", &tone, rate, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, tone.clone(), rate);
    v.set_chain(
        WAVE,
        vec![Slot {
            effect: "parametric_eq".into(),
            enabled: true,
            params: Default::default(),
            preset: None,
            ..Default::default()
        }],
    );
    v.set_levels(
        WAVE,
        Levels {
            input_db: 6.0,
            output_db: 0.0,
            mix: 1.0,
            on: true,
            after: false,
        },
    );
    let loud = |v: &View| {
        let mut out = vec![0.0; 4800];
        let s = v.sources(rate);
        aae_native_ui::sound::mix_into(&s, 24_000, &mut out, &mut Vec::new(), false);
        out.iter().fold(0.0f32, |a, x| a.max(x.abs()))
    };
    assert!((loud(&v) - 0.4).abs() < 0.01, "heard {}", loud(&v));
    v.apply_wave_chain();
    assert!(v.wave_chain_now().0.is_empty(), "{:?}", v.chosen);
    assert!((loud(&v) - 0.4).abs() < 0.01, "written {}", loud(&v));
    v.undo();
    assert!((loud(&v) - 0.2).abs() < 0.01, "undone {}", loud(&v));
}

#[test]
fn what_is_exported_has_the_pan_volume_line_and_stretch_that_is_heard() {
    use aae_native_ui::session::model::{new_id, Bus, ClipStretch, Output};
    let dir = std::env::temp_dir().join(format!("aae-mix-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("a.wav");
    write_tone(&wav, 4, 300.0);
    let mut s = Session::new("Episode", 48_000);
    let media = new_id();
    s.media.push(MediaRef {
        id: media,
        path: wav,
        relative_path: None,
        sample_rate: 48_000,
        channels: 2,
        length: 4 * 48_000,
        stream: None,
    });
    let mut t = Track::new("Host", ChannelLayout::Stereo);
    t.pan = 100.0;
    let mut c = aae_native_ui::session_save::new_clip(media, "a").unwrap();
    c.source_out = 4 * 48_000;
    c.stretch = Some(ClipStretch {
        ratio: 1.5,
        ..Default::default()
    });
    let mut env: serde_json::Value = serde_json::json!({
        "id": new_id(), "target": { "type": "volume" }, "enabled": true, "points": []
    });
    env["points"] = serde_json::json!([
        { "position": 0, "value": 0.0, "curve": "linear" },
        { "position": 3 * 48_000, "value": 0.0, "curve": "linear" },
        { "position": 3 * 48_000 + 10, "value": -96.0, "curve": "linear" },
        { "position": 6 * 48_000, "value": -96.0, "curve": "linear" }
    ]);
    if let Ok(e) = serde_json::from_value(env) {
        c.envelopes = vec![e];
    }
    let lined = !c.envelopes.is_empty();
    t.clips.push(c);
    // Through a bus that turns it down.
    let mut bus = Bus::new("Voices", ChannelLayout::Stereo);
    bus.volume_db = -6.0;
    t.output = Output::Bus { bus_id: bus.id };
    s.buses.push(bus);
    s.tracks.push(t);
    let path = dir.join("ep.altaudio");
    file::save(&s, &path, &[]).unwrap();

    let mut v = shown(&path);
    v.sink = Some(Box::new(Out));
    let wave = v.media[0].clone().unwrap();
    v.set_pcm(&wave, vec![0.1f32; 4 * 48_000 * 2]);
    let mix = v.mix_sources(48_000);
    assert_eq!(v.chosen, None);
    assert_eq!(aae_native_ui::sound::end_frame(&mix), 6 * 48_000);
    let peak = |from: u64| {
        let mut out = vec![0.0f32; 9_600];
        aae_native_ui::sound::mix_into(&mix, from, &mut out, &mut Vec::new(), false);
        let side = |k: usize| {
            out.iter()
                .skip(k)
                .step_by(2)
                .fold(0.0f32, |a, x| a.max(x.abs()))
        };
        (side(0), side(1))
    };
    let (l, r) = peak(48_000);
    assert!(l < 0.001, "all of it is on the right: {l}");
    // The tone's level, less the bus's 6 dB (the pan law can lift a panned sound by 3).
    let tone = 8000.0 / 32768.0;
    assert!(r > tone * 0.45 && r < tone * 0.75, "{r}");
    if lined {
        assert!(peak(4 * 48_000).1 < 0.001, "the volume line silences it");
    }
    assert!(lined, "the volume line was read");
    let _ = std::fs::remove_dir_all(&dir);
}
