// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Panels and workspaces through the window: the Window menu, tabs, lines and saving.

use aae_native_ui::panel_tabs::tab_point;
use aae_native_ui::render_view;
use aae_native_ui::shell::{layout, Scene, View};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn shown(v: &View) {
    // Drawing is what lays the tabs out.
    render_view(1600, 900, 1.6, v);
}

#[test]
fn a_panel_opens_works_where_it_is_and_closes() {
    let mut v = View::demo(Scene::Multitrack);
    v.choose("Window > Markers", W, H);
    assert!(v.dock.is_front("markers"));
    v.choose("Window > Markers", W, H);
    assert!(!v.dock.is_open("markers"));
    v.choose("Window > Voice Chain", W, H);
    assert!(
        !v.dock.is_open("voice-chain"),
        "an open panel closes, as on the web"
    );
    v.choose("Window > Reset to Default Layout", W, H);
    assert!(v.dock.is_front("voice-chain"));
}

#[test]
fn a_line_between_panels_is_dragged_and_the_editor_follows() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.click(W, H, egui::pos2(270.0, 300.0));
    v.pointer_dragged(W, H, egui::pos2(370.0, 300.0));
    v.released();
    assert_eq!(layout(W, H).editor.min.x, 372.0);
    // What is drawn and what is clicked agree: the ruler answers at its new place.
    v.click(W, H, egui::pos2(372.0 + 214.0 + 2.0 * 46.875, 56.0 + 80.0));
    v.released();
    assert!((v.playhead - 2.0).abs() < 0.02, "{}", v.playhead);
}

#[test]
fn a_tab_dragged_to_an_edge_makes_a_group_of_its_own_and_is_kept() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    shown(&v);
    let from = tab_point(&v, "quickpass").unwrap();
    let libs = layout(W, H).libs;
    let to = egui::pos2(libs.center().x, libs.max.y - 4.0);
    v.click(W, H, from);
    v.pointer_dragged(W, H, to);
    v.released();
    let q = layout(W, H).quickpass;
    assert!(q.min.y > layout(W, H).libs.max.y && q.min.x == libs.min.x);

    let saved = v.saved_docks();
    let mut again = View::demo(Scene::Multitrack);
    again.restore_docks(&saved);
    assert_eq!(layout(W, H).quickpass, q);
}

#[test]
fn every_workspace_draws_and_comes_back_as_it_was_left() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    for p in &aae_native_ui::docking::registry().presets {
        v.choose(&format!("Window > Workspace > {}", p.name), W, H);
        assert_eq!(v.dock.workspace, p.id);
        shown(&v);
        for s in &p.steps {
            let listed = v.tab_lists.borrow().iter().any(|l| l.1.contains(&s.id));
            assert!(
                listed || tab_point(&v, &s.id).is_some(),
                "{} in {}",
                s.id,
                p.id
            );
        }
    }
    v.choose("Window > Workspace > Focused Edit", W, H);
    v.choose("Window > Libraries", W, H);
    v.choose("Window > Workspace > Default", W, H);
    v.choose("Window > Workspace > Focused Edit", W, H);
    assert!(v.dock.is_open("libraries"));
    v.choose("Window > Workspace > Reset Workspace", W, H);
    assert!(!v.dock.is_open("libraries"));
}

#[test]
fn the_overview_moves_and_zooms_the_lanes() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    let e = layout(W, H).editor;
    let y = e.min.y + 60.0;
    let (_, w0) = aae_native_ui::lanes_look::window(e, v.timeline(), v.end);
    // The right grip pulled in to half: the lanes show half as much, from the same start.
    let shown = v.mt_view.pps;
    v.click(W, H, egui::pos2(e.min.x + w0, y));
    v.pointer_dragged(W, H, egui::pos2(e.min.x + w0 / 2.0, y));
    v.released();
    assert!(
        (v.mt_view.pps / shown - 2.0).abs() < 0.02,
        "{} {shown} {w0}",
        v.mt_view.pps
    );
    assert_eq!(v.mt_view.start, 0.0);
    // Held in its middle, the window follows the pointer.
    v.click(W, H, egui::pos2(e.min.x + w0 / 4.0, y));
    v.pointer_dragged(W, H, egui::pos2(e.min.x + w0 / 4.0 + 100.0, y));
    v.released();
    let k = aae_native_ui::lanes_look::strip(e).width() / 60.0;
    assert!((v.mt_view.start - 100.0 / k).abs() < 0.02);
}

#[test]
fn tabs_that_do_not_fit_are_in_a_list() {
    let mut v = View::demo(Scene::Multitrack);
    for p in ["markers", "history", "takes"] {
        v.show_panel(p);
    }
    shown(&v);
    let (at, ids) = v.tab_lists.borrow()[0].clone();
    assert!(!ids.is_empty() && !ids.contains(&"takes".to_string()));
    v.click(W, H, at.center());
    v.released();
    v.click(W, H, egui::pos2(at.max.x - 40.0, at.max.y + 12.0));
    v.released();
    assert!(v.dock.is_front(&ids[0]));
}

/// Video Edit was laid out anew. One kept from before follows, unless somebody had changed it.
#[test]
fn a_workspace_laid_out_anew_reaches_those_who_left_it_alone() {
    let (w, h) = (1920.0, 1080.0);
    let mut v = View::demo(Scene::Multitrack);
    v.size = (w, h);
    v.choose("Window > Workspace > Video Edit", w, h);
    let new = v.dock.clone();
    let (video, editor) = (new.rect(w, h, "video"), new.rect(w, h, "editor"));
    assert!(video.max.y <= editor.min.y + 4.0 && video.width() > 1000.0);
    let old = r#"{"now":"video-edit","docks":{"video-edit":OLD}}"#;
    let was = aae_native_ui::dock::Dock::before("video-edit").unwrap();
    let kept = |d: &aae_native_ui::dock::Dock| {
        let mut v = View::demo(Scene::Multitrack);
        let old = old.replace("OLD", &serde_json::to_string(d).unwrap());
        v.restore_docks(&serde_json::from_str(&old).unwrap());
        v.dock
    };
    assert_eq!(kept(&was), new);
    let mut changed = was.clone();
    changed.show("history");
    assert_eq!(
        kept(&changed).groups(w, h).len(),
        changed.groups(w, h).len()
    );
    assert!(kept(&changed).is_open("history"));
}
