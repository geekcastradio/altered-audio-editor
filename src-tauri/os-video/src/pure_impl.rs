// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Video pictures decoded inside the program, with no system codecs.
//!
//! Opt-in and experimental (feature `pure-video`, and a switch in the Video
//! panel), and used by itself when the system has no decoder for a file. MP4,
//! MOV, MKV and WebM files with H.264, H.265 (HEVC), VP9 or AV1 pictures are
//! read with the same container reader the audio side uses and decoded by pure
//! Rust decoders. Anything else returns an error, and the caller falls back to
//! the system decoder.
//!
//! H.264 is 8-bit 4:2:0 only. The others may have more bits and more color
//! detail; both are brought down to 8-bit 4:2:0 for the screen, and HDR
//! pictures get a plain brightness curve for a normal screen.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
use std::fs::File;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use craft_media::{CodecId, CodecParams};
use craft_video::frame::{ColorFamily, Plane, Samples, VideoFrame};
use craft_video::h264::decode::Decoder as H264;
use craft_video::TrackDecoder;
use symphonia::core::codecs::video::well_known::extra_data::{
    VIDEO_EXTRA_DATA_ID_AVC_DECODER_CONFIG, VIDEO_EXTRA_DATA_ID_HEVC_DECODER_CONFIG,
};
use symphonia::core::codecs::video::well_known::{
    CODEC_ID_AV1, CODEC_ID_H264, CODEC_ID_HEVC, CODEC_ID_VP9,
};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{TimeBase, Timestamp};

use crate::mp4_boxes::{picture_tracks, Quiet};
use crate::{Backend, How, Planes, RawFrame, VideoInfo};

/// A decoded picture: 8-bit, 4:2:0, whatever it was made from.
struct Picture {
    width: u32,
    height: u32,
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
    y_stride: usize,
    uv_stride: usize,
    matrix: u8,
    full_range: bool,
    pts: i64,
}

/// The picture formats read here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Codec {
    H264,
    Hevc,
    Vp9,
    Av1,
}

enum Engine {
    H264(Box<H264>),
    Other(Box<TrackDecoder>),
}

impl Engine {
    /// The decoder, and how many bytes say how long each piece of a packet is (0 for formats
    /// without such pieces).
    fn new(codec: Codec, config: &[u8]) -> Result<(Self, usize), String> {
        let id = match codec {
            Codec::H264 => {
                let dec = H264::from_avcc(config).map_err(|e| format!("Video (setup): {e}"))?;
                // The length prefix size is the low two bits of byte 4, plus one.
                let size = config.get(4).map_or(4, |b| usize::from(b & 3) + 1);
                return Ok((Self::H264(Box::new(dec)), size));
            }
            Codec::Hevc => CodecId::Hevc,
            Codec::Vp9 => CodecId::Vp9,
            Codec::Av1 => CodecId::Av1,
        };
        let size = match codec {
            Codec::Hevc => config.get(21).map_or(4, |b| usize::from(b & 3) + 1),
            _ => 0,
        };
        let params = CodecParams::new(id).with_extradata(config);
        // One core is left for the sound.
        let cores = std::thread::available_parallelism().map_or(2, usize::from);
        let threads = (cores - 1).clamp(2, 8);
        let dec = TrackDecoder::with_threads(&params, threads)
            .map_err(|e| format!("Video (setup): {e}"))?;
        Ok((Self::Other(Box::new(dec)), size))
    }

    /// A damaged picture is skipped; the next key picture recovers.
    fn decode(&mut self, data: &[u8], ts: i64) -> Vec<Picture> {
        match self {
            Self::H264(d) => {
                let all = d.decode(data, ts).unwrap_or_default();
                all.into_iter().map(Into::into).collect()
            }
            Self::Other(d) => {
                let all = d.decode(data, ts).unwrap_or_default();
                all.iter().filter_map(small).collect()
            }
        }
    }

    fn flush(&mut self) -> Vec<Picture> {
        match self {
            Self::H264(d) => d.flush().into_iter().map(Into::into).collect(),
            Self::Other(d) => {
                let all = d.flush().unwrap_or_default();
                all.iter().filter_map(small).collect()
            }
        }
    }
}

impl From<craft_video::h264::decode::Picture> for Picture {
    fn from(p: craft_video::h264::decode::Picture) -> Self {
        Self {
            width: p.width,
            height: p.height,
            y: p.y,
            u: p.u,
            v: p.v,
            y_stride: p.y_stride,
            uv_stride: p.uv_stride,
            matrix: p.color.matrix,
            full_range: p.color.full_range,
            pts: p.pts,
        }
    }
}

