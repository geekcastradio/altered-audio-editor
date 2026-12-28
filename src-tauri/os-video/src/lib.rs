// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Video pictures through the decoders built into the operating system.
//!
//! This is its own small crate because talking to the system decoders needs
//! `unsafe` calls, and the app crate forbids `unsafe` everywhere. Keeping it
//! here means that rule still holds for the app itself.
//!
//! One frame at a time: a [`VideoReader`] decodes forward from where it was
//! asked to be and hands back one picture, already shrunk to the size the
//! preview needs. Nothing is decoded ahead and no picture is kept, so the
//! memory in use stays at a frame or two however long the video is.
//!
//! Windows: Media Foundation. Other systems: [`VideoReader::open`] returns
//! an error that says so.

mod machine;
pub use machine::memory;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

/// True where this build can show video.
pub const AVAILABLE: bool = cfg!(windows)
    || cfg!(all(target_os = "macos", feature = "apple"))
    || cfg!(feature = "pure-video");

/// Why video is not available here, for the error message.
pub const UNAVAILABLE: &str =
    "Video pictures are not available on this system yet. The sound of a video still opens.";

/// What a video file holds.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    /// Frames per second (0 when the file does not say).
    pub fps: f64,
    /// Length in seconds (0 when unknown).
    pub duration: f64,
    /// True when the file also has a sound track.
    pub has_audio: bool,
    /// The picture codec by its common name ("H.264", "HEVC"), or empty when unknown.
    pub codec: String,
}

/// Whether to ask the system for a hardware decoder first. Off by default:
/// software decoding is what has been tried the most. Applies to videos
/// opened after it is set.
static PREFER_HARDWARE: AtomicBool = AtomicBool::new(false);

static LOG_ON: AtomicBool = AtomicBool::new(false);
static LOG_FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);
static LOG_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// Starts or stops the playback log. With a path, timing lines for each picture request are
/// appended to that file on this computer (nothing is sent anywhere); with None the file is closed.
/// For finding out why playback stutters.
pub fn set_log(path: Option<&Path>) -> Result<(), String> {
    let mut file = LOG_FILE
        .lock()
        .map_err(|_| "Video log: busy.".to_string())?;
    match path {
        Some(p) => {
            let f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .map_err(|e| format!("Could not open the video log: {e}"))?;
            *file = Some(f);
            LOG_ON.store(true, Ordering::Relaxed);
            drop(file);
            log_line("log started");
            for line in machine::lines() {
                log_line(&line);
            }
        }
        None => {
            LOG_ON.store(false, Ordering::Relaxed);
            *file = None;
        }
    }
    Ok(())
}

/// Adds one line to the playback log, when it is on. The time is milliseconds since the log began.
pub(crate) fn log_line(text: &str) {
    if !LOG_ON.load(Ordering::Relaxed) {
        return;
    }
    use std::io::Write;
    let ms = LOG_START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0;
    if let Ok(mut f) = LOG_FILE.lock() {
        if let Some(f) = f.as_mut() {
            let _ = writeln!(f, "{ms:10.1}  {text}");
        }
    }
}

/// Adds lines the page measured (it alone sees how long a picture takes to arrive and paint) to
/// the playback log, when it is on. Each line is one picture; the text is the page's own.
pub fn log_page(lines: &[String]) {
    for l in lines.iter().take(200) {
        log_line(&format!(
            "page  {}",
            l.chars().take(200).collect::<String>()
        ));
    }
}

fn logging() -> bool {
    LOG_ON.load(Ordering::Relaxed)
}

/// One second of decoder work, counted instead of logged line by line, so the playback log stays
/// small enough to post. Seeks are still logged on their own line.
#[derive(Default)]
struct Tally {
    since: Option<Instant>,
    read_ahead: u32,
    read_ahead_ms: f64,
    read_ahead_max: f64,
    from_line: u32,
    read_on: u32,
    read_on_ms: f64,
    read_on_max: f64,
}

static TALLY: Mutex<Tally> = Mutex::new(Tally {
    since: None,
    read_ahead: 0,
    read_ahead_ms: 0.0,
    read_ahead_max: 0.0,
    from_line: 0,
    read_on: 0,
    read_on_ms: 0.0,
    read_on_max: 0.0,
});

/// What a counted decoder event was.
#[derive(Clone, Copy)]
enum Count {
    ReadAhead,
    FromLine,
    ReadOn,
}

/// Counts one decoder event (with its time in ms) and writes one summary line a second.
fn tally(kind: Count, ms: f64, line_left: usize) {
    if !logging() {
        return;
    }
    let Ok(mut t) = TALLY.lock() else { return };
    match kind {
        Count::ReadAhead => {
            t.read_ahead += 1;
            t.read_ahead_ms += ms;
            t.read_ahead_max = t.read_ahead_max.max(ms);
        }
        Count::FromLine => t.from_line += 1,
        Count::ReadOn => {
            t.read_on += 1;
            t.read_on_ms += ms;
            t.read_on_max = t.read_on_max.max(ms);
        }
    }
    let start = *t.since.get_or_insert_with(Instant::now);
    if start.elapsed().as_secs_f64() < 1.0 {
        return;
    }
    let avg = |sum: f64, n: u32| if n == 0 { 0.0 } else { sum / f64::from(n) };
    let text = format!(
        "decoder  1s  read-ahead={} avg={:.1}ms max={:.1}ms  from-line={}  read-on={} avg={:.1}ms max={:.1}ms  line-left={}",
        t.read_ahead,
        avg(t.read_ahead_ms, t.read_ahead),
        t.read_ahead_max,
        t.from_line,
        t.read_on,
        avg(t.read_on_ms, t.read_on),
        t.read_on_max,
        line_left
    );
    *t = Tally::default();
    drop(t);
    log_line(&text);
}

/// Sets whether videos opened from now on ask for hardware decoding first.
/// If that fails the video opens with software decoding instead.
pub fn set_prefer_hardware(on: bool) {
    PREFER_HARDWARE.store(on, Ordering::Relaxed);
}

/// Whether hardware decoding is asked for first.
pub fn prefer_hardware() -> bool {
    PREFER_HARDWARE.load(Ordering::Relaxed)
}

/// How long pictures took to get, for the Video panel's details line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DecodeStats {
    /// Pictures delivered.
    pub frames: u64,
    /// Pictures that took longer than one frame of the video to get.
    pub slow: u64,
    pub total_ms: f64,
    pub max_ms: f64,
    /// Pictures that needed a seek, and the time those took in all.
    pub seeks: u64,
    pub seek_ms: f64,
    /// Pictures reached by reading on, the frames read for them, and the time those took in all.
    pub reads: u64,
    pub read_frames: u64,
    pub read_ms: f64,
    /// Time spent turning and shrinking pictures, in all.
    pub scale_ms: f64,
}

impl DecodeStats {
    /// Counts one picture that took `ms`, against `budget_ms` (one frame).
    pub fn record(&mut self, ms: f64, budget_ms: f64) {
        self.frames += 1;
        self.total_ms += ms;
        if ms > self.max_ms {
            self.max_ms = ms;
        }
        if ms > budget_ms {
            self.slow += 1;
        }
    }

    /// A picture that was reached by a seek (`forward` false) or by reading `frames` on.
    pub fn record_path(&mut self, forward: bool, frames: usize, ms: f64) {
        if forward {
            self.reads += 1;
            self.read_frames += frames as u64;
            self.read_ms += ms;
        } else {
            self.seeks += 1;
            self.seek_ms += ms;
        }
    }

    /// Mean time per picture, 0 before the first.
    pub fn average_ms(&self) -> f64 {
        if self.frames == 0 {
            0.0
        } else {
            self.total_ms / self.frames as f64
        }
    }
}

