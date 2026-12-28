// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Ogg files: writing Vorbis (`.ogg`) and Opus (`.opus`), and the comments inside them.
//!
//! The encoders are pure Rust and BSD-3-Clause: `vorbis-enc` (a port of aoTuV, checked by its
//! authors against the original byte for byte) and `opus-pure` (checked against the reference
//! encoder the same way).
//!
//! Tags, chapters and cover art are all lines in the comment header. Changing them writes the
//! header pages again and numbers the pages after them; the sound itself is copied as it is.

use std::fs::{self, File};
use std::io::{BufWriter, Error, ErrorKind, Result, Write};
use std::num::{NonZeroU32, NonZeroU8};
use std::path::Path;

use opus_pure::{Application, OggOpusWriter, OpusEncoder, OpusHead, OpusTags, MAX_PACKET_BYTES};

use super::chapters::{replace, vorbis_items};

/// Opus works at one rate inside, whatever the source has.
pub const OPUS_RATE: u32 = 48_000;
/// kbps for the whole file. 48 is plenty for one voice, 96 for a podcast with music.
pub const OPUS_BITRATES: [u16; 9] = [24, 32, 48, 64, 96, 128, 160, 192, 256];
/// Vorbis can go higher, but few players follow.
pub const VORBIS_MAX_RATE: u32 = 96_000;

pub fn nearest_opus_bitrate(kbps: u16) -> u16 {
    *OPUS_BITRATES
        .iter()
        .min_by_key(|b| b.abs_diff(kbps))
        .unwrap_or(&96)
}

fn other(e: impl std::fmt::Display) -> Error {
    Error::other(e.to_string())
}

pub struct VorbisWriter {
    enc: vorbis_enc::Encoder<BufWriter<File>>,
    split: Vec<Vec<f32>>,
}

impl VorbisWriter {
    pub fn create(path: &Path, rate: u32, channels: u16, quality: u8) -> Result<Self> {
        let rate = NonZeroU32::new(rate).ok_or_else(|| other("No sample rate."))?;
        let ch = u8::try_from(channels)
            .ok()
            .and_then(NonZeroU8::new)
            .ok_or_else(|| other("Too many channels."))?;
        let file = BufWriter::new(File::create(path)?);
        let enc = vorbis_enc::EncoderBuilder::new(rate, ch, file)
            .bitrate_management_strategy(vorbis_enc::BitrateManagementStrategy::QualityVbr {
                target_quality: f32::from(quality.min(10)) / 10.0,
            })
            .build()
            .map_err(other)?;
        Ok(Self {
            enc,
            split: vec![Vec::new(); usize::from(channels)],
        })
    }

    pub fn write(&mut self, interleaved: &[f32]) -> Result<()> {
        let ch = self.split.len();
        for (c, one) in self.split.iter_mut().enumerate() {
            one.clear();
            one.extend(interleaved.iter().skip(c).step_by(ch));
        }
        self.enc.encode_audio_block(&self.split).map_err(other)
    }

    pub fn finish(self) -> Result<()> {
        self.enc.finish().map_err(other)?.flush()
    }
}

pub struct OpusWriter {
    enc: OpusEncoder,
    out: OggOpusWriter<BufWriter<File>>,
    pending: Vec<f32>,
    packet: Vec<u8>,
    ch: usize,
}

impl OpusWriter {
    /// 20 ms, the usual packet.
    const FRAME: usize = OPUS_RATE as usize / 50;

    pub fn create(path: &Path, channels: u16, kbps: u16) -> Result<Self> {
        let ch = usize::from(channels);
        let mut enc = OpusEncoder::new(OPUS_RATE as i32, ch, Application::Audio).map_err(other)?;
        enc.bitrate_bps = i32::from(kbps) * 1000;
        enc.complexity = 10;
        let head = OpusHead::for_encoder(&enc, OPUS_RATE);
        let file = BufWriter::new(File::create(path)?);
        let out = OggOpusWriter::with_tags(file, head, OpusTags::new()).map_err(other)?;
        Ok(Self {
            enc,
            out,
            pending: Vec::new(),
            packet: vec![0; MAX_PACKET_BYTES],
            ch,
        })
    }

    fn block(&mut self, samples: &[f32], keep: usize) -> Result<()> {
        let n = self
            .enc
            .encode(samples, Self::FRAME, &mut self.packet)
            .map_err(other)?;
        self.out
            .write_packet_with_duration(&self.packet[..n], keep as u32)
            .map_err(other)
    }

    pub fn write(&mut self, interleaved: &[f32]) -> Result<()> {
        self.pending.extend_from_slice(interleaved);
        let block = Self::FRAME * self.ch;
        let pending = std::mem::take(&mut self.pending);
        let mut at = 0;
        while pending.len() - at >= block {
            self.block(&pending[at..at + block], Self::FRAME)?;
            at += block;
        }
        self.pending = pending;
        self.pending.drain(..at);
        Ok(())
    }

