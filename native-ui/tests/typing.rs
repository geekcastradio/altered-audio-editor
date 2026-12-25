// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Typing in fields, and the keys that are not typed: each does its one thing once.
#![cfg(feature = "media")]

use aae_native_ui::audio::Audio;
use aae_native_ui::keys::Press;
use aae_native_ui::shell::{Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn press(key: &str, held: &str) -> Press {
    Press {
        key: key.into(),
        ctrl: held.contains("ctrl"),
        shift: held.contains("shift"),
        alt: held.contains("alt"),
    }
}

fn publish() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.name = "Ep 12 The Cafe".into();
    v.choose("File > Save as Session Template...", W, H);
    assert!(v.modal.is_some() || v.dialog.is_some(), "{:?}", v.chosen);
    v
}

/// The text of the field being typed in.
fn text(v: &View) -> String {
    match &v.small.typing {
        Some(t) => t.2.clone(),
        None => v.dialog_texts[&v.text_focus.expect("a field")].clone(),
    }
}

/// Draws a frame, as the window does, and takes in the press before it.
fn frame(v: &mut View) {
    let _ = aae_native_ui::render_view(W as usize, H as usize, 1.0, v);
    v.text_settle();
}

fn open_field(v: &mut View) -> egui::Rect {
    let p = v.modal_placed(W, H).expect("a dialog");
    let act = p.body.fields().first().expect("a field").clone();
    let b = p.body.hits_of(&act).unwrap();
    v.click(W, H, egui::pos2(b.max.x - 6.0, b.center().y));
    v.released();
    frame(v);
    b
}

#[test]
fn the_caret_goes_where_it_is_pressed_and_moves_with_the_keys() {
    let mut v = publish();
    let b = open_field(&mut v);
    let whole = text(&v);
    assert!(!whole.is_empty());
    // At the end: what is typed is added, not put over the name.
    v.type_text("!");
    assert_eq!(text(&v), format!("{whole}!"));
    v.text_key(&press("Home", ""));
    v.type_text("A ");
    assert_eq!(text(&v), format!("A {whole}!"));
    v.text_key(&press("Delete", "ctrl"));
    v.text_key(&press("ArrowLeft", ""));
    v.text_key(&press("Backspace", ""));
    v.text_key(&press("Z", "ctrl"));
    v.text_key(&press("Z", "ctrl"));
    assert_eq!(text(&v), format!("A {whole}!"));
    // Selected with Shift, and typed over.
    v.text_key(&press("Home", ""));
    v.text_key(&press("ArrowRight", "shift"));
    v.text_key(&press("ArrowRight", "shift"));
    assert_eq!(v.text_copied(false).as_deref(), Some("A "));
    v.type_text("B");
    assert_eq!(text(&v), format!("B{whole}!"));
    // A press at the left edge puts the caret first, a double press picks the word.
    v.click(W, H, egui::pos2(b.min.x + 3.0, b.center().y));
    v.released();
    frame(&mut v);
    v.type_text("(");
    assert_eq!(text(&v), format!("(B{whole}!"));
    frame(&mut v);
    v.double_click(W, H, egui::pos2(b.min.x + 20.0, b.center().y));
    frame(&mut v);
    let word = v.text_copied(false).expect("a word");
    assert!(!word.contains(' ') && word.starts_with('B'), "{word}");
    // All of it goes at once.
    v.text_key(&press("A", "ctrl"));
    assert_eq!(v.text_copied(true), Some(format!("(B{whole}!")));
    assert_eq!(text(&v), "");
}

#[test]
fn a_drag_in_the_field_selects() {
    let mut v = publish();
    let b = open_field(&mut v);
    v.click(W, H, egui::pos2(b.min.x + 3.0, b.center().y));
    frame(&mut v);
    v.pointer_dragged(W, H, egui::pos2(b.max.x - 4.0, b.center().y));
    frame(&mut v);
    v.released();
    assert_eq!(v.text_copied(false), Some(text(&v)));
}

#[test]
fn letters_typed_in_a_panel_are_not_shortcuts() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    let marks = v.master.markers.len();
    v.small.typing = Some(("files", "find".into(), String::new(), true));
    for key in ["M", "Space", "Delete", "R", "ArrowLeft", "Home"] {
        assert!(v.text_key(&press(key, "")), "{key} got past the field");
    }
    assert_eq!(v.master.markers.len(), marks);
    // A function key still is one.
    assert!(!v.text_key(&press("F8", "")));
    v.small.typing = None;
    assert!(!v.text_key(&press("M", "")));
}

#[test]
fn undo_copy_and_paste_each_happen_once_for_one_press() {
    let mut v = View::demo(Scene::Waveform);
    v.size = (W, H);
    let wave = v.wave.clone();
    v.open_audio(&wave, Audio::from(vec![0.1f32; 48_000 * 4]), 48_000);
    let length = |v: &View| v.wave_doc.as_ref().unwrap().length();
    let whole = length(&v);
    let rate = f64::from(v.wave.rate);
    v.selection = Some((0.0, 0.5 * rate));
    v.key_pressed(&press("C", "ctrl"), W, H);
    v.selection = None;
    v.key_pressed(&press("V", "ctrl"), W, H);
    assert_eq!(length(&v), whole + 24_000, "{:?}", v.chosen);
    v.key_pressed(&press("V", "ctrl"), W, H);
    let two = length(&v);
    v.selection = None;
    v.key_pressed(&press("V", "ctrl"), W, H);
    let three = length(&v);
    assert!(three > whole);
    v.key_pressed(&press("Z", "ctrl"), W, H);
    assert_eq!(length(&v), two, "one press undoes one step");
    v.key_pressed(&press("Y", "ctrl"), W, H);
    assert_eq!(length(&v), three);
    // Delete takes the selection once.
    let rate = f64::from(v.wave.rate);
    v.selection = Some((0.0, 0.25 * rate));
    v.key_pressed(&press("Delete", ""), W, H);
    assert_eq!(length(&v), three - 12_000);
}