/// The common name for a picture codec from the first four bytes of its
/// format code (a four-letter tag such as "H264"), or empty when unknown.
pub fn codec_name(tag: u32) -> String {
    let bytes = tag.to_le_bytes();
    let text: String = bytes.iter().map(|b| char::from(*b)).collect();
    let name = match text.to_ascii_uppercase().as_str() {
        "H264" | "AVC1" | "X264" => "H.264",
        "H265" | "HEVC" | "HVC1" | "HEV1" => "HEVC",
        "AV01" => "AV1",
        "VP90" => "VP9",
        "VP80" => "VP8",
        "MP4V" | "MP4S" => "MPEG-4",
        "WMV3" | "WVC1" => "Windows Media Video",
        "MJPG" => "Motion JPEG",
        _ => "",
    };
    if !name.is_empty() {
        return name.to_string();
    }
    if bytes.iter().all(|b| b.is_ascii_graphic()) {
        text
    } else {
        String::new()
    }
}

/// An error message for a failed system call. Two failures have a plain
/// answer the person can act on; everything else keeps the system's own text.
pub fn explain(what: &str, code: u32, text: &str) -> String {
    match code {
        // No decoder installed for this picture format.
        0xC00D_5212 => "Video: Windows has no decoder for this video's codec. For HEVC or AV1, \
            install the matching video extension from the Microsoft Store, then open it again."
            .to_string(),
        // The file type is not one the system can read.
        0xC00D_36C4 => "Video: Windows can't read this kind of file. MP4 and MOV files with \
            H.264 pictures are the safest. For MKV, try Settings > Video > built-in decoder."
            .to_string(),
        _ => format!("Video ({what}): {text}"),
    }
}

/// A picture as the system decoder delivered it: blue, green, red and a
/// spare byte per pixel, top row first.
pub struct RawFrame {
    pub width: u32,
    pub height: u32,
    /// Bytes from the start of one row to the next.
    pub stride: usize,
    pub bgra: Vec<u8>,
    /// Where in the video this picture belongs, in seconds.
    pub time: f64,
    /// The picture as the decoder made it, in place of `bgra`, when it was asked for that way.
    pub planes: Option<Planes>,
}

/// A picture as decoders make it: how light each pixel is, and the color of every four together.
/// The graphics card turns this into colors on the screen; it is less than half the size.
#[derive(Debug, Clone, PartialEq)]
pub struct Planes {
    /// The size as decoded, before `turns`.
    pub width: u32,
    pub height: u32,
    /// `width` by `height` bytes, no padding.
    pub y: Vec<u8>,
    /// Blue and red differences in turn, half as many each way (rounded up), no padding.
    pub uv: Vec<u8>,
    /// BT.709 colors (high definition), else BT.601.
    pub hd: bool,
    /// Light runs from 0 to 255, not from 16 to 235.
    pub full_range: bool,
    /// Clockwise quarter turns that stand the picture upright.
    pub turns: u32,
}

impl Planes {
    /// The color of one pixel as decoded, worked out as `to_rgb` says. For tests.
    pub fn rgb(&self, x: u32, y: u32) -> [f32; 3] {
        let at = (y * self.width + x) as usize;
        let c = ((y / 2) * self.width.div_ceil(2) + x / 2) as usize * 2;
        let v = [self.y[at], self.uv[c], self.uv[c + 1]].map(f32::from);
        let m = to_rgb(self.hd, self.full_range);
        [0, 1, 2].map(|i| {
            let r = &m[i];
            (r[0] * v[0] + r[1] * v[1] + r[2] * v[2] + r[3]).clamp(0.0, 255.0)
        })
    }
}

/// How light, blue difference and red difference (0 to 255) make red, green and blue: three rows of
/// what each is multiplied by, and what is added.
pub fn to_rgb(hd: bool, full_range: bool) -> [[f32; 4]; 3] {
    let (kr, kb) = if hd {
        (0.2126f32, 0.0722f32)
    } else {
        (0.299, 0.114)
    };
    let kg = 1.0 - kr - kb;
    let (ys, cs, off) = if full_range {
        (1.0, 255.0 / 254.0, 0.0)
    } else {
        (255.0 / 219.0, 255.0 / 224.0, 16.0)
    };
    let red = 2.0 * (1.0 - kr) * cs;
    let blue = 2.0 * (1.0 - kb) * cs;
    let (gb, gr) = (-kb * blue / kg, -kr * red / kg);
    [
        [ys, 0.0, red, -off * ys - 128.0 * red],
        [ys, gb, gr, -off * ys - 128.0 * (gb + gr)],
        [ys, blue, 0.0, -off * ys - 128.0 * blue],
    ]
}

/// A picture ready to draw: red, green, blue, alpha per pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub time: f64,
    pub rgba: Vec<u8>,
    /// In place of `rgba` for a reader opened with `open_planes`: the whole picture, not shrunk.
    pub planes: Option<Arc<Planes>>,
}

impl Frame {
    /// How much memory the picture takes.
    fn bytes(&self) -> usize {
        self.rgba.len() + self.planes.as_ref().map_or(0, |p| p.y.len() + p.uv.len())
    }
}

/// Turns a picture clockwise by `quarters` quarter turns (phone clips carry a
/// rotation the decoder does not apply). The result has no row padding.
pub fn rotate(mut raw: RawFrame, quarters: u32) -> RawFrame {
    let q = quarters % 4;
    if q == 0 {
        return raw;
    }
    if let Some(p) = raw.planes.as_mut() {
        // The graphics card turns it.
        p.turns = q;
        if q % 2 == 1 {
            std::mem::swap(&mut raw.width, &mut raw.height);
        }
        return raw;
    }
    let (w, h) = (raw.width as usize, raw.height as usize);
    let (nw, nh) = if q == 2 { (w, h) } else { (h, w) };
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..h {
        for x in 0..w {
            let src = y * raw.stride + x * 4;
            let (dx, dy) = match q {
                1 => (h - 1 - y, x),
                2 => (w - 1 - x, h - 1 - y),
                _ => (y, w - 1 - x),
            };
            let dst = (dy * nw + dx) * 4;
            if let (Some(s), Some(d)) = (raw.bgra.get(src..src + 4), out.get_mut(dst..dst + 4)) {
                d.copy_from_slice(s);
            }
        }
    }
    RawFrame {
        width: nw as u32,
        height: nh as u32,
        stride: nw * 4,
        bgra: out,
        time: raw.time,
        planes: None,
    }
}

/// Shrinks a decoded picture to at most `max_width` pixels across (never
/// enlarging it), averaging the pixels that fall into each new one, and puts
/// the colors in drawing order.
pub fn scale(raw: &RawFrame, max_width: u32) -> Frame {
    let sw = raw.width.max(1) as usize;
    let sh = raw.height.max(1) as usize;
    let dw = (max_width.max(1) as usize).min(sw);
    let dh = ((sh * dw + sw / 2) / sw).max(1);
    // The quick ways need every row to be all there. A short buffer takes the careful one.
    if raw.stride < sw * 4 || raw.bgra.len() < (sh - 1) * raw.stride + sw * 4 {
        return scale_checked(raw, max_width);
    }
    let mut rgba = Vec::with_capacity(dw * dh * 4);
    if dw == sw && dh == sh {
        // No shrinking: only the order of the bytes changes.
        for y in 0..sh {
            let row = &raw.bgra[y * raw.stride..y * raw.stride + sw * 4];
            for px in row.as_chunks::<4>().0 {
                rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
            }
        }
    } else {
        // Each output pixel is the average of the source pixels it covers. The rows it covers are
        // added up per source column once, and then each output pixel adds up its columns.
        let columns: Vec<(usize, usize)> = (0..dw)
            .map(|x| {
                let x0 = x * sw / dw;
                (x0, (((x + 1) * sw).div_ceil(dw)).clamp(x0 + 1, sw))
            })
            .collect();
        let mut acc = vec![[0u32; 3]; sw];
        for y in 0..dh {
            let y0 = y * sh / dh;
            let y1 = (((y + 1) * sh).div_ceil(dh)).clamp(y0 + 1, sh);
            acc.fill([0; 3]);
            for yy in y0..y1 {
                let row = &raw.bgra[yy * raw.stride..yy * raw.stride + sw * 4];
                for (a, px) in acc.iter_mut().zip(row.as_chunks::<4>().0) {
                    a[0] += u32::from(px[0]);
                    a[1] += u32::from(px[1]);
                    a[2] += u32::from(px[2]);
                }
            }
            for &(x0, x1) in &columns {
                let (mut b, mut g, mut r) = (0u32, 0u32, 0u32);
                for a in &acc[x0..x1] {
                    b += a[0];
                    g += a[1];
                    r += a[2];
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                rgba.extend_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8, 255]);
            }
        }
    }
    Frame {
        width: dw as u32,
        height: dh as u32,
        time: raw.time,
        rgba,
        planes: None,
    }
}

