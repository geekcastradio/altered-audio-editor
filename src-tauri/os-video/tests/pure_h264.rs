// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The built-in H.264 decoder, through the public reader. The clip is six
//! seconds of ffmpeg's test pattern, 25 frames a second, a key picture every
//! second and B-frames, so seeking and reordering are both exercised.
#![cfg(feature = "pure-video")]

use altered_os_video::{set_prefer_built_in, VideoReader};
use std::path::PathBuf;

fn clip() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/h264-testsrc.mp4")
}

#[test]
fn reports_what_the_file_holds() {
    set_prefer_built_in(true);
    let r = VideoReader::open(&clip()).unwrap();
    let i = r.info();
    assert_eq!((i.width, i.height), (320, 240));
    assert!((i.fps - 25.0).abs() < 0.5, "{}", i.fps);
    assert!((i.duration - 6.0).abs() < 0.1, "{}", i.duration);
    assert_eq!(i.codec, "H.264");
}

#[test]
fn frames_come_out_in_order_and_cover_the_clip() {
    set_prefer_built_in(true);
    let r = VideoReader::open(&clip()).unwrap();
    let mut last = -1.0f64;
    let mut n = 0;
    while let Some(f) = r.next_frame(320).unwrap() {
        assert!(f.time > last, "{} after {}", f.time, last);
        last = f.time;
        n += 1;
    }
    assert!((148..=151).contains(&n), "{n}");
}

#[test]
fn a_seek_lands_on_the_right_picture() {
    set_prefer_built_in(true);
    let r = VideoReader::open(&clip()).unwrap();
    // Stepping through gives the reference picture for each time.
    let mut all = Vec::new();
    while let Some(f) = r.next_frame(320).unwrap() {
        all.push(f);
    }
    for t in [0.0, 1.0, 2.5, 4.2, 5.9] {
        let want = all.iter().rfind(|f| f.time <= t + 1e-6).unwrap();
        let got = r.frame_at(t, 320).unwrap();
        assert!(
            (got.time - want.time).abs() < 1e-6,
            "t={t}: {} vs {}",
            got.time,
            want.time
        );
        assert_eq!(got.rgba, want.rgba, "t={t}");
    }
}

