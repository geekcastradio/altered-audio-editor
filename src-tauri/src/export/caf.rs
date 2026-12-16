// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! CAF output: whole-number PCM at 16 or 24 bits, little-endian samples. The
//! layout is the public Apple Core Audio Format description: a file header
//! (`caff`, version 1), a `desc` chunk saying what the audio is, and one `data`
//! chunk. All sizes are eight bytes, so a file has no practical size limit.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

/// Where the `data` chunk's size field sits: after the file header (8) and the `desc` chunk (12 + 32), then the chunk type (4).
const SIZE_AT: u64 = 8 + 12 + 32 + 4;

pub struct CafWriter {
    out: BufWriter<File>,
    bytes: u64,
    frame: u64,
}

fn header(channels: u16, rate: u32, bits: u16, data_bytes: u64) -> Vec<u8> {
    let mut h = Vec::with_capacity(68);
    h.extend_from_slice(b"caff");
    h.extend_from_slice(&1u16.to_be_bytes());
    h.extend_from_slice(&0u16.to_be_bytes());
    h.extend_from_slice(b"desc");
    h.extend_from_slice(&32i64.to_be_bytes());
    h.extend_from_slice(&f64::from(rate).to_be_bytes());
    h.extend_from_slice(b"lpcm");
    // Bit 1 set: the samples are little-endian.
    h.extend_from_slice(&2u32.to_be_bytes());
    let frame = u32::from(channels) * u32::from(bits / 8);
    h.extend_from_slice(&frame.to_be_bytes());
    h.extend_from_slice(&1u32.to_be_bytes());
    h.extend_from_slice(&u32::from(channels).to_be_bytes());
    h.extend_from_slice(&u32::from(bits).to_be_bytes());
    h.extend_from_slice(b"data");
    // The size counts the four-byte edit count that follows.
    h.extend_from_slice(&((data_bytes + 4) as i64).to_be_bytes());
    h.extend_from_slice(&0u32.to_be_bytes());
    h
}

impl CafWriter {
    pub fn create(path: &Path, channels: u16, rate: u32, bits: u16) -> std::io::Result<Self> {
        if bits != 16 && bits != 24 {
            return Err(std::io::Error::other("CAF is written at 16 or 24 bits."));
        }
        let mut out = BufWriter::new(File::create(path)?);
        out.write_all(&header(channels, rate, bits, 0))?;
        Ok(Self {
            out,
            bytes: 0,
            frame: u64::from(channels) * u64::from(bits / 8),
        })
    }

    pub fn put_i16(&mut self, v: i16) -> std::io::Result<()> {
        self.bytes += 2;
        self.out.write_all(&v.to_le_bytes())
    }

    /// A 24-bit sample held in an i32.
    pub fn put_i24(&mut self, v: i32) -> std::io::Result<()> {
        self.bytes += 3;
        self.out.write_all(&v.to_le_bytes()[..3])
    }

    /// Writes the data size and closes the file. Returns the frames written.
    pub fn finish(mut self) -> std::io::Result<u64> {
        self.out.flush()?;
        let mut f = self.out.into_inner().map_err(|e| e.into_error())?;
        f.seek(SeekFrom::Start(SIZE_AT))?;
        f.write_all(&((self.bytes + 4) as i64).to_be_bytes())?;
        f.flush()?;
        Ok(self.bytes / self.frame.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_the_chunks_sizes_and_little_endian_samples() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.caf");
        let mut w = CafWriter::create(&p, 2, 48_000, 16).unwrap();
        for v in [1i16, -2, 256, -32768] {
            w.put_i16(v).unwrap();
        }
        assert_eq!(w.finish().unwrap(), 2);
        let b = std::fs::read(&p).unwrap();
        assert_eq!(&b[..4], b"caff");
        assert_eq!(&b[8..12], b"desc");
        assert_eq!(f64::from_be_bytes(b[20..28].try_into().unwrap()), 48_000.0);
        assert_eq!(&b[28..32], b"lpcm");
        assert_eq!(&b[52..56], b"data");
        assert_eq!(i64::from_be_bytes(b[56..64].try_into().unwrap()), 8 + 4);
        assert_eq!(&b[68..], &[1, 0, 0xFE, 0xFF, 0, 1, 0, 0x80]);
    }

    #[test]
    fn other_depths_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert!(CafWriter::create(&dir.path().join("c.caf"), 1, 44_100, 8).is_err());
    }
}
