// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The line on a clip that moves a setting of one of its effects: picked from the clip's small
//! menu, drawn, dragged, heard, saved and cut with the clip.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::multitrack::{Slot, HEADER_W};
use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, Pos2};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// One 8 second clip with a Gain effect of its own.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    let pcm: Vec<f32> = (0..384_000)
        .flat_map(|i| [(i as f32 * 0.05).sin() * 0.2; 2])
        .collect();
    let wave = wave_data("talk", &pcm, 48_000, 2);
    let audio = Audio::from(pcm);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "talk".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    v.tracks.truncate(1);
    v.tracks[0].clips[0].chain.push(Slot {
        effect: "altaudio.gain".into(),
        ..Default::default()
    });
    v.choices.volume = false;
    v.choices.pan = false;
    v.choices.snap = false;
    v.selected_clip = None;
    v
}

/// The clip's left edge, and the top and bottom of its lane.
fn lane(v: &View) -> (f32, f32, f32) {
    let rect = layout(W, H).editor;
    let tl = v.timeline();
    let place = aae_native_ui::rows::places(&v.tracks, &v.master.buses)[0];
    let top = rect.min.y + 96.0 + tl.head + place.top;
    let x = tl.x(rect.min.x + HEADER_W, v.tracks[0].clips[0].start);
    (x, top, top + place.high - aae_native_ui::rows::GAP)
}

/// Picks the row that says `label` in the open small menu.
fn pick(v: &mut View, label: &str) {
    let act = {
        let (_, _, rows) = v.small.list.as_ref().expect("a menu");
        let found = rows.iter().position(|r| r.0.ends_with(label));
        found.unwrap_or_else(|| panic!("no {label} in {rows:?}"))
    };
    let from = v.small.list.as_ref().unwrap().1;
    let y = from.max.y + 2.0 + (act as f32 + 0.5) * aae_native_ui::small_panels::ROW;
    v.click(W, H, pos2(from.min.x + 10.0, y));
    v.released();
}

fn chip(v: &View) -> Pos2 {
    let (x, top, _) = lane(v);
    pos2(
        x + v.tracks[0].clips[0].length * v.timeline().pps - 30.0,
        top + 8.0,
    )
}

/// The value's height on the line of a control that goes from `low` to `high`.
fn y_of(v: &View, value: f64) -> f32 {
    let (_, top, bottom) = lane(v);
    let (a, b) = (f64::from(top) + 17.0, f64::from(bottom) - 3.0);
    (a + (24.0 - value) / 72.0 * (b - a)) as f32
}

/// How loud the mix is from `from` to `to` seconds.
fn loud(v: &View, from: usize, to: usize) -> f32 {
    loud_in(&v.session_on_disk(48_000).unwrap(), from, to)
}

fn loud_in(s: &aae_native_ui::session::model::Session, from: usize, to: usize) -> f32 {
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut out: Vec<f32> = Vec::new();
    aae_native_ui::export::mixdown::render_mix(
        s,
        &Default::default(),
        &cancel,
        |_, _| {},
        |b| {
            out.extend(b.as_chunks::<2>().0.iter().map(|f| f[0]));
            Ok(())
        },
    )
    .unwrap();
    let part = &out[from * 48_000..to * 48_000];
    (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
}

#[test]
fn an_effect_setting_is_picked_dragged_heard_saved_and_cut() {
    let mut v = view();
    let at = chip(&v);
    v.click(W, H, at);
    v.released();
    pick(&mut v, "Effect Setting...");
    pick(&mut v, "Gain Gain");
    assert!(v.choices.fx);
    // Two points: 0 dB two seconds in, and -20 dB six seconds in.
    let (x, _, _) = lane(&v);
    let pps = v.timeline().pps;
    v.click(W, H, pos2(x + 2.0 * pps, y_of(&v, 0.0)));
    v.released();
    let second = pos2(x + 6.0 * pps, y_of(&v, 0.0));
    v.click(W, H, second);
    v.pointer_dragged(W, H, pos2(second.x, y_of(&v, -20.0)));
    v.released();
    let points = v.tracks[0].clips[0].more.fx[0].points.clone();
    assert_eq!(points.len(), 2, "{points:?}");
    assert!((points[1].1 + 20.0).abs() < 1.0, "{points:?}");
    let undo = v.history.snapshot().undo_label;
    assert_eq!(undo.as_deref(), Some("Add Gain Gain Point"));
    if let Ok(dir) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(format!("{dir}/fx_line.png"), png).unwrap();
    }
    let (a, b) = (loud(&v, 0, 2), loud(&v, 6, 8));
    assert!((a / b - 10.0).abs() < 1.5, "{a} {b}");
    // The second half of a cut keeps the part of the line it covers.
    v.playhead = 4.0;
    v.selected_clip = Some((0, 0));
    v.split_at_playhead();
    let right = &v.tracks[0].clips[1].more.fx[0].points;
    assert!((right[0].1 + 10.0).abs() < 1.0, "{right:?}");
    let after = loud(&v, 6, 8);
    assert!((after / b - 1.0).abs() < 0.05, "{after} {b}");
}

