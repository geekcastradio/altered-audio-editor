// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reads the language and the name of each track from an MP4 or M4A file's header.
//! The decoder does not pass these on, and they are what tells a viewer which audio
//! stream is which. Only the movie header box is read, never the media data.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The largest movie header box read into memory.
const MAX_MOOV: u64 = 64 * 1024 * 1024;

/// What the file's header says about one track.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackNames {
    /// Three-letter language code, or None when the file says "undetermined".
    pub language: Option<String>,
    /// The track's title when the file has one, not a generic handler name.
    pub name: Option<String>,
}

/// Track id to names, for every track in the file's movie header. An empty map when the
/// file is not an MP4 family file or cannot be read.
pub fn read_track_names(path: &Path) -> HashMap<u32, TrackNames> {
    read(path).map(|m| parse_moov(&m)).unwrap_or_default()
}

/// The longest encoder's delay believed, in seconds. More than this is not a delay but a cut made
/// without touching the sound, and what was cut away is left for the user to see.
const MOST_DELAY: f64 = 0.5;

/// How long the encoder's own delay is at the start of an AAC track, in seconds: silence the
/// encoder needed to get going, which the file says to leave out. 0 when the file names none or is
/// not an MP4 family file.
pub fn encoder_delay(path: &Path, track: u32) -> f64 {
    read(path)
        .and_then(|m| delay_in(&m, track))
        .filter(|d| *d > 0.0 && *d <= MOST_DELAY)
        .unwrap_or(0.0)
}

fn delay_in(moov: &[u8], track: u32) -> Option<f64> {
    let traks: Vec<&[u8]> = boxes(moov)
        .into_iter()
        .filter(|(k, _)| k == b"trak")
        .map(|(_, b)| b)
        .collect();
    let trak = traks
        .iter()
        .map(|t| boxes(t))
        .find(|t| find(t, b"tkhd").and_then(track_id) == Some(track))?;
    let listed = find(&trak, b"edts")
        .and_then(|e| find(&boxes(e), b"elst"))
        .and_then(first_played);
    if let Some(at) = listed.filter(|at| *at > 0) {
        let mdia = boxes(find(&trak, b"mdia")?);
        let scale = find(&mdia, b"mdhd").and_then(time_scale)?;
        return Some(at as f64 / f64::from(scale));
    }
    // Files from some music programs only say it in a comment, in samples.
    if traks.len() != 1 {
        return None;
    }
    let mdia = boxes(find(&trak, b"mdia")?);
    let scale = find(&mdia, b"mdhd").and_then(time_scale)?;
    Some(f64::from(delay_comment(moov)?) / f64::from(scale))
}

/// Where in the track the first part that plays begins, in the track's own units.
fn first_played(elst: &[u8]) -> Option<i64> {
    let long = *elst.first()? == 1;
    let count = u32::from_be_bytes(elst.get(4..8)?.try_into().ok()?);
    let size = if long { 20 } else { 12 };
    for i in 0..(count as usize).min(16) {
        let e = elst.get(8 + i * size..8 + (i + 1) * size)?;
        let at = if long {
            i64::from_be_bytes(e[8..16].try_into().ok()?)
        } else {
            i64::from(i32::from_be_bytes(e[4..8].try_into().ok()?))
        };
        // Minus one is a stretch with nothing in it.
        if at >= 0 {
            return Some(at);
        }
    }
    None
}

fn time_scale(mdhd: &[u8]) -> Option<u32> {
    let at = if *mdhd.first()? == 1 {
        4 + 8 + 8
    } else {
        4 + 4 + 4
    };
    let b = mdhd.get(at..at + 4)?;
    Some(u32::from_be_bytes(b.try_into().ok()?)).filter(|s| *s > 0)
}