/// The same picture as `scale`, worked out one pixel at a time with every read checked. Slower;
/// used for a buffer that is shorter than its size says, and as the reference in tests.
fn scale_checked(raw: &RawFrame, max_width: u32) -> Frame {
    let sw = raw.width.max(1) as usize;
    let sh = raw.height.max(1) as usize;
    let dw = (max_width.max(1) as usize).min(sw);
    let dh = ((sh * dw + sw / 2) / sw).max(1);
    let mut rgba = Vec::with_capacity(dw * dh * 4);
    for y in 0..dh {
        let y0 = y * sh / dh;
        let y1 = (((y + 1) * sh).div_ceil(dh)).clamp(y0 + 1, sh);
        for x in 0..dw {
            let x0 = x * sw / dw;
            let x1 = (((x + 1) * sw).div_ceil(dw)).clamp(x0 + 1, sw);
            let (mut b, mut g, mut r) = (0u32, 0u32, 0u32);
            for yy in y0..y1 {
                let row = yy * raw.stride;
                for xx in x0..x1 {
                    let p = row + xx * 4;
                    if let Some(px) = raw.bgra.get(p..p + 3) {
                        b += u32::from(px[0]);
                        g += u32::from(px[1]);
                        r += u32::from(px[2]);
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            rgba.extend_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8, 255]);
        }
    }
    Frame {
        width: dw as u32,
        height: dh as u32,
        time: raw.time,
        rgba,
        planes: None,
    }
}

/// How a video is opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct How {
    pub hardware: bool,
    pub planes: bool,
}

/// How a platform's decoder is driven. Lives on the thread that made it,
/// because system decoder objects are tied to the thread that opened them.
trait Backend: Sized {
    /// `how` asks the system for a hardware decoder first, and for pictures as `Planes`. A decoder
    /// that cannot give those gives colors.
    fn open(path: &Path, how: How) -> Result<(Self, VideoInfo), String>;
    /// The picture showing at `seconds`: seeks to the key frame before it and
    /// decodes forward to it.
    fn frame_at(&mut self, seconds: f64) -> Result<RawFrame, String>;
    /// The next picture after the one last returned; None at the end.
    fn next_frame(&mut self) -> Result<Option<RawFrame>, String>;
    /// Clockwise quarter turns to apply to every picture so it shows upright.
    /// The size in `VideoInfo` is already the turned size.
    fn quarter_turns(&self) -> u32 {
        0
    }
}

#[cfg(windows)]
mod windows_impl;
#[cfg(windows)]
use windows_impl::Decoder as SysDecoder;

#[cfg(all(target_os = "macos", feature = "apple"))]
mod mac_impl;
#[cfg(all(target_os = "macos", feature = "apple"))]
use mac_impl::Decoder as SysDecoder;

#[cfg(feature = "pure-video")]
#[path = "../../src/codecs/mp4_boxes.rs"]
mod mp4_boxes;
#[cfg(feature = "pure-video")]
mod pure_impl;

/// Whether videos opened from now on try the built-in decoder first. Off by
/// default. With it on, any file the built-in decoder cannot read opens with
/// the system decoder instead.
static PREFER_BUILT_IN: AtomicBool = AtomicBool::new(false);

/// Sets whether videos opened from now on try the built-in decoder first.
pub fn set_prefer_built_in(on: bool) {
    PREFER_BUILT_IN.store(on, Ordering::Relaxed);
}

/// Whether the built-in decoder is tried first.
pub fn prefer_built_in() -> bool {
    PREFER_BUILT_IN.load(Ordering::Relaxed)
}

/// True when this build has the built-in decoder.
pub const BUILT_IN: bool = cfg!(feature = "pure-video");

/// The decoder in use for one open video: the built-in one or the system's.
enum Decoder {
    #[cfg(any(windows, all(target_os = "macos", feature = "apple")))]
    System(SysDecoder),
    #[cfg(feature = "pure-video")]
    BuiltIn(Box<pure_impl::PureDecoder>),
    /// Never made: keeps the enum valid in a build with no decoder at all.
    #[allow(dead_code)]
    None(std::convert::Infallible),
}

impl Backend for Decoder {
    fn open(path: &Path, how: How) -> Result<(Self, VideoInfo), String> {
        #[cfg(feature = "pure-video")]
        {
            // Only the system decodes on the graphics card, so that way is its own.
            let card = how.hardware && how.planes && SYSTEM;
            if (PREFER_BUILT_IN.load(Ordering::Relaxed) && !card) || !SYSTEM {
                match pure_impl::PureDecoder::open(path, how) {
                    Ok((d, info)) => return Ok((Decoder::BuiltIn(Box::new(d)), info)),
                    Err(e) if !SYSTEM => return Err(e),
                    Err(_) => {}
                }
            }
        }
        #[cfg(any(windows, all(target_os = "macos", feature = "apple")))]
        {
            let got = SysDecoder::open(path, how).map(|(d, info)| (Decoder::System(d), info));
            // The system has no decoder for it (H.265 on many PCs): the one in the program may.
            #[cfg(feature = "pure-video")]
            if let (Err(why), false) = (&got, how.hardware) {
                if let Ok((d, info)) = pure_impl::PureDecoder::open(path, how) {
                    log_line(&format!("built-in decoder, because: {why}"));
                    return Ok((Decoder::BuiltIn(Box::new(d)), info));
                }
            }
            got
        }
        #[cfg(not(any(windows, all(target_os = "macos", feature = "apple"))))]
        {
            let _ = (path, how);
            Err(UNAVAILABLE.into())
        }
    }
    fn frame_at(&mut self, seconds: f64) -> Result<RawFrame, String> {
        let _ = seconds;
        match self {
            #[cfg(any(windows, all(target_os = "macos", feature = "apple")))]
            Decoder::System(d) => d.frame_at(seconds),
            #[cfg(feature = "pure-video")]
            Decoder::BuiltIn(d) => d.frame_at(seconds),
            Decoder::None(n) => match *n {},
        }
    }
    fn next_frame(&mut self) -> Result<Option<RawFrame>, String> {
        match self {
            #[cfg(any(windows, all(target_os = "macos", feature = "apple")))]
            Decoder::System(d) => d.next_frame(),
            #[cfg(feature = "pure-video")]
            Decoder::BuiltIn(d) => d.next_frame(),
            Decoder::None(n) => match *n {},
        }
    }
    fn quarter_turns(&self) -> u32 {
        match self {
            #[cfg(any(windows, all(target_os = "macos", feature = "apple")))]
            Decoder::System(d) => d.quarter_turns(),
            #[cfg(feature = "pure-video")]
            Decoder::BuiltIn(d) => d.quarter_turns(),
            Decoder::None(n) => match *n {},
        }
    }
}

/// True where a system decoder exists in this build.
#[cfg(feature = "pure-video")]
const SYSTEM: bool = cfg!(windows) || cfg!(all(target_os = "macos", feature = "apple"));

/// A decoded picture, upright and ready to hand over: shrunk to `max_width`, or as the decoder
/// made it.
fn finish(raw: RawFrame, quarters: u32, max_width: u32) -> Frame {
    let mut raw = rotate(raw, quarters);
    match raw.planes.take() {
        Some(p) => Frame {
            width: raw.width,
            height: raw.height,
            time: raw.time,
            rgba: Vec::new(),
            planes: Some(Arc::new(p)),
        },
        None => scale(&raw, max_width),
    }
}

enum Cmd {
    At {
        seconds: f64,
        max_width: u32,
        reply: mpsc::Sender<Result<Frame, String>>,
    },
    Next {
        max_width: u32,
        reply: mpsc::Sender<Result<Option<Frame>, String>>,
    },
}

/// An open video. Cheap to keep: one thread holding the system decoder.
pub struct VideoReader {
    tx: Option<mpsc::Sender<Cmd>>,
    thread: Option<JoinHandle<()>>,
    info: VideoInfo,
    path: PathBuf,
    stats: Arc<Mutex<DecodeStats>>,
    hardware: Arc<AtomicBool>,
}