#[test]
fn picked_points_move_and_go_together() {
    let mut v = view();
    v.choices.volume = true;
    v.tracks[0].clips[0].more.volume = vec![(1.0, 0.0), (3.0, -6.0), (5.0, 0.0)];
    let (x, top, bottom) = lane(&v);
    let pps = v.timeline().pps;
    let range = aae_native_ui::envelope::range_of(aae_native_ui::envelope::EnvKind::Volume);
    let y = |db: f64| {
        aae_native_ui::envelope::value_to_y(
            db,
            f64::from(top) + 17.0,
            f64::from(bottom - top) - 20.0,
            range,
        ) as f32
    };
    v.click(W, H, pos2(x + pps, y(0.0)));
    v.released();
    v.ctrl = true;
    v.click(W, H, pos2(x + 3.0 * pps, y(-6.0)));
    v.released();
    v.ctrl = false;
    let from = pos2(x + pps, y(0.0));
    v.click(W, H, from);
    v.pointer_dragged(W, H, from + egui::vec2(pps, 0.0));
    v.released();
    let points = &v.tracks[0].clips[0].more.volume;
    assert!((points[0].0 - 2.0).abs() < 0.05, "{points:?}");
    assert!((points[1].0 - 4.0).abs() < 0.05, "{points:?}");
    assert!((points[1].1 + 6.0).abs() < 0.1, "{points:?}");
    assert_eq!(points[2], (5.0, 0.0));
    let press = aae_native_ui::keys::Press {
        key: "Delete".into(),
        ..Default::default()
    };
    v.key_pressed(&press, W, H);
    assert_eq!(v.tracks[0].clips[0].more.volume, vec![(5.0, 0.0)]);
}

/// Drags a new point to `value` on a line that goes from 0 at the bottom to `high`.
fn point(v: &mut View, seconds: f32, value: f64, high: f64) {
    let (x, top, bottom) = lane(v);
    let (a, b) = (f64::from(top) + 17.0, f64::from(bottom) - 3.0);
    let y = |share: f64| (a + (1.0 - share) * (b - a)) as f32;
    let px = x + seconds * v.timeline().pps;
    // On the line first, wherever that is now, then to its place.
    let rest = v.tracks[0].clips[0]
        .more
        .fx
        .iter()
        .find(|l| l.slot.is_nil());
    let now = rest.and_then(|l| l.points.last()).map_or(high, |p| p.1);
    v.click(W, H, pos2(px, y(now / high)));
    v.pointer_dragged(W, H, pos2(px, y(value / high)));
    v.released();
}

#[test]
fn the_whole_chain_switches_off_and_on_along_the_clip() {
    let mut v = view();
    v.tracks[0].clips[0].chain[0]
        .params
        .insert("gain".into(), -20.0);
    let at = chip(&v);
    v.click(W, H, at);
    v.released();
    pick(&mut v, "Chain Power");
    assert!(v.choices.fx);
    point(&mut v, 2.0, 1.0, 1.0);
    point(&mut v, 4.0, 0.0, 1.0);
    let l = &v.tracks[0].clips[0].more.fx[0];
    assert!(l.slot.is_nil() && l.param == "power", "{l:?}");
    let values: Vec<f64> = l.points.iter().map(|p| p.1).collect();
    assert_eq!(values, [1.0, 0.0]);
    // It holds until the next point: no fading between on and off.
    let (on, late, off) = (loud(&v, 0, 2), loud(&v, 3, 4), loud(&v, 5, 8));
    assert!((late / on - 1.0).abs() < 0.02, "{on} {late}");
    assert!((off / on - 10.0).abs() < 0.5, "{on} {off}");
}

#[test]
fn a_chain_with_no_effects_still_has_its_gains() {
    let mut v = view();
    v.tracks[0].clips[0].chain.clear();
    let plain = loud(&v, 5, 8);
    let line = aae_native_ui::multitrack::FxLine {
        slot: uuid::Uuid::nil(),
        param: "output_gain".into(),
        points: vec![(0.0, -6.0206)],
    };
    v.tracks[0].clips[0].more.fx.push(line);
    assert!((loud(&v, 5, 8) / plain - 0.5).abs() < 0.01);
    // On a track too, from its automation lanes.
    v.tracks[0].clips[0].more.fx.clear();
    let mut s = v.session_on_disk(48_000).unwrap();
    let lane = serde_json::json!({
        "id": uuid::Uuid::new_v4(), "enabled": true,
        "target": { "type": "effect_param", "slot_id": uuid::Uuid::nil(), "param": "input_gain" },
        "points": [{ "position": 0, "value": -6.0206, "curve": "linear" }],
    });
    s.tracks[0].envelopes = vec![serde_json::from_value(lane).unwrap()];
    assert!((loud_in(&s, 5, 8) / plain - 0.5).abs() < 0.01);
}
