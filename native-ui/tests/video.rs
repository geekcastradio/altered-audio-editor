// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Video pictures in the native window (feature `video`): the player asks for the picture at the
//! playhead on a thread of its own, keeps up with the sound by skipping, and counts what was late.
#![cfg(feature = "video")]

use aae_native_ui::shell::{Scene, View};
use aae_native_ui::video::{FrameSource, Player};
use altered_os_video::{Frame, VideoInfo};
use std::time::{Duration, Instant};

/// A picture source that takes `ms` to make each picture, and draws the time into the colour.
struct Fake {
    ms: u64,
    fps: f64,
}

impl FrameSource for Fake {
    fn info(&self) -> VideoInfo {
        VideoInfo {
            width: 64,
            height: 36,
            fps: self.fps,
            duration: 10.0,
            has_audio: false,
            codec: "Fake".into(),
        }
    }
    fn frame_at(&mut self, seconds: f64, _max_width: u32) -> Result<Frame, String> {
        std::thread::sleep(Duration::from_millis(self.ms));
        Ok(Frame {
            width: 64,
            height: 36,
            time: seconds,
            rgba: vec![(seconds * 20.0) as u8; 64 * 36 * 4],
        })
    }
}

fn wait_for(p: &Player, seen: u64) -> (u64, Frame) {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(f) = p.take_frame(seen) {
            return f;
        }
        assert!(Instant::now() < until, "no picture came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_picture_at_the_playhead_is_made_on_its_own_thread() {
    let p = Player::with_source(Box::new(Fake { ms: 1, fps: 25.0 }), "a.mp4".into());
    p.request(2.0);
    let (n, f) = wait_for(&p, 0);
    assert_eq!(f.time, 2.0);
    assert_eq!(p.stats().frames, 1);
    assert!(p.take_frame(n).is_none(), "nothing newer yet");
    p.request(4.5);
    assert_eq!(wait_for(&p, n).1.time, 4.5);
}

#[test]
fn a_slow_decoder_skips_pictures_and_counts_the_late_ones() {
    // Each picture takes 60 ms and the video wants one every 40.
    let p = Player::with_source(Box::new(Fake { ms: 60, fps: 25.0 }), "slow.mp4".into());
    for i in 0..30 {
        p.request(f64::from(i) * 0.04);
        std::thread::sleep(Duration::from_millis(10));
    }
    // The newest ask is the one that ends up on the screen.
    let until = Instant::now() + Duration::from_secs(5);
    let last = loop {
        let s = p.stats();
        if let Some((_, f)) = p.take_frame(0) {
            if (f.time - 29.0 * 0.04).abs() < 1e-9 {
                break f;
            }
        }
        assert!(
            Instant::now() < until,
            "the newest ask was never made: {s:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    let s = p.stats();
    assert!(last.time > 1.0);
    assert!(s.frames < 30, "not every ask was made: {s:?}");
    assert!(s.skipped > 10, "{s:?}");
    assert_eq!(
        s.late, s.frames,
        "every picture took longer than a frame: {s:?}"
    );
    assert!(s.average_ms() >= 55.0, "{s:?}");
}

#[test]
fn the_window_follows_the_playhead_and_the_tab_shows_up() {
    let mut v = View::demo(Scene::Multitrack);
    v.open_video(Player::with_source(
        Box::new(Fake { ms: 1, fps: 25.0 }),
        "ep.mp4".into(),
    ));
    assert!(v.dock.is_front("video"));
    assert!(v.dock.is_front("video"));
    v.playhead = 3.0;
    v.video_follow();
    // The picture for the start may come first; the playhead's follows it.
    let p = v.video.as_ref().unwrap();
    let (mut seen, mut f) = wait_for(p, 0);
    while f.time != 3.0 {
        (seen, f) = wait_for(p, seen);
    }
    // The Window menu turns the tab off and on.
    v.choose("Window > Video", 1600.0, 900.0);
    assert!(!v.dock.is_open("video"));
    v.choose("Window > Video", 1600.0, 900.0);
    assert!(v.dock.is_front("video"));
}

#[test]
fn a_real_h264_file_gives_pictures_that_change_with_the_time() {
    // Made with ffmpeg when it is there; the test is skipped on a machine without it.
    let dir = std::env::temp_dir().join(format!("aae-video-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.mp4");
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=3:size=320x240:rate=25",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=3",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            "-y",
        ])
        .arg(&file)
        .status();
    if !matches!(made, Ok(s) if s.success()) || !file.is_file() {
        eprintln!("no ffmpeg or no H.264 encoder here: skipped");
        return;
    }
    let p = Player::open(&file).unwrap();
    assert_eq!((p.info.width, p.info.height), (320, 240));
    assert!((p.info.fps - 25.0).abs() < 0.5, "{:?}", p.info);
    p.request(0.2);
    let (n, a) = wait_for(&p, 0);
    p.request(2.4);
    let (_, b) = wait_for(&p, n);
    assert_eq!(a.width, 320);
    assert!(a.time < 0.5 && b.time > 2.0, "{} {}", a.time, b.time);
    assert_ne!(a.rgba, b.rgba, "the picture moved on with the time");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_small_step_back_is_jitter_and_a_jump_is_not() {
    use aae_native_ui::video::is_small_step_back;
    assert!(is_small_step_back(10.0, 9.9));
    assert!(!is_small_step_back(10.0, 9.0));
    assert!(!is_small_step_back(10.0, 10.04));
}

#[test]
fn a_second_of_pictures_makes_one_log_line() {
    use aae_native_ui::video::ShownWindow;
    let mut w = ShownWindow::default();
    let start = std::time::Instant::now();
    let mut lines = Vec::new();
    for i in 0..31u64 {
        let now = start + std::time::Duration::from_millis(i * 40);
        lines.extend(w.shown(now, 10.0, 0.2, i as f64 * 0.04));
    }
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("26 pictures"), "{}", lines[0]);
    assert!(lines[0].contains("route=native"));
}

#[test]
fn a_slow_computer_gets_smaller_pictures_and_a_quick_one_full_ones() {
    let mut s = aae_native_ui::video::Sharpness::of("auto");
    for _ in 0..40 {
        s.record(60.0, 33.0);
    }
    assert_eq!(s.share, 0.25);
    for _ in 0..200 {
        s.record(4.0, 33.0);
    }
    assert_eq!(s.share, 1.0);
    let mut half = aae_native_ui::video::Sharpness::of("half");
    half.record(200.0, 33.0);
    assert_eq!(half.share, 0.5);
}
