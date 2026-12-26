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
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

/// How wide pictures are decoded before the panel has said how wide it is.
const WIDTH: u32 = 480;
/// The widest picture asked for, as in the web interface.
const MAX_WIDTH: u32 = 1280;
/// A step back shorter than this while playing is jitter of the clock, not a jump.
pub const SMALL_STEP_BACK: f64 = 0.25;

/// The environment variable the app sets, with the file to log to, when its playback log is on.
pub const LOG_VARIABLE: &str = "AAE_VIDEO_LOG";

/// Whether an ask for `next` after `last` is a small step back. While playing, asking for it would
/// send the decoder back to an earlier keyframe, so the picture on screen stays instead.
pub fn is_small_step_back(last: f64, next: f64) -> bool {
    next < last && last - next < SMALL_STEP_BACK
}

/// What showing one picture cost, for Help > Show Log.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Decoding it.
    pub get_ms: f64,
    /// Handing it to the graphics card.
    pub paint_ms: f64,
    /// From asking for it to having it on screen.
    pub took_ms: f64,
    /// How long one picture may take at this frame rate.
    pub budget_ms: f64,
    pub width: u32,
    pub height: u32,
}

impl Timing {
    /// Adds it to the log under the names the web interface uses, so the two reports match.
    pub fn record(&self, perf: &mut crate::perf_log::PerfLog, now: f64) {
        perf.record_draw(
            "video picture get (decode and transfer)",
            self.get_ms,
            now,
            now,
        );
        perf.record_draw("video paint", self.paint_ms, now, now);
        perf.record_picture_size(f64::from(self.width), f64::from(self.height));
        perf.record_picture(self.took_ms, self.budget_ms, now);
    }
}

/// One second of pictures shown, for the playback log. The line has the web panel's fields, so
/// the two can be laid side by side.
#[derive(Default)]
pub struct ShownWindow {
    since: Option<Instant>,
    last: Option<Instant>,
    pictures: u32,
    get_ms: f64,
    get_max: f64,
    paint_max: f64,
    gap_ms: f64,
    gap_max: f64,
    mid: u32,
    late: u32,
    pub held_back: u32,
}

impl ShownWindow {
    /// Counts a picture put on screen at `now`: `get` is the time to decode it, `paint` the time
    /// to hand it to the graphics card. Returns the finished line once a second.
    pub fn shown(&mut self, now: Instant, get: f64, paint: f64, at: f64) -> Option<String> {
        let since = *self.since.get_or_insert(now);
        if let Some(last) = self.last.replace(now) {
            let gap = now.duration_since(last).as_secs_f64() * 1000.0;
            // A long pause (stopped, or a new file) is not a stall.
            if gap < 2000.0 {
                self.gap_ms += gap;
                self.gap_max = self.gap_max.max(gap);
                if gap > 100.0 {
                    self.late += 1;
                } else if gap > 45.0 {
                    self.mid += 1;
                }
            }
        }
        self.pictures += 1;
        self.get_ms += get;
        self.get_max = self.get_max.max(get);
        self.paint_max = self.paint_max.max(paint);
        if now.duration_since(since).as_secs_f64() < 1.0 {
            return None;
        }
        let n = f64::from(self.pictures);
        let line = format!(
            "{} pictures  get avg={:.0}ms max={:.0}ms  paint max={:.1}ms  gap avg={:.0}ms max={:.0}ms  gaps 45-100ms={}  over 100ms={}  held-back={}  at={at:.3}  route=native",
            self.pictures,
            self.get_ms / n,
            self.get_max,
            self.paint_max,
            self.gap_ms / n,
            self.gap_max,
            self.mid,
            self.late,
            self.held_back,
        );
        *self = ShownWindow {
            since: Some(now),
            last: self.last,
            ..ShownWindow::default()
        };
        Some(line)
    }
}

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

/// How much of its shown size a picture is made at while a video plays (Settings > Video, Picture
/// sharpness): a share that is chosen, or one that follows what the computer keeps up with, as in
/// the web interface's `PictureScale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sharpness {
    pub share: f32,
    fixed: bool,
    average: f64,
    calm: u32,
}

impl Default for Sharpness {
    fn default() -> Self {
        Self::of("auto")
    }
}

impl Sharpness {
    pub fn of(mode: &str) -> Self {
        let share = match mode {
            "half" => 0.5,
            "quarter" => 0.25,
            _ => 1.0,
        };
        Self {
            share,
            fixed: matches!(mode, "full" | "half" | "quarter"),
            average: 0.0,
            calm: 0,
        }
    }

    /// Notes a picture that took `ms` to make and draw, where the video has one every `budget`.
    pub fn record(&mut self, ms: f64, budget: f64) {
        if self.fixed {
            return;
        }
        self.average = match self.average == 0.0 {
            true => ms,
            false => self.average * 0.7 + ms * 0.3,
        };
        if self.average > budget * 0.9 {
            self.share = (self.share * 0.8).max(0.25);
            (self.average, self.calm) = (0.0, 0);
        } else if self.average < budget * 0.35 && self.share < 1.0 {
            self.calm += 1;
            if self.calm >= 15 {
                self.share = (self.share * 1.2).min(1.0);
                self.calm = 0;
            }
        } else {
            self.calm = 0;
        }
    }
}

#[derive(Default)]
struct Shared {
    /// The newest ask: the time wanted, and when it was asked.
    want: Mutex<Option<(f64, Instant)>>,
    cv: Condvar,
    frame: Mutex<Option<(u64, Frame)>>,
    /// The width to decode at, 0 until the panel has said.
    width: AtomicU32,
    /// How long the newest picture took to decode.
    last_ms: Mutex<f64>,
    /// When the newest picture was asked for.
    asked: Mutex<Option<Instant>>,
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
                let (t, asked) = {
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
                let width = match work.width.load(Ordering::Relaxed) {
                    0 => WIDTH,
                    w => w,
                };
                match source.frame_at(t.max(0.0), width) {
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
                        if let Ok(mut last) = work.last_ms.lock() {
                            *last = ms;
                        }
                        if let Ok(mut a) = work.asked.lock() {
                            *a = Some(asked);
                        }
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
            if want.replace((seconds, Instant::now())).is_some() {
                if let Ok(mut s) = self.shared.stats.lock() {
                    s.skipped += 1;
                }
            }
        }
        self.shared.cv.notify_one();
    }

    /// How wide the panel shows the picture, in screen pixels.
    pub fn set_width(&self, pixels: f32) {
        let w = (pixels.max(160.0) as u32).min(MAX_WIDTH) / 2 * 2;
        self.shared.width.store(w, Ordering::Relaxed);
    }

    /// How long the newest picture took to decode, in milliseconds.
    pub fn last_ms(&self) -> f64 {
        self.shared.last_ms.lock().map(|m| *m).unwrap_or_default()
    }

    /// Milliseconds since the newest picture was asked for.
    pub fn since_asked_ms(&self) -> f64 {
        self.shared
            .asked
            .lock()
            .ok()
            .and_then(|a| *a)
            .map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0)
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
