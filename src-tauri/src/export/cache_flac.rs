// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Shrinking working files. A recording or an untitled file in the cache is a WAV
//! that can run to gigabytes. When the session is saved, each is written again as
//! FLAC, read back and compared with the WAV sample by sample, and only then
//! offered to the session as its new file. The WAV is never touched here.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use super::convert::convert_file;
use super::encode::{FormatKind, OutputFormat};
use crate::codecs::{probe, AudioReader};

/// Most channels FLAC carries.
const MAX_CHANNELS: u16 = 8;

/// Why a file was left as it is.
#[derive(Debug, PartialEq, Eq)]
pub enum Skip {
    /// Not a WAV, or a FLAC with that name is already there.
    NotApplicable,
    /// The WAV carries cue markers, which FLAC would drop.
    HasMarkers,
    /// The check found a difference, or the file could not be read or written.
    Failed(String),
}

/// The bit depth FLAC will hold for a source of `bits`: 16, or 24 for anything deeper
/// (float included, whose 24-bit mantissa 24-bit audio fits exactly).
fn target_bits(bits: Option<u32>) -> u16 {
    match bits {
        Some(b) if b <= 16 => 16,
        _ => 24,
    }
}

/// True when a RIFF WAV has a `cue ` chunk. Walks the chunk headers only, so a file of
/// any length costs a few reads. Files that are not plain RIFF (RF64, Wave64) count as
/// having one, so they are left alone.
fn has_cue_chunk(path: &Path) -> std::io::Result<bool> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let mut head = [0u8; 12];
    f.read_exact(&mut head)?;
    if &head[..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return Ok(true);
    }
    let mut hdr = [0u8; 8];
    while f.read_exact(&mut hdr).is_ok() {
        if &hdr[..4] == b"cue " {
            return Ok(true);
        }
        let len = u64::from(u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]));
        // Chunks are padded to an even length.
        f.seek(SeekFrom::Current((len + (len & 1)) as i64))?;
    }
    Ok(false)
}

/// Writes `src` as a FLAC beside it and checks it. Returns the FLAC's path. On any
/// problem the new file is removed and the reason returned; `src` is never changed.
pub fn compress(src: &Path) -> Result<PathBuf, Skip> {
    let is_wav = src
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
    let dest = src.with_extension("flac");
    if !is_wav || dest.exists() {
        return Err(Skip::NotApplicable);
    }
    match has_cue_chunk(src) {
        Ok(false) => {}
        Ok(true) => return Err(Skip::HasMarkers),
        Err(e) => return Err(Skip::Failed(e.to_string())),
    }
    let info = probe(src).map_err(|e| Skip::Failed(e.to_string()))?;
    if info.channels == 0 || info.channels > MAX_CHANNELS || info.length == 0 {
        return Err(Skip::NotApplicable);
    }
    let bits = target_bits(info.bit_depth);
    let fmt = OutputFormat {
        kind: FormatKind::Flac,
        bit_depth: Some(bits),
        // Round to the nearest step; noise would make the check meaningless.
        dither: false,
        ..OutputFormat::default()
    };
    let cancel = AtomicBool::new(false);
    convert_file(src, &dest, &fmt, false, &cancel, |_, _| {}).map_err(Skip::Failed)?;
    match same_audio(src, &dest, info.channels as usize, bits) {
        Ok(true) => Ok(dest),
        Ok(false) => {
            let _ = std::fs::remove_file(&dest);
            Err(Skip::Failed("The FLAC did not match the original.".into()))
        }
        Err(e) => {
            let _ = std::fs::remove_file(&dest);
            Err(Skip::Failed(e))
        }
    }
}

/// True when both files hold the same audio to within one step of `bits`.
fn same_audio(a: &Path, b: &Path, channels: usize, bits: u16) -> Result<bool, String> {
    // Rounding to the nearest step moves a sample by at most half a step; allow a whole one.
    let tolerance = 1.0 / f64::from(1u32 << (bits - 1));
    let mut ra = AudioReader::open(a, channels, None).map_err(|e| e.to_string())?;
    let mut rb = AudioReader::open(b, channels, None).map_err(|e| e.to_string())?;
    let (mut xa, mut xb): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    let (mut da, mut db) = (false, false);
    loop {
        if xa.len() < 1 << 16 && !da {
            da = !ra.read_into(&mut xa).map_err(|e| e.to_string())?;
        }
        if xb.len() < 1 << 16 && !db {
            db = !rb.read_into(&mut xb).map_err(|e| e.to_string())?;
        }
        let n = xa.len().min(xb.len());
        if xa[..n]
            .iter()
            .zip(&xb[..n])
            .any(|(p, q)| f64::from((p - q).abs()) > tolerance)
        {
            return Ok(false);
        }
        xa.drain(..n);
        xb.drain(..n);
        if da && db {
            return Ok(xa.is_empty() && xb.is_empty());
        }
        if (da && xa.is_empty() && !xb.is_empty()) || (db && xb.is_empty() && !xa.is_empty()) {
            return Ok(false);
        }
    }
}