    /// The encoder still holds a few milliseconds: silence pushes them out, and the last packet
    /// says how much of itself is sound, so the file is exactly as long as what went in.
    pub fn finish(mut self) -> Result<()> {
        let mut left = self.pending.len() / self.ch + self.enc.lookahead();
        while left > 0 {
            let mut block = std::mem::take(&mut self.pending);
            block.resize(Self::FRAME * self.ch, 0.0);
            let keep = left.min(Self::FRAME);
            self.block(&block, keep)?;
            left -= keep;
        }
        self.out.finish().map_err(other)?.flush()
    }
}

fn bad() -> Error {
    Error::new(ErrorKind::InvalidData, "Not an Ogg Vorbis or Opus file.")
}

/// The Ogg checksum: polynomial 04c11db7, high bit first, no final change.
fn crc(page: &[u8]) -> u32 {
    let mut c = 0u32;
    for b in page {
        c ^= u32::from(*b) << 24;
        for _ in 0..8 {
            c = (c << 1) ^ if c & 0x8000_0000 != 0 { 0x04c1_1db7 } else { 0 };
        }
    }
    c
}

/// One page: where it starts and ends in the file, and where its sound starts.
struct Page {
    at: usize,
    body: usize,
    end: usize,
}

fn page(data: &[u8], at: usize) -> Option<Page> {
    let head = data.get(at..at + 27)?;
    if &head[..5] != b"OggS\0" {
        return None;
    }
    let body = at + 27 + usize::from(head[26]);
    let len: usize = data
        .get(at + 27..body)?
        .iter()
        .map(|n| usize::from(*n))
        .sum();
    let end = body + len;
    (end <= data.len()).then_some(Page { at, body, end })
}

/// The header packets of the file's one stream and where the pages of sound begin.
struct Headers {
    packets: Vec<Vec<u8>>,
    serial: [u8; 4],
    sound: usize,
}

fn headers(data: &[u8]) -> Result<Headers> {
    let mut out = Headers {
        packets: vec![Vec::new()],
        serial: [0; 4],
        sound: 0,
    };
    let mut want = 1;
    let mut done = 0;
    while done < want {
        let p = page(data, out.sound).ok_or_else(bad)?;
        let serial: [u8; 4] = data[p.at + 14..p.at + 18].try_into().map_err(|_| bad())?;
        if out.sound == 0 {
            out.serial = serial;
        } else if out.serial != serial {
            // More than one stream side by side: left alone.
            return Err(bad());
        }
        let mut at = p.body;
        for n in &data[p.at + 27..p.body] {
            if done == want {
                // Sound on a header's page, which the format forbids.
                return Err(bad());
            }
            let n = usize::from(*n);
            let last = out.packets.last_mut().ok_or_else(bad)?;
            last.extend_from_slice(&data[at..at + n]);
            at += n;
            if n < 255 {
                if done == 0 {
                    want = match last.get(..8) {
                        Some(b"OpusHead") => 2,
                        Some(b) if &b[..7] == b"\x01vorbis" => 3,
                        _ => return Err(bad()),
                    };
                }
                done += 1;
                if done < want {
                    out.packets.push(Vec::new());
                }
            }
        }
        out.sound = p.end;
    }
    Ok(out)
}

/// What stands before the comments in the comment header.
const MARKS: [&[u8]; 2] = [b"\x03vorbis", b"OpusTags"];

fn body_of(packet: &[u8]) -> Option<(&'static [u8], &[u8])> {
    MARKS
        .iter()
        .find_map(|m| packet.strip_prefix(*m).map(|b| (*m, b)))
}

/// The comment lines ("KEY=value") of an Ogg Vorbis or Opus file.
pub fn comments(path: &Path) -> Result<Vec<String>> {
    use std::io::Read;
    // The headers are at the front: a few megabytes hold any cover picture.
    let mut data = Vec::new();
    File::open(path)?
        .take(24 * 1024 * 1024)
        .read_to_end(&mut data)?;
    let h = headers(&data)?;
    let (_, body) = body_of(&h.packets[1]).ok_or_else(bad)?;
    Ok(vorbis_items(body))
}