/// How HDR brightness (the PQ curve) shows on a normal screen: from a 10-bit light level, 0 to
/// 1023, to an 8-bit one, both in the range of video.
fn pq_table() -> &'static [u8; 1024] {
    static T: std::sync::OnceLock<[u8; 1024]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u8; 1024];
        for (i, o) in t.iter_mut().enumerate() {
            let e = ((i as f64 - 64.0) / 876.0).clamp(0.0, 1.0);
            // SMPTE ST 2084, to candelas per square meter.
            let p = e.powf(1.0 / 78.84375);
            let top = (p - 0.8359375).max(0.0);
            let nits = 10_000.0 * (top / (18.8515625 - 18.6875 * p)).powf(1.0 / 0.1593017578125);
            // A white page is 203; what is brighter is folded in up to 1000.
            let (l, most) = (nits / 203.0 * 2.0, 1000.0 / 203.0 * 2.0);
            let shown = (l * (1.0 + l / (most * most)) / (1.0 + l)).min(1.0);
            *o = (16.0 + 219.0 * shown.powf(1.0 / 2.4)).round() as u8;
        }
        t
    })
}

/// Row `y` of a plane, as 8 bits.
fn row8(p: &Plane, y: u32, pq: bool, out: &mut Vec<u8>) {
    let from = y as usize * p.stride();
    let to = from + p.width() as usize;
    let more = u32::from(p.bit_depth().saturating_sub(8));
    match p.samples() {
        Samples::U8(v) => out.extend_from_slice(v.get(from..to).unwrap_or_default()),
        Samples::U16(v) => {
            let row = v.get(from..to).unwrap_or_default();
            if pq && more >= 2 {
                let t = pq_table();
                out.extend(
                    row.iter()
                        .map(|s| t[usize::from(s >> (more - 2)).min(1023)]),
                );
            } else {
                out.extend(row.iter().map(|s| (s >> more).min(255) as u8));
            }
        }
    }
}

/// Any picture made 8-bit 4:2:0. None for a kind of picture that is not shown.
fn small(f: &VideoFrame) -> Option<Picture> {
    let (w, h) = (f.width(), f.height());
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let pq = f.color.transfer == 16;
    let mut y = Vec::with_capacity(w as usize * h as usize);
    for row in 0..h {
        row8(f.plane(0)?, row, pq, &mut y);
    }
    let count = cw as usize * ch as usize;
    let chroma = |i: usize| -> Option<Vec<u8>> {
        let p = f.plane(i)?;
        let s = f.subsampling();
        let mut out = Vec::with_capacity(count);
        let mut line = Vec::new();
        for row in 0..ch {
            let at = if s.y == 0 { row * 2 } else { row };
            if s.x == 1 {
                row8(p, at, false, &mut out);
                continue;
            }
            line.clear();
            row8(p, at, false, &mut line);
            out.extend(line.iter().step_by(2));
        }
        Some(out)
    };
    let (u, v) = match f.family() {
        ColorFamily::YCbCr if f.subsampling().x <= 1 && f.subsampling().y <= 1 => {
            (chroma(1)?, chroma(2)?)
        }
        ColorFamily::Gray => (vec![128; count], vec![128; count]),
        _ => return None,
    };
    let full = (w as usize * h as usize, count, count);
    if (y.len(), u.len(), v.len()) != full {
        return None;
    }
    Some(Picture {
        width: w,
        height: h,
        y,
        u,
        v,
        y_stride: w as usize,
        uv_stride: cw as usize,
        matrix: f.color.matrix,
        full_range: f.color.full_range,
        pts: f.pts.unwrap_or(0),
    })
}

/// The kinds (NAL types) of the pieces of an H.264 or H.265 packet.
fn kinds(data: &[u8], length_size: usize, hevc: bool) -> impl Iterator<Item = u8> + '_ {
    let mut i = 0;
    std::iter::from_fn(move || {
        let head = i + length_size;
        let len = data
            .get(i..head)?
            .iter()
            .fold(0usize, |a, b| (a << 8) | usize::from(*b));
        let h = *data.get(head)?;
        i = head.saturating_add(len);
        Some(if hevc { (h >> 1) & 0x3f } else { h & 0x1f })
    })
}

