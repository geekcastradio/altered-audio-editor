// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Video pictures for the native window. The app's own video reader (`altered-os-video`: the
//! system's decoder on Windows, the built-in H.264 one the builds turn on) decodes on a thread of
//! its own, and the window asks it for the picture at the playhead. The sound is the clock: while
//! it plays, pictures are made a little ahead of it and wait in line, each with its own time, and the
//! window shows the one that is due: a picture that takes long to make is not a late one. When the
//! decoder falls behind it skips to where the sound is, and the pictures that took too long are
//! counted, so a slow decoder shows as a number and never holds the sound or the window up.

use altered_os_video::{Frame, VideoInfo, VideoReader};
use std::collections::VecDeque;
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

/// How many pictures wait in line while playing.
const LINE: usize = 6;
/// Behind the sound by more pictures than this, the decoder goes to where the sound is.
const BEHIND: f64 = 2.0;

/// What the decoder does next while playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// The picture after the last one.
    Next,
    /// The picture at the playhead: it moved, or the decoder is far behind.
    Go,
    /// The line is full.
    Wait,
}

/// `stands` is the time of the last picture made, `first` of the first one in line, `held` how many
/// are in line and `step` how long one shows.
fn next_step(stands: Option<f64>, first: Option<f64>, held: usize, at: f64, step: f64) -> Step {
    let Some(stands) = stands else {
        return Step::Go;
    };
    // The one on screen came before the first in line, and the clock may step back a little.
    let from = first.unwrap_or(stands) - step - SMALL_STEP_BACK;
    if at < from || at > stands + BEHIND * step {
        Step::Go
    } else if held >= LINE {
        Step::Wait
    } else {
        Step::Next
    }
}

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
    /// The picture after the last one given, or none at the end.
    fn next_frame(&mut self, max_width: u32) -> Result<Option<Frame>, String>;
    /// Whether the graphics card decodes.
    fn on_card(&self) -> bool {
        false
    }
}

impl FrameSource for VideoReader {
    fn info(&self) -> VideoInfo {
        VideoReader::info(self).clone()
    }
    fn frame_at(&mut self, seconds: f64, max_width: u32) -> Result<Frame, String> {
        VideoReader::frame_at(self, seconds, max_width)
    }
    fn next_frame(&mut self, max_width: u32) -> Result<Option<Frame>, String> {
        VideoReader::next_frame(self, max_width)
    }
    fn on_card(&self) -> bool {
        self.hardware()
    }
}

/// How the decoder has done so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// Pictures decoded.
    pub frames: u64,
    /// Asks that were skipped because a newer one came while a picture was being made, and pictures
    /// that were made but passed before the window drew.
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

/// What the window wants.
#[derive(Default)]
struct Want {
    /// The newest ask that was not taken up yet, and when it was made.
    ask: Option<(f64, Instant)>,
    /// Playing, and where.
    playing: Option<f64>,
}

#[derive(Default)]
struct Shared {
    want: Mutex<Want>,
    cv: Condvar,
    /// While playing: the pictures that wait to be shown, in order.
    line: Mutex<VecDeque<Frame>>,
    frame: Mutex<Option<(u64, Frame)>>,
    /// The width to decode at, 0 until the panel has said.
    width: AtomicU32,
    /// How long the newest picture took to decode.
    last_ms: Mutex<f64>,
    /// When the newest picture was asked for.
    asked: Mutex<Option<Instant>>,
    serial: AtomicU64,
    /// The graphics card decodes; it colors and shrinks.
    decodes: AtomicBool,
    draws: AtomicBool,
    /// The picture last asked for again to be shown larger, and how wide.
    sharpened: Mutex<(u64, u32)>,
    stats: Mutex<Stats>,
    stop: AtomicBool,
    error: Mutex<Option<String>>,
    repaint: Mutex<Option<egui::Context>>,
}

