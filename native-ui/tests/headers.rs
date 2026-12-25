// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The track headers and the corner by the ruler: automation lanes drawn, moved and heard, the
//! effects view, following, and stretching a clip by its handle or its edge with Alt.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::multitrack::Slot;
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, vec2, Pos2};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm: Vec<f32> = (0..192_000)
        .flat_map(|i| [(i as f32 * 0.05).sin() * 0.2; 2])
        .collect();
    let wave = wave_data("talk", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "talk".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    v.tracks.truncate(1);
    v.selected_track = Some(0);
    v
}

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, to);
    v.released();
}

fn shot(v: &View, name: &str) {
    if let Ok(dir) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(format!("{dir}/{name}.png"), png).unwrap();
    }
}

/// How loud the mix is between two times.
fn loud(v: &View, from: f32, to: f32) -> f32 {
    let s = v.session_on_disk(48_000).unwrap();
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
    let at = |t: f32| ((t * 48_000.0) as usize * 2).min(out.len());
    let part = &out[at(from)..at(to)];
    (part.iter().map(|x| x * x).sum::<f32>() / part.len().max(1) as f32).sqrt()
}

#[test]
fn an_automation_lane_is_drawn_and_heard() {
    let mut v = view();
    let e = layout(W, H).editor;
    let (x0, top) = (e.min.x, e.min.y + 96.0);
    let high = v.tracks[0].row.height;
    // The button at the end of the header's last line shows the lanes.
    v.click(W, H, pos2(x0 + 176.0, top + 100.0));
    v.released();
    assert!(v.tracks[0].auto.shown, "{:?}", v.chosen);
    let lane = top + high;
    let tl = v.timeline();
    let at = |t: f32, y: f32| pos2(tl.x(x0 + 214.0, t), lane + y);
    // Two points: full at one second and silent at two.
    let zero = 5.0 + 41.0 * 12.0 / 72.0;
    drag(&mut v, at(1.0, zero), at(1.0, zero));
    drag(&mut v, at(2.0, zero), at(2.0, 60.0));
    let points = |v: &View| {
        v.tracks[0].auto.lanes[0]["points"]
            .as_array()
            .unwrap()
            .clone()
    };
    let p = points(&v);
    assert_eq!(p.len(), 2, "{p:?}");
    assert_eq!(p[0]["value"], 0.0);
    assert_eq!(p[1]["value"], -60.0);
    assert!((p[1]["position"].as_f64().unwrap() - 96_000.0).abs() < 800.0);
    let (full, gone) = (loud(&v, 0.2, 0.9), loud(&v, 2.5, 3.5));
    assert!(full > 0.1 && gone < 0.001, "{full} {gone}");
    shot(&v, "lane");
    // Both picked move together, and Delete takes them out.
    v.click(W, H, at(1.0, zero));
    v.released();
    v.shift = true;
    v.click(W, H, at(2.0, 46.0));
    v.released();
    v.shift = false;
    v.delete_selected();
    assert!(points(&v).is_empty());
    v.choose("Edit > Undo", W, H);
    assert_eq!(points(&v).len(), 2);
    // Off, it plays nothing; the plus adds a Pan lane under it.
    v.click(W, H, pos2(x0 + 20.0, lane + 34.0));
    v.released();
    assert!(loud(&v, 2.5, 3.5) > 0.1);
    v.click(W, H, pos2(x0 + 155.0, lane + 34.0));
    v.released();
    assert_eq!(v.tracks[0].auto.lanes[1]["target"]["type"], "pan");
    // What is under the lanes is lower by their height.
    let places = aae_native_ui::rows::length(&v.tracks, &[]);
    assert_eq!(places, high + 54.0 * 2.0);
}

#[test]
fn the_corner_and_the_effects_view_work() {
    let mut v = view();
    let e = layout(W, H).editor;
    let corner = |x: f32| pos2(e.min.x + x, e.min.y + 85.0);
    let press = |v: &mut View, at: Pos2| {
        v.click(W, H, at);
        v.released();
    };
    // Follow: on, smooth, off, on.
    assert!(v.choices.follow && !v.choices.smooth);
    press(&mut v, corner(128.0));
    assert!(v.choices.follow && v.choices.smooth);
    press(&mut v, corner(128.0));
    assert!(!v.choices.follow);
    press(&mut v, corner(128.0));
    assert!(v.choices.follow && !v.choices.smooth);
    let snap = v.choices.snap;
    press(&mut v, corner(175.0));
    assert_eq!(v.choices.snap, !snap);
    press(&mut v, corner(198.0));
    assert_eq!(v.master.markers.len(), 1);
    // The effects view: a slot's light turns it off, and a drag changes the order.
    let slot = |id: &str| Slot {
        effect: id.into(),
        enabled: true,
        ..Default::default()
    };
    v.set_chain(0, vec![slot("altaudio.limiter"), slot("altaudio.dynamics")]);
    press(&mut v, corner(59.0));
    assert!(v.corner.effects);
    let row = |n: f32| pos2(e.min.x + 70.0, e.min.y + 96.0 + 25.0 + n * 17.0 + 8.0);
    press(&mut v, row(0.0) - vec2(48.0, 0.0));
    assert!(!v.tracks[0].chain[0].enabled);
    shot(&v, "fxview");
    drag(&mut v, row(0.0), row(1.0));
    assert_eq!(v.tracks[0].chain[1].effect, "altaudio.limiter");
    assert!(!v.tracks[0].chain[1].enabled);
}

