// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Time Info: its times are true, and can be dragged, turned with the wheel and typed.
#![cfg(feature = "media")]

use aae_native_ui::audio::Audio;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn place(v: &View, act: &str) -> egui::Pos2 {
    let rect = v.dock.rect(W, H, "time-info");
    let b = v.small_form("time-info", rect).hits_of(act);
    b.unwrap_or_else(|| panic!("nothing does {act}")).center()
}

fn write(v: &mut View, what: &str, text: &str) {
    let at = place(v, &format!("time:{what}"));
    v.click(W, H, at);
    v.released();
    assert!(v.editing_text(), "{what}");
    v.type_text(text);
    v.small_commit();
}

fn drag(v: &mut View, what: &str, by: f32) {
    let at = place(v, &format!("time:{what}"));
    v.click(W, H, at);
    v.pointer_dragged(W, H, at + egui::vec2(by, 0.0));
    v.released();
    assert!(!v.editing_text(), "a drag does not open it for typing");
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join(name), png).unwrap();
    }
}

#[test]
fn a_sessions_times_are_typed_dragged_and_turned() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.mt_selection = None;
    v.selected_clip = None;
    v.choose_clips(&[]);
    write(&mut v, "playhead", "4.5");
    assert_eq!(v.playhead, 4.5);
    write(&mut v, "sel:end", "0:06");
    assert_eq!(v.mt_selection, Some((4.5, 6.0)), "from the playhead");
    write(&mut v, "sel:duration", "2");
    assert_eq!(v.mt_selection, Some((4.5, 6.5)));
    // One pixel of the drag is one pixel of the timeline.
    drag(&mut v, "sel:start", 46.875);
    let (a, _) = v.mt_selection.unwrap();
    assert!((a - 5.5).abs() < 0.01, "{a}");
    v.shift = true;
    drag(&mut v, "playhead", 46.875);
    v.shift = false;
    assert!((v.playhead - 14.5).abs() < 0.01, "{}", v.playhead);
    let at = place(&v, "time:playhead");
    v.wheel(W, H, at, -1.0);
    assert!((v.playhead - (14.5 - 10.0 / 46.875)).abs() < 0.01);
    // What is in view.
    write(&mut v, "view:start", "3");
    assert_eq!(v.mt_view.start, 3.0);
    write(&mut v, "view:duration", "10");
    let editor = aae_native_ui::shell::layout(W, H).editor;
    let wide = aae_native_ui::multitrack::lane_width(editor);
    assert!((v.mt_view.pps - wide / 10.0).abs() < 0.01);
    // What is not a time changes nothing.
    write(&mut v, "playhead", "soon");
    assert!((v.playhead - (14.5 - 10.0 / 46.875)).abs() < 0.01);
    shot(&v, "times.png");

    // Without a selection it shows the picked clips, which are only read.
    v.mt_selection = None;
    v.choose_clips(&[(0, 0)]);
    let c = &v.tracks[0].clips[0];
    let span = (c.start, c.start + c.length);
    let shown = v.time_info_selection().unwrap();
    assert!((shown.0 - span.0).abs() < 1e-3 && (shown.1 - span.1).abs() < 1e-3);
    let rect = v.dock.rect(W, H, "time-info");
    let form = v.small_form("time-info", rect);
    assert!(form.words().iter().any(|w| w == "Clips"));
    assert!(form.hits_of("time:sel:start").is_none());
}

#[test]
fn an_open_files_times_are_its_own() {
    let mut v = View::empty();
    v.size = (W, H);
    let tone = vec![0.2f32; 44_100 * 2 * 20];
    let wave = wave_data("talk", &tone, 44_100, 2);
    v.add_file(wave);
    let open = v.wave.clone();
    v.open_audio(&open, Audio::from(tone), 44_100);
    write(&mut v, "sel:end", "2");
    assert_eq!(v.selection, Some((0.0, 88_200.0)));
    write(&mut v, "view:duration", "5");
    let (from, step) = v.zoom.unwrap();
    assert_eq!(from, 0.0);
    assert!(step > 1.0 && step < 400.0, "{step}");
    let rect = v.dock.rect(W, H, "time-info");
    let words = v.small_form("time-info", rect).words();
    assert!(words.iter().any(|w| w == "44,100 Hz"), "{words:?}");
    assert!(words.iter().any(|w| w == "6.7 MB"), "{words:?}");
    let at = place(&v, "time:playhead");
    assert!(rect.contains(pos2(at.x, at.y)));
    shot(&v, "times-file.png");
}
