// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Video pictures for the native window. The app's own video reader (`altered-os-video`: the
//! system's decoder on Windows, the built-in H.264 one the builds turn on) decodes on a thread of
//! its own, and the window asks it for the picture at the playhead. The sound is the clock: while
//! it plays, each time the window asks again, a picture the decoder has not got to yet is skipped
//! (the newest ask wins), and the pictures that came late are counted, so a slow decoder shows as
//! a number and never holds the sound or the window up.

use altered_os_video::{Frame, VideoInfo, VideoReader};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// How wide the pictures are decoded (the panel shows them at most this wide).
const WIDTH: u32 = 480;

/// Where pictures come from: the app's reader, or a stand-in in the tests.
pub trait FrameSource: Send {
    fn info(&self) -> VideoInfo;
    fn frame_at(&mut self, seconds: f64, max_width: u32) -> Result<Frame, String>;
}

impl FrameSource for VideoReader {
    fn info(&self) -> VideoInfo {
        VideoReader::info(self).clone()
    }
    fn frame_at(&mut self, seconds: f64, max_width: u32) -> Result<Frame, String> {
        VideoReader::frame_at(self, seconds, max_width)
    }
}

/// How the decoder has done so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// Pictures decoded.
    pub frames: u64,
    /// Asks that were skipped because a newer one came while a picture was being made.
    pub skipped: u64,
    /// Pictures that took longer than one frame of the video.
    pub late: u64,
    pub total_ms: f64,
    pub worst_ms: f64,
}

impl Stats {
    pub fn average_ms(&self) -> f64 {
        if self.frames == 0 {
            0.0
        } else {
            self.total_ms / self.frames as f64
        }
    }
}

#[derive(Default)]
struct Shared {
    want: Mutex<Option<f64>>,
    cv: Condvar,
    frame: Mutex<Option<(u64, Frame)>>,
    serial: AtomicU64,
    stats: Mutex<Stats>,
    stop: AtomicBool,
    error: Mutex<Option<String>>,
    repaint: Mutex<Option<egui::Context>>,
}

/// An open video: its facts, and the thread making its pictures.
pub struct Player {
    pub name: String,
    pub info: VideoInfo,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Player {
    /// Opens a video file (a short wait for the system's decoder to start: call it off the
    /// window's thread).
    pub fn open(path: &Path) -> Result<Player, String> {
        let reader = VideoReader::open(path)?;
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        Ok(Player::with_source(Box::new(reader), name))
    }

    /// A player over any source of pictures.
    pub fn with_source(mut source: Box<dyn FrameSource>, name: String) -> Player {
        let info = source.info();
        let shared = Arc::new(Shared::default());
        let work = Arc::clone(&shared);
        let budget_ms = if info.fps > 1.0 {
            1000.0 / info.fps
        } else {
            40.0
        };
        let thread = std::thread::Builder::new()
            .name("video pictures".into())
            .spawn(move || loop {
                let t = {
                    let mut want = work.want.lock().expect("video ask");
                    loop {
                        if work.stop.load(Ordering::Relaxed) {
                            return;
                        }
                        if let Some(t) = want.take() {
                            break t;
                        }
                        want = work.cv.wait(want).expect("video ask");
                    }
                };
                let began = Instant::now();
                match source.frame_at(t.max(0.0), WIDTH) {
                    Ok(frame) => {
                        let ms = began.elapsed().as_secs_f64() * 1000.0;
                        if let Ok(mut s) = work.stats.lock() {
                            s.frames += 1;
                            s.total_ms += ms;
                            s.worst_ms = s.worst_ms.max(ms);
                            if ms > budget_ms {
                                s.late += 1;
                            }
                        }
                        let n = work.serial.fetch_add(1, Ordering::Relaxed) + 1;
                        if let Ok(mut f) = work.frame.lock() {
                            *f = Some((n, frame));
                        }
                        if let Ok(mut e) = work.error.lock() {
                            *e = None;
                        }
                    }
                    Err(e) => {
                        if let Ok(mut err) = work.error.lock() {
                            *err = Some(e);
                        }
                    }
                }
                if let Ok(r) = work.repaint.lock() {
                    if let Some(ctx) = r.as_ref() {
                        ctx.request_repaint();
                    }
                }
            })
            .expect("the video thread");
        Player {
            name,
            info,
            shared,
            thread: Some(thread),
        }
    }

    /// Asks for the picture at `seconds`. An ask the decoder has not taken up yet is replaced.
    pub fn request(&self, seconds: f64) {
        if let Ok(mut want) = self.shared.want.lock() {
            if want.replace(seconds).is_some() {
                if let Ok(mut s) = self.shared.stats.lock() {
                    s.skipped += 1;
                }
            }
        }
        self.shared.cv.notify_one();
    }

    /// The newest picture, if it is newer than `seen`: (its number, the picture).
    pub fn take_frame(&self, seen: u64) -> Option<(u64, Frame)> {
        let f = self.shared.frame.lock().ok()?;
        match f.as_ref() {
            Some((n, frame)) if *n > seen => Some((*n, frame.clone())),
            _ => None,
        }
    }

    pub fn stats(&self) -> Stats {
        self.shared
            .stats
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    /// The last thing that went wrong with a picture, if the newest ask failed.
    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|e| e.clone())
    }

    /// The window to wake when a picture is ready.
    pub fn set_repaint(&self, ctx: &egui::Context) {
        if let Ok(mut r) = self.shared.repaint.lock() {
            *r = Some(ctx.clone());
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.cv.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// File types that may hold pictures (their sound opens the usual way).
pub fn looks_like_video(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv"]
            .iter()
            .any(|v| e.eq_ignore_ascii_case(v))
    })
}
