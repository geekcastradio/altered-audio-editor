// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Telling what a file is from its first bytes, not its name. A renamed or extensionless file
//! still opens when the header says it is something the app can read.

use std::io::Read;
use std::path::Path;

/// What the header says a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sniffed {
    /// A container the app's own decoder reads (WAV, AIFF, FLAC, Ogg, MP3, AAC, MP4/MOV, MKV).
    Audio,
    /// AVI or ASF/WMV: the system decodes the sound (Windows).
    Convert,
}

impl Sniffed {
    pub fn name(self) -> &'static str {
        match self {
            Sniffed::Audio => "audio",
            Sniffed::Convert => "convert",
        }
    }
}

/// The kind of a file whose first bytes are `b`, if the app can open it.
pub fn sniff_bytes(b: &[u8]) -> Option<Sniffed> {
    let starts = |s: &[u8]| b.starts_with(s);
    // RIFF family: WAVE and AVI sit at offset 8.
    if starts(b"RIFF") && b.len() >= 12 {
        return match &b[8..12] {
            b"WAVE" => Some(Sniffed::Audio),
            b"AVI " => Some(Sniffed::Convert),
            _ => None,
        };
    }
    if starts(b"RF64") && b.len() >= 12 && &b[8..12] == b"WAVE" {
        return Some(Sniffed::Audio);
    }
    // Wave64: the RIFF GUID.
    if starts(&[0x72, 0x69, 0x66, 0x66, 0x2E, 0x91, 0xCF, 0x11]) {
        return Some(Sniffed::Audio);
    }
    if starts(b"FORM") && b.len() >= 12 && (&b[8..12] == b"AIFF" || &b[8..12] == b"AIFC") {
        return Some(Sniffed::Audio);
    }
    // Core Audio Format.
    if starts(b"caff") {
        return Some(Sniffed::Audio);
    }
    if starts(b"fLaC") || starts(b"OggS") || starts(b"ID3") {
        return Some(Sniffed::Audio);
    }
    // MP4, MOV, M4A: a "ftyp" box right after its size.
    if b.len() >= 8 && &b[4..8] == b"ftyp" {
        return Some(Sniffed::Audio);
    }
    // Matroska and WebM: the EBML header.
    if starts(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return Some(Sniffed::Audio);
    }
    // ASF (WMV, WMA): its header object GUID.
    if starts(&[
        0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE,
        0x6C,
    ]) {
        return Some(Sniffed::Convert);
    }
    // Bare MP3 or ADTS AAC: an 11-bit frame sync.
    if b.len() >= 2 && b[0] == 0xFF && b[1] & 0xE0 == 0xE0 {
        return Some(Sniffed::Audio);
    }
    None
}

/// Reads the first bytes of `path` and sniffs them. None when unreadable or not recognised.
pub fn sniff(path: &Path) -> Option<Sniffed> {
    let mut f = std::fs::File::open(path).ok()?;
    if !f.metadata().ok()?.is_file() {
        return None;
    }
    let mut buf = [0u8; 16];
    let n = f.read(&mut buf).ok()?;
    sniff_bytes(&buf[..n])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_headers_are_recognised() {
        assert_eq!(sniff_bytes(b"RIFF\x24\0\0\0WAVEfmt "), Some(Sniffed::Audio));
        assert_eq!(
            sniff_bytes(b"RIFF\x24\0\0\0AVI LIST"),
            Some(Sniffed::Convert)
        );
        assert_eq!(sniff_bytes(b"RIFF\x24\0\0\0WEBPVP8 "), None);
        assert_eq!(sniff_bytes(b"FORM\0\0\0\0AIFFCOMM"), Some(Sniffed::Audio));
        assert_eq!(sniff_bytes(b"fLaC\0\0\0\x22"), Some(Sniffed::Audio));
        assert_eq!(sniff_bytes(b"caff\0\x01\0\0"), Some(Sniffed::Audio));
        assert_eq!(sniff_bytes(b"OggS\0\x02"), Some(Sniffed::Audio));
        assert_eq!(sniff_bytes(b"ID3\x03\0\0"), Some(Sniffed::Audio));
        assert_eq!(sniff_bytes(b"\0\0\0\x20ftypmp42"), Some(Sniffed::Audio));
        assert_eq!(sniff_bytes(b"\0\0\0\x14ftypqt  "), Some(Sniffed::Audio));
        assert_eq!(
            sniff_bytes(&[0x1A, 0x45, 0xDF, 0xA3, 0x9F]),
            Some(Sniffed::Audio)
        );
        assert_eq!(sniff_bytes(&[0xFF, 0xFB, 0x90, 0x00]), Some(Sniffed::Audio));
        assert_eq!(
            sniff_bytes(&[
                0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62,
                0xCE, 0x6C
            ]),
            Some(Sniffed::Convert)
        );
    }

    #[test]
    fn other_files_are_not_recognised() {
        assert_eq!(sniff_bytes(b""), None);
        assert_eq!(sniff_bytes(b"hello world, this is text"), None);
        assert_eq!(sniff_bytes(b"{\"schema_version\":1}"), None);
        assert_eq!(sniff_bytes(b"\xFF"), None);
    }

    #[test]
    fn a_missing_file_is_not_recognised() {
        assert_eq!(sniff(Path::new("/no/such/file.bin")), None);
    }
}
