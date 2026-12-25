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
    use aae_native_ui::shell::{Scene, View};
    let (w, h) = (1600.0, 900.0);
    let mut v = View::demo(Scene::Multitrack);
    // Nothing to export without markers.
    v.choose(ce::KEY, w, h);
    assert!(v.modal.is_none());
    v.playhead = 0.0;
    v.choose("Edit > Markers > Add Chapter Marker", w, h);
    v.playhead = 40.0;
    v.choose("Edit > Markers > Add Chapter Marker", w, h);
    v.playhead = 75.0;
    v.choose("Edit > Markers > Add Cue Marker", w, h);
    v.choose(ce::KEY, w, h);
    let words = |v: &View| {
        v.modal_placed(w, h)
            .expect("a dialog")
            .body
            .words()
            .join("|")
    };
    // Chapter markers only, as a timestamp list.
    assert!(words(&v).contains("0:00 Chapter 1|0:40 Chapter 2"));
    assert!(!words(&v).contains("1:15"));
    // Every marker adds the cue.
    v.modal_act("which:all");
    assert!(words(&v).contains("1:15"), "{}", words(&v));
    // The CSV format has its header row and the JSON format is the podcast chapters file.
    v.modal_act("format:1");
    assert!(words(&v).contains("Start"), "{}", words(&v));
    v.modal_act("format:2");
    assert!(words(&v).contains("chapters"), "{}", words(&v));
    // Save... hands the window the text, named for the session and the kind of file.
    let p = v.modal_placed(w, h).unwrap();
    v.click(w, h, p.feet.hits_of("save").expect("Save is on").center());
    let t = v.want_save_text.take().expect("a text to save");
    assert_eq!(t.ext, "json");
    assert!(t.name.ends_with(" chapters"), "{}", t.name);
    assert!(t.content.contains("\"version\""), "{}", t.content);
    v.finished_save_text(Ok(std::path::PathBuf::from("/tmp/x.json")));
    assert!(v.modal.is_none());
}