/// Every way to open a video, the one asked for first and the plainest last: decoding on the
/// graphics card, then on the processor with the card drawing, then the processor doing it all.
fn ways(hardware: bool, planes: bool) -> Vec<How> {
    let mut all = vec![How { hardware, planes }];
    for next in [
        How {
            hardware: false,
            planes,
        },
        How::default(),
    ] {
        if !all.contains(&next) {
            all.push(next);
        }
    }
    all
}

/// Opens the first way that works. Says which it was.
fn open_first(path: &Path, ways: &[How]) -> Result<(Decoder, VideoInfo, How), String> {
    let mut why = String::new();
    for how in ways {
        match Decoder::open(path, *how) {
            Ok((d, info)) => {
                log_line(&format!(
                    "opened  card-decoding={}  card-drawing={}",
                    how.hardware, how.planes
                ));
                return Ok((d, info, *how));
            }
            Err(e) => {
                log_line(&format!("not opened with {how:?}: {e}"));
                why = e;
            }
        }
    }
    Err(why)
}

/// After `how` failed on a picture: the first plainer way that has the picture at `seconds`, with
/// it. None when there is none, and then the decoder in use stays.
fn plainer(
    path: &Path,
    how: How,
    seconds: f64,
    frame_len: f64,
    max_width: u32,
) -> Option<(Decoder, How, Frame)> {
    for next in ways(how.hardware, how.planes).into_iter().skip(1) {
        let Ok((mut dec, _)) = Decoder::open(path, next) else {
            continue;
        };
        let mut cost = Cost::default();
        let ahead = STEP_AHEAD_SECONDS;
        let got = picture_at(
            &mut dec, None, seconds, frame_len, ahead, max_width, &mut cost,
        );
        if let Ok(frame) = got {
            log_line(&format!(
                "fell back  from {how:?} to {next:?}  at={seconds:.3}"
            ));
            return Some((dec, next, frame));
        }
    }
    None
}

/// The least distance past the last picture that a request can be and still be reached by
/// reading forward. During playback every request is the next picture or two, so reading on
/// from where the decoder already is costs one decode.
const STEP_AHEAD_SECONDS: f64 = 1.0;
/// The most it is worth reading forward, however slow a seek has been.
const STEP_AHEAD_MAX_SECONDS: f64 = 20.0;

/// What a seek and a plain read have cost lately, so a request is served the cheaper way.
/// A seek goes back to the key frame before the time and decodes forward from there, which on
/// a file with far-apart key frames costs seconds. Reading forward costs a little per picture,
/// so when the seek is the dearer, a longer way ahead is reached by reading on.
#[derive(Clone, Copy, Debug)]
struct Pace {
    /// How long the last seek took, in ms. Zero until one has.
    seek_ms: f64,
    /// About how long one picture takes when read on from the last, in ms.
    read_ms: f64,
}

impl Pace {
    fn new(frame_ms: f64) -> Self {
        Self {
            seek_ms: 0.0,
            read_ms: frame_ms.max(1.0),
        }
    }

    /// How far past the last picture a request can be and still be read forward, in seconds.
    fn ahead(&self, frame_len: f64) -> f64 {
        if self.seek_ms <= 0.0 {
            return STEP_AHEAD_SECONDS;
        }
        let pictures = self.seek_ms / self.read_ms.max(0.5);
        (pictures * frame_len).clamp(STEP_AHEAD_SECONDS, STEP_AHEAD_MAX_SECONDS)
    }

    /// Notes that a seek took `ms`.
    fn seeked(&mut self, ms: f64) {
        self.seek_ms = if self.seek_ms <= 0.0 {
            ms
        } else {
            self.seek_ms * 0.5 + ms * 0.5
        };
    }

    /// Notes that reading forward `pictures` pictures took `ms`.
    fn read_on(&mut self, pictures: usize, ms: f64) {
        if pictures == 0 {
            return;
        }
        self.read_ms = self.read_ms * 0.8 + (ms / pictures as f64) * 0.2;
    }
}

/// True when a request for `seconds` is reached by reading on from `last` (the time of the last
/// picture given) instead of seeking.
fn reads_forward(last: Option<f64>, seconds: f64, frame_len: f64, ahead: f64) -> bool {
    match last {
        Some(t0) => seconds > t0 + frame_len / 2.0 && seconds <= t0 + ahead,
        None => false,
    }
}

/// The most pictures read past on the way to a request that are kept for one arriving late: the
/// panel has three requests out at most.
const PASSED_PICTURES: usize = 2;

/// The picture at `seconds`. When the last picture given was a short way
/// before it, reads forward from there; otherwise (a jump, a step back, the
/// first picture, the end of the file) seeks.
fn raw_at<B: Backend>(
    dec: &mut B,
    last: Option<f64>,
    seconds: f64,
    frame_len: f64,
    ahead: f64,
    passed: &mut VecDeque<RawFrame>,
) -> Result<RawFrame, String> {
    if reads_forward(last, seconds, frame_len, ahead) {
        let half = frame_len / 2.0;
        let most = (ahead / frame_len.max(0.001)).ceil() as usize + 2;
        for _ in 0..most {
            match dec.next_frame()? {
                None => break,
                Some(f) => {
                    if f.time + half >= seconds {
                        return Ok(f);
                    }
                    if passed.len() == PASSED_PICTURES {
                        passed.pop_front();
                    }
                    passed.push_back(f);
                }
            }
        }
        passed.clear();
    }
    dec.frame_at(seconds)
}

/// What one picture cost, in milliseconds, and what was read on the way: getting it from the decoder, and turning and shrinking it.
#[derive(Default)]
struct Cost {
    get_ms: f64,
    scale_ms: f64,
    /// How wide the decoded picture is before it is shrunk.
    full: u32,
    /// The last pictures read past on the way.
    passed: VecDeque<RawFrame>,
}

fn picture_at(
    dec: &mut Decoder,
    last: Option<f64>,
    seconds: f64,
    frame_len: f64,
    ahead: f64,
    max_width: u32,
    cost: &mut Cost,
) -> Result<Frame, String> {
    let q = dec.quarter_turns();
    let t = Instant::now();
    let raw = raw_at(dec, last, seconds, frame_len, ahead, &mut cost.passed)?;
    cost.get_ms = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    cost.full = if q % 2 == 1 { raw.height } else { raw.width };
    let pic = finish(raw, q, max_width);
    cost.scale_ms = t.elapsed().as_secs_f64() * 1000.0;
    Ok(pic)
}

/// How many pictures to keep ready: about a second, within a size that stays small in memory.
fn line_cap(info: &VideoInfo, width: u32, planes: bool) -> usize {
    const MAX_BYTES: usize = 48 * 1024 * 1024;
    let whole = info.width.max(1);
    let w = if planes { whole } else { width.clamp(1, whole) } as usize;
    let h = (info.height.max(1) as usize * w / info.width.max(1) as usize).max(1);
    let one = if planes { w * h * 3 / 2 } else { w * h * 4 };
    let by_size = MAX_BYTES / one.max(1);
    let by_time = if info.fps > 0.0 {
        info.fps.ceil() as usize
    } else {
        25
    };
    by_time.min(by_size).clamp(2, 60)
}

/// Takes the picture for `seconds` out of the line, dropping the ones before it. None when it
/// is not there. The width it was scaled to does not matter: the panel asks for smaller or larger
/// pictures while it plays, and dropping the line for that sent the decoder on a slow seek each time,
/// about once a second (issue 493).
fn take_ready(
    line: &mut VecDeque<Frame>,
    recent: &mut Recent,
    seconds: f64,
    frame_len: f64,
) -> Option<Frame> {
    // The nearest picture within half a frame, and when two are equally near (a request that
    // lands exactly between them, which playback drifts onto) the earlier one, the same
    // picture a seek to that time gives. A plain "within half a frame" test missed such a
    // request both ways on a rounding error and sent the decoder on a slow seek about once a
    // second. A picture the decoder never delivered (a gap in the line) is covered by the one
    // before it.
    let half = frame_len / 2.0 + 1e-6;
    let mut best: Option<(usize, f64)> = None;
    for (k, r) in line.iter().enumerate() {
        let d = (seconds - r.time).abs();
        if best.is_none_or(|(_, bd)| d < bd - 1e-6) {
            best = Some((k, d));
        }
    }
    let i = match best {
        Some((k, d)) if d <= half => k,
        _ => {
            let k = line.iter().rposition(|r| r.time <= seconds)?;
            if k + 1 == line.len() {
                return None;
            }
            k
        }
    };
    // The ones passed over are kept a moment: requests can arrive out of order.
    for r in line.drain(..i) {
        recent.keep(r);
    }
    let pic = line.pop_front()?;
    recent.keep(pic.clone());
    Some(pic)
}