/// The delay in an `iTunSMPB` comment: numbers in hexadecimal, of which the second is the delay.
fn delay_comment(moov: &[u8]) -> Option<u32> {
    let name = b"iTunSMPB";
    let at = moov.windows(name.len()).position(|w| w == name)? + name.len();
    let rest = &moov[at..moov.len().min(at + 200)];
    let text = rest.windows(4).position(|w| w == b"data")? + 12;
    let text = String::from_utf8_lossy(rest.get(text..)?);
    u32::from_str_radix(text.split_whitespace().nth(1)?, 16).ok()
}

/// The file's movie header box, without its own header.
fn read(path: &Path) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut pos = 0u64;
    while pos + 8 <= len {
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut head = [0u8; 16];
        let got = f.read(&mut head).ok()?;
        if got < 8 {
            return None;
        }
        let mut size = u64::from(u32::from_be_bytes(head[0..4].try_into().ok()?));
        let kind = &head[4..8];
        let mut header = 8u64;
        if size == 1 {
            if got < 16 {
                return None;
            }
            size = u64::from_be_bytes(head[8..16].try_into().ok()?);
            header = 16;
        } else if size == 0 {
            size = len - pos;
        }
        if size < header {
            return None;
        }
        if kind == b"moov" {
            let body = size - header;
            if body > MAX_MOOV || pos + size > len {
                return None;
            }
            f.seek(SeekFrom::Start(pos + header)).ok()?;
            let mut buf = vec![0u8; body as usize];
            f.read_exact(&mut buf).ok()?;
            return Some(buf);
        }
        pos += size;
    }
    None
}

/// The boxes directly inside `buf`, as (type, body).
fn boxes(buf: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at + 8 <= buf.len() {
        let size = u32::from_be_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]) as usize;
        let kind = [buf[at + 4], buf[at + 5], buf[at + 6], buf[at + 7]];
        let (header, size) = if size == 1 {
            if at + 16 > buf.len() {
                break;
            }
            let big = u64::from_be_bytes(buf[at + 8..at + 16].try_into().unwrap_or([0; 8]));
            (16usize, usize::try_from(big).unwrap_or(usize::MAX))
        } else if size == 0 {
            (8usize, buf.len() - at)
        } else {
            (8usize, size)
        };
        if size < header || at.checked_add(size).is_none_or(|end| end > buf.len()) {
            break;
        }
        out.push((kind, &buf[at + header..at + size]));
        at += size;
    }
    out
}

fn find<'a>(list: &[([u8; 4], &'a [u8])], kind: &[u8; 4]) -> Option<&'a [u8]> {
    list.iter().find(|(k, _)| k == kind).map(|(_, b)| *b)
}

fn parse_moov(moov: &[u8]) -> HashMap<u32, TrackNames> {
    let mut out = HashMap::new();
    for (kind, trak) in boxes(moov) {
        if &kind != b"trak" {
            continue;
        }
        let inner = boxes(trak);
        let Some(id) = find(&inner, b"tkhd").and_then(track_id) else {
            continue;
        };
        let mut names = TrackNames::default();
        if let Some(mdia) = find(&inner, b"mdia") {
            let m = boxes(mdia);
            names.language = find(&m, b"mdhd").and_then(language);
            names.name = find(&m, b"hdlr").and_then(handler_name);
        }
        // A title the muxer wrote on purpose (`trak/udta/name`) beats the handler name.
        if let Some(title) =
            find(&inner, b"udta").and_then(|u| find(&boxes(u), b"name").and_then(udta_title))
        {
            names.name = Some(title);
        }
        out.insert(id, names);
    }
    out
}

/// The text of a track's `name` box: plain UTF-8, or a 16-bit length and a 16-bit language first.
fn udta_title(body: &[u8]) -> Option<String> {
    let prefixed =
        body.len() >= 4 && usize::from(u16::from_be_bytes([body[0], body[1]])) == body.len() - 4;
    let text = if prefixed { &body[4..] } else { body };
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    let title = String::from_utf8_lossy(&text[..end]).trim().to_string();
    (!title.is_empty()).then_some(title)
}

