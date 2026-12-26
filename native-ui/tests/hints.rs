// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The words that show when the pointer rests on a button.

use aae_native_ui::shell::{layout, Scene, View};
use aae_native_ui::transport_bar;
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn hint(v: &View, x: f32, y: f32) -> String {
    let words = v.hint_at(W, H, pos2(x, y));
    words.unwrap_or_else(|| panic!("nothing said at {x}, {y}"))
}

#[test]
fn every_button_that_is_only_a_picture_says_what_it_is_for() {
    for scene in [Scene::Waveform, Scene::Multitrack] {
        let v = View::demo(scene);
        // The strip: Spectrum and Pitch, the tools and the spectral tools.
        for x in [
            224.0, 254.0, 299.0, 329.0, 359.0, 389.0, 428.0, 458.0, 489.0, 518.0,
        ] {
            assert!(hint(&v, x, 39.0).contains(": "));
        }
        assert!(hint(&v, 329.0, 39.0).starts_with("Razor (R): "));
        assert!(hint(&v, 50.0, 39.0).starts_with("Waveform Editor (9): "));
        // The transport and the zooms.
        let editor = layout(W, H).editor;
        let y = transport_bar::bar(editor).center().y;
        for (_, _, x) in transport_bar::buttons(editor, scene == Scene::Waveform, false) {
            hint(&v, x, y);
        }
        // The Files panel's buttons.
        let files = layout(W, H).files;
        for n in 0..5 {
            hint(&v, files.min.x + 16.0 + n as f32 * 24.0, files.min.y + 38.0);
        }
        assert!(hint(&v, files.min.x + 16.0, files.min.y + 38.0).contains("(Ctrl+N)"));
    }
}

#[test]
fn headers_and_mixer_strips_say_what_their_buttons_do() {
    let mut v = View::demo(Scene::Multitrack);
    let editor = layout(W, H).editor;
    let y = editor.min.y + 96.0 + 10.0;
    assert_eq!(hint(&v, editor.min.x + 85.0, y), "Mute");
    assert_eq!(hint(&v, editor.min.x + 108.0, y), "Solo");
    assert!(hint(&v, editor.min.x + 15.0, editor.min.y + 84.0).starts_with("Mix: "));
    v.scene = Scene::Mixer;
    let p = v
        .mixer_places(editor, aae_native_ui::mixer::Who::Track(0))
        .unwrap();
    let at = p.fader.center();
    assert!(hint(&v, at.x, at.y).starts_with("Volume."));
    // Nothing is said over a menu that is open.
    v.right_click(W, H, at);
    v.scene = Scene::Multitrack;
    v.right_click(W, H, pos2(editor.min.x + 40.0, y));
    assert_eq!(v.hint_at(W, H, pos2(editor.min.x + 85.0, y)), None);
}

#[test]
fn it_waits_for_the_pointer_to_rest() {
    let mut v = View::demo(Scene::Multitrack);
    assert_eq!(v.hint_due(), None);
    v.pointer_moved(pos2(329.0, 39.0));
    if let Ok(to) = std::env::var("SHOT") {
        std::thread::sleep(std::time::Duration::from_millis(650));
        let c = aae_native_ui::render_view(W as usize, H as usize, 1.0, &v);
        let png = aae_native_ui::encode_png(W as u32, H as u32, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join("hint.png"), png).unwrap();
    } else {
        assert!(v.hint_due().is_some());
    }
    v.click(W, H, pos2(329.0, 39.0));
    assert_eq!(v.hint_due(), None, "a press puts it away");
    v.pointer_moved(pos2(360.0, 39.0));
    assert!(v.hint_due().is_some());
}

#[test]
fn a_greyed_command_says_what_to_do_first() {
    use aae_native_ui::menus::{Kind, Open};
    let mut v = View::demo(Scene::Multitrack);
    v.selected_clip = None;
    v.mt_selection = None;
    for (scene, menu) in [(Scene::Multitrack, "Clip"), (Scene::Empty, "Multitrack")] {
        v.scene = scene;
        let menus = v.live_menus();
        let n = menus.iter().position(|m| m.label == menu).unwrap();
        let d = &menus[n].dropdown;
        let off = |r: &&aae_native_ui::menus::Row| r.kind == Kind::Item && r.disabled;
        let row = d.rows.iter().find(off).expect("something is off");
        let at = pos2(d.x + row.x + 30.0, d.y + row.y + row.h / 2.0);
        v.open = Some(Open {
            menu: n,
            ..Default::default()
        });
        assert!(hint(&v, at.x, at.y).contains("first"), "{}", row.label);
        v.chosen = None;
        v.click(W, H, at);
        assert!(v.open.is_none());
        assert!(v.chosen.as_deref().unwrap().contains("first"));
    }
}