/// Whether pictures can be decoded from this packet on.
fn is_key(codec: Codec, data: &[u8], length_size: usize) -> bool {
    match codec {
        Codec::H264 => kinds(data, length_size, false).any(|k| k == 5),
        Codec::Hevc => kinds(data, length_size, true).any(|k| (16..=21).contains(&k)),
        Codec::Vp9 => craft_video::vp9::decode::is_keyframe(data),
        Codec::Av1 => craft_video::av1::decode::is_key_frame_unit(data),
    }
}

pub struct PureDecoder {
    format: Box<dyn FormatReader>,
    path: std::path::PathBuf,
    track_id: u32,
    time_base: TimeBase,
    length_size: usize,
    codec: Codec,
    config: Vec<u8>,
    dec: Engine,
    /// Decoding began at a picture that others, later in the file but shown before it, need
    /// something earlier for. Those cannot be decoded and are passed over.
    open_start: Option<bool>,
    turns: u32,
    /// Pictures decoded but not yet handed out, in display order, with their
    /// timestamps in track ticks.
    ready: VecDeque<(Picture, i64)>,
    /// Packets read ahead while looking for a key picture, to decode first.
    queue: VecDeque<(i64, Vec<u8>)>,
    /// Decode times of the packets fed so far that have not yet been given to
    /// a picture. The file reader hands out decode times, not display times,
    /// and pictures come out in display order, so the smallest unused time
    /// belongs to the next picture out.
    times: BinaryHeap<Reverse<i64>>,
    ended: bool,
    /// Pictures go out as they were decoded, for the graphics card to color.
    planes: bool,
}

fn err<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> String + '_ {
    move |e| format!("Video ({what}): {e}")
}

struct Source(Quiet);

impl std::io::Read for Source {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }
}

impl std::io::Seek for Source {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        self.0.seek(to)
    }
}

impl MediaSource for Source {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        self.0.byte_len()
    }
}

fn open_format(path: &Path) -> Result<Box<dyn FormatReader>, String> {
    let file = File::open(path).map_err(err("open"))?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mss = MediaSourceStream::new(
        Box::new(Source(Quiet::new(file).map_err(err("open"))?)),
        Default::default(),
    );
    symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(err("read"))
}

/// Says why the built-in decoder cannot read this H.264 stream, from its decoder settings
/// (the avcC record). It reads 8-bit 4:2:0 only; anything else would show a blank picture.
fn unsupported_picture_format(config: &[u8]) -> Option<String> {
    let profile = *config.get(1)?;
    if !matches!(profile, 100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128) {
        return None;
    }
    let mut at = 5;
    let sps = usize::from(*config.get(at)? & 0x1f);
    at += 1;
    for _ in 0..sps {
        let n = usize::from(u16::from_be_bytes([*config.get(at)?, *config.get(at + 1)?]));
        at += 2 + n;
    }
    let pps = usize::from(*config.get(at)?);
    at += 1;
    for _ in 0..pps {
        let n = usize::from(u16::from_be_bytes([*config.get(at)?, *config.get(at + 1)?]));
        at += 2 + n;
    }
    let chroma = *config.get(at)? & 3;
    let depth = (*config.get(at + 1)? & 7) + 8;
    let kind = match chroma {
        0 => "4:0:0",
        1 => "4:2:0",
        2 => "4:2:2",
        _ => "4:4:4",
    };
    if chroma != 1 || depth != 8 {
        Some(format!(
            "Video: the built-in decoder reads 8-bit 4:2:0 H.264 only, and this file is {depth}-bit {kind}"
        ))
    } else {
        None
    }
}

impl PureDecoder {
    fn secs(&self, ts: i64) -> f64 {
        self.time_base
            .calc_time(Timestamp::new(ts))
            .map_or(0.0, |t| t.as_secs_f64())
    }

    fn ticks(&self, seconds: f64) -> i64 {
        let t = seconds.max(0.0);
        let time = symphonia::core::units::Time::try_from_secs_f64(t)
            .unwrap_or(symphonia::core::units::Time::ZERO);
        self.time_base.calc_timestamp(time).map_or(0, |ts| ts.get())
    }

    /// Reads and decodes one packet. Returns false at the end of the file.
    fn feed_next_packet(&mut self) -> Result<bool, String> {
        if let Some((ts, data)) = self.queue.pop_front() {
            self.decode_packet(&data, ts)?;
            return Ok(true);
        }
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => {
                    self.finish();
                    return Ok(false);
                }
                Err(symphonia::core::errors::Error::IoError(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    self.finish();
                    return Ok(false);
                }
                Err(e) => return Err(format!("Video (read): {e}")),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let ts = packet.dts.get();
            self.decode_packet(&packet.data, ts)?;
            return Ok(true);
        }
    }

