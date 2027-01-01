// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The search box of Settings finds pages by what is on them (issue 493). `SHOT=folder` writes
//! pictures.

use aae_native_ui::dialogs::Op;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::{encode_png, render_view};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn shot(v: &View, name: &str) {
    let picture = render_view(1600, 900, 1.6, v).to_rgba();
    if let Ok(dir) = std::env::var("SHOT") {
        std::fs::create_dir_all(&dir).unwrap();
        let png = encode_png(1600, 900, &picture);
        std::fs::write(format!("{dir}/{name}.png"), png).unwrap();
    }
}

/// The pages in the list, with where each is pressed.
fn listed(v: &View) -> Vec<(String, egui::Pos2)> {
    let (d, _) = v.dialog_shown(W, H).unwrap();
    let row = |o: &Op| match o {
        Op::Button {
            x, y, w, h, label, ..
        } if *x < 380.0 && *y < H => Some((label.clone(), egui::pos2(x + w / 2.0, y + h / 2.0))),
        _ => None,
    };
    d.ops.iter().filter_map(row).collect()
}

fn find(v: &mut View) {
    let (d, _) = v.dialog_shown(W, H).unwrap();
    let at = d.ops.iter().find_map(|o| match o {
        Op::Text {
            input: true,
            boxx,
            y,
            text,
            ..
        } if text == "Search settings" => Some(egui::pos2(boxx + 20.0, y + 8.0)),
        _ => None,
    });
    v.click(W, H, at.unwrap());
    v.released();
}

#[test]
fn the_list_keeps_the_pages_that_have_the_words() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.choose("Edit > Settings > Video", W, H);
    let all = listed(&v);
    assert!(all.len() > 12, "{all:?}");
    find(&mut v);
    v.type_text("decoder");
    shot(&v, "search-video");
    let few = listed(&v);
    assert!(
        few.iter().any(|p| p.0 == "Video") && few.len() < 4,
        "{few:?}"
    );
    assert_eq!(
        few[0].1, all[0].1,
        "the first stands at the top of the list"
    );
    // Another search, and its page opened from the list: the words stay.
    for _ in 0.."decoder".len() {
        v.backspace();
    }
    assert_eq!(listed(&v), all);
    v.type_text("autosave every");
    let few = listed(&v);
    let page = few.iter().find(|p| p.0 == "Autosave").expect("Autosave");
    v.click(W, H, page.1);
    v.released();
    assert_eq!(v.dialog.as_deref(), Some("Edit > Settings > Autosave"));
    assert_eq!(listed(&v), few);
    shot(&v, "search-autosave");
    // Nothing, then Escape: the whole list again, with the dialog still open.
    find(&mut v);
    v.type_text(" zebra");
    assert!(listed(&v).is_empty());
    shot(&v, "search-none");
    assert!(v.clear_sought());
    assert_eq!(listed(&v).len(), all.len());
    assert!(v.dialog.is_some() && !v.clear_sought());
}

#[test]
fn a_page_drawn_as_it_is_now_is_searched_too() {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.choose("Edit > Settings > General", W, H);
    find(&mut v);
    v.type_text("bumpers");
    let few = listed(&v);
    let page = few.iter().find(|p| p.0 == "Network Library");
    v.click(W, H, page.unwrap_or_else(|| panic!("{few:?}")).1);
    v.released();
    shot(&v, "search-network");
}