#[test]
fn a_clip_stretches_by_its_handle_and_with_alt() {
    let mut v = view();
    let e = layout(W, H).editor;
    let lane_x = e.min.x + 214.0;
    let top = e.min.y + 96.0;
    let end = |v: &View| {
        let c = &v.tracks[0].clips[0];
        v.timeline().x(lane_x, c.start + c.length)
    };
    let pps = v.timeline().pps;
    v.choices.snap = false;
    // With Alt the edge stretches: twice as long is half as fast.
    v.alt = true;
    let x = end(&v);
    drag(
        &mut v,
        pos2(x - 1.0, top + 60.0),
        pos2(x + 4.0 * pps, top + 60.0),
    );
    v.alt = false;
    let c = v.tracks[0].clips[0].clone();
    assert!((c.length - 8.0).abs() < 0.05, "{}", c.length);
    assert!((c.stretch.unwrap().ratio - 2.0).abs() < 0.01);
    v.choose("Edit > Undo", W, H);
    assert!(v.tracks[0].clips[0].stretch.is_none());
    // The handles show in the corners when they are on.
    v.click(W, H, pos2(e.min.x + 152.0, e.min.y + 85.0));
    v.released();
    assert!(v.choices.handles);
    let x = end(&v);
    drag(
        &mut v,
        pos2(x - 4.0, top + 5.0),
        pos2(x - 2.0 * pps, top + 5.0),
    );
    let c = &v.tracks[0].clips[0];
    assert!((c.length - 2.0).abs() < 0.1, "{}", c.length);
    assert!((c.stretch.unwrap().ratio - 0.5).abs() < 0.03);
    shot(&v, "stretch");
}

#[test]
fn a_touched_volume_is_recorded_into_its_lane() {
    let mut v = view();
    let e = layout(W, H).editor;
    v.tracks[0].row.auto = "touch".into();
    v.playing = true;
    v.tick(0.0);
    assert!(v.auto_take.is_some());
    // The knob goes down by 20 dB between one second and two, and is let go at three.
    let knob = pos2(e.min.x + 37.0, e.min.y + 96.0 + 35.0);
    v.playhead = 1.0;
    v.click(W, H, knob);
    for k in 1..=20 {
        v.playhead = 1.0 + k as f32 * 0.05;
        v.pointer_dragged(W, H, knob + vec2(0.0, k as f32 * 10.0));
    }
    assert!(
        (v.tracks[0].volume_db + 20.0).abs() < 0.2,
        "{}",
        v.tracks[0].volume_db
    );
    v.playhead = 3.0;
    v.released();
    v.playhead = 3.8;
    v.playing = false;
    v.tick(0.0);
    assert!(v.auto_take.is_none());
    // The knob is back where it was, and the lane holds the move.
    assert_eq!(v.tracks[0].volume_db, 0.0);
    let lanes = &v.tracks[0].auto.lanes;
    assert_eq!(lanes.len(), 1, "{:?}", v.chosen);
    let (early, late) = (loud(&v, 0.2, 0.9), loud(&v, 2.3, 2.9));
    assert!((early / late - 10.0).abs() < 1.0, "{early} {late}");
    // One undo takes it all back.
    v.choose("Edit > Undo", W, H);
    assert!(v.tracks[0].auto.lanes.is_empty());
    assert_eq!(v.tracks[0].volume_db, 0.0);
}

#[test]
fn a_tall_header_shows_its_sends() {
    let mut v = view();
    let e = layout(W, H).editor;
    v.choose("Multitrack > Tracks > Add Track > Bus Track", W, H);
    v.scene = Scene::Multitrack;
    assert_eq!(v.master.buses.len(), 1);
    v.tracks[0].row.height = 200.0;
    v.mixer_refresh();
    let at = |x: f32, y: f32| pos2(e.min.x + x, e.min.y + 96.0 + 115.0 + y);
    // The list under them adds one.
    v.click(W, H, at(60.0, 8.0));
    let (_, from, rows) = v.small.list.clone().expect("a list");
    assert_eq!(rows.len(), 1);
    v.click(W, H, pos2(from.min.x + 20.0, from.max.y + 10.0));
    v.released();
    v.mixer_refresh();
    let sends = |v: &View| v.session_now().unwrap().tracks[0].sends.clone();
    assert_eq!(sends(&v).len(), 1, "{:?}", v.chosen);
    // Its level follows a drag, and P makes it pre-fader.
    drag(&mut v, at(60.0, 20.0), at(40.0, 20.0));
    assert_eq!(sends(&v)[0].level_db, -5.0);
    v.click(W, H, at(161.0, 7.0));
    v.released();
    assert!(sends(&v)[0].pre_fader);
    shot(&v, "sends");
}
