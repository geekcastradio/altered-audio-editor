// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Music Mode's rows: the Metronome track, the tempo strip and times shown in bars and beats. With
//! Music Mode off none of them shows.
#![cfg(feature = "media")]

use aae_native_ui::choices::TimeFormat;
use aae_native_ui::shell::{layout, Scene, View};
use egui::{pos2, Pos2};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn press(v: &mut View, at: Pos2) {
    v.click(W, H, at);
    v.released();
}

fn labels(v: &View) -> Vec<String> {
    let menus = v.live_menus();
    let subs = menus.iter().flat_map(|m| m.subs.values());
    subs.flat_map(|s| s.rows.iter().map(|r| r.label.clone()))
        .collect()
}

fn shot(v: &View, name: &str) {
    if let Ok(dir) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(format!("{dir}/{name}.png"), png).unwrap();
    }
}

#[test]
fn music_mode_brings_the_metronome_the_strip_and_bars() {
    let dir = std::env::temp_dir().join(format!("aae-native-tempo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.settings_dir = Some(dir.clone());
    v.choose("Multitrack > Tracks > Add Track > Stereo Track", W, H);
    v.end = 60.0;
    let e = layout(W, H).editor;
    let top = e.min.y + 96.0;
    let metronome = pos2(e.min.x + 106.0, e.min.y + 85.0);
    // Off: the button is not there, and neither are the rows of the menus.
    press(&mut v, metronome);
    assert!(!v.beat.on);
    assert_eq!(v.timeline().head, 0.0);
    assert!(!labels(&v)
        .iter()
        .any(|l| l == "Bars and Beats" || l == "MIDI Track"));
    v.choose("View > Music Mode", W, H);
    assert!(labels(&v).iter().any(|l| l == "Bars and Beats"));
    assert!(labels(&v).iter().any(|l| l == "MIDI Track"));
    press(&mut v, metronome);
    assert!(v.beat.on);
    assert_eq!(v.timeline().head, 62.0);
    // Its tempo is the session's: typed, it is one undo step.
    press(&mut v, pos2(e.min.x + 70.0, top + 49.0));
    v.type_text("90");
    v.small_commit();
    assert_eq!(v.tempo_now().bpm, 90.0, "{:?}", v.chosen);
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.tempo_now().bpm, 120.0);
    // Mute and the level are kept between runs.
    press(&mut v, pos2(e.min.x + 154.0, top + 11.0));
    v.click(W, H, pos2(e.min.x + 23.0, top + 30.0));
    v.pointer_dragged(W, H, pos2(e.min.x + 23.0, top + 40.0));
    v.released();
    let mut again = View::demo(Scene::Multitrack);
    again.load_choices(&dir);
    assert!(again.beat.on && again.beat.muted);
    assert_eq!(again.beat.level, -8.0);
    // Bars and Beats: the readouts and the ruler count bars, and the strip shows.
    v.choose("View > Time Format > Bars and Beats", W, H);
    assert_eq!(v.choices.format, TimeFormat::Bars);
    v.set_readouts();
    assert_eq!(aae_native_ui::choices::readout(2.5), "2.2.000");
    assert_eq!(v.timeline().head, 62.0 + 17.0);
    // A double press on the strip adds a change at the nearest bar and opens its box.
    let lane_x = e.min.x + 214.0;
    let tl = v.timeline();
    let strip = top + 62.0 + 8.0;
    v.double_click(W, H, pos2(tl.x(lane_x, 4.1), strip));
    let changes = |v: &View| v.tempo_now().changes.unwrap_or_default();
    assert_eq!(changes(&v).len(), 1, "{:?}", v.chosen);
    assert_eq!(changes(&v)[0].bar, 2.0);
    v.modal_typed("words:bpm", "60");
    v.modal_typed("words:meter", "3/4");
    v.modal_act("apply");
    let c = changes(&v)[0].clone();
    assert_eq!((c.bpm, c.beats_per_bar), (60.0, 3.0));
    shot(&v, "tempo");
    // The flag is dragged one bar back, and its menu takes it out.
    let x = tl.x(lane_x, 4.0) + 8.0;
    v.click(W, H, pos2(x, strip));
    v.pointer_dragged(W, H, pos2(tl.x(lane_x, 2.1), strip));
    v.released();
    assert_eq!(changes(&v)[0].bar, 1.0);
    v.right_click(W, H, pos2(tl.x(lane_x, 2.0) + 8.0, strip));
    let (_, from, rows) = v.small.list.clone().expect("a menu");
    assert_eq!(rows[1].0, "Delete Tempo Change");
    press(&mut v, pos2(from.min.x + 10.0, from.max.y + 30.0));
    assert!(changes(&v).is_empty(), "{:?}", v.chosen);
    // A press in the first track still finds it, under the rows.
    press(&mut v, pos2(e.min.x + 100.0, top + 79.0 + 60.0));
    assert_eq!(v.selected_track, Some(0));
    // Off again, everything goes.
    v.choose("View > Time Format > Seconds", W, H);
    v.choose("View > Music Mode", W, H);
    assert_eq!(v.timeline().head, 0.0);
    let _ = std::fs::remove_dir_all(dir);
}