/// One working file that was shrunk: the session should use `to` from now on.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Compressed {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// Files this young may still be written to, so they are left for the next save.
const MIN_AGE_SECS: u64 = 10;

/// Shrinks those of `paths` that are in the Recordings or Untitled folder of the cache at
/// `root`, are not in `busy`, and have settled. Returns the pairs that worked.
pub fn compress_files(
    root: &Path,
    paths: &[PathBuf],
    busy: &std::collections::HashSet<PathBuf>,
) -> Vec<Compressed> {
    use crate::cache_clean::key;
    let homes: Vec<PathBuf> = ["untitled", "recordings"]
        .iter()
        .map(|f| key(&root.join(f)))
        .collect();
    let min_age = std::time::Duration::from_secs(MIN_AGE_SECS);
    let mut done = Vec::new();
    for p in paths {
        let k = key(p);
        let ours = homes.iter().any(|h| k.starts_with(h));
        let settled = std::fs::metadata(&k)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|a| a >= min_age);
        if !ours || !settled || busy.contains(&k) {
            continue;
        }
        match compress(&k) {
            // Named like the path the session already uses (not the canonical form, which
            // on Windows has a \\?\ prefix).
            Ok(_) => done.push(Compressed {
                from: p.clone(),
                to: p.with_extension("flac"),
            }),
            Err(Skip::Failed(e)) => {
                eprintln!("cache compress skipped {}: {e}", p.display());
            }
            Err(_) => {}
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bits: u16, float: bool, frames: usize, channels: u16, gain: f32) {
        let spec = hound::WavSpec {
            channels,
            sample_rate: 48_000,
            bits_per_sample: bits,
            sample_format: if float {
                hound::SampleFormat::Float
            } else {
                hound::SampleFormat::Int
            },
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..frames {
            let t = i as f32 / 48_000.0;
            for c in 0..channels {
                let v = (t * 440.0 * (c + 1) as f32 * std::f32::consts::TAU).sin() * 0.5 * gain;
                if float {
                    w.write_sample(v).unwrap();
                } else {
                    w.write_sample((v * (1 << (bits - 1)) as f32) as i32)
                        .unwrap();
                }
            }
        }
        w.finalize().unwrap();
    }

    #[test]
    fn a_float_recording_becomes_a_smaller_flac_that_matches() {
        let d = tempfile::tempdir().unwrap();
        let wav = d.path().join("take.wav");
        write(&wav, 32, true, 96_000, 2, 1.0);
        let flac = compress(&wav).unwrap();
        assert_eq!(flac, d.path().join("take.flac"));
        assert!(wav.exists(), "the WAV is left for the caller");
        let (a, b) = (
            std::fs::metadata(&wav).unwrap().len(),
            std::fs::metadata(&flac).unwrap().len(),
        );
        assert!(b < a / 2, "{b} should be well under {a}");
        assert!(same_audio(&wav, &flac, 2, 24).unwrap());
    }

    #[test]
    fn sixteen_bit_files_stay_sixteen_bit_and_exact() {
        let d = tempfile::tempdir().unwrap();
        let wav = d.path().join("a.wav");
        write(&wav, 16, false, 48_000, 1, 1.0);
        let flac = compress(&wav).unwrap();
        assert_eq!(probe(&flac).unwrap().bit_depth, Some(16));
        assert!(same_audio(&wav, &flac, 1, 16).unwrap());
    }

    #[test]
    fn audio_over_full_scale_is_left_as_a_wav() {
        let d = tempfile::tempdir().unwrap();
        let wav = d.path().join("hot.wav");
        write(&wav, 32, true, 48_000, 1, 3.0);
        assert!(matches!(compress(&wav), Err(Skip::Failed(_))));
        assert!(!d.path().join("hot.flac").exists(), "no half result left");
        assert!(wav.exists());
    }

    #[test]
    fn files_that_are_not_wavs_or_already_have_a_flac_are_skipped() {
        let d = tempfile::tempdir().unwrap();
        let wav = d.path().join("a.wav");
        write(&wav, 16, false, 4_800, 1, 1.0);
        std::fs::write(d.path().join("a.flac"), b"x").unwrap();
        assert_eq!(compress(&wav), Err(Skip::NotApplicable));
        assert_eq!(compress(&d.path().join("b.mp3")), Err(Skip::NotApplicable));
    }

    #[test]
    fn a_wav_with_markers_is_left_alone() {
        let d = tempfile::tempdir().unwrap();
        let wav = d.path().join("m.wav");
        write(&wav, 16, false, 48_000, 1, 1.0);
        crate::codecs::cue::write_cues(
            &wav,
            &[crate::codecs::cue::Cue {
                position: 100,
                length: 0,
                label: "x".into(),
            }],
        )
        .unwrap();
        assert_eq!(compress(&wav), Err(Skip::HasMarkers));
    }
}
