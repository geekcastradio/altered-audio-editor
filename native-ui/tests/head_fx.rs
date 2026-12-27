// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Voice Chains in the track headers (the Effects view).
#![cfg(feature = "media")]

use aae_native_ui::multitrack::{hit, Hit, Slot};
use aae_native_ui::shell::{layout, Scene, View};
use egui::{vec2, Pos2, Rect};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Two tracks showing their effects; the first has a limiter in its first slot.
fn view() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.clear_session();
    v.choose("View > Multitrack Editor", W, H);
    while v.tracks.len() < 2 {
        v.selected_track = None;
        v.add_track();
    }
    v.tracks[0].chain = vec![Slot {
        effect: "altaudio.limiter".into(),
        enabled: true,
        ..Default::default()
    }];
    v.corner.effects = true;
    v.selected_track = None;
    v
}

fn box_of(v: &View, track: usize) -> Rect {
    let all = v.head_boxes(W, H);
    all.into_iter().find(|b| b.0 == track).expect("a box").1
}

/// The middle of numbered slot `row` at `x` from the left of the box.
fn slot(v: &View, track: usize, row: usize, x: f32) -> Pos2 {
    box_of(v, track).min + vec2(x, 20.5 + 18.0 * row as f32 + 9.0)
}

fn drag(v: &mut View, from: Pos2, to: Pos2) {
    v.click(W, H, from);
    v.pointer_dragged(W, H, from.lerp(to, 0.5));
    v.pointer_dragged(W, H, to);
    v.last_at = Some(to);
    v.released();
}

#[test]
fn the_chain_and_an_effect_have_their_own_power() {
    let mut v = view();
    let top = box_of(&v, 0).min + vec2(27.0, 10.0);
    v.click(W, H, top);
    assert!(!v.tracks[0].levels.on);
    v.click(W, H, top);
    assert!(v.tracks[0].levels.on);
    let at = slot(&v, 0, 0, 27.0);
    v.click(W, H, at);
    assert!(!v.tracks[0].chain[0].enabled);
    v.choose("Edit > Undo", W, H);
    assert!(v.tracks[0].chain[0].enabled);
    assert_eq!(v.selected_track, None, "nothing was picked by it");
}

#[test]
fn an_effect_moves_to_a_slot_and_is_copied_to_another_track() {
    let mut v = view();
    let (from, to) = (slot(&v, 0, 0, 60.0), slot(&v, 0, 1, 60.0));
    drag(&mut v, from, to);
    assert_eq!(v.tracks[0].chain[0].at, Some(1), "in the second slot now");
    let (from, to) = (slot(&v, 0, 1, 60.0), slot(&v, 1, 0, 60.0));
    drag(&mut v, from, to);
    assert_eq!(v.tracks[0].chain.len(), 1);
    assert_eq!(v.tracks[1].chain.len(), 1);
    assert_eq!(v.tracks[1].chain[0].effect, "altaudio.limiter");
}

#[test]
fn an_empty_slot_offers_effects_and_the_bar_scrolls_to_the_last() {
    let mut v = view();
    let at = slot(&v, 1, 1, 60.0);
    v.click(W, H, at);
    let menu = v.context.as_ref().expect("a menu");
    assert!(menu.searches());
    v.context_act("head:use:altaudio.limiter", W, H);
    assert_eq!(v.tracks[1].chain.len(), 1);
    assert_eq!(v.tracks[1].chain[0].at, Some(1));
    v.close_modal();
    v.context = None;
    v.corner.effects = true;
    let mut v = view();
    let b = box_of(&v, 1);
    let bar = egui::pos2(b.max.x - 3.0, b.min.y + 24.0);
    drag(&mut v, bar, bar + vec2(0.0, 200.0));
    // The last row in the box is the sixteenth slot.
    let last = egui::pos2(b.min.x + 60.0, b.max.y - 4.0);
    let words = v.hint_at(W, H, last);
    assert_eq!(words.as_deref(), Some("Slot 16: click to add an effect"));
    let _ = aae_native_ui::render_view(1600, 900, 1.0, &v);
}

#[test]
fn mono_goes_up_beside_the_other_buttons() {
    let mut v = view();
    let e = layout(W, H).editor;
    let at = egui::pos2(e.min.x + 177.0, box_of(&v, 0).min.y - 14.0);
    let on = |v: &View| hit(e, &v.tracks, &v.master.buses, v.timeline(), at);
    assert_eq!(on(&v), Hit::Button(0, 3));
    v.corner.effects = false;
    assert_eq!(on(&v), Hit::Button(0, 5));
    v.tracks[0].row.folded = true;
    assert_eq!(on(&v), Hit::Button(0, 3));
}
