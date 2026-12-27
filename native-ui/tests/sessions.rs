// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Several sessions open at once: each keeps its own edits, undo and place.
#![cfg(feature = "media")]

use aae_native_ui::keys::Press;
use aae_native_ui::shell::{layout, Scene, View};
use egui::pos2;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Two new sessions, "One" with one track added and "Two" in front with two.
fn two() -> View {
    let mut v = View::empty();
    v.size = (W, H);
    v.new_session("One").unwrap();
    v.choose(STEREO, W, H);
    v.new_session("Two").unwrap();
    v.choose(STEREO, W, H);
    v.choose(STEREO, W, H);
    v
}

const STEREO: &str = "Multitrack > Tracks > Add Track > Add Stereo Track";

/// The place of the row `i` of the open sessions.
fn row(i: usize) -> egui::Pos2 {
    let files = layout(W, H).files;
    pos2(
        files.min.x + 60.0,
        files.min.y + 72.0 + 20.0 * i as f32 + 8.0,
    )
}

fn names(v: &View) -> Vec<String> {
    let front = std::iter::once(v.name.clone());
    front
        .chain(v.asides.iter().map(|a| a.name.clone()))
        .collect()
}

#[test]
fn each_session_keeps_its_edits_and_its_undo() {
    let mut v = two();
    let had = v.tracks.len();
    assert_eq!(names(&v), ["Two", "One"]);
    assert!(v.asides[0].dirty());
    v.double_click(W, H, row(1));
    assert_eq!(names(&v), ["One", "Two"]);
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(std::path::Path::new(&to).join("sessions.png"), png).unwrap();
    }
    assert_eq!(v.tracks.len() + 1, had);
    assert!(v.undo().is_some());
    assert!(!v.session_dirty(), "its only edit is undone");
    assert!(v.redo().is_some());
    v.double_click(W, H, row(1));
    assert_eq!((names(&v)[0].as_str(), v.tracks.len()), ("Two", had));
    assert!(v.undo().is_some());
    assert_eq!(v.tracks.len() + 1, had);
}

#[test]
fn a_tab_brings_its_session_to_the_front_and_keeps_its_place() {
    let mut v = two();
    let editor = layout(W, H).editor;
    // The tabs stand after the panel's own, which are placed when they are drawn.
    aae_native_ui::render_view(1600, 900, 1.0, &v);
    assert!(v.session_tabs(editor).is_empty(), "off until Settings asks");
    v.prefs.session_tabs = true;
    let tabs = v.session_tabs(editor);
    assert_eq!(tabs.iter().map(|t| t.0).collect::<Vec<_>>(), [1, 0]);
    let first = tabs[0].1;
    v.click(W, H, first.left_center() + egui::vec2(20.0, 0.0));
    assert_eq!(names(&v), ["One", "Two"]);
    let tabs = v.session_tabs(editor);
    assert_eq!(tabs[0], (0, first), "One is still the first tab");
    // Its button closes it, asking first.
    v.click(W, H, tabs[1].1.right_center() - egui::vec2(8.0, 0.0));
    assert!(v.leaving.is_some() || v.dialog.is_some(), "it asks to save");
}

#[test]
fn next_session_or_file_goes_round_the_open_sessions() {
    let mut v = two();
    let tab = |v: &mut View| {
        let press = Press {
            ctrl: true,
            alt: false,
            shift: false,
            key: "Tab".into(),
        };
        v.key_pressed(&press, W, H);
    };
    tab(&mut v);
    assert_eq!(v.name, "One");
    tab(&mut v);
    assert_eq!(v.name, "Two");
    assert_eq!(v.scene, Scene::Multitrack);
}

#[test]
fn a_new_session_nobody_touched_is_not_kept() {
    let mut v = View::empty();
    v.new_session("Blank").unwrap();
    v.new_session("Next").unwrap();
    assert_eq!(names(&v), ["Next"]);
}

#[test]
fn a_session_that_is_open_comes_to_the_front_when_opened_again() {
    let mut v = two();
    let one = v.asides[0].source.as_ref().unwrap().0.clone();
    v.want_session = Some((one.clone(), false));
    assert!(v.take_wanted_session().is_none(), "nothing to load");
    assert_eq!(names(&v), ["One", "Two"]);
    v.want_session = Some((one, false));
    assert!(v.take_wanted_session().is_none());
    assert_eq!(names(&v), ["One", "Two"]);
}

