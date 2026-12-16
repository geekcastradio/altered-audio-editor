// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! AIFF output: big-endian whole-number PCM at 16 or 24 bits. The format
//! stores every size in four bytes, so a file stops at about 4 GB; past that
//! the writer reports an error and the caller offers WAV (which goes on as RF64).
//! The layout is the public Apple AIFF 1.3 description: a FORM chunk holding a
//! COMM chunk (channels, frames, bits, rate as an 80-bit float) and an SSND chunk.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

/// The most data bytes a file can hold: the FORM size is four bytes and the headers and a pad byte come out of it.
const MAX_DATA: u64 = u32::MAX as u64 - 64;

pub struct AiffWriter {
    out: BufWriter<File>,
    channels: u16,
    bits: u16,
    rate: u32,
    bytes: u64,
}

/// A whole sample rate as the 10-byte IEEE extended float AIFF uses.
pub fn extended(rate: u32) -> [u8; 10] {
    let mut b = [0u8; 10];
    if rate == 0 {
        return b;
    }
    let top = 31 - rate.leading_zeros();
    let exp = 16_383 + top as u16;
    let mant = u64::from(rate) << (63 - top);
    b[..2].copy_from_slice(&exp.to_be_bytes());
    b[2..].copy_from_slice(&mant.to_be_bytes());
    b
}

fn header(channels: u16, rate: u32, bits: u16, frames: u32, data_bytes: u32) -> Vec<u8> {
    let pad = (data_bytes & 1) as u32;
    let ssnd = data_bytes + 8;
    let form = 4 + (8 + 18) + (8 + ssnd) + pad;
    let mut h = Vec::with_capacity(54);
    h.extend_from_slice(b"FORM");
    h.extend_from_slice(&form.to_be_bytes());
    h.extend_from_slice(b"AIFF");
    h.extend_from_slice(b"COMM");
    h.extend_from_slice(&18u32.to_be_bytes());
    h.extend_from_slice(&channels.to_be_bytes());
    h.extend_from_slice(&frames.to_be_bytes());
    h.extend_from_slice(&bits.to_be_bytes());
    h.extend_from_slice(&extended(rate));
    h.extend_from_slice(b"SSND");
    h.extend_from_slice(&ssnd.to_be_bytes());
    h.extend_from_slice(&0u32.to_be_bytes());
    h.extend_from_slice(&0u32.to_be_bytes());
    h
}

impl AiffWriter {
    pub fn create(path: &Path, channels: u16, rate: u32, bits: u16) -> std::io::Result<Self> {
        if bits != 16 && bits != 24 {
            return Err(std::io::Error::other("AIFF is written at 16 or 24 bits."));
        }
        let mut out = BufWriter::new(File::create(path)?);
        out.write_all(&header(channels, rate, bits, 0, 0))?;
        Ok(Self {
            out,
            channels,
            bits,
            rate,
            bytes: 0,
        })
    }

    fn put(&mut self, b: &[u8]) -> std::io::Result<()> {
        self.bytes += b.len() as u64;
        if self.bytes > MAX_DATA {
            return Err(std::io::Error::other(
                "An AIFF file can't hold more than 4 GB. Save as WAV for a longer file.",
            ));
        }
        self.out.write_all(b)
    }

    pub fn put_i16(&mut self, v: i16) -> std::io::Result<()> {
        self.put(&v.to_be_bytes())
    }

    /// A 24-bit sample held in an i32.
    pub fn put_i24(&mut self, v: i32) -> std::io::Result<()> {
        self.put(&v.to_be_bytes()[1..])
    }

    /// Writes the sizes and closes the file. Returns the frames written.
    pub fn finish(mut self) -> std::io::Result<u64> {
        if self.bytes & 1 == 1 {
            self.out.write_all(&[0])?;
        }
        self.out.flush()?;
        let frame = u64::from(self.channels) * u64::from(self.bits / 8);
        let frames = self.bytes / frame.max(1);
        let mut f = self.out.into_inner().map_err(|e| e.into_error())?;
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&header(
            self.channels,
            self.rate,
            self.bits,
            frames as u32,
            self.bytes as u32,
        ))?;
        f.flush()?;
        Ok(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_an_80_bit_float() {
        // 44100 Hz is the well-known 400E AC44 0000 0000 0000.
        assert_eq!(extended(44_100), [0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]);
        assert_eq!(extended(48_000), [0x40, 0x0E, 0xBB, 0x80, 0, 0, 0, 0, 0, 0]);
        assert_eq!(extended(8_000)[..4], [0x40, 0x0B, 0xFA, 0x00]);
    }

    #[test]
    fn a_file_has_the_sizes_and_big_endian_samples() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.aiff");
        let mut w = AiffWriter::create(&p, 2, 44_100, 16).unwrap();
        for v in [1i16, -2, 256, -32768] {
            w.put_i16(v).unwrap();
        }
        assert_eq!(w.finish().unwrap(), 2);
        let b = std::fs::read(&p).unwrap();
        assert_eq!(&b[..4], b"FORM");
        assert_eq!(
            u32::from_be_bytes(b[4..8].try_into().unwrap()) as usize,
            b.len() - 8
        );
        assert_eq!(&b[8..12], b"AIFF");
        assert_eq!(&b[12..16], b"COMM");
        assert_eq!(u16::from_be_bytes(b[20..22].try_into().unwrap()), 2);
        assert_eq!(u32::from_be_bytes(b[22..26].try_into().unwrap()), 2);
        assert_eq!(&b[38..42], b"SSND");
        assert_eq!(&b[54..], &[0, 1, 0xFF, 0xFE, 1, 0, 0x80, 0]);
    }

    #[test]
    fn a_24_bit_mono_file_with_an_odd_byte_count_is_padded() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("b.aiff");
        let mut w = AiffWriter::create(&p, 1, 48_000, 24).unwrap();
        w.put_i24(0x123456).unwrap();
        assert_eq!(w.finish().unwrap(), 1);
        let b = std::fs::read(&p).unwrap();
        assert_eq!(&b[54..57], &[0x12, 0x34, 0x56]);
        assert_eq!(b.len() % 2, 0);
        assert_eq!(
            u32::from_be_bytes(b[4..8].try_into().unwrap()) as usize,
            b.len() - 8
        );
    }

    #[test]
    fn other_depths_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert!(AiffWriter::create(&dir.path().join("c.aiff"), 1, 44_100, 8).is_err());
    }
}
