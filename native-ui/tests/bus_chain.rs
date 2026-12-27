// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Buses: their fader and pan are heard and saved, and so is a Voice Chain of their own.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::multitrack::Slot;
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// A session whose one track goes to its one bus.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm: Vec<f32> = (0..96_000)
        .flat_map(|i| [(i as f32 * 0.05).sin() * 0.2; 2])
        .collect();
    let wave = wave_data("talk", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "talk".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    v.tracks.truncate(1);
    v.choose("Multitrack > Tracks > Add Track > Bus Track", W, H);
    v.scene = Scene::Multitrack;
    let id = v.master.buses[0].id.clone();
    v.tracks[0].row.output = id;
    v
}

/// How loud the left and right of the mix are.
fn loud(v: &View) -> (f32, f32) {
    let s = v.session_on_disk(48_000).unwrap();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let (mut l, mut r) = (0.0f32, 0.0f32);
    let req = Default::default();
    aae_native_ui::export::mixdown::render_mix(
        &s,
        &req,
        &cancel,
        |_, _| {},
        |b| {
            for f in b.as_chunks::<2>().0 {
                (l, r) = (l + f[0] * f[0], r + f[1] * f[1]);
            }
            Ok(())
        },
    )
    .unwrap();
    (l.sqrt(), r.sqrt())
}

#[test]
fn a_bus_fader_and_pan_are_heard_and_saved() {
    let mut v = view();
    let (l, _) = loud(&v);
    assert!(l > 1.0);
    v.master.buses[0].volume_db = -20.0;
    let (low, _) = loud(&v);
    assert!((l / low - 10.0).abs() < 0.1, "{l} {low}");
    v.master.buses[0].pan = 100.0;
    let (left, right) = loud(&v);
    assert!(right > left * 20.0, "{left} {right}");
    let s = v.session_now().unwrap();
    assert_eq!((s.buses[0].volume_db, s.buses[0].pan), (-20.0, 100.0));
}

#[test]
fn a_bus_has_a_voice_chain_of_its_own() {
    let mut v = view();
    let e = layout(W, H).editor;
    let (l, _) = loud(&v);
    // Its header chooses it, and the panel then shows its chain.
    let row = e.min.y + 96.0 + v.tracks[0].row.height;
    v.click(W, H, pos2(e.min.x + 100.0, row + 60.0));
    v.released();
    assert_eq!(v.selected_bus, Some(0));
    let limiter = Slot {
        effect: "altaudio.limiter".into(),
        enabled: true,
        ..Default::default()
    };
    v.set_chain(aae_native_ui::multitrack::BUS, vec![limiter]);
    assert_eq!(v.master.buses[0].chain.len(), 1);
    assert!(v.tracks[0].chain.is_empty());
    // A chain on the bus is heard: this one turns the sound down.
    let gain = Slot {
        effect: "altaudio.gain".into(),
        enabled: true,
        params: [("gain".to_string(), -20.0)].into_iter().collect(),
        ..Default::default()
    };
    v.set_chain(aae_native_ui::multitrack::BUS, vec![gain]);
    let (low, _) = loud(&v);
    assert!((l / low - 10.0).abs() < 0.3, "{l} {low}");
    let s = v.session_now().unwrap();
    assert_eq!(s.buses[0].effects.slots.len(), 1);
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.master.buses[0].chain[0].effect, "altaudio.limiter");
    // The headers' effects view shows it too: its power button turns it off.
    v.click(W, H, pos2(e.min.x + 59.0, e.min.y + 85.0));
    v.released();
    v.click(W, H, pos2(e.min.x + 47.0, row + 56.0));
    v.released();
    assert!(!v.master.buses[0].chain[0].enabled);
}
