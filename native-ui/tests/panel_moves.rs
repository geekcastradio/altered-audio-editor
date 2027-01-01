// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Moving a panel says where it can go and where it will be, and Spectrum Controls fits beside
//! Levels. `SHOT=folder` writes pictures of both.

use aae_native_ui::panel_tabs::tab_point;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::{encode_png, render_view};
use egui::{pos2, CursorIcon};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn shot(v: &View, w: f32, h: f32, name: &str) {
    let picture = render_view(w as usize, h as usize, 1.6, v).to_rgba();
    if let Ok(dir) = std::env::var("SHOT") {
        std::fs::create_dir_all(&dir).unwrap();
        let png = encode_png(w as u32, h as u32, &picture);
        std::fs::write(format!("{dir}/{name}.png"), png).unwrap();
    }
}

fn demo() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    shot(&v, W, H, "start");
    v
}

#[test]
fn the_place_that_lights_up_is_where_the_panel_lands() {
    let editor = demo().dock.rect(W, H, "editor");
    let libs = demo().dock.rect(W, H, "libraries");
    for (name, to) in [
        ("right", pos2(editor.max.x - 9.0, editor.center().y)),
        ("left", pos2(editor.min.x + 9.0, editor.center().y)),
        ("below", pos2(libs.center().x, libs.max.y - 6.0)),
        ("above", pos2(libs.center().x, libs.min.y + 30.0)),
        ("tab", libs.center()),
    ] {
        let mut v = demo();
        v.click(W, H, tab_point(&v, "quickpass").unwrap());
        v.pointer_dragged(W, H, to);
        assert_eq!(v.pointer_shape(W, H, to), Some(CursorIcon::Grabbing));
        shot(&v, W, H, &format!("move-{name}"));
        let (_, lit) = v.dock.drop_at(W, H, "quickpass", to).unwrap();
        v.released();
        let is = v.dock.rect(W, H, "quickpass");
        // Panels over each other share the height anew, so there only the size is the same.
        let off = (lit.size() - is.size()).length();
        assert!(off < 6.0, "{name}: {lit:?} {is:?}");
        assert!((lit.min.x - is.min.x).abs() < 6.0, "{name}: {lit:?} {is:?}");
    }
}

#[test]
fn a_tab_shows_that_it_can_be_moved_and_the_editor_does_not() {
    let mut v = demo();
    let tab = tab_point(&v, "quickpass").unwrap();
    assert_eq!(v.pointer_shape(W, H, tab), Some(CursorIcon::Grab));
    let editor = tab_point(&v, "editor").unwrap();
    assert_ne!(v.pointer_shape(W, H, editor), Some(CursorIcon::Grab));
    let before = v.dock.clone();
    v.click(W, H, editor);
    v.pointer_dragged(W, H, pos2(100.0, 300.0));
    shot(&v, W, H, "move-editor");
    v.released();
    assert_eq!(v.dock, before);
    // Alone in its group, a panel has every other group to go to, not its own.
    let all = v.dock.groups(W, H).len();
    assert_eq!(v.dock.drop_groups(W, H, "files").len(), all - 1);
    assert_eq!(v.dock.drop_groups(W, H, "quickpass").len(), all);
}

// Without the audio parts there is no spectrum, and the panel is another one's.
#[cfg(feature = "media")]
#[test]
fn spectrum_controls_needs_no_more_room_than_levels() {
    for (w, h) in [(1920.0, 1032.0), (1600.0, 900.0), (1366.0, 768.0)] {
        for name in ["Default", "Master"] {
            let mut v = demo();
            v.size = (w, h);
            v.choose(&format!("Window > Workspace > {name}"), w, h);
            v.show_panel("spectrum-controls");
            shot(&v, w, h, &format!("spectrum-{name}-{w}"));
            let b = v.dock.rect(w, h, "spectrum-controls");
            assert_ne!(b, aae_native_ui::dock::HIDDEN);
            assert_eq!(b.height(), 124.0, "{name} {w}");
            let f = v.small_form("spectrum-controls", b);
            for act in ["number:lowest", "log:slide", "list:fft", "stacked:"]
                .into_iter()
                .chain(["palette:0", "palette:3"])
            {
                let at = f.hits_of(act).unwrap_or_else(|| panic!("{act} {name} {w}"));
                assert!(b.contains_rect(at), "{act} {name} {w}: {at:?} in {b:?}");
            }
            assert!(f.most() < 0.5, "{name} at {w} scrolls: {}", f.most());
        }
    }
}
