// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! H.265, VP9 and AV1 through the built-in decoder. Each clip is four seconds of the same test
//! pattern as the H.264 one, which changes with every picture, so a picture at the wrong time or
//! with the wrong colors differs from the H.264 clip's picture at that time.
#![cfg(feature = "pure-video")]

use altered_os_video::{set_prefer_built_in, Frame, VideoReader};
use std::path::PathBuf;

fn open(name: &str) -> VideoReader {
    set_prefer_built_in(true);
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    VideoReader::open(&at.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// How far apart two pictures are, 0 to 255.
fn apart(a: &Frame, b: &Frame) -> f64 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let sum: u64 = a
        .rgba
        .iter()
        .zip(&b.rgba)
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    sum as f64 / a.rgba.len() as f64
}

fn every_picture(name: &str, codec: &str) {
    let r = open(name);
    let i = r.info();
    assert_eq!((i.width, i.height, i.codec.as_str()), (320, 240, codec));
    assert!((i.fps - 25.0).abs() < 0.5, "{name}: {}", i.fps);
    let reference = open("h264-testsrc.mp4");
    let mut all = Vec::new();
    while let Some(f) = r.next_frame(320).unwrap() {
        let want = reference.next_frame(320).unwrap().unwrap();
        let d = apart(&f, &want);
        assert!(d < 6.0, "{name}: picture {} differs by {d:.1}", all.len());
        all.push(f);
    }
    assert_eq!(all.len(), 100, "{name}");
    assert!(all.windows(2).all(|w| w[1].time > w[0].time), "{name}");
    // Going to a time finds the same picture as playing up to it does.
    for t in [0.0, 1.0, 1.045, 1.92, 2.52, 3.0, 0.52, 3.96] {
        let want = all.iter().rfind(|f| f.time <= t + 1e-6).unwrap();
        let got = r.frame_at(t, 320).unwrap();
        let times = (got.time, want.time);
        assert!((times.0 - times.1).abs() < 1e-6, "{name} at {t}: {times:?}");
        assert!(apart(&got, want) < 0.01, "{name} at {t}");
        // And reading goes on from there.
        let next = r.next_frame(320).unwrap();
        let after = all.iter().find(|f| f.time > want.time + 1e-6);
        assert_eq!(next.map(|f| f.time), after.map(|f| f.time), "{name} at {t}");
    }
}

#[test]
fn hevc_with_open_groups() {
    every_picture("hevc-open.mp4", "HEVC");
}

#[test]
fn hevc_with_ten_bits_in_matroska() {
    every_picture("hevc-10bit.mkv", "HEVC");
}

#[test]
fn vp9_in_webm() {
    every_picture("vp9.webm", "VP9");
}

#[test]
fn av1_in_mp4_and_webm() {
    every_picture("av1.mp4", "AV1");
    every_picture("av1.webm", "AV1");
}

#[test]
fn a_picture_filmed_sideways_stands_up() {
    let r = open("hevc-turned.mp4");
    assert_eq!((r.info().width, r.info().height), (240, 320));
    let got = r.frame_at(0.0, 240).unwrap();
    assert_eq!((got.width, got.height), (240, 320));
    let flat = open("hevc-open.mp4").frame_at(0.0, 320).unwrap();
    // A quarter turn clockwise: the bottom left corner comes to the top left.
    let at = |f: &Frame, x: u32, y: u32| {
        let i = ((y * f.width + x) * 4) as usize;
        [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2]]
    };
    for (x, y) in [(10, 20), (100, 200), (300, 30)] {
        assert_eq!(at(&got, 239 - y, x), at(&flat, x, y));
    }
}