    fn decode_packet(&mut self, data: &[u8], ts: i64) -> Result<(), String> {
        self.times.push(Reverse(ts));
        if self.codec == Codec::Hevc {
            let has = |r: std::ops::RangeInclusive<u8>| {
                kinds(data, self.length_size, true).any(|k| r.contains(&k))
            };
            let open = match self.open_start {
                // The first packet: a picture of the kinds that may have such others.
                None => has(16..=18) || has(21..=21),
                Some(open) => open,
            };
            if open && self.open_start.is_some() && has(8..=9) {
                // Its place in the order goes with it.
                self.times.pop();
                return Ok(());
            }
            // They come right after the picture they belong to.
            self.open_start = Some(open && !has(0..=5));
        }
        let dec = &mut self.dec;
        let pictures = catch_unwind(AssertUnwindSafe(|| dec.decode(data, ts)))
            .map_err(|_| "Video: the built-in decoder stopped on this file".to_string())?;
        self.take_times(pictures);
        Ok(())
    }

    fn take_times(&mut self, pictures: Vec<Picture>) {
        for p in pictures {
            let ts = self.times.pop().map_or(p.pts, |Reverse(t)| t);
            self.ready.push_back((p, ts));
        }
    }

    /// A decoded picture as it is handed on.
    fn picture(&self, f: &Picture, time: f64) -> RawFrame {
        match self.planes {
            true => to_planes(f, time),
            false => to_bgra(f, time),
        }
    }

    fn finish(&mut self) {
        if !self.ended {
            self.ended = true;
            let dec = &mut self.dec;
            if let Ok(rest) = catch_unwind(AssertUnwindSafe(|| dec.flush())) {
                self.take_times(rest);
            }
        }
    }

    /// Frames per second from the gaps between the first packets' decode
    /// times, for files that do not say. Leaves the reader at the start.
    fn estimate_fps(&mut self) -> f64 {
        let mut times = Vec::new();
        while times.len() < 24 {
            match self.format.next_packet() {
                Ok(Some(p)) if p.track_id == self.track_id => times.push(p.dts.get()),
                Ok(Some(_)) => {}
                _ => break,
            }
        }
        times.sort_unstable();
        let gap = times
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|g| *g > 0)
            .min();
        let _ = self.format.seek(
            SeekMode::Accurate,
            SeekTo::Timestamp {
                ts: Timestamp::new(0),
                track_id: self.track_id,
            },
        );
        match gap.and_then(|g| self.time_base.calc_time(Timestamp::new(g))) {
            Some(t) if t.as_secs_f64() > 0.0 => 1.0 / t.as_secs_f64(),
            _ => 0.0,
        }
    }

    /// Reads from a little before `seconds` and queues every packet from the
    /// last key picture at or before it, plus a little after, ready to decode.
    fn queue_from_key_before(&mut self, seconds: f64) -> Result<(), String> {
        let target = self.ticks(seconds);
        let slack = self.ticks(0.5);
        let mut window = 2.0f64;
        loop {
            let start = (seconds - window).max(0.0);
            let sought = self.format.seek(
                SeekMode::Accurate,
                SeekTo::Timestamp {
                    ts: Timestamp::new(self.ticks(start)),
                    track_id: self.track_id,
                },
            );
            if sought.is_err() {
                // A playhead past the end of the video asks for a time the file does not have.
                // Step back toward the start until a seek works.
                if start > 0.0 {
                    window *= 2.0;
                    continue;
                }
                // Even the start is refused when the first picture comes later than zero (common
                // in Matroska files). Read the file from its first packet instead.
                self.format = open_format(&self.path)?;
            }
            let mut run: VecDeque<(i64, Vec<u8>)> = VecDeque::new();
            let mut has_key = false;
            while let Ok(Some(p)) = self.format.next_packet() {
                if p.track_id != self.track_id {
                    continue;
                }
                let ts = p.dts.get();
                if ts > target + slack {
                    // Keep this one too: reading goes on after it.
                    if has_key {
                        run.push_back((ts, p.data.to_vec()));
                    }
                    break;
                }
                // Reading from the very start, the first key picture counts even when it is later
                // than the target (a file whose first picture comes after time zero).
                if (ts <= target || (start <= 0.0 && !has_key))
                    && is_key(self.codec, &p.data, self.length_size)
                {
                    run.clear();
                    has_key = true;
                }
                if has_key {
                    run.push_back((ts, p.data.to_vec()));
                }
            }
            if has_key || start <= 0.0 {
                self.queue = run;
                return Ok(());
            }
            window *= 2.0;
        }
    }
}

