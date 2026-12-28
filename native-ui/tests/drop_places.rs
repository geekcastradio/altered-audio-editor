// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Files dragged in from another program: the place under the pointer that takes them shows.
#![cfg(feature = "media")]

use aae_native_ui::shell::View;
use egui::{pos2, Pos2};

const W: usize = 1600;
const H: usize = 900;

fn picture(v: &View, name: &str) -> Vec<u8> {
    let img = aae_native_ui::render_view(W, H, 1.0, v).to_rgba();
    if let Ok(to) = std::env::var("SHOT") {
        let png = aae_native_ui::encode_png(W as u32, H as u32, &img);
        std::fs::write(std::path::Path::new(&to).join(format!("{name}.png")), png).unwrap();
    }
    img
}

/// How many pixels of a panel are not as they were.
fn changed(v: &View, panel: &str, a: &[u8], b: &[u8]) -> usize {
    let r = v.dock.rect(W as f32, H as f32, panel);
    let mut n = 0;
    for y in r.min.y as usize..(r.max.y as usize).min(H) {
        for x in r.min.x as usize..(r.max.x as usize).min(W) {
            let i = (y * W + x) * 4;
            n += usize::from(a[i..i + 3] != b[i..i + 3]);
        }
    }
    n
}

#[test]
fn the_place_under_the_pointer_shows() {
    let mut v = View::empty();
    v.size = (W as f32, H as f32);
    v.new_session("Show").unwrap();
    let plain = picture(&v, "drop-none");
    let file = std::path::PathBuf::from("/none/Interview.mp3");
    let over = |v: &mut View, at: Option<Pos2>| v.incoming = Some((vec![file.clone()], at));
    let files = v.dock.rect(W as f32, H as f32, "files");
    over(&mut v, Some(files.center()));
    let a = picture(&v, "drop-files");
    assert!(changed(&v, "files", &plain, &a) > 10_000);
    assert_eq!(changed(&v, "libraries", &plain, &a), 0);
    let library = v.dock.rect(W as f32, H as f32, "libraries");
    over(&mut v, Some(library.center()));
    let a = picture(&v, "drop-library");
    assert!(changed(&v, "libraries", &plain, &a) > 10_000);
    assert_eq!(changed(&v, "files", &plain, &a), 0);
    over(&mut v, Some(pos2(800.0, 260.0)));
    let a = picture(&v, "drop-tracks");
    assert!(changed(&v, "editor", &plain, &a) > 100_000);
    // Where the system does not say, both of the main places.
    over(&mut v, None);
    let a = picture(&v, "drop-blind");
    assert!(changed(&v, "files", &plain, &a) > 10_000);
    assert!(changed(&v, "editor", &plain, &a) > 100_000);
    v.incoming = None;
    assert_eq!(changed(&v, "editor", &plain, &picture(&v, "drop-after")), 0);
}