/// Most pictures, and most bytes, kept after they were given or passed over.
const RECENT_PICTURES: usize = 12;
const RECENT_BYTES: usize = 32 * 1024 * 1024;

/// The pictures just given or passed over, oldest first. The panel
/// has several requests out at once, each on a thread of its own, so one can arrive after the
/// request that follows it, and the playhead's clock can step back a little. A seek for that goes
/// back to the key frame, costs up to a second in a file with far-apart key frames, and throws the
/// line away. The picture is still here, so it is handed over and the decoder stays where it is.
#[derive(Default)]
struct Recent {
    kept: VecDeque<Frame>,
    bytes: usize,
}

impl Recent {
    fn keep(&mut self, pic: Frame) {
        // A time that does not follow: what was kept no longer lines up.
        if self.kept.back().is_some_and(|r| r.time >= pic.time) {
            self.clear();
        }
        self.bytes += pic.bytes();
        self.kept.push_back(pic);
        while self.kept.len() > RECENT_PICTURES
            || (self.kept.len() > 1 && self.bytes > RECENT_BYTES)
        {
            if let Some(r) = self.kept.pop_front() {
                self.bytes -= r.bytes();
            }
        }
    }

    fn clear(&mut self) {
        self.kept.clear();
        self.bytes = 0;
    }

    /// The kept picture for `seconds`: the nearest within half a frame, the earlier of two equally
    /// near ones, as `take_ready` picks. None when it is not here.
    fn find(&self, seconds: f64, frame_len: f64) -> Option<Frame> {
        let half = frame_len / 2.0 + 1e-6;
        let mut best: Option<(&Frame, f64)> = None;
        for r in &self.kept {
            let d = (seconds - r.time).abs();
            if best.is_none_or(|(_, bd)| d < bd - 1e-6) {
                best = Some((r, d));
            }
        }
        best.filter(|(_, d)| *d <= half).map(|(r, _)| r.clone())
    }
}

fn picture_next(dec: &mut Decoder, max_width: u32) -> Result<Option<Frame>, String> {
    let q = dec.quarter_turns();
    dec.next_frame().map(|f| f.map(|f| finish(f, q, max_width)))
}