/// Pages holding `packets`, from page number `seq` on. Every packet but one that fills pages of its
/// own ends on a page, and the last page ends with the last packet.
fn pages(packets: &[Vec<u8>], serial: [u8; 4], mut seq: u32, out: &mut Vec<u8>) -> u32 {
    let mut lace: Vec<u8> = Vec::new();
    for p in packets {
        lace.extend(std::iter::repeat_n(255u8, p.len() / 255));
        lace.push((p.len() % 255) as u8);
    }
    let bytes: Vec<u8> = packets.concat();
    let mut at = 0;
    let mut goes_on = false;
    for part in lace.chunks(255) {
        let len: usize = part.iter().map(|n| usize::from(*n)).sum();
        let start = out.len();
        out.extend_from_slice(b"OggS\0");
        out.push(u8::from(goes_on));
        // A page no packet ends on says so with -1; a header page that one ends on says 0.
        let ends = part.iter().any(|n| *n < 255);
        out.extend_from_slice(&if ends { 0i64 } else { -1 }.to_le_bytes());
        out.extend_from_slice(&serial);
        out.extend_from_slice(&seq.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.push(part.len() as u8);
        out.extend_from_slice(part);
        out.extend_from_slice(&bytes[at..at + len]);
        let sum = crc(&out[start..]);
        out[start + 22..start + 26].copy_from_slice(&sum.to_le_bytes());
        at += len;
        seq += 1;
        goes_on = part.last() == Some(&255);
    }
    seq
}

/// Changes the comment lines: `edit` gets the old ones and returns the new ones. The encoder's
/// name in the file stays.
pub fn set_comments(path: &Path, edit: impl FnOnce(Vec<String>) -> Vec<String>) -> Result<()> {
    let data = fs::read(path)?;
    let mut h = headers(&data)?;
    let (mark, body) = body_of(&h.packets[1]).ok_or_else(bad)?;
    let items = edit(vorbis_items(body));
    let vendor = body
        .get(..4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .and_then(|n| body.get(..4 + n))
        .ok_or_else(bad)?;
    let mut new = mark.to_vec();
    new.extend_from_slice(vendor);
    new.extend_from_slice(&(items.len() as u32).to_le_bytes());
    for s in &items {
        new.extend_from_slice(&(s.len() as u32).to_le_bytes());
        new.extend_from_slice(s.as_bytes());
    }
    if mark == MARKS[0] {
        // Vorbis ends its comments with one set bit.
        new.push(1);
    }
    h.packets[1] = new;

    // The first page holds the first header alone and stays as it is.
    let first = page(&data, 0).ok_or_else(bad)?;
    let mut out = data[..first.end].to_vec();
    out.reserve(data.len());
    let mut seq = pages(&h.packets[1..], h.serial, 1, &mut out);
    let mut at = h.sound;
    while let Some(p) = page(&data, at) {
        let start = out.len();
        out.extend_from_slice(&data[p.at..p.end]);
        out[start + 18..start + 22].copy_from_slice(&seq.to_le_bytes());
        out[start + 22..start + 26].fill(0);
        let sum = crc(&out[start..]);
        out[start + 22..start + 26].copy_from_slice(&sum.to_le_bytes());
        seq += 1;
        at = p.end;
    }
    if at < data.len() {
        // Something we do not know follows: better no tag than a damaged file.
        return Err(bad());
    }
    replace(path, &out)
}

/// Replaces the lines with one of these keys by `lines`.
pub fn replace_keys(path: &Path, is_ours: impl Fn(&str) -> bool, lines: Vec<String>) -> Result<()> {
    set_comments(path, |old| {
        let mut v: Vec<String> = old
            .into_iter()
            .filter(|c| !is_ours(&c.split('=').next().unwrap_or("").to_ascii_uppercase()))
            .collect();
        v.extend(lines);
        v
    })
}

#[cfg(test)]
mod tests {
    use super::super::chapters::{embed_chapters, read_chapters, Chapter};
    use super::super::cover::{read_cover, write_cover};
    use super::super::encode::{FormatKind, OutputFormat, Writer};
    use super::super::tags::{read_tags, write_tags, Tags};
    use super::*;
    use crate::codecs::{probe, AudioReader};

    /// Two seconds and a bit: a tone that says which channel it is.
    fn made(path: &Path, kind: FormatKind, rate: u32, ch: u16) -> Vec<f32> {
        let n = rate as usize * 2 + 137;
        let mut data = Vec::with_capacity(n * usize::from(ch));
        for i in 0..n {
            for c in 0..ch {
                let hz = 440.0 * f32::from(c + 1);
                data.push((i as f32 * hz * std::f32::consts::TAU / rate as f32).sin() * 0.5);
            }
        }
        let fmt = OutputFormat {
            kind,
            vorbis_quality: 6,
            opus_bitrate: 128,
            ..Default::default()
        };
        let r = fmt.resolve(rate, ch, 24).unwrap();
        let mut w = Writer::create(path, &r, rate, ch).unwrap();
        for part in data.chunks(7_001 * usize::from(ch)) {
            w.write(part).unwrap();
        }
        w.finish().unwrap();
        data
    }

    fn decoded(path: &Path) -> Vec<f32> {
        let ch = usize::from(probe(path).unwrap().channels);
        let mut r = AudioReader::open(path, ch, None).unwrap();
        let mut out = Vec::new();
        while r.read_into(&mut out).unwrap() {}
        out
    }

    #[test]
    fn both_come_back_the_same_length_in_time_and_in_the_right_channels() {
        let dir = tempfile::tempdir().unwrap();
        for (kind, name) in [(FormatKind::Ogg, "a.ogg"), (FormatKind::Opus, "a.opus")] {
            for ch in [1u16, 2] {
                let p = dir.path().join(name);
                let data = made(&p, kind, 48_000, ch);
                let info = probe(&p).unwrap();
                assert_eq!((info.sample_rate, info.channels), (48_000, ch), "{name}");
                let back = decoded(&p);
                assert_eq!(back.len(), data.len(), "{name} {ch}");
                // Away from the ends, what comes back is the same wave in the same place.
                let span = 9_600..data.len() - 9_600;
                let err: f32 = data[span.clone()]
                    .iter()
                    .zip(&back[span.clone()])
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>()
                    / span.len() as f32;
                assert!(err.sqrt() < 0.02, "{name} {ch}: {}", err.sqrt());
            }
        }
    }

    #[test]
    fn an_opus_file_from_another_encoder_starts_with_its_sound() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media/tone.opus");
        assert_eq!(probe(&p).unwrap().length, 24_000, "half a second");
        assert_eq!(
            decoded(&p).len(),
            24_000 * usize::from(probe(&p).unwrap().channels)
        );
        // After a jump it is the same sound at the same place.
        let ch = usize::from(probe(&p).unwrap().channels);
        let all = decoded(&p);
        let mut r = AudioReader::open(&p, ch, None).unwrap();
        r.seek(0.25).unwrap();
        let mut back = Vec::new();
        while r.read_into(&mut back).unwrap() {}
        assert_eq!(back.len(), all.len() / 2);
        let far = all[all.len() / 2..]
            .iter()
            .zip(&back)
            .skip(960 * ch)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(far < 0.01, "{far}");
    }

    #[test]
    fn opus_is_always_48_khz_and_vorbis_keeps_its_rate() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.opus"), dir.path().join("a.ogg"));
        made(&a, FormatKind::Opus, 44_100, 2);
        made(&b, FormatKind::Ogg, 44_100, 2);
        assert_eq!(probe(&a).unwrap().sample_rate, 48_000);
        assert_eq!(probe(&b).unwrap().sample_rate, 44_100);
    }

    #[test]
    fn tags_chapters_and_a_big_cover_go_in_and_the_sound_stays() {
        let dir = tempfile::tempdir().unwrap();
        for (kind, name) in [(FormatKind::Ogg, "a.ogg"), (FormatKind::Opus, "a.opus")] {
            let p = dir.path().join(name);
            made(&p, kind, 48_000, 2);
            let before = decoded(&p);
            let tags = Tags {
                title: Some("Episode 12".into()),
                artist: Some("The Show".into()),
                ..Tags::default()
            };
            assert!(write_tags(&p, &tags).unwrap());
            let ch = |title: &str, start_ms| Chapter {
                title: title.into(),
                start_ms,
                end_ms: None,
                url: None,
                image: None,
            };
            assert!(embed_chapters(&p, &[ch("Intro", 0), ch("Main", 1_250)]).unwrap());
            // Far more than one page holds.
            let mut img = vec![0xff, 0xd8, 0xff, 0xe0];
            img.extend((0..300_000u32).map(|i| (i % 251) as u8));
            assert!(write_cover(&p, Some(&img)).unwrap());

            let got = read_tags(&p);
            assert_eq!(got.title.as_deref(), Some("Episode 12"), "{name}");
            assert_eq!(got.artist.as_deref(), Some("The Show"));
            let list = read_chapters(&p);
            assert_eq!(list.len(), 2);
            assert_eq!((list[1].title.as_str(), list[1].start_ms), ("Main", 1_250));
            assert_eq!(read_cover(&p).unwrap(), ("image/jpeg".into(), img));
            assert_eq!(decoded(&p), before, "{name}: the sound is untouched");

            // Again replaces, and taking the cover out keeps the rest.
            assert!(embed_chapters(&p, &[ch("Only", 0)]).unwrap());
            assert!(write_cover(&p, None).unwrap());
            assert_eq!(read_chapters(&p).len(), 1);
            assert!(read_cover(&p).is_none());
            assert_eq!(read_tags(&p).title.as_deref(), Some("Episode 12"));
            assert_eq!(decoded(&p), before);
        }
    }

    #[test]
    fn a_file_that_is_not_ogg_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.ogg");
        fs::write(&p, b"OggS but not really").unwrap();
        assert!(set_comments(&p, |v| v).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"OggS but not really");
    }
}
