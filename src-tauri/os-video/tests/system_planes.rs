// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.
#![cfg(windows)]

use altered_os_video::VideoReader;
use std::path::PathBuf;

fn clip() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/h264-testsrc.mp4")
}

/// Asks for decoding on the graphics card, as the tests' computer has none: the video opens the
/// next way, with the same picture and time. With a card, this is the card's own picture.
#[test]
fn card_decoding_falls_back_and_seeks_right() {
    let plain = VideoReader::open(&clip()).unwrap();
    altered_os_video::set_prefer_hardware(true);
    let card = VideoReader::open_planes(&clip()).unwrap();
    altered_os_video::set_prefer_hardware(false);
    eprintln!("decoded on a graphics card: {}", card.hardware());
    for at in [0.0, 3.0, 1.0] {
        let (a, b) = (
            plain.frame_at(at, 320).unwrap(),
            card.frame_at(at, 320).unwrap(),
        );
        assert!((a.time - b.time).abs() < 0.001);
        same(&a, &b);
    }
    let next = card.next_frame(320).unwrap().unwrap();
    assert!((next.time - 1.04).abs() < 0.01, "{}", next.time);
}

/// Windows' own decoder gives the picture as it made it too, or colors where it cannot.
#[test]
fn windows_gives_the_same_picture_as_decoded() {
    let plain = VideoReader::open(&clip()).unwrap();
    let raw = VideoReader::open_planes(&clip()).unwrap();
    let (a, b) = (
        plain.frame_at(2.0, 320).unwrap(),
        raw.frame_at(2.0, 320).unwrap(),
    );
    assert_eq!((a.width, a.height), (b.width, b.height));
    assert!((a.time - b.time).abs() < 0.001);
    same(&a, &b);
}

/// The picture as decoded has the colors of the plain one. Windows blends the colors between
/// pixels, so the edges differ a little.
fn same(a: &altered_os_video::Frame, b: &altered_os_video::Frame) {
    let p = b.planes.as_ref().expect("the picture as decoded");
    let (mut off, mut n) = (0.0, 0.0);
    for (i, px) in a.rgba.as_chunks::<4>().0.iter().enumerate() {
        let c = p.rgb(i as u32 % 320, i as u32 / 320);
        for k in 0..3 {
            off += (c[k] - f32::from(px[k])).abs();
            n += 1.0;
        }
    }
    assert!(off / n < 6.0, "{} off on average", off / n);
}
