// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Every place that asks for a color has colors to pick from, and a box to type one in.
#![cfg(feature = "media")]

use aae_native_ui::multitrack::{DemoMarker, MarkKind};
use aae_native_ui::shell::{Scene, View};
use egui::{Color32, Rect};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let img = aae_native_ui::render_view(1600, 900, 1.0, v).to_rgba();
        let png = aae_native_ui::encode_png(1600, 900, &img);
        std::fs::write(std::path::Path::new(&to).join(format!("{name}.png")), png).unwrap();
    }
}

/// The colors a dialog offers under `act`, and where each is.
fn offered(v: &View, act: &str) -> Vec<(String, Rect)> {
    let p = v.modal_placed(W, H).expect("a dialog");
    let mut all = Vec::new();
    for y in 0..H as usize / 5 {
        for x in 0..W as usize / 4 {
            let at = egui::pos2(x as f32 * 4.0 + 1.0, y as f32 * 5.0 + 1.0);
            let hit = p.body.hit(at).filter(|h| h.starts_with(act));
            if let Some(h) = hit.filter(|h| all.iter().all(|(a, _)| a != h)) {
                all.push((h, Rect::from_center_size(at, egui::Vec2::ZERO)));
            }
        }
    }
    all
}

fn pick(v: &mut View, act: &str) -> Color32 {
    let all = offered(v, act);
    assert!(all.len() > 150, "{} colors", all.len());
    let (hex, b) = &all[all.len() / 3];
    let c = aae_native_ui::model::parse_hex(hex.strip_prefix(act).unwrap()).unwrap();
    v.click(W, H, b.center());
    c
}

#[test]
fn a_marker_takes_the_color_picked() {
    let mut v = View::empty();
    v.size = (W, H);
    v.new_session("Show").unwrap();
    v.master.markers = vec![DemoMarker {
        id: "m1".into(),
        name: "Marker 1".into(),
        kind: MarkKind::Cue,
        position: 3.0,
        ..Default::default()
    }];
    v.show_panel("markers");
    let rect = v.dock.rect(W, H, "markers");
    let list = v.small_form("markers", rect).hits_of("list:colour:m1");
    v.click(W, H, list.unwrap().center());
    let (_, from, rows) = v.small.list.clone().expect("the list");
    let n = rows.iter().position(|r| r.1.starts_with("colour:other"));
    let b = aae_native_ui::small_panels::list_box(from, rows.len(), H);
    let row = aae_native_ui::small_panels::ROW;
    let at = b.min.y + 2.0 + (n.expect("Other color") as f32 + 0.5) * row;
    v.click(W, H, egui::pos2(b.center().x, at));
    shot(&v, "color-marker");
    let c = pick(&mut v, "swatch:");
    assert!(v.modal.is_none());
    assert_eq!(v.master.markers[0].colour, Some(c));
    v.undo();
    assert_eq!(v.master.markers[0].colour, None);
}

#[test]
fn a_clip_takes_the_color_picked() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.selected_clip = Some((0, 0));
    v.choose("Clip > Clip Color...", W, H);
    shot(&v, "color-clip");
    assert!(offered(&v, "swatch:#").len() > 150);
}

#[test]
fn the_two_colors_of_the_spectrum_are_picked_one_after_the_other() {
    let mut v = View::demo(Scene::Waveform);
    v.size = (W, H);
    v.open_spectrum_colours(0);
    shot(&v, "color-pair");
    let quiet = pick(&mut v, "to:");
    let all = offered(&v, "side:");
    v.click(
        W,
        H,
        all.iter().find(|a| a.0 == "side:1").unwrap().1.center(),
    );
    let loud = pick(&mut v, "to:");
    let hex = |c: Color32| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
    assert_eq!(v.spectrum.scheme[1], hex(quiet));
    assert_eq!(v.spectrum.scheme[2], hex(loud));
}
