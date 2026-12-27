// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.
#![cfg(windows)]

use altered_os_video::VideoReader;
use std::path::PathBuf;

fn clip() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/h264-testsrc.mp4")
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
    let p = b.planes.expect("the picture as decoded");
    let (mut off, mut n) = (0.0, 0.0);
    for (i, px) in a.rgba.as_chunks::<4>().0.iter().enumerate() {
        let c = p.rgb(i as u32 % 320, i as u32 / 320);
        for k in 0..3 {
            off += (c[k] - f32::from(px[k])).abs();
            n += 1.0;
        }
    }
    // Windows blends the colors between pixels, so the edges differ a little.
    assert!(off / n < 6.0, "{} off on average", off / n);
}
