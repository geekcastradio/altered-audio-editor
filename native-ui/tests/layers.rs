// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Unfold Layers: clips that lie over each other in bands of their own.
#![cfg(feature = "media")]

use aae_native_ui::multitrack::{hit, zone, Hit, Zone};
use aae_native_ui::shell::{layout, plain_clip, Scene, View};
use egui::{pos2, Pos2};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// One track with "under" and "over" on it, the second over the end of the first.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.choose("View > Multitrack Editor", W, H);
    if v.tracks.is_empty() {
        v.add_track();
    }
    v.tracks.truncate(1);
    v.tracks[0].clips = vec![
        plain_clip("under".into(), 1.0, 10.0, 0),
        plain_clip("over".into(), 4.0, 10.0, 0),
    ];
    v.choose("View > Zoom to Fit", W, H);
    v
}

fn all(v: &View) -> Vec<(Pos2, Hit)> {
    let e = layout(W, H).editor;
    let mut out = vec![];
    let mut y = e.min.y + 97.0;
    while y < e.min.y + 200.0 {
        let mut x = e.min.x;
        while x < e.max.x {
            let at = pos2(x, y);
            let tl = v.timeline();
            out.push((at, hit(e, &v.tracks, &v.master.buses, tl, at)));
            x += 3.0;
        }
        y += 2.0;
    }
    out
}

fn find(v: &View, want: Hit) -> Option<Pos2> {
    all(v).into_iter().find(|a| a.1 == want).map(|a| a.0)
}

fn names(v: &View) -> Vec<&str> {
    v.tracks[0].clips.iter().map(|c| c.name.as_str()).collect()
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join(format!("{name}.png")), png).unwrap();
    }
}

#[test]
fn layers_unfold_into_bands_and_a_clip_is_restacked_by_dragging_it() {
    let mut v = view();
    shot(&v, "layers-folded");
    let button = find(&v, Hit::Button(0, 7)).expect("the button is there");
    // Folded, the part of the lower clip that is covered cannot be reached.
    let e = layout(W, H).editor;
    let tl = v.timeline();
    let x = aae_native_ui::multitrack::header_w() + e.min.x + (6.0 - tl.start) * tl.pps;
    let first = e.min.y + 96.0 + tl.head;
    let high = v.tracks[0].row.height - 3.0;
    let (upper, lower) = (pos2(x, first + 12.0), pos2(x, first + high * 0.8));
    let under = |v: &View, at| hit(e, &v.tracks, &v.master.buses, v.timeline(), at);
    assert_eq!(under(&v, upper), Hit::Clip(0, 1));
    v.click(W, H, button + egui::vec2(3.0, 3.0));
    v.released();
    assert!(v.tracks[0].row.unfolded);
    shot(&v, "layers-unfolded");
    assert_eq!(under(&v, upper), Hit::Clip(0, 0));
    assert_eq!(under(&v, lower), Hit::Clip(0, 1));
    // The edges are each clip's own, in its own band.
    let end = pos2(x + 5.0 * tl.pps, upper.y);
    let of = |v: &View, at| zone(e, &v.tracks, &v.master.buses, v.timeline(), at);
    assert_eq!(of(&v, end), Some((0, 0, Zone::End)));

    // Down is toward the front.
    v.click(W, H, upper);
    v.pointer_dragged(W, H, upper.lerp(lower, 0.5));
    v.pointer_dragged(W, H, lower);
    v.released();
    assert_eq!(names(&v), ["over", "under"]);
    assert_eq!(v.tracks[0].clips[1].start, 1.0);
    // It stays unfolded through the edit and its undo.
    assert!(v.tracks[0].row.unfolded);
    v.choose("Edit > Undo", W, H);
    assert_eq!(names(&v), ["under", "over"]);
    assert!(v.tracks[0].row.unfolded);
    // And up is toward the back.
    v.click(W, H, lower);
    v.pointer_dragged(W, H, lower.lerp(upper, 0.5));
    v.pointer_dragged(W, H, upper);
    v.released();
    assert_eq!(names(&v), ["over", "under"]);
}

#[test]
fn a_track_with_nothing_over_anything_has_no_button() {
    let mut v = view();
    v.tracks[0].clips[1].start = 12.0;
    assert_eq!(find(&v, Hit::Button(0, 7)), None);
    v.tracks[0].clips[1].start = 4.0;
    assert!(find(&v, Hit::Button(0, 7)).is_some());
}
