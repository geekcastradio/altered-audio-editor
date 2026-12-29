// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A clip's gain and fades in a session: read, heard, kept through a cut and written back.
#![cfg(feature = "media")]

use aae_native_ui::audio::MediaSrc;
use aae_native_ui::session::file;
use aae_native_ui::session::model::{ChannelLayout, Fade, FadeShape, MediaRef, Session, Track};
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

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

#[test]
fn a_clips_gain_and_fades_are_heard_kept_through_a_cut_and_saved() {
    let dir = std::env::temp_dir().join(format!("aae-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("a.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&wav, spec).unwrap();
    for i in 0..48_000u64 * 6 {
        let v = ((i as f32 * 300.0 * std::f32::consts::TAU / 48_000.0).sin() * 8000.0) as i16;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();

    let mut s = Session::new("Look", 48_000);
    let media = aae_native_ui::session::model::new_id();
    s.media.push(MediaRef {
        id: media,
        path: wav.clone(),
        relative_path: None,
        sample_rate: 48_000,
        channels: 2,
        length: 6 * 48_000,
        stream: None,
    });
    let mut host = Track::new("Host", ChannelLayout::Stereo);
    let mut clip = aae_native_ui::session_save::new_clip(media, "a").unwrap();
    clip.source_out = 6 * 48_000;
    clip.gain_db = 6.0;
    clip.fade_in = Fade {
        length: 48_000,
        shape: FadeShape::Cosine,
        curve: 0.0,
    };
    clip.fade_out = Fade {
        length: 48_000,
        shape: FadeShape::Linear,
        curve: 0.0,
    };
    host.clips.push(clip);
    s.tracks.push(host);
    let original = dir.join("ep.altaudio");
    file::save(&s, &original, &[]).unwrap();

    let loaded = aae_native_ui::model::load(&original).unwrap();
    let look = loaded.tracks[0].clips[0].look;
    assert_eq!(look.gain_db, 6.0);
    assert!((look.fade_in.length - 1.0).abs() < 1e-6);
    assert_eq!(
        look.fade_in.shape,
        aae_native_ui::multitrack::FadeShape::Cosine
    );
    assert_eq!(
        look.fade_out.shape,
        aae_native_ui::multitrack::FadeShape::Linear
    );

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

    // Heard: the first tenth of a second is nearly silent, the middle is 6 dB over the file, the
    // last tenth is nearly silent again.
    let level = |v: &View, from: f32| {
        let mut out = vec![0.0f32; 4800 * 2];
        aae_native_ui::sound::mix_into(
            &v.sources(48_000),
            (from * 48_000.0) as u64,
            &mut out,
            &mut Vec::new(),
            false,
        );
        rms(&out)
    };
    let plain = {
        let mut o = vec![0.0f32; 4800 * 2];
        let a = aae_native_ui::sound::decode(&wav, 48_000).unwrap();
        a.read(3 * 48_000, &mut o);
        rms(&o)
    };
    let (start, middle, end) = (level(&v, 0.0), level(&v, 3.0), level(&v, 5.9));
    assert!(start < plain * 0.1, "fade in: {start} vs {plain}");
    assert!(
        (middle / plain - 2.0).abs() < 0.05,
        "6 dB is twice the level: {}",
        middle / plain
    );
    assert!(end < plain * 0.4, "fade out: {end}");

    // Cut at 3 s: the first half keeps the fade in, the second the fade out.
    v.playhead = 3.0;
    v.selected_clip = Some((0, 0));
    v.split_at_playhead();
    assert_eq!(v.tracks[0].clips.len(), 2);
    assert_eq!(v.tracks[0].clips[0].look.fade_out.length, 0.0);
    assert_eq!(v.tracks[0].clips[1].look.fade_in.length, 0.0);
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
    assert!(problems.is_empty(), "{problems:?}");
    let back = file::open(&req.target).unwrap().session;
    let clips = &back.tracks[0].clips;
    assert_eq!(clips.len(), 2);
    let first = clips.iter().find(|c| c.start == 0).unwrap();
    let second = clips.iter().find(|c| c.start > 0).unwrap();
    assert_eq!(first.gain_db, 6.0);
    assert_eq!(second.gain_db, 6.0);
    assert_eq!(first.fade_in.length, 48_000);
    assert_eq!(first.fade_in.shape, FadeShape::Cosine);
    assert_eq!(first.fade_out.length, 0);
    assert_eq!(second.fade_in.length, 0);
    assert_eq!(second.fade_out.length, 48_000);
    let _ = std::fs::remove_dir_all(&dir);
    let _: Option<MediaSrc> = None;
}
