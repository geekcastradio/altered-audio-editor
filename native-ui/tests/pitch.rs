// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Pitch Tune and Pitch Curve in the Waveform editor.
#![cfg(feature = "media")]

use std::sync::Arc;

use aae_native_ui::modal::Kind;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::Pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;
const RATE: u32 = 24_000;

/// Two seconds of a buzzing voice-like tone at `hz`, or of nothing at all.
fn view(hz: f32) -> View {
    let mut v = View::demo(Scene::Waveform);
    v.size = (W, H);
    let pcm: Vec<f32> = (0..RATE * 2)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32 * hz * std::f32::consts::TAU;
            let s = if hz > 0.0 {
                0.4 * t.sin() + 0.05 * (2.0 * t).sin()
            } else {
                0.0
            };
            [s, s]
        })
        .collect();
    let wave = Arc::new(wave_data("voice", &pcm, RATE, 1));
    v.wave = wave.clone();
    v.open_audio(&wave, pcm, RATE);
    v
}

fn press(v: &mut View, act: &str, share: f32) {
    let p = v.modal_placed(W, H).unwrap();
    let foot = p.feet.buttons().into_iter().find(|b| b.1 == act);
    let at = foot.map(|b| b.2).unwrap_or_else(|| {
        let mut at = p.inside.min;
        while p.body.hit(at).as_deref() != Some(act) {
            at.x += 4.0;
            if at.x > p.inside.max.x {
                at = Pos2::new(p.inside.min.x, at.y + 4.0);
            }
            assert!(at.y < p.inside.max.y, "nothing asks for {act}");
        }
        p.body.under(at).unwrap()
    });
    v.click(
        W,
        H,
        Pos2::new(at.min.x + at.width() * share, at.center().y),
    );
    v.released();
}

fn wait(v: &mut View) {
    while v.modal_tick() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// How often the sound goes up through nothing in the middle second.
fn turns(v: &View) -> usize {
    let all = v.wave_doc.as_ref().unwrap().render_all();
    let left: Vec<f32> = all.iter().step_by(2).copied().collect();
    let mid = &left[RATE as usize / 2..RATE as usize * 3 / 2];
    mid.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

#[test]
fn a_voice_is_tuned_to_the_nearest_note_and_undo_takes_it_back() {
    // A fifth of a semitone above A3 (220 Hz).
    let mut v = view(225.0);
    v.choose(
        "Effects > Pitch and Time > Pitch Tune (automatic correction)...",
        W,
        H,
    );
    assert!(matches!(v.modal.as_ref().unwrap().kind, Kind::Pitch(_)));
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join("pitch.png"), png).unwrap();
    }
    press(&mut v, "pitch-apply", 0.5);
    wait(&mut v);
    let said = v.chosen.clone().unwrap();
    assert!(said.starts_with("Clear pitch was found in"), "{said}");
    assert!((218..=222).contains(&turns(&v)), "{}", turns(&v));
    v.choose("Edit > Undo", W, H);
    assert!((224..=226).contains(&turns(&v)));
}

#[test]
fn a_bend_moves_the_pitch_along_its_line() {
    let mut v = view(200.0);
    v.choose(
        "Effects > Pitch and Time > Pitch Curve (bend over time)...",
        W,
        H,
    );
    // Nothing to do until something is moved.
    let feet = v.modal_placed(W, H).unwrap().feet.buttons();
    assert!(feet.iter().all(|b| b.1 != "pitch-apply"));
    press(&mut v, "slide:start", 1.0);
    press(&mut v, "slide:end", 1.0);
    let Kind::Pitch(p) = &v.modal.as_ref().unwrap().kind else {
        panic!()
    };
    assert_eq!((p.choices.bend_start, p.choices.bend_end), (700.0, 700.0));
    press(&mut v, "pitch-apply", 0.5);
    wait(&mut v);
    // Seven semitones up is half as fast again.
    assert!((295..=305).contains(&turns(&v)), "{}", turns(&v));
}

#[test]
fn silence_has_no_pitch() {
    let mut v = view(0.0);
    v.choose(
        "Effects > Pitch and Time > Pitch Tune (automatic correction)...",
        W,
        H,
    );
    press(&mut v, "pitch-apply", 0.5);
    wait(&mut v);
    let said = v.chosen.clone().unwrap();
    assert!(said.contains("No clear pitch"), "{said}");
}