impl Shared {
    fn count(&self, ms: f64, budget_ms: f64, asked: Instant) {
        if let Ok(mut s) = self.stats.lock() {
            s.frames += 1;
            s.total_ms += ms;
            s.worst_ms = s.worst_ms.max(ms);
            if ms > budget_ms {
                s.late += 1;
            }
        }
        if let Ok(mut last) = self.last_ms.lock() {
            *last = ms;
        }
        if let Ok(mut a) = self.asked.lock() {
            *a = Some(asked);
        }
        if let Ok(mut e) = self.error.lock() {
            *e = None;
        }
    }

    fn show(&self, frame: Frame) {
        let n = self.serial.fetch_add(1, Ordering::Relaxed) + 1;
        if let Ok(mut f) = self.frame.lock() {
            *f = Some((n, frame));
        }
    }

    /// Takes in a picture: one that was asked for shows at once, the next one waits in line.
    fn give(&self, frame: Frame, at_once: bool) {
        if let Ok(mut line) = self.line.lock() {
            if !at_once {
                line.push_back(frame);
                return;
            }
            line.clear();
        }
        self.show(frame);
    }

    /// While playing, the picture that is due goes from the line to the window.
    fn next_due(&self) {
        let Some(at) = self.want.lock().ok().and_then(|w| w.playing) else {
            return;
        };
        let (mut due, mut passed) = (None, 0);
        if let Ok(mut line) = self.line.lock() {
            // A clock a hair before the picture's time still means that picture.
            while line.front().is_some_and(|f| f.time <= at + 0.002) {
                passed += u64::from(due.is_some());
                due = line.pop_front();
            }
        }
        if let Some(frame) = due {
            if let Ok(mut s) = self.stats.lock() {
                s.skipped += passed;
            }
            self.show(frame);
            self.cv.notify_one();
        }
    }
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
        Self::over(VideoReader::open(path)?, path)
    }

    /// The same, with the pictures as they were decoded, for the graphics card. `fits` says
    /// whether the card takes pictures of a size; the plain way is taken for one it does not.
    pub fn open_for_card(path: &Path, fits: fn(u32, u32) -> bool) -> Result<Player, String> {
        let reader = VideoReader::open_planes(path)?;
        match fits(reader.info().width, reader.info().height) {
            true => Self::over(reader, path),
            false => Self::open(path),
        }
    }

    fn over(reader: VideoReader, path: &Path) -> Result<Player, String> {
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
            .spawn(move || {
                // The time of the last picture made, and whether the video ended there.
                let (mut stands, mut ended) = (None, false);
                loop {
                    let (go, asked) = {
                        let mut want = work.want.lock().expect("video ask");
                        loop {
                            if work.stop.load(Ordering::Relaxed) {
                                return;
                            }
                            if let Some((t, asked)) = want.ask.take() {
                                break (Some(t), asked);
                            }
                            if let Some(at) = want.playing {
                                let line = work.line.lock().expect("video line");
                                let first = line.front().map(|f| f.time);
                                let step = budget_ms / 1000.0;
                                match next_step(stands, first, line.len(), at, step) {
                                    Step::Go => break (Some(at), Instant::now()),
                                    Step::Next if !ended => break (None, Instant::now()),
                                    _ => {}
                                }
                            }
                            want = work.cv.wait(want).expect("video ask");
                        }
                    };
                    let began = Instant::now();
                    let width = match work.width.load(Ordering::Relaxed) {
                        0 => WIDTH,
                        w => w,
                    };
                    let made = match go {
                        Some(t) => source.frame_at(t.max(0.0), width).map(Some),
                        None => source.next_frame(width),
                    };
                    match made {
                        Ok(Some(frame)) => {
                            let ms = began.elapsed().as_secs_f64() * 1000.0;
                            work.count(ms, budget_ms, asked);
                            let draws = frame.planes.is_some();
                            work.draws.store(draws, Ordering::Relaxed);
                            let decodes = draws && source.on_card();
                            work.decodes.store(decodes, Ordering::Relaxed);
                            // The picture at a place starts there, however its own time is rounded.
                            stands = Some(frame.time.max(go.unwrap_or(0.0)));
                            ended = false;
                            work.give(frame, go.is_some());
                        }
                        Ok(None) => ended = true,
                        Err(e) => {
                            // Not again and again for the same place: that waits for the next ask.
                            stands = go.or(stands);
                            ended = true;
                            if let Ok(mut err) = work.error.lock() {
                                *err = Some(e);
                            }
                        }
                    }
                    if let Ok(r) = work.repaint.lock() {
                        if let Some(ctx) = r.as_ref().filter(|_| go.is_some()) {
                            ctx.request_repaint();
                        }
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
            want.playing = None;
            if want.ask.replace((seconds, Instant::now())).is_some() {
                if let Ok(mut s) = self.shared.stats.lock() {
                    s.skipped += 1;
                }
            }
        }
        self.shared.cv.notify_one();
    }

    /// The sound plays at `seconds`: pictures are made ahead of it, and `take_frame` gives the one
    /// that is due.
    pub fn play_at(&self, seconds: f64) {
        if let Ok(mut want) = self.shared.want.lock() {
            want.playing = Some(seconds);
        }
        self.shared.cv.notify_one();
    }

    pub fn is_playing(&self) -> bool {
        self.shared.want.lock().is_ok_and(|w| w.playing.is_some())
    }

    /// How wide the panel shows the picture, in screen pixels.
    pub fn set_width(&self, pixels: f32) {
        let w = (pixels.max(160.0) as u32).min(MAX_WIDTH) / 2 * 2;
        self.shared.width.store(w, Ordering::Relaxed);
    }

    /// Nothing plays and the picture is shown larger than it was made: asks for it once more, at
    /// the size it is shown.
    pub fn sharpen(&self) {
        let want = self.shared.width.load(Ordering::Relaxed);
        let whole = want.min(self.info.width);
        let Ok(shown) = self.shared.frame.lock() else {
            return;
        };
        let Some((_, f)) = shown.as_ref() else { return };
        let small = f.planes.is_none() && f.width + 2 < whole;
        let (key, time) = ((f.time.to_bits(), want), f.time);
        drop(shown);
        let asked = |last: &mut (u64, u32)| std::mem::replace(last, key) == key;
        if small
            && !self.is_playing()
            && !self
                .shared
                .sharpened
                .lock()
                .is_ok_and(|mut l| asked(&mut l))
        {
            self.request(time);
        }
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
        self.shared.next_due();
        let f = self.shared.frame.lock().ok()?;
        match f.as_ref() {
            Some((n, frame)) if *n > seen => Some((*n, frame.clone())),
            _ => None,
        }
    }

    /// What the graphics card does for this video, in words. None when it does nothing.
    pub fn card_does(&self) -> Option<&'static str> {
        let on = |b: &AtomicBool| b.load(Ordering::Relaxed);
        match (on(&self.shared.decodes), on(&self.shared.draws)) {
            (true, _) => Some("graphics card decodes and draws"),
            (_, true) => Some("graphics card draws"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_decoder_goes_on_waits_or_goes_to_the_sound() {
        let step = 0.04;
        assert_eq!(next_step(None, None, 0, 1.0, step), Step::Go);
        assert_eq!(next_step(Some(1.2), Some(1.04), 5, 1.0, step), Step::Next);
        assert_eq!(next_step(Some(1.24), Some(1.04), 6, 1.0, step), Step::Wait);
        // A little behind it goes on, far behind it skips ahead.
        assert_eq!(next_step(Some(1.0), None, 0, 1.07, step), Step::Next);
        assert_eq!(next_step(Some(1.0), None, 0, 1.1, step), Step::Go);
        // The clock steps back a hair, or the playhead was moved.
        assert_eq!(next_step(Some(1.24), Some(1.04), 6, 0.95, step), Step::Wait);
        assert_eq!(next_step(Some(1.24), Some(1.04), 6, 0.2, step), Step::Go);
    }
}
