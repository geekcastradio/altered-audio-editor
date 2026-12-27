// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Long files in the Waveform editor: an edit writes only what it changed, the picture comes from
//! peaks that are known already, and playing over a cut never goes silent.
#![cfg(feature = "media")]

use std::sync::{Arc, Mutex};

use aae_native_ui::audio::{Audio, Sink as Store};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::sound::{mix_into, Sink, Source};
use aae_native_ui::waveedit::{wave_data_audio, WaveDoc};

const RATE: u32 = 8000;
const LONG: u64 = 200 * RATE as u64;

/// Loud and uneven, so a wrong place shows.
fn sample(i: u64) -> f32 {
    let slow = ((i / 700) % 97) as f32 / 97.0;
    (0.1 + 0.8 * slow) * if i % 7 < 3 { 1.0 } else { -0.6 }
}

fn long() -> Audio {
    aae_native_ui::ram::set_room(Some(0));
    let mut s = Store::new(RATE);
    for at in (0..LONG).step_by(10_000) {
        let n = 10_000.min(LONG - at);
        let block: Vec<f32> = (at..at + n)
            .flat_map(|i| [sample(i), -0.5 * sample(i)])
            .collect();
        s.push(&block).unwrap();
    }
    let a = s.finish().unwrap();
    assert!(matches!(a, Audio::File(_)));
    a
}

fn near(a: &[f32], b: &[f32]) {
    assert_eq!(a.len(), b.len());
    let worst = a.iter().zip(b).map(|(x, y)| (x - y).abs());
    assert!(worst.fold(0.0, f32::max) < 1e-5);
}

#[test]
fn an_effect_on_a_moment_keeps_the_rest_where_it_is() {
    let audio = long();
    let wave = wave_data_audio("long", &audio, RATE, 2);
    let mut d = WaveDoc::drawn(&wave, audio, RATE);
    let mut want = d.render_all();
    let at = 90 * RATE as u64 + 13;
    d.delete(at, at + 4001).unwrap();
    want.drain(at as usize * 2..(at as usize + 4001) * 2);
    let (a, b) = (70 * RATE as u64 + 5, 72 * RATE as u64);
    d.bake(a, b, false, &mut |p, _| {
        p.iter().map(|v| v * 0.25).collect()
    })
    .unwrap();
    for v in &mut want[a as usize * 2..b as usize * 2] {
        *v *= 0.25;
    }
    near(&d.render_all(), &want);
    // Only the changed two seconds were added.
    assert_eq!(d.source.frames(), LONG + (b - a));
    // A longer result moves what follows, and one from audio already added works too.
    let more = d.length();
    d.bake(a + 100, a + 200, false, &mut |p, last| {
        if last {
            vec![0.5; 100]
        } else {
            p.to_vec()
        }
    })
    .unwrap();
    assert_eq!(d.length(), more + 50);
    let at = (a as usize + 200) * 2;
    want.splice(at..at, vec![0.5; 100]);
    near(&d.render_all(), &want);

    // The picture is that of the same audio read through, or a hair fuller where blocks differ.
    let quick = d.wave_data();
    let mut all = Store::new(RATE);
    all.push(&want).unwrap();
    let exact = wave_data_audio("long", &all.finish().unwrap(), RATE, 2);
    assert_eq!(quick.length, exact.length);
    assert_eq!(quick.levels.len(), exact.levels.len());
    let (q, e) = (&quick.levels[0].1, &exact.levels[0].1);
    assert_eq!(q.len(), e.len());
    for (q, e) in q.chunks(2).zip(e.chunks(2)) {
        assert!(q[0] <= e[0] + 1 && q[1] >= e[1] - 1, "{q:?} {e:?}");
    }
    let apart = q.iter().zip(e).filter(|(a, b)| a.abs_diff(**b) > 2).count();
    assert!(apart * 10 < q.len(), "{apart} of {}", q.len());
}

#[test]
fn changing_all_of_it_leaves_nothing_behind() {
    let audio = long();
    let wave = wave_data_audio("long", &audio, RATE, 2);
    let mut d = WaveDoc::drawn(&wave, audio, RATE);
    d.set_cues(&[(1000, 0, "a".into()), (80_000, 10, "b".into())]);
    d.bake(0, LONG, true, &mut |p, _| p.to_vec()).unwrap();
    assert_eq!(d.source.frames(), LONG);
    assert_eq!(d.cues().len(), 2);
    let all = d.render_all();
    assert!((all[0] - sample(LONG - 1)).abs() < 1e-5);
}

/// A sound output that reads as a device does, in real time at eight times the speed.
#[derive(Clone, Default)]
struct Device(Arc<Mutex<Vec<f32>>>);

