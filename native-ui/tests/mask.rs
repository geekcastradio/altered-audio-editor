// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip > Mask to Frequency Range: the chain acts inside the box, in the mix and after a cut.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::multitrack::Slot;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;

const W: f32 = 1600.0;
const H: f32 = 900.0;
const RATE: u32 = 48_000;

/// How loud the mix is around `hz`, from `from` to `from + 0.5` seconds.
fn level(v: &View, hz: f64, from: f64) -> f64 {
    let s = v.session_on_disk(RATE).unwrap();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut out: Vec<f32> = Vec::new();
    let req = Default::default();
    aae_native_ui::export::mixdown::render_mix(
        &s,
        &req,
        &cancel,
        |_, _| {},
        |b| {
            out.extend_from_slice(b);
            Ok(())
        },
    )
    .unwrap();
    let a = (from * f64::from(RATE)) as usize;
    let (mut re, mut im) = (0.0, 0.0);
    for i in 0..24_000 {
        let x = f64::from(out[(a + i) * 2]);
        let p = std::f64::consts::TAU * hz * i as f64 / f64::from(RATE);
        re += x * p.cos();
        im += x * p.sin();
    }
    (re * re + im * im).sqrt() / 12_000.0
}

#[test]
fn a_mask_holds_the_chain_to_its_box() {
    let dir = std::env::temp_dir().join(format!("aae-mask-{}", std::process::id()));
    aae_native_ui::engine::clip_mask::set_dir(dir.clone());
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    // Two tones, 100 Hz and 3 kHz, for two seconds.
    let pcm: Vec<f32> = (0..RATE as usize * 2)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32 * std::f32::consts::TAU;
            [0.2 * (t * 100.0).sin() + 0.2 * (t * 3000.0).sin(); 2]
        })
        .collect();
    let wave = wave_data("tones", &pcm, RATE, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "tones".into()));
    v.insert_audio(false, wave, Some((audio, RATE)));
    let t = v.selected_track.unwrap();
    v.choose("Edit > Select > Select All", W, H);
    v.choose("Clip > Mask to Frequency Range...", W, H);
    assert!(v.modal.is_none(), "no effect in the clip's chain yet");
    // An effect that turns everything down.
    v.tracks[t].clips[0].chain = vec![Slot {
        effect: "altaudio.gain".into(),
        params: [("gain".to_string(), -24.0)].into(),
        ..Default::default()
    }];
    let full = level(&v, 3000.0, 0.2);
    v.choose("Clip > Mask to Frequency Range...", W, H);
    assert!(v.modal.is_some(), "{:?}", v.chosen);
    v.modal_typed("number:start", "0");
    v.modal_typed("number:end", "1");
    v.modal_typed("number:low", "2000");
    v.modal_typed("number:high", "4000");
    v.modal_act("mask-apply");
    while v.modal_tick() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(v.modal.is_none(), "{:?}", v.chosen);
    assert_eq!(v.tracks[t].clips[0].more.mask.len(), 1);
    // In the box the high tone is down; the low tone, and the second half, are not.
    let (high, low, later) = (
        level(&v, 3000.0, 0.2),
        level(&v, 100.0, 0.2),
        level(&v, 3000.0, 1.3),
    );
    assert!(
        high < low * 0.2 && later > low * 0.8,
        "{high} {low} {later}"
    );
    assert!(low > full * 4.0, "{low} {full}");
    // Cut inside the box: the right half's box starts at its own edge and ends where it did.
    v.playhead = 0.5;
    v.choose("Clip > Split at Playhead", W, H);
    let m = v.tracks[t].clips[1].more.mask[0];
    assert!(m.from.abs() < 1e-3 && (m.to - 0.5).abs() < 1e-2, "{m:?}");
    v.choose("Edit > Undo", W, H);
    v.choose("Edit > Select > Select All", W, H);
    v.choose("Clip > Remove Mask", W, H);
    assert!(v.tracks[t].clips[0].more.mask.is_empty());
    assert!(level(&v, 100.0, 0.2) < low * 0.2);
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.tracks[t].clips[0].more.mask.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