#[test]
fn reading_ahead_while_idle_gives_the_same_pictures() {
    set_prefer_built_in(true);
    let r = VideoReader::open(&clip()).unwrap();
    // The reference: each time asked for on its own, with no time to read ahead.
    let times = [
        0.0, 0.04, 0.08, 0.12, 0.16, 0.2, 1.5, 1.54, 1.58, 0.4, 0.44, 3.0, 3.04, 3.5,
    ];
    let mut want = Vec::new();
    for &t in &times {
        want.push(r.frame_at(t, 320).unwrap());
    }
    // The same times, with a pause after each so the decoder thread reads on, and a different
    // width partway through (the line of pictures kept ready is dropped).
    for (i, &t) in times.iter().enumerate() {
        let w = if i == 5 { 160 } else { 320 };
        let got = r.frame_at(t, w).unwrap();
        assert!(
            (got.time - want[i].time).abs() < 1e-6,
            "t={t}: {} vs {}",
            got.time,
            want[i].time
        );
        if w == 320 {
            assert_eq!(got.rgba, want[i].rgba, "t={t}");
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    // Stepping forward after a read ahead does not skip or repeat a picture.
    let a = r.frame_at(2.0, 320).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(80));
    let b = r.next_frame(320).unwrap().unwrap();
    assert!(
        b.time > a.time && b.time - a.time < 0.06,
        "{} then {}",
        a.time,
        b.time
    );
}

#[test]
fn a_full_line_of_ready_pictures_gives_the_same_pictures() {
    set_prefer_built_in(true);
    let r = VideoReader::open(&clip()).unwrap();
    let times: Vec<f64> = (0..20).map(|i| 1.0 + f64::from(i) * 0.04).collect();
    let want: Vec<_> = times.iter().map(|&t| r.frame_at(t, 320).unwrap()).collect();
    // Ask for the first, wait until the line has filled, then take the rest one after another.
    let first = r.frame_at(times[0], 320).unwrap();
    assert_eq!(first.rgba, want[0].rgba);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    for (i, &t) in times.iter().enumerate().skip(1) {
        let got = r.frame_at(t, 320).unwrap();
        assert!((got.time - want[i].time).abs() < 1e-6, "t={t}");
        assert_eq!(got.rgba, want[i].rgba, "t={t}");
    }
    // A step back after that still finds the right picture.
    let back = r.frame_at(1.0, 320).unwrap();
    assert_eq!(back.rgba, want[0].rgba);
}

#[test]
fn a_test_pattern_has_color() {
    set_prefer_built_in(true);
    let r = VideoReader::open(&clip()).unwrap();
    let f = r.frame_at(0.0, 320).unwrap();
    let distinct: std::collections::HashSet<[u8; 3]> =
        f.rgba.chunks(4).map(|p| [p[0], p[1], p[2]]).collect();
    assert!(distinct.len() > 8, "{}", distinct.len());
}

/// A Matroska file whose first picture is at half a second. Asking for a time before it, or for a
/// time past the end, used to fail with "seek timestamp is out-of-range".
#[test]
fn a_file_that_starts_late_can_be_asked_for_any_time() {
    set_prefer_built_in(true);
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/h264-offset.mkv");
    let r = VideoReader::open(&p).unwrap();
    let first = r.frame_at(0.0, 160).unwrap();
    assert!((0.5..0.7).contains(&first.time), "{}", first.time);
    let early = r.frame_at(0.2, 160).unwrap();
    assert!((early.time - first.time).abs() < 1e-6);
    let mid = r.frame_at(1.5, 160).unwrap();
    assert!((mid.time - 1.5).abs() < 0.05, "{}", mid.time);
    let past = r.frame_at(100.0, 160).unwrap();
    assert!(past.time > 2.3, "{}", past.time);
}

#[test]
fn playing_with_repeats_and_jitter_seeks_once() {
    set_prefer_built_in(true);
    let r = VideoReader::open(&clip()).unwrap();
    // A player asks on its own clock: the same picture twice, then a little early or late.
    let mut t = 1.0;
    let mut times = Vec::new();
    for i in 0..40 {
        times.push(t);
        if i % 3 == 0 {
            times.push(t + 0.005);
        }
        t += 0.04 + if i % 2 == 0 { 0.006 } else { -0.006 };
    }
    let mut last = -1.0;
    for (i, &t) in times.iter().enumerate() {
        let f = r.frame_at(t, 320).unwrap();
        assert!(
            f.time + 0.0001 >= last,
            "went back at request {i}: {} after {last}",
            f.time
        );
        assert!((f.time - t).abs() < 0.05, "t={t} got {}", f.time);
        last = f.time;
        if i % 4 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    }
    let seeks = r.stats().seeks;
    assert!(seeks <= 1, "{seeks} seeks while playing");
}

#[test]
fn pictures_it_cannot_read_are_refused_with_the_reason() {
    set_prefer_built_in(true);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let e = VideoReader::open(&dir.join("h264-444.mp4"))
        .err()
        .expect("4:4:4 refused");
    assert!(e.contains("4:4:4"), "{e}");
    let e = VideoReader::open(&dir.join("h264-10bit.mp4"))
        .err()
        .expect("10-bit refused");
    assert!(e.contains("10-bit"), "{e}");
}

#[test]
fn a_mov_file_with_h264_opens_and_seeks() {
    set_prefer_built_in(true);
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/h264-testsrc.mov");
    let r = VideoReader::open(&p).unwrap();
    let i = r.info();
    assert_eq!((i.width, i.height, i.codec.as_str()), (320, 240, "H.264"));
    assert!((i.duration - 3.0).abs() < 0.1, "{}", i.duration);
    let f = r.frame_at(1.0, 320).unwrap();
    assert!((f.time - 1.0).abs() < 0.05, "{}", f.time);
}

/// Playback with the requests of two neighbouring pictures swapped every so often, as threads can
/// swap them (issue 493). Each gets its own picture, and none of them makes the decoder seek.
#[test]
fn requests_that_arrive_out_of_order_do_not_seek() {
    set_prefer_built_in(true);
    let all: Vec<_> = {
        let r = VideoReader::open(&clip()).unwrap();
        std::iter::from_fn(|| r.next_frame(320).unwrap()).collect()
    };
    let r = VideoReader::open(&clip()).unwrap();
    let mut order: Vec<usize> = (0..100).collect();
    for k in (5..98).step_by(10) {
        order.swap(k, k + 1);
    }
    order.swap(50, 52);
    for k in order {
        let got = r.frame_at(all[k].time, 320).unwrap();
        assert_eq!(got.time, all[k].time);
        assert_eq!(got.rgba, all[k].rgba, "picture {k}");
    }
    assert_eq!(r.stats().seeks, 1, "only the first picture seeks");
    // A real jump back still lands on the right picture.
    assert_eq!(r.frame_at(all[10].time, 320).unwrap().rgba, all[10].rgba);
}

/// The panel asks for smaller or larger pictures while it plays, to suit the machine. That must not
/// throw the ready pictures away and seek back for the next one: it stopped playback about once a
/// second (issue 493).
#[test]
fn another_picture_size_while_playing_does_not_seek() {
    set_prefer_built_in(true);
    let times: Vec<f64> = {
        let r = VideoReader::open(&clip()).unwrap();
        std::iter::from_fn(|| r.next_frame(320).unwrap())
            .map(|f| f.time)
            .collect()
    };
    let r = VideoReader::open(&clip()).unwrap();
    let mut last = 0.0;
    for (k, t) in times.iter().take(100).enumerate() {
        let width = [320, 256, 205][(k / 15) % 3];
        last = *t;
        assert_eq!(r.frame_at(*t, width).unwrap().time, *t);
        // The decoder gets ahead, as it does between two pictures of playback.
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    assert_eq!(r.stats().seeks, 1, "only the first picture seeks");
    // Stopped: the picture on screen asked for again at full size comes at full size.
    let sharp = r.frame_at(last, 320).unwrap();
    assert_eq!((sharp.time, sharp.width), (last, 320));
    // Asked for wider than the video is, again and again: there is nothing sharper to go back for.
    let seeks = r.stats().seeks;
    for _ in 0..3 {
        r.frame_at(last, 4000).unwrap();
    }
    assert_eq!(r.stats().seeks, seeks);
}

/// For the graphics card a picture comes as it was decoded, whole. Its colors, worked out the way
/// the card does, are the ones the plain way gives.
#[test]
fn a_picture_as_decoded_has_the_same_colors() {
    set_prefer_built_in(true);
    let plain = VideoReader::open(&clip()).unwrap();
    let raw = VideoReader::open_planes(&clip()).unwrap();
    assert_eq!(plain.info(), raw.info());
    for at in [0.0, 2.52, 4.0] {
        let a = plain.frame_at(at, 320).unwrap();
        let b = raw.frame_at(at, 100).unwrap();
        assert_eq!(a.time, b.time);
        assert!(a.planes.is_none() && b.rgba.is_empty());
        let p = b.planes.unwrap();
        assert_eq!((b.width, b.height, p.width, p.height), (320, 240, 320, 240));
        assert_eq!((p.y.len(), p.uv.len()), (320 * 240, 320 * 120));
        for (i, px) in a.rgba.as_chunks::<4>().0.iter().enumerate() {
            let c = p.rgb(i as u32 % 320, i as u32 / 320);
            for k in 0..3 {
                assert!((c[k] - f32::from(px[k])).abs() <= 1.01, "{i} {c:?} {px:?}");
            }
        }
    }
    // Reading on, and stepping back a little, stay as decoded.
    let next = raw.next_frame(320).unwrap().unwrap();
    assert!(next.planes.is_some() && next.time > 4.0);
    assert!(raw.frame_at(4.0, 320).unwrap().planes.is_some());
}