impl Sink for Device {
    fn rate(&self) -> u32 {
        RATE
    }
    fn play(&mut self, sources: Vec<Source>, from: u64) {
        let mut out = vec![];
        let mut scratch = vec![0.0; 4096];
        for k in 0..100 {
            let mut block = vec![0.0; 320];
            mix_into(&sources, from + k * 160, &mut block, &mut scratch, true);
            out.extend(block);
            std::thread::sleep(std::time::Duration::from_micros(2500));
        }
        *self.0.lock().unwrap() = out;
    }
    fn stop(&mut self) {}
    fn position(&self) -> Option<u64> {
        None
    }
}

#[test]
fn playing_over_a_cut_and_from_anywhere_is_never_silent() {
    let heard = Device::default();
    let mut v = View::demo(Scene::Waveform);
    v.size = (1600.0, 900.0);
    v.sink = Some(Box::new(heard.clone()));
    let audio = long();
    let wave = Arc::new(wave_data_audio("long", &audio, RATE, 2));
    v.wave = wave.clone();
    v.end = 200.0;
    v.open_audio(&wave, audio, RATE);
    let check = |v: &mut View, from: f32| {
        v.playhead = from;
        v.playing = false;
        v.press(aae_native_ui::shell::Transport::Play);
        v.press(aae_native_ui::shell::Transport::Play);
        let got = heard.0.lock().unwrap().clone();
        let all = v.wave_doc.as_ref().unwrap().render_all();
        let at = (f64::from(from) * f64::from(RATE)) as usize * 2;
        near(&got, &all[at..at + got.len()]);
    };
    // The start of what is heard is there at once.
    check(&mut v, 150.0);
    // Two cuts, 60 seconds of the file apart.
    let r = f64::from(RATE);
    v.selection = Some((20.5 * r, 80.5 * r));
    assert!(v.delete_range());
    v.selection = Some((21.5 * r, 100.5 * r));
    assert!(v.delete_range());
    check(&mut v, 19.9);
}

#[test]
fn a_long_change_runs_beside_the_window_and_can_be_stopped() {
    let mut v = View::demo(Scene::Waveform);
    v.size = (1600.0, 900.0);
    let audio = long();
    let wave = Arc::new(wave_data_audio("long", &audio, RATE, 2));
    v.wave = wave.clone();
    v.open_audio(&wave, audio, RATE);
    let wait = |v: &mut View| {
        while v.modal_tick() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(v.modal.is_none());
    };
    assert!(v.reverse_range());
    assert!(v.modal.is_some());
    v.modal_act("stop");
    wait(&mut v);
    let first = |v: &View| {
        let mut out = [0.0; 2];
        v.wave_doc.as_ref().unwrap().clip_sources()[0]
            .pcm
            .read(0, &mut out);
        out[0]
    };
    assert!((first(&v) - sample(0)).abs() < 1e-5, "{:?}", v.chosen);
    v.reverse_range();
    wait(&mut v);
    assert_eq!(v.chosen.as_deref(), Some("Reverse"));
    assert!((first(&v) - sample(LONG - 1)).abs() < 1e-5);
    v.choose("Edit > Undo", 1600.0, 900.0);
    assert!((first(&v) - sample(0)).abs() < 1e-5);
    // A Voice Chain that is stopped while it is written stays in the panel. Done, it goes.
    let slot = aae_native_ui::multitrack::Slot {
        effect: "altaudio.limiter".into(),
        ..Default::default()
    };
    v.set_chain(aae_native_ui::multitrack::WAVE, vec![slot]);
    v.apply_wave_chain();
    v.modal_act("stop");
    wait(&mut v);
    assert_eq!(v.wave_chain_now().0.len(), 1, "{:?}", v.chosen);
    v.apply_wave_chain();
    wait(&mut v);
    assert_eq!(v.wave_chain_now().0.len(), 0, "{:?}", v.chosen);
    assert!(v.chosen.as_deref().unwrap().contains("done"));
}

#[test]
fn stretch_goes_by_the_selection() {
    let mut v = View::demo(Scene::Waveform);
    v.size = (1600.0, 900.0);
    let audio = long();
    let wave = Arc::new(wave_data_audio("long", &audio, RATE, 2));
    v.wave = wave.clone();
    v.open_audio(&wave, audio, RATE);
    let r = f64::from(RATE);
    v.wave_doc.as_mut().unwrap().set_cues(&[
        ((12.0 * r) as u64, 0, "a".into()),
        (LONG - 8, 0, "b".into()),
    ]);
    v.selection = Some((10.0 * r, 14.0 * r));
    assert!(v.stretch_to(6.0));
    let d = v.wave_doc.as_ref().unwrap();
    assert_eq!(d.length(), LONG + 2 * u64::from(RATE));
    let cues: Vec<u64> = d.cues().iter().map(|c| c.0).collect();
    assert_eq!(cues, [(13.0 * r) as u64, LONG - 8 + 2 * u64::from(RATE)]);
    assert_eq!(v.selection, Some((10.0 * r, 16.0 * r)));
}