/// Whether a picture has BT.709 colors. Matrix 1 is BT.709, 5 and 6 are BT.601; when the file does
/// not say, pictures from 720 lines up are taken as 709.
fn is_hd(f: &Picture) -> bool {
    match f.matrix {
        1 => true,
        5 | 6 => false,
        _ => f.height >= 720,
    }
}

/// A decoded picture without the padding, its two color planes in one.
fn to_planes(f: &Picture, time: f64) -> RawFrame {
    let (w, h) = (f.width as usize, f.height as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let mut y = Vec::with_capacity(w * h);
    for row in 0..h {
        y.extend_from_slice(&f.y[row * f.y_stride..][..w]);
    }
    let mut uv = Vec::with_capacity(cw * ch * 2);
    for row in 0..ch {
        let at = row * f.uv_stride;
        for (u, v) in f.u[at..at + cw].iter().zip(&f.v[at..at + cw]) {
            uv.extend_from_slice(&[*u, *v]);
        }
    }
    RawFrame {
        width: f.width,
        height: f.height,
        stride: 0,
        bgra: Vec::new(),
        time,
        planes: Some(Planes {
            width: f.width,
            height: f.height,
            y,
            uv,
            hd: is_hd(f),
            full_range: f.full_range,
            turns: 0,
        }),
    }
}

/// Converts a decoded picture to blue, green, red, spare.
fn to_bgra(f: &Picture, time: f64) -> RawFrame {
    let (w, h) = (f.width as usize, f.height as usize);
    let hd = is_hd(f);
    let (kr, kb) = if hd {
        (0.2126f32, 0.0722f32)
    } else {
        (0.299, 0.114)
    };
    let kg = 1.0 - kr - kb;
    let (ys, cs) = if f.full_range {
        (1.0, 255.0 / 254.0)
    } else {
        (255.0 / 219.0, 255.0 / 224.0)
    };
    let off = if f.full_range { 0.0 } else { 16.0 };
    let mut bgra = vec![255u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let yy = f.y[y * f.y_stride + x] as f32;
            let ci = (y / 2) * f.uv_stride + x / 2;
            let u = f.u[ci] as f32;
            let v = f.v[ci] as f32;
            let yl = (yy - off) * ys;
            let cb = (u - 128.0) * cs;
            let cr = (v - 128.0) * cs;
            let r = yl + 2.0 * (1.0 - kr) * cr;
            let b = yl + 2.0 * (1.0 - kb) * cb;
            let g = (yl - kr * r - kb * b) / kg;
            let o = (y * w + x) * 4;
            bgra[o] = b.clamp(0.0, 255.0) as u8;
            bgra[o + 1] = g.clamp(0.0, 255.0) as u8;
            bgra[o + 2] = r.clamp(0.0, 255.0) as u8;
        }
    }
    RawFrame {
        width: f.width,
        height: f.height,
        stride: w * 4,
        bgra,
        time,
        planes: None,
    }
}

impl Backend for PureDecoder {
    fn quarter_turns(&self) -> u32 {
        self.turns
    }