#[test]
fn closing_asks_about_the_session_of_that_row_and_shows_the_next() {
    let mut v = two();
    v.middle_pressed(W, H, row(1));
    assert_eq!(v.name, "One", "the one that would be lost is in front");
    let asks = |v: &View| v.dialog.clone().unwrap_or_default();
    assert!(asks(&v).ends_with(":One"), "{}", asks(&v));
    v.dialog = None;
    v.answer_leave("Don't Save");
    assert_eq!(names(&v), ["Two"]);
    assert!(v.session_dirty());
}

#[test]
fn leaving_asks_about_every_open_session() {
    let mut v = two();
    v.choose("File > Exit", W, H);
    let mut asked = Vec::new();
    while let Some(d) = v.dialog.take() {
        asked.push(d.rsplit(':').next().unwrap().to_string());
        v.answer_leave("Don't Save");
    }
    assert_eq!(asked, ["One", "Two"]);
    assert!(v.want_exit);

    let mut v = two();
    v.choose("File > Close All", W, H);
    while v.dialog.take().is_some() {
        v.answer_leave("Don't Save");
    }
    assert!(v.asides.is_empty() && v.tracks.iter().all(|t| t.clips.is_empty()));
}

#[test]
fn a_session_set_aside_with_changes_has_a_recovery_copy_until_it_is_let_go() {
    let dir = std::env::temp_dir().join(format!("aae-sessions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let copies = || {
        let list = std::fs::read_dir(dir.join("autosave"));
        let list = list.into_iter().flatten().flatten().map(|e| e.path());
        list.filter(|p| p.extension().is_some_and(|x| x == "altaudio"))
            .count()
    };
    let mut v = View::empty();
    v.settings_dir = Some(dir.clone());
    v.new_session("One").unwrap();
    v.choose(STEREO, W, H);
    v.new_session("Two").unwrap();
    assert_eq!(copies(), 1, "{:?}", v.chosen);
    v.middle_pressed(W, H, row(1));
    v.dialog = None;
    v.answer_leave("Don't Save");
    assert_eq!(copies(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_long_files_list_scrolls_by_its_bar_with_the_sessions_in_it() {
    let mut v = two();
    for n in 0..20 {
        v.new_session(&format!("More {n}")).unwrap();
        v.choose(STEREO, W, H);
    }
    let files = layout(W, H).files;
    let bar = |v: &View| v.scroll_bars(W, H).into_iter().find(|b| b.id == "files");
    let b = bar(&v).expect("more rows than fit");
    assert!(b.rect.contains(row(0)) && !b.rect.contains(row(21)));
    // The thumb goes to the bottom, and the last row can be pressed there.
    let from = b.thumb().center();
    v.click(W, H, from);
    v.pointer_dragged(W, H, pos2(from.x, files.max.y));
    v.released();
    let b = bar(&v).unwrap();
    assert_eq!(b.now, b.most);
    v.click(W, H, pos2(files.min.x + 60.0, b.rect.max.y - 8.0));
    assert_eq!(v.picked_session, Some(21));
    // The wheel goes back up.
    for _ in 0..20 {
        v.wheel(W, H, row(3), 1.0);
    }
    assert_eq!(bar(&v).unwrap().now, 0.0);
    v.click(W, H, row(0));
    assert_eq!(v.picked_session, Some(0));
}

#[test]
fn a_panel_with_room_for_everything_has_no_scroll_bar() {
    let mut v = two();
    for path in [
        "Window > Markers",
        "Window > History",
        "Window > Drive Manager",
    ] {
        v.choose(path, W, H);
        v.choose("Window > Reset to Default Layout", W, H);
        v.choose(path, W, H);
        let bars = v.scroll_bars(W, H);
        let own = ["markers", "history", "drive-manager", "libraries"];
        let some = bars.iter().find(|b| own.contains(&b.id.as_str()));
        assert!(some.is_none(), "{path}: {some:?}");
    }
}