fn track_id(tkhd: &[u8]) -> Option<u32> {
    let version = *tkhd.first()?;
    let at = if version == 1 { 4 + 8 + 8 } else { 4 + 4 + 4 };
    let b = tkhd.get(at..at + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn language(mdhd: &[u8]) -> Option<String> {
    let version = *mdhd.first()?;
    let at = if version == 1 {
        4 + 8 + 8 + 4 + 8
    } else {
        4 + 4 + 4 + 4 + 4
    };
    let b = mdhd.get(at..at + 2)?;
    let packed = u16::from_be_bytes([b[0], b[1]]);
    let chars: Vec<u8> = (0..3)
        .map(|i| (((packed >> (10 - 5 * i)) & 0x1f) as u8).wrapping_add(0x60))
        .collect();
    if !chars.iter().all(u8::is_ascii_lowercase) {
        return None;
    }
    let code = String::from_utf8(chars).ok()?;
    (code != "und").then_some(code)
}

/// Handler names that every muxer writes when the track has no title of its own.
const GENERIC: &[&str] = &[
    "soundhandler",
    "soundhandle",
    "sound media handler",
    "sound handler",
    "audio handler",
    "audiohandler",
    "core media audio",
    "iso media file produced by google inc.",
    "mp4 sound media handler",
    "apple sound media handler",
];

fn handler_name(hdlr: &[u8]) -> Option<String> {
    // Version and flags, a pre-defined field, the handler type and 12 reserved bytes.
    let raw = hdlr.get(4 + 4 + 4 + 12..)?;
    if raw.is_empty() {
        return None;
    }
    // Older QuickTime files store a length byte first; MP4 files end the text with a zero.
    let text: &[u8] = if usize::from(raw[0]) == raw.len() - 1 {
        &raw[1..]
    } else {
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        &raw[..end]
    };
    let name = String::from_utf8_lossy(text).trim().to_string();
    if name.is_empty() || GENERIC.contains(&name.to_lowercase().as_str()) {
        None
    } else {
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    fn lang_code(code: &str) -> [u8; 2] {
        let b = code.as_bytes();
        let packed =
            (u16::from(b[0] - 0x60) << 10) | (u16::from(b[1] - 0x60) << 5) | u16::from(b[2] - 0x60);
        packed.to_be_bytes()
    }

    fn mdhd(code: &str) -> Vec<u8> {
        let mut body = vec![0u8; 20];
        body.extend_from_slice(&lang_code(code));
        body.extend_from_slice(&[0, 0]);
        bx(b"mdhd", &body)
    }

    fn hdlr(name: &[u8]) -> Vec<u8> {
        let mut body = vec![0u8; 8];
        body.extend_from_slice(b"soun");
        body.extend_from_slice(&[0u8; 12]);
        body.extend_from_slice(name);
        bx(b"hdlr", &body)
    }

    fn tkhd(id: u32) -> Vec<u8> {
        let mut body = vec![0u8; 8];
        body.extend_from_slice(&[0u8; 4]);
        body.extend_from_slice(&id.to_be_bytes());
        body.extend_from_slice(&[0u8; 20]);
        bx(b"tkhd", &body)
    }

    fn trak(id: u32, code: &str, name: &[u8]) -> Vec<u8> {
        let mdia = bx(b"mdia", &[mdhd(code), hdlr(name)].concat());
        bx(b"trak", &[tkhd(id), mdia].concat())
    }

    #[test]
    fn reads_language_and_name_per_track() {
        let moov = [trak(2, "eng", b"English\0"), trak(3, "deu", b"Deutsch\0")].concat();
        let map = parse_moov(&moov);
        assert_eq!(map[&2].language.as_deref(), Some("eng"));
        assert_eq!(map[&2].name.as_deref(), Some("English"));
        assert_eq!(map[&3].language.as_deref(), Some("deu"));
        assert_eq!(map[&3].name.as_deref(), Some("Deutsch"));
    }

    #[test]
    fn undetermined_language_and_generic_names_are_dropped() {
        let moov = trak(1, "und", b"SoundHandler\0");
        let map = parse_moov(&moov);
        assert_eq!(map[&1], TrackNames::default());
    }

    #[test]
    fn a_title_in_the_track_user_data_wins_over_the_handler_name() {
        let udta = bx(b"udta", &bx(b"name", b"Host mic"));
        let mdia = bx(b"mdia", &[mdhd("eng"), hdlr(b"SoundHandler\0")].concat());
        let moov = bx(b"trak", &[tkhd(1), mdia, udta].concat());
        let map = parse_moov(&moov);
        assert_eq!(map[&1].name.as_deref(), Some("Host mic"));
    }

    #[test]
    fn a_title_with_a_length_and_language_in_front_is_read() {
        assert_eq!(
            udta_title(&[0, 5, 0x15, 0xc7, b'G', b'u', b'e', b's', b't']).as_deref(),
            Some("Guest")
        );
        assert_eq!(udta_title(b"Guest").as_deref(), Some("Guest"));
        assert_eq!(udta_title(b"  \0"), None);
    }

    #[test]
    fn a_length_prefixed_name_is_read() {
        let text = "Română";
        let mut name = vec![text.len() as u8];
        name.extend_from_slice(text.as_bytes());
        let map = parse_moov(&trak(1, "ron", &name));
        assert_eq!(map[&1].name.as_deref(), Some("Română"));
    }

    fn timed_trak(id: u32, scale: u32, played: &[i32]) -> Vec<u8> {
        let mut head = vec![0u8; 12];
        head.extend_from_slice(&scale.to_be_bytes());
        head.extend_from_slice(&[0; 8]);
        let mdia = bx(b"mdia", &bx(b"mdhd", &head));
        let mut elst = vec![0u8; 4];
        elst.extend_from_slice(&(played.len() as u32).to_be_bytes());
        for p in played {
            elst.extend_from_slice(&1000u32.to_be_bytes());
            elst.extend_from_slice(&p.to_be_bytes());
            elst.extend_from_slice(&[0, 1, 0, 0]);
        }
        let edts = bx(b"edts", &bx(b"elst", &elst));
        bx(b"trak", &[tkhd(id), edts, mdia].concat())
    }

    #[test]
    fn the_encoders_delay_is_read_for_the_track_asked_for() {
        let moov = [
            timed_trak(1, 90_000, &[3003]),
            timed_trak(2, 48_000, &[-1, 1024]),
        ]
        .concat();
        assert_eq!(delay_in(&moov, 2), Some(1024.0 / 48_000.0));
        assert_eq!(delay_in(&moov, 1), Some(3003.0 / 90_000.0));
        assert_eq!(delay_in(&moov, 3), None);
    }

    #[test]
    fn the_delay_in_a_comment_counts_when_the_track_names_none() {
        let mut comment = b"iTunSMPB\0\0\0\x20data\0\0\0\x01\0\0\0\0".to_vec();
        comment.extend_from_slice(b" 00000000 00000840 000001CA 00000000003F31F6");
        let moov = [timed_trak(1, 44_100, &[0]), comment.clone()].concat();
        assert_eq!(delay_comment(&moov), Some(2112));
        let udta = bx(b"udta", &comment);
        let moov = [timed_trak(1, 44_100, &[0]), udta].concat();
        assert_eq!(delay_in(&moov, 1), Some(2112.0 / 44_100.0));
    }

    #[test]
    fn damaged_boxes_do_not_panic() {
        let whole = timed_trak(1, 48_000, &[1024]);
        for n in 0..whole.len() {
            let _ = delay_in(&whole[..n], 1);
        }
        let mut moov = trak(1, "eng", b"x\0");
        moov.truncate(moov.len() - 5);
        let _ = parse_moov(&moov);
        let _ = parse_moov(&[0, 0, 0, 1, b't', b'r', b'a', b'k']);
        let _ = parse_moov(&[]);
    }
}
