// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Libraries panel on a real folder.
#![cfg(feature = "media")]

use aae_native_ui::libs::{place, Hit, Want};
use aae_native_ui::shell::{layout, Scene, View};

#[test]
fn a_library_is_made_filled_and_reopened() {
    let dir = std::env::temp_dir().join(format!("aae-libs-{}", std::process::id()));
    let (lib, src) = (dir.join("Show"), dir.join("bed.wav"));
    std::fs::create_dir_all(&lib).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&src, spec).unwrap();
    for i in 0..96_000 {
        w.write_sample((i % 100) as i16).unwrap();
    }
    w.finalize().unwrap();

    let (w, h) = (1600.0, 900.0);
    let rect = layout(w, h).libs;
    let mut v = View::demo(Scene::Multitrack);
    v.click(w, h, place(rect, false, Hit::New).center());
    assert_eq!(v.libs.want.take(), Some(Want::New));
    v.libs.create(&lib);
    v.libs.add(std::slice::from_ref(&src));
    assert_eq!(v.libs.rows.len(), 1, "{}", v.libs.status);
    assert!((v.libs.rows[0].seconds - 2.0).abs() < 0.01);
    assert!(v.libs.rows[0].path.starts_with(&lib));
    v.click(w, h, place(rect, true, Hit::Row(0)).center());
    v.click(w, h, place(rect, true, Hit::ToTrack).center());
    assert_eq!(
        v.libs.want.take(),
        Some(Want::Place(v.libs.rows[0].path.clone()))
    );
    v.click(w, h, place(rect, true, Hit::Close).center());
    assert!(v.libs.dir.is_none());
    v.libs.open(&lib);
    assert_eq!(v.libs.name, "Show");
    assert_eq!(v.libs.rows.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}
