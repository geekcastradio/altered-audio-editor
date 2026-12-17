// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! SoundFont 2 files, read through ArtCraft's `craft-sf2` (MIT OR Apache-2.0, pinned in
//! `Cargo.toml`). Our own types stand between the rest of the program and that crate, so it can
//! be swapped without touching callers. This reads and describes a font; nothing plays it yet
//! (a MIDI track without a VST3 instrument needs a sampler, which is not built).

use std::path::Path;

/// A font is refused above this size, before it is read.
pub const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// One preset as the program lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetInfo {
    pub name: String,
    pub bank: u16,
    pub program: u16,
    /// Key and velocity zones that can sound.
    pub regions: usize,
}

/// What a SoundFont file holds.
#[derive(Debug, Clone, PartialEq)]
pub struct FontInfo {
    pub name: String,
    /// Sample frames in the pool, all presets together.
    pub sample_frames: usize,
    pub presets: Vec<PresetInfo>,
}

/// Reads a SoundFont from bytes and describes it.
pub fn describe_bytes(bytes: &[u8]) -> Result<FontInfo, String> {
    let font = craft_sf2::read(bytes).map_err(|e| e.to_string())?;
    let mut presets: Vec<PresetInfo> = font
        .presets
        .iter()
        .map(|p| PresetInfo {
            name: p.name.clone(),
            bank: p.bank,
            program: p.program,
            regions: p.regions.len(),
        })
        .collect();
    presets.sort_by_key(|p| (p.bank, p.program));
    Ok(FontInfo {
        name: font.name.clone(),
        sample_frames: font.pool.len(),
        presets,
    })
}

/// Reads a SoundFont file and describes it.
pub fn describe_file(path: &Path) -> Result<FontInfo, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err("The SoundFont is larger than 512 MB.".into());
    }
    describe_bytes(&std::fs::read(path).map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_sf2::fixture::{build, Sample};

    fn tiny() -> Vec<u8> {
        let sample = Sample {
            data: (0..400).map(|i| ((i % 40) as i16 - 20) * 500).collect(),
            rate: 22_050,
            pitch: 60,
            gens: vec![],
        };
        build(&[sample], &[], 2)
    }

    #[test]
    fn describes_a_real_font_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tiny.sf2");
        std::fs::write(&path, tiny()).unwrap();
        let info = describe_file(&path).unwrap();
        assert_eq!(info.name, "Tiny");
        assert_eq!(info.presets.len(), 1);
        assert_eq!(info.presets[0].name, "Test");
        assert_eq!((info.presets[0].bank, info.presets[0].program), (0, 5));
        assert!(info.presets[0].regions >= 1);
        assert!(info.sample_frames >= 400);
    }

    #[test]
    fn refuses_what_is_not_a_font() {
        assert!(describe_bytes(b"RIFF....nope").is_err());
        assert!(describe_bytes(&[]).is_err());
        let mut cut = tiny();
        cut.truncate(cut.len() / 2);
        assert!(describe_bytes(&cut).is_err());
    }
}
