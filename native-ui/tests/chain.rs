// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The app's own effects run over audio in the native window (feature `media`).
#![cfg(feature = "media")]

use aae_native_ui::chain;

fn tone(rate: u32, seconds: f32, hz: f32, level: f32) -> Vec<f32> {
    (0..(rate as f32 * seconds) as usize)
        .flat_map(|i| {
            let v = level * (i as f32 * hz * std::f32::consts::TAU / rate as f32).sin();
            [v, v]
        })
        .collect()
}

fn rms(a: &[f32]) -> f32 {
    (a.iter().map(|x| x * x).sum::<f32>() / a.len().max(1) as f32).sqrt()
}

#[test]
fn menu_names_find_their_effects() {
    assert_eq!(chain::effect_id("Hum Cut"), Some("altaudio.hum_cut"));
    assert_eq!(
        chain::effect_id("Speech Leveler"),
        Some("altaudio.speech_leveler")
    );
    assert!(chain::effect_id("Not An Effect").is_none());
}

#[test]
fn hum_cut_takes_the_hum_out_and_leaves_the_voice_band() {
    let rate = 48_000;
    // 60 Hz hum.
    let mut hum = tone(rate, 2.0, 60.0, 0.5);
    let before = rms(&hum);
    chain::apply("altaudio.hum_cut", &mut hum, rate).unwrap();
    // After the filter has settled the hum is far down.
    let after = rms(&hum[rate as usize..]);
    assert!(after < before * 0.2, "{before} -> {after}");
    // A 1 kHz tone passes almost untouched.
    let mut voice = tone(rate, 2.0, 1000.0, 0.5);
    let before = rms(&voice);
    chain::apply("altaudio.hum_cut", &mut voice, rate).unwrap();
    let after = rms(&voice[rate as usize..]);
    assert!((after / before - 1.0).abs() < 0.1, "{before} -> {after}");
}

#[test]
fn a_limiter_holds_loud_audio_under_its_ceiling() {
    let rate = 48_000;
    let mut loud = tone(rate, 2.0, 440.0, 0.95);
    chain::apply("altaudio.limiter", &mut loud, rate).unwrap();
    let peak = loud[rate as usize..]
        .iter()
        .fold(0f32, |m, x| m.max(x.abs()));
    // The default ceiling is -6 dB (0.5).
    assert!(peak < 0.6, "{peak}");
}

#[test]
fn an_effects_menu_item_runs_the_effect_on_the_open_file_and_undo_takes_it_back() {
    use aae_native_ui::shell::{Scene, View};
    use std::sync::Arc;
    let rate = 48_000u32;
    let mut v = View::demo(Scene::Waveform);
    let wave = v.wave.clone();
    v.open_audio(&wave, Arc::new(tone(rate, 3.0, 60.0, 0.5)), rate);
    let heard = |v: &View| {
        v.pcm
            .iter()
            .find(|(w, _)| Arc::ptr_eq(w, &v.wave))
            .map(|(_, p)| p.clone())
            .unwrap()
    };
    let before = rms(&heard(&v)[rate as usize * 2..]);
    v.choose("Effects > EQ and Filters > Hum Cut", 1600.0, 900.0);
    assert_eq!(v.history.snapshot().undo_label.as_deref(), Some("Hum Cut"));
    let after = rms(&heard(&v)[rate as usize * 2..]);
    assert!(after < before * 0.2, "{before} -> {after}");
    v.undo();
    let back = rms(&heard(&v)[rate as usize * 2..]);
    assert!((back / before - 1.0).abs() < 1e-3);
}

#[test]
fn every_effect_in_the_catalog_runs_or_says_why_not() {
    use aae_native_ui::dsp::effects::catalog;
    let rate = 48_000;
    let mut ran = 0;
    let mut said = Vec::new();
    for e in catalog() {
        let mut audio = tone(rate, 0.5, 300.0, 0.3);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            chain::apply(e.id, &mut audio, rate)
        }));
        match r {
            Ok(Ok(())) => {
                ran += 1;
                assert!(
                    audio.iter().all(|x| x.is_finite()),
                    "{} gave non-finite audio",
                    e.id
                );
            }
            Ok(Err(why)) => said.push(format!("{}: {why}", e.id)),
            Err(_) => panic!("{} panicked", e.id),
        }
    }
    eprintln!("ran {ran}, said no to {}: {said:?}", said.len());
    assert!(ran >= 30, "only {ran} effects ran");
}