    fn open(path: &Path, how: How) -> Result<(Self, VideoInfo), String> {
        let format = open_format(path)?;
        let tracks = format.tracks();
        let track = tracks
            .iter()
            .find(|t| t.codec_params.as_ref().and_then(|p| p.video()).is_some())
            .ok_or("Video: no picture track in this file")?;
        let vp = track
            .codec_params
            .as_ref()
            .and_then(|p| p.video())
            .ok_or("Video: no picture track in this file")?;
        // An MP4 or MOV file is asked itself: the file reader does not name every format in it.
        let own = File::open(path).ok();
        let own = own.map(|mut f| picture_tracks(&mut f)).unwrap_or_default();
        let own = own.into_iter().next().unwrap_or_default();
        let codec = match (vp.codec, &own.kind) {
            (CODEC_ID_H264, _) => Codec::H264,
            (CODEC_ID_HEVC, _) | (_, b"hvc1" | b"hev1" | b"dvh1" | b"dvhe") => Codec::Hevc,
            (CODEC_ID_VP9, _) | (_, b"vp09") => Codec::Vp9,
            (CODEC_ID_AV1, _) | (_, b"av01") => Codec::Av1,
            _ => {
                return Err(
                    "Video: the built-in decoder reads H.264, H.265, VP9 and AV1 only".into(),
                )
            }
        };
        let (name, extra) = match codec {
            Codec::H264 => ("H.264", Some(VIDEO_EXTRA_DATA_ID_AVC_DECODER_CONFIG)),
            Codec::Hevc => ("HEVC", Some(VIDEO_EXTRA_DATA_ID_HEVC_DECODER_CONFIG)),
            // These say all they need in their pictures.
            Codec::Vp9 => ("VP9", None),
            Codec::Av1 => ("AV1", None),
        };
        let given = |id| vp.extra_data.iter().find(|e| e.id == id);
        let config = match extra {
            None => Vec::new(),
            Some(id) => match given(id) {
                Some(e) => e.data.to_vec(),
                None if !own.config.is_empty() => own.config.clone(),
                None => return Err(format!("Video: this {name} file has no decoder settings")),
            },
        };
        if codec == Codec::H264 {
            if let Some(why) = unsupported_picture_format(&config) {
                return Err(why);
            }
        }
        let time_base = track.time_base.ok_or("Video: the file has no timing")?;
        let has_audio = tracks
            .iter()
            .any(|t| t.codec_params.as_ref().and_then(|p| p.audio()).is_some());
        let (width, height) = (
            u32::from(vp.width.unwrap_or(0)),
            u32::from(vp.height.unwrap_or(0)),
        );
        let duration = track
            .duration
            .and_then(|d| time_base.calc_time(Timestamp::new(d.get() as i64)))
            .map_or(0.0, |t| t.as_secs_f64());
        let fps = match (track.num_frames, duration) {
            (Some(n), d) if d > 0.0 => n as f64 / d,
            _ => 0.0,
        };
        let track_id = track.id;
        let (dec, length_size) = Engine::new(codec, &config)?;
        let turns = own.turns;
        let _ = TrackType::Video;
        let me = Self {
            format,
            path: path.to_path_buf(),
            track_id,
            time_base,
            length_size,
            codec,
            config,
            dec,
            open_start: None,
            turns,
            ready: VecDeque::new(),
            queue: VecDeque::new(),
            times: BinaryHeap::new(),
            ended: false,
            planes: how.planes,
        };
        let mut me = me;
        let fps = if fps > 0.0 { fps } else { me.estimate_fps() };
        let (width, height) = match turns % 2 {
            1 => (height, width),
            _ => (width, height),
        };
        let info = VideoInfo {
            width,
            height,
            fps,
            duration,
            has_audio,
            codec: name.into(),
        };
        Ok((me, info))
    }

    fn frame_at(&mut self, seconds: f64) -> Result<RawFrame, String> {
        if self.ended {
            // The file reader cannot seek again once it has read to the end.
            self.format = open_format(&self.path)?;
        }
        self.queue_from_key_before(seconds)?;
        let (dec, ls) = Engine::new(self.codec, &self.config)?;
        self.open_start = None;
        self.dec = dec;
        self.length_size = ls;
        self.ready.clear();
        self.times.clear();
        self.ended = false;
        let target = self.ticks(seconds);
        let mut last: Option<(Picture, i64)> = None;
        loop {
            while let Some((f, ts)) = self.ready.pop_front() {
                if ts <= target {
                    last = Some((f, ts));
                } else {
                    // First picture after the target: the one before it shows now. With nothing
                    // before it (the target is earlier than the first picture), this one shows.
                    return Ok(match last {
                        Some((shown, shown_ts)) => {
                            self.ready.push_front((f, ts));
                            self.picture(&shown, self.secs(shown_ts))
                        }
                        None => self.picture(&f, self.secs(ts)),
                    });
                }
            }
            if !self.feed_next_packet()? {
                // End of file: whatever is left is the last picture.
                while let Some((f, ts)) = self.ready.pop_front() {
                    if ts <= target {
                        last = Some((f, ts));
                    }
                }
                return match last {
                    Some((f, ts)) => Ok(self.picture(&f, self.secs(ts))),
                    None => Err("Video: no picture at this time".into()),
                };
            }
        }
    }

    fn next_frame(&mut self) -> Result<Option<RawFrame>, String> {
        loop {
            if let Some((f, ts)) = self.ready.pop_front() {
                return Ok(Some(self.picture(&f, self.secs(ts))));
            }
            if self.ended || !self.feed_next_packet()? {
                return Ok(self
                    .ready
                    .pop_front()
                    .map(|(f, ts)| self.picture(&f, self.secs(ts))));
            }
        }
    }
}