impl VideoReader {
    /// Opens `path` and reports what it holds.
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::open_as(path, false)
    }

    /// The same, for a graphics card that makes the colors: each picture comes with `planes` where
    /// the decoder can give them, and with `rgba` where it cannot.
    pub fn open_planes(path: &Path) -> Result<Self, String> {
        Self::open_as(path, true)
    }

    fn open_as(path: &Path, planes: bool) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel::<Cmd>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<VideoInfo, String>>();
        let owned = path.to_path_buf();
        let stats = Arc::new(Mutex::new(DecodeStats::default()));
        let hardware = Arc::new(AtomicBool::new(false));
        let (stats_in, hardware_in) = (Arc::clone(&stats), Arc::clone(&hardware));
        let thread = thread::Builder::new()
            .name("video".into())
            .spawn(move || {
                let (mut dec, info, mut how) = match open_first(&owned, &ways(prefer_hardware(), planes)) {
                    Ok(opened) => opened,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                hardware_in.store(how.hardware, Ordering::Relaxed);
                // One frame of the video, the time a picture may take.
                let budget = if info.fps > 0.0 {
                    1000.0 / info.fps
                } else {
                    40.0
                };
                let frame_len = budget / 1000.0;
                // When the last picture given sits in the video, so a request just after it can read on.
                let mut dec_time: Option<f64> = None;
                // The last picture handed out, so a request for the same picture again costs nothing.
                let mut shown: Option<(u32, Frame)> = None;
                // Pictures after the last one given, decoded and scaled while nobody was waiting, so a
                // request for the next frame of playback only has to be taken from the line and sent.
                let mut line: VecDeque<Frame> = VecDeque::new();
                let mut recent = Recent::default();
                let mut last_width: u32 = 0;
                // The video's own width: a picture is never wider, whatever is asked for.
                let mut full_width = u32::MAX;
                let mut read_ahead = false;
                let mut pace = Pace::new(budget);
                let cap_info = info.clone();
                let _ = ready_tx.send(Ok(info));
                loop {
                    let cmd = match rx.try_recv() {
                        Ok(c) => c,
                        Err(mpsc::TryRecvError::Disconnected) => break,
                        Err(mpsc::TryRecvError::Empty) => {
                            if read_ahead
                                && last_width > 0
                                && line.len() < line_cap(&cap_info, last_width, planes)
                            {
                                let ra_start = Instant::now();
                                match dec.next_frame() {
                                    Ok(Some(f)) => {
                                        // The decoder now sits on this picture.
                                        dec_time = Some(f.time);
                                        let pic = finish(f, dec.quarter_turns(), last_width);
                                        line.push_back(pic);
                                        tally(
                                            Count::ReadAhead,
                                            ra_start.elapsed().as_secs_f64() * 1000.0,
                                            line.len(),
                                        );
                                    }
                                    Ok(None) => read_ahead = false,
                                    Err(_) => {
                                        read_ahead = false;
                                        dec_time = None;
                                    }
                                }
                                continue;
                            }
                            match rx.recv() {
                                Ok(c) => c,
                                Err(_) => break,
                            }
                        }
                    };
                    let started = Instant::now();
                    let counted = match cmd {
                        Cmd::At {
                            seconds,
                            max_width,
                            reply,
                        } => {
                            last_width = max_width;
                            let again = shown.as_ref().filter(|(_, f)| {
                                (seconds - f.time).abs() <= frame_len / 2.0 + 1e-6
                            });
                            // The picture on screen, asked for larger, is decoded once more: playing
                            // has stopped and the panel wants it sharp.
                            let sharper = again.is_some_and(|(w, _)| *w < max_width.min(full_width));
                            if let (Some((_, f)), false) = (again, sharper) {
                                let _ = reply.send(Ok(f.clone()));
                                continue;
                            }
                            // One given or passed over a moment ago. The decoder, its line and the
                            // newest picture given all stay as they are.
                            let kept = recent.find(seconds, frame_len).filter(|_| !sharper);
                            if let Some(f) = kept {
                                tally(Count::FromLine, 0.0, line.len());
                                let _ = reply.send(Ok(f));
                                continue;
                            }
                            let mut hit = true;
                            let mut passed = VecDeque::new();
                            let ready = match sharper {
                                true => None,
                                false => take_ready(&mut line, &mut recent, seconds, frame_len),
                            };
                            let mut r = match ready {
                                Some(p) => {
                                    tally(Count::FromLine, 0.0, line.len());
                                    Ok(p)
                                }
                                None => {
                                    hit = false;
                                    // What the line and the last picture given held when this
                                    // request missed, so the log shows why (playback logs, 2026-12-22).
                                    let span = format!(
                                        "line={}..{}  shown={}",
                                        line.front()
                                            .map_or("none".to_string(), |r| format!("{:.3}", r.time)),
                                        line.back()
                                            .map_or("none".to_string(), |r| format!("{:.3}", r.time)),
                                        shown
                                            .as_ref()
                                            .map_or("none".to_string(), |(_, f)| format!("{:.3}", f.time))
                                    );
                                    // The picture just before this one may still be asked for.
                                    for r in line.drain(..) {
                                        recent.keep(r);
                                    }
                                    let ahead = pace.ahead(frame_len);
                                    let forward =
                                        reads_forward(dec_time, seconds, frame_len, ahead);
                                    let t0 = dec_time;
                                    let mut cost = Cost::default();
                                    let got = picture_at(
                                        &mut dec, dec_time, seconds, frame_len, ahead, max_width,
                                        &mut cost,
                                    );
                                    if got.is_ok() {
                                        let n = t0.map_or(0, |t| {
                                            ((seconds - t) / frame_len).round().max(1.0) as usize
                                        });
                                        if forward {
                                            pace.read_on(n, cost.get_ms);
                                        } else {
                                            pace.seeked(cost.get_ms);
                                        }
                                        if let Ok(mut st) = stats_in.lock() {
                                            st.record_path(forward, n, cost.get_ms);
                                            st.scale_ms += cost.scale_ms;
                                        }
                                        full_width = cost.full.max(1);
                                        passed = std::mem::take(&mut cost.passed);
                                        if forward {
                                            tally(Count::ReadOn, cost.get_ms, line.len());
                                        } else if logging() {
                                            log_line(&format!(
                                                "request  at={seconds:.3}  {}  frames={n}  get={:.1}ms  scale={:.1}ms  decoder-was={}  look-ahead={ahead:.2}s  seek-est={:.0}ms  read-est={:.1}ms  budget={budget:.1}ms  {span}",
                                                if forward { "read-on" } else { "SEEK" },
                                                cost.get_ms,
                                                cost.scale_ms,
                                                t0.map_or("none".to_string(), |t| format!("{t:.3}")),
                                                pace.seek_ms,
                                                pace.read_ms
                                            ));
                                        }
                                    }
                                    got
                                }
                            };
                            if r.is_err() {
                                if let Some((d, next, f)) =
                                    plainer(&owned, how, seconds, frame_len, max_width)
                                {
                                    (dec, how, r) = (d, next, Ok(f));
                                    hardware_in.store(how.hardware, Ordering::Relaxed);
                                }
                            }
                            if !hit {
                                dec_time = r.as_ref().ok().map(|f| f.time);
                            }
                            // What was given can be smaller than what was asked for (it was ready).
                            shown = r.as_ref().ok().map(|f| (f.width.max(1), f.clone()));
                            let counted = r.is_ok();
                            read_ahead = counted;
                            let _ = reply.send(r);
                            // After the answer, so nobody waits for it: the pictures read past on
                            // the way, then the one given.
                            if let (false, Some((_, f))) = (hit, &shown) {
                                let q = dec.quarter_turns();
                                for raw in passed {
                                    recent.keep(finish(raw, q, max_width));
                                }
                                recent.keep(f.clone());
                            }
                            counted
                        }
                        Cmd::Next { max_width, reply } => {
                            last_width = max_width;
                            let mut from_line = true;
                            let mut r = match line.pop_front() {
                                Some(ready) => Ok(Some(ready)),
                                None => {
                                    from_line = false;
                                    picture_next(&mut dec, max_width)
                                }
                            };
                            if r.is_err() {
                                let after = dec_time.map_or(0.0, |t| t + frame_len);
                                if let Some((d, next, f)) =
                                    plainer(&owned, how, after, frame_len, max_width)
                                {
                                    (dec, how, r) = (d, next, Ok(Some(f)));
                                    hardware_in.store(how.hardware, Ordering::Relaxed);
                                }
                            }
                            if !from_line {
                                dec_time = match &r {
                                    Ok(Some(f)) => Some(f.time),
                                    _ => None,
                                };
                            }
                            if let Ok(Some(f)) = &r {
                                recent.keep(f.clone());
                            }
                            shown = match &r {
                                Ok(Some(f)) => Some((f.width.max(1), f.clone())),
                                _ => None,
                            };
                            let counted = matches!(r, Ok(Some(_)));
                            read_ahead = counted;
                            let _ = reply.send(r);
                            counted
                        }
                    };
                    if counted {
                        let ms = started.elapsed().as_secs_f64() * 1000.0;
                        if let Ok(mut s) = stats_in.lock() {
                            s.record(ms, budget);
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let info = ready_rx
            .recv()
            .map_err(|_| "The video decoder stopped unexpectedly.".to_string())??;
        Ok(Self {
            tx: Some(tx),
            thread: Some(thread),
            info,
            path: path.to_path_buf(),
            stats,
            hardware,
        })
    }

    /// How long pictures have taken so far.
    pub fn stats(&self) -> DecodeStats {
        self.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// True when this video is being decoded with a hardware decoder the
    /// system accepted (it can still be the software one if that failed).
    pub fn hardware(&self) -> bool {
        self.hardware.load(Ordering::Relaxed)
    }

    pub fn info(&self) -> &VideoInfo {
        &self.info
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The picture showing at `seconds`, at most `max_width` pixels across.
    pub fn frame_at(&self, seconds: f64, max_width: u32) -> Result<Frame, String> {
        let (reply, got) = mpsc::channel();
        self.send(Cmd::At {
            seconds,
            max_width,
            reply,
        })?;
        got.recv()
            .map_err(|_| "The video decoder stopped unexpectedly.".to_string())?
    }

    /// The picture after the last one given, or None at the end.
    pub fn next_frame(&self, max_width: u32) -> Result<Option<Frame>, String> {
        let (reply, got) = mpsc::channel();
        self.send(Cmd::Next { max_width, reply })?;
        got.recv()
            .map_err(|_| "The video decoder stopped unexpectedly.".to_string())?
    }

    fn send(&self, cmd: Cmd) -> Result<(), String> {
        self.tx
            .as_ref()
            .ok_or_else(|| "The video is closed.".to_string())?
            .send(cmd)
            .map_err(|_| "The video decoder stopped unexpectedly.".to_string())
    }
}

impl Drop for VideoReader {
    fn drop(&mut self) {
        // Closing the channel ends the thread's loop; it closes the decoder itself.
        self.tx.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// What a video file holds, without keeping it open.
pub fn probe(path: &Path) -> Result<VideoInfo, String> {
    VideoReader::open(path).map(|r| r.info().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_opens_the_plain_way_when_nothing_else_works() {
        let how = |hardware, planes| How { hardware, planes };
        assert_eq!(
            ways(true, true),
            [how(true, true), how(false, true), how(false, false)]
        );
        assert_eq!(ways(true, false), [how(true, false), how(false, false)]);
        assert_eq!(ways(false, false), [how(false, false)]);
    }

    /// A picture of pseudo-random bytes, with `pad` spare bytes at the end of each row.
    fn noise(w: u32, h: u32, pad: usize) -> RawFrame {
        let stride = w as usize * 4 + pad;
        let mut s = 12345u32;
        let bgra = (0..stride * h as usize)
            .map(|_| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (s >> 24) as u8
            })
            .collect();
        RawFrame {
            planes: None,
            width: w,
            height: h,
            stride,
            bgra,
            time: 1.5,
        }
    }

    fn ready(time: f64) -> Frame {
        Frame {
            planes: None,
            width: 1,
            height: 1,
            time,
            rgba: vec![0; 4],
        }
    }

    fn line_of(times: &[f64]) -> VecDeque<Frame> {
        times.iter().map(|t| ready(*t)).collect()
    }

    #[test]
    fn a_request_between_two_pictures_is_taken_from_the_line() {
        // Frames 40 ms apart; the request sits exactly between 0.662 and 0.702.
        let mut line = line_of(&[0.622, 0.662, 0.702, 0.742]);
        let got =
            take_ready(&mut line, &mut Recent::default(), 0.682, 0.04).expect("a hit, not a seek");
        // The earlier of the two, as a seek to that time would give.
        assert!((got.time - 0.662).abs() < 1e-9);
        // The pictures before it are dropped, the ones after stay.
        assert_eq!(line.len(), 2);
    }

    #[test]
    fn pictures_just_given_or_passed_over_are_still_there() {
        let mut line = line_of(&[1.00, 1.04, 1.08, 1.12]);
        let mut recent = Recent::default();
        // 1.08 arrives before 1.04: 1.00 and 1.04 are passed over.
        assert_eq!(
            take_ready(&mut line, &mut recent, 1.08, 0.04).map(|f| f.time),
            Some(1.08)
        );
        let find = |t: f64| recent.find(t, 0.04).map(|f| f.time);
        assert_eq!(find(1.04), Some(1.04));
        assert_eq!(find(1.00), Some(1.00));
        // Not here: before the first kept, and after the last given.
        assert_eq!(find(0.90), None);
        assert_eq!(find(1.12), None);
        assert_eq!(line.len(), 1, "the line is left alone");
    }

    #[test]
    fn what_is_kept_stays_small_and_starts_over_after_a_step_back() {
        let mut recent = Recent::default();
        for k in 0..100 {
            recent.keep(ready(f64::from(k) * 0.04));
        }
        assert_eq!(recent.kept.len(), RECENT_PICTURES);
        assert_eq!(recent.bytes, RECENT_PICTURES * 4);
        recent.keep(ready(1.0));
        assert_eq!((recent.kept.len(), recent.bytes), (1, 4));
    }

    #[test]
    fn a_request_near_a_picture_takes_that_picture() {
        let mut line = line_of(&[0.622, 0.662, 0.702]);
        let got = take_ready(&mut line, &mut Recent::default(), 0.665, 0.04).unwrap();
        assert!((got.time - 0.662).abs() < 1e-9);
        assert_eq!(line.len(), 1);
    }

    #[test]
    fn a_gap_in_the_line_is_covered_by_the_picture_before_it() {
        // 1.422 never came from the decoder.
        let mut line = line_of(&[1.342, 1.382, 1.462, 1.502]);
        let got = take_ready(&mut line, &mut Recent::default(), 1.42, 0.04).unwrap();
        assert!((got.time - 1.382).abs() < 1e-9);
        assert_eq!(line.len(), 2);
        // Closer to the later picture, it takes that one.
        let mut line = line_of(&[1.342, 1.382, 1.462, 1.502]);
        let got = take_ready(&mut line, &mut Recent::default(), 1.45, 0.04).unwrap();
        assert!((got.time - 1.462).abs() < 1e-9);
    }

    #[test]
    fn a_request_the_line_cannot_cover_is_a_miss() {
        // Behind the line (a jump back).
        let mut line = line_of(&[2.0, 2.04, 2.08]);
        assert!(take_ready(&mut line, &mut Recent::default(), 1.5, 0.04).is_none());
        assert_eq!(line.len(), 3);
        // Past the end of the line (a jump forward).
        assert!(take_ready(&mut line, &mut Recent::default(), 3.0, 0.04).is_none());
        // Just past the last picture, within half a frame, is still a hit.
        assert!(take_ready(&mut line, &mut Recent::default(), 2.09, 0.04).is_some());
    }

    #[test]
    fn the_quick_scale_gives_exactly_the_careful_one() {
        for (w, h, pad) in [
            (7u32, 5u32, 0usize),
            (64, 48, 0),
            (65, 47, 8),
            (320, 180, 16),
            (1000, 563, 0),
        ] {
            let raw = noise(w, h, pad);
            for max in [1u32, 3, 20, 64, 333, 640, 4096] {
                let (a, b) = (scale(&raw, max), scale_checked(&raw, max));
                assert_eq!(
                    (a.width, a.height, a.time),
                    (b.width, b.height, b.time),
                    "{w}x{h} to {max}"
                );
                assert!(a.rgba == b.rgba, "{w}x{h} to {max}: pixels differ");
            }
        }
    }

    #[test]
    fn a_short_buffer_is_scaled_without_panicking() {
        let mut raw = noise(40, 30, 0);
        raw.bgra.truncate(40 * 4 * 10);
        let a = scale(&raw, 20);
        let b = scale_checked(&raw, 20);
        assert!(a.rgba == b.rgba);
    }

    fn solid(w: u32, h: u32, bgr: [u8; 3]) -> RawFrame {
        let mut bgra = Vec::new();
        for _ in 0..w * h {
            bgra.extend_from_slice(&[bgr[0], bgr[1], bgr[2], 0]);
        }
        RawFrame {
            planes: None,
            width: w,
            height: h,
            stride: w as usize * 4,
            bgra,
            time: 1.5,
        }
    }

    #[test]
    fn colors_come_out_in_drawing_order_with_full_alpha() {
        // Blue 10, green 20, red 30 in; red 30, green 20, blue 10, opaque out.
        let f = scale(&solid(4, 2, [10, 20, 30]), 4);
        assert_eq!((f.width, f.height), (4, 2));
        assert_eq!(&f.rgba[..4], &[30, 20, 10, 255]);
        assert_eq!(f.time, 1.5);
    }

    #[test]
    fn a_picture_is_shrunk_by_averaging_and_keeps_its_shape() {
        // Left half black, right half white, 8x4 down to 4x2: each new pixel is
        // pure black or pure white, none in between.
        let mut raw = solid(8, 4, [0, 0, 0]);
        for y in 0..4 {
            for x in 4..8 {
                let p = y * raw.stride + x * 4;
                raw.bgra[p..p + 3].copy_from_slice(&[255, 255, 255]);
            }
        }
        let f = scale(&raw, 4);
        assert_eq!((f.width, f.height), (4, 2));
        assert_eq!(f.rgba[0], 0);
        assert_eq!(f.rgba[4 * 3], 255);
        // A 2x2 block of two different values averages.
        let mut mix = solid(2, 2, [0, 0, 0]);
        mix.bgra[0..3].copy_from_slice(&[200, 200, 200]);
        let one = scale(&mix, 1);
        assert_eq!((one.width, one.height), (1, 1));
        assert_eq!(one.rgba[0], 50);
    }

    #[test]
    fn a_small_picture_is_never_enlarged() {
        let f = scale(&solid(16, 9, [1, 2, 3]), 640);
        assert_eq!((f.width, f.height), (16, 9));
    }

    #[test]
    fn rows_are_read_by_their_stride() {
        // Two 1-pixel rows with 4 spare bytes after each.
        let raw = RawFrame {
            planes: None,
            width: 1,
            height: 2,
            stride: 8,
            bgra: vec![0, 0, 255, 0, 9, 9, 9, 9, 255, 0, 0, 0, 9, 9, 9, 9],
            time: 0.0,
        };
        let f = scale(&raw, 1);
        // Top pixel is red, bottom is blue.
        assert_eq!(&f.rgba[..3], &[255, 0, 0]);
        assert_eq!(&f.rgba[4..7], &[0, 0, 255]);
    }

    #[cfg(not(windows))]
    #[test]
    fn a_clockwise_turn_moves_the_top_left_to_the_top_right() {
        // 2 wide, 1 tall: [A][B] turned once clockwise is 1 wide, 2 tall: A over B.
        let raw = RawFrame {
            planes: None,
            width: 2,
            height: 1,
            stride: 8,
            bgra: vec![1, 1, 1, 255, 2, 2, 2, 255],
            time: 0.5,
        };
        let r = rotate(raw, 1);
        assert_eq!((r.width, r.height, r.stride), (1, 2, 4));
        assert_eq!(r.bgra, vec![1, 1, 1, 255, 2, 2, 2, 255]);
        assert_eq!(r.time, 0.5);
    }

    #[test]
    fn four_turns_come_back_and_two_turns_flip_both_ways() {
        let raw = |q| {
            rotate(
                RawFrame {
                    planes: None,
                    width: 2,
                    height: 2,
                    stride: 8,
                    bgra: (0..4u8).flat_map(|i| [i, i, i, 255]).collect(),
                    time: 0.0,
                },
                q,
            )
            .bgra
        };
        assert_eq!(raw(4), raw(0));
        let flipped: Vec<u8> = (0..4u8).rev().flat_map(|i| [i, i, i, 255]).collect();
        assert_eq!(raw(2), flipped);
        // Three clockwise turns put the top-right pixel (1) at the top-left.
        assert_eq!(&raw(3)[..4], &[1, 1, 1, 255]);
    }

    #[test]
    fn codecs_get_their_common_names() {
        let tag = |s: &[u8; 4]| u32::from_le_bytes(*s);
        assert_eq!(codec_name(tag(b"H264")), "H.264");
        assert_eq!(codec_name(tag(b"avc1")), "H.264");
        assert_eq!(codec_name(tag(b"hvc1")), "HEVC");
        assert_eq!(codec_name(tag(b"AV01")), "AV1");
        assert_eq!(codec_name(tag(b"VP90")), "VP9");
        // An unknown but readable tag is shown as it is; an unreadable one is empty.
        assert_eq!(codec_name(tag(b"ABCD")), "ABCD");
        assert_eq!(codec_name(0x0000_0001), "");
    }

    #[test]
    fn two_failures_get_a_plain_answer_and_the_rest_keep_the_systems_text() {
        assert!(explain("open", 0xC00D_5212, "x").contains("no decoder"));
        assert!(explain("open", 0xC00D_5212, "x").contains("Microsoft Store"));
        assert!(explain("open", 0xC00D_36C4, "x").contains("can't read"));
        assert_eq!(explain("read", 5, "boom"), "Video (read): boom");
    }

    #[test]
    fn stats_split_seeks_from_reads() {
        let mut s = DecodeStats::default();
        s.record_path(false, 0, 900.0);
        s.record_path(true, 12, 300.0);
        s.record_path(true, 8, 200.0);
        assert_eq!((s.seeks, s.reads, s.read_frames), (1, 2, 20));
        assert_eq!((s.seek_ms, s.read_ms), (900.0, 500.0));
    }

    #[test]
    fn stats_count_slow_pictures_against_one_frame() {
        let mut s = DecodeStats::default();
        assert_eq!(s.average_ms(), 0.0);
        s.record(10.0, 33.0);
        s.record(50.0, 33.0);
        s.record(30.0, 33.0);
        assert_eq!(s.frames, 3);
        assert_eq!(s.slow, 1);
        assert_eq!(s.max_ms, 50.0);
        assert!((s.average_ms() - 30.0).abs() < 1e-9);
    }

    #[test]
    fn opening_says_why_when_unavailable() {
        let e = VideoReader::open(Path::new("nothing.mp4")).err().unwrap();
        if AVAILABLE {
            // A real decoder reports the file it could not open.
            assert!(!e.is_empty() && e != UNAVAILABLE, "{e}");
        } else {
            assert_eq!(e, UNAVAILABLE);
        }
    }

    /// A decoder made of numbered pictures, counting seeks and reads.
    struct Counting {
        at: usize,
        len: f64,
        count: usize,
        seeks: usize,
        reads: usize,
    }

    impl Backend for Counting {
        fn open(_: &Path, _: How) -> Result<(Self, VideoInfo), String> {
            Err("not a real decoder".into())
        }
        fn frame_at(&mut self, seconds: f64) -> Result<RawFrame, String> {
            self.seeks += 1;
            self.at = ((seconds / self.len).round() as usize).min(self.count - 1);
            Ok(self.picture(self.at))
        }
        fn next_frame(&mut self) -> Result<Option<RawFrame>, String> {
            self.reads += 1;
            if self.at + 1 >= self.count {
                return Ok(None);
            }
            self.at += 1;
            Ok(Some(self.picture(self.at)))
        }
    }

    impl Counting {
        fn new() -> Self {
            Self {
                at: 0,
                len: 0.04,
                count: 1000,
                seeks: 0,
                reads: 0,
            }
        }
        fn picture(&self, n: usize) -> RawFrame {
            RawFrame {
                planes: None,
                width: 1,
                height: 1,
                stride: 4,
                bgra: vec![0; 4],
                time: n as f64 * self.len,
            }
        }
    }

    #[test]
    fn playback_reads_forward_and_only_the_jumps_seek() {
        let mut d = Counting::new();
        let len = d.len;
        // The first picture has nothing before it, so it seeks.
        let mut last = raw_at(
            &mut d,
            None,
            10.0,
            len,
            STEP_AHEAD_SECONDS,
            &mut VecDeque::new(),
        )
        .unwrap()
        .time;
        assert_eq!(d.seeks, 1);
        // Twenty frames of playback: one picture each, no seeks.
        for i in 1..=20 {
            let want = 10.0 + i as f64 * len;
            last = raw_at(
                &mut d,
                Some(last),
                want,
                len,
                STEP_AHEAD_SECONDS,
                &mut VecDeque::new(),
            )
            .unwrap()
            .time;
            assert!((last - want).abs() < 1e-9, "frame {i} at {last}");
        }
        assert_eq!(d.seeks, 1);
        assert_eq!(d.reads, 20);
        // A request a few frames ahead steps through them without a seek.
        let want = last + 4.0 * len;
        let got = raw_at(
            &mut d,
            Some(last),
            want,
            len,
            STEP_AHEAD_SECONDS,
            &mut VecDeque::new(),
        )
        .unwrap()
        .time;
        assert!((got - want).abs() < 1e-9);
        assert_eq!(d.seeks, 1);
        // A jump far ahead, and a step back, seek.
        raw_at(
            &mut d,
            Some(got),
            got + 30.0,
            len,
            STEP_AHEAD_SECONDS,
            &mut VecDeque::new(),
        )
        .unwrap();
        assert_eq!(d.seeks, 2);
        raw_at(
            &mut d,
            Some(got + 30.0),
            2.0,
            len,
            STEP_AHEAD_SECONDS,
            &mut VecDeque::new(),
        )
        .unwrap();
        assert_eq!(d.seeks, 3);
    }

    #[test]
    fn reading_forward_falls_back_to_a_seek_at_the_end_of_the_file() {
        let mut d = Counting::new();
        let len = d.len;
        let end = (d.count - 1) as f64 * len;
        d.at = d.count - 1;
        // Asked for a time just past the last picture: the read finds nothing, the seek returns the last picture.
        let got = raw_at(
            &mut d,
            Some(end),
            end + 0.5,
            len,
            STEP_AHEAD_SECONDS,
            &mut VecDeque::new(),
        )
        .unwrap();
        assert!((got.time - end).abs() < 1e-9);
        assert_eq!(d.seeks, 1);
    }

    #[test]
    fn a_dear_seek_makes_a_longer_read_forward_worth_it() {
        let len = 0.04;
        let mut p = Pace::new(40.0);
        // Nothing learned yet: the plain one second.
        assert_eq!(p.ahead(len), STEP_AHEAD_SECONDS);
        // A cheap seek (about as cheap as two pictures) changes nothing.
        p.seeked(80.0);
        assert_eq!(p.ahead(len), STEP_AHEAD_SECONDS);
        // A seek of three seconds on a video that reads a picture in 13 ms: reading on wins for a long way.
        let mut p = Pace::new(13.0);
        p.seeked(3000.0);
        let a = p.ahead(len);
        assert!(a > 5.0 && a <= STEP_AHEAD_MAX_SECONDS, "{a}");
        // And it never goes past the cap.
        p.seeked(600_000.0);
        assert_eq!(p.ahead(len), STEP_AHEAD_MAX_SECONDS);
    }

    #[test]
    fn a_longer_reach_reads_on_instead_of_seeking() {
        let mut d = Counting::new();
        let len = d.len;
        let last = raw_at(
            &mut d,
            None,
            10.0,
            len,
            STEP_AHEAD_SECONDS,
            &mut VecDeque::new(),
        )
        .unwrap()
        .time;
        assert_eq!(d.seeks, 1);
        // Four seconds on: a seek by the one second rule, a read forward when seeks are dear.
        raw_at(
            &mut d,
            Some(last),
            last + 4.0,
            len,
            8.0,
            &mut VecDeque::new(),
        )
        .unwrap();
        assert_eq!(d.seeks, 1);
        raw_at(
            &mut d,
            Some(last + 4.0),
            last + 8.5,
            len,
            STEP_AHEAD_SECONDS,
            &mut VecDeque::new(),
        )
        .unwrap();
        assert_eq!(d.seeks, 2);
    }

    #[test]
    fn reading_forward_is_only_for_requests_ahead() {
        assert!(reads_forward(Some(5.0), 5.5, 0.04, 1.0));
        assert!(!reads_forward(Some(5.0), 5.0, 0.04, 1.0));
        assert!(!reads_forward(Some(5.0), 4.0, 0.04, 1.0));
        assert!(!reads_forward(Some(5.0), 7.0, 0.04, 1.0));
        assert!(!reads_forward(None, 1.0, 0.04, 1.0));
    }
}
