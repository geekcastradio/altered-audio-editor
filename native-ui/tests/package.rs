// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Publish Package in the native window (feature `media`).
#![cfg(feature = "media")]

use aae_native_ui::package;

#[test]
fn slugs_are_plain_letters_digits_and_single_dashes() {
    assert_eq!(
        package::slug_of("Ep 12: Café Déjà Vu!"),
        "Ep-12-Cafe-Deja-Vu"
    );
    assert_eq!(package::slug_of("  ---  "), "episode");
    assert_eq!(package::slug_of(""), "episode");
    let long = "a".repeat(100);
    assert_eq!(package::slug_of(&long).len(), 80);
}

#[test]
fn the_markers_and_chapters_dialog_previews_each_format_and_saves_its_text() {
    use aae_native_ui::chapters_export as ce;
    use aae_native_ui::dialogs::{dialog_for, Op};
    use aae_native_ui::shell::{Scene, View};
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    // Nothing to export without markers.
    v.choose(ce::KEY, w, h);
    assert!(v.dialog.is_none());
    v.playhead = 0.0;
    v.choose("Edit > Markers > Add Chapter Marker", w, h);
    v.playhead = 40.0;
    v.choose("Edit > Markers > Add Chapter Marker", w, h);
    v.playhead = 75.0;
    v.choose("Edit > Markers > Add Cue Marker", w, h);
    v.choose(ce::KEY, w, h);
    assert_eq!(v.dialog.as_deref(), Some(ce::KEY));
    let lines = |v: &View| -> Vec<String> {
        dialog_for(v.scene, ce::KEY)
            .unwrap()
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text {
                    text, mono: true, ..
                } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    // Chapter markers only, as a timestamp list.
    assert_eq!(lines(&v), ["0:00 Chapter 1", "0:40 Chapter 2"]);
    // Every marker adds the cue; the radio buttons are the dump's.
    let (arrow, only, all) = ce::field_ops();
    v.dialog_fields.insert(only, 0.0);
    v.dialog_fields.insert(all, 1.0);
    v.refresh_chapters_dialog();
    assert_eq!(lines(&v).len(), 3);
    // The CSV format has its header row and the JSON format is the podcast chapters file.
    v.dialog_fields.insert(arrow, 1.0);
    v.refresh_chapters_dialog();
    assert!(lines(&v)[0].contains(','), "{:?}", lines(&v));
    v.dialog_fields.insert(arrow, 2.0);
    v.refresh_chapters_dialog();
    assert!(lines(&v).concat().contains("chapters"), "{:?}", lines(&v));
    // Save... hands the window the text, named for the session and the kind of file.
    let d = dialog_for(v.scene, ce::KEY).unwrap();
    let save = d
        .ops
        .iter()
        .find_map(|o| match o {
            Op::Button {
                x,
                y,
                w,
                h,
                label,
                off: false,
                ..
            } if label == "Save..." => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .expect("Save is on");
    v.click(w, h, save);
    let t = v.want_save_text.take().expect("a text to save");
    assert_eq!(t.ext, "json");
    assert!(t.name.ends_with(" chapters"), "{}", t.name);
    assert!(t.content.contains("\"version\""), "{}", t.content);
    v.finished_save_text(Ok(std::path::PathBuf::from("/tmp/x.json")));
    assert!(v.dialog.is_none());
}
