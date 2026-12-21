// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Opens an audio file with the app's own decoder and peak builder and returns what the Waveform
//! editor draws from: the peak levels. The decoder and builder are the app's source files,
//! included by `lib.rs`, so a file is read and summarised exactly as the app does.

use crate::waveform::WaveData;
use std::path::Path;

/// The peaks of the audio file at `path`. Builds them first (the file is read once).
pub fn wave_data(path: &Path) -> Result<WaveData, String> {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    crate::peaks::with_levels(path, None, |summary, levels| WaveData {
        name,
        rate: summary.sample_rate,
        channels: usize::from(summary.channels),
        length: summary.length,
        levels: summary
            .levels
            .iter()
            .zip(levels)
            .map(|(info, data)| (info.block, data.clone()))
            .collect(),
    })
    .map_err(|e| format!("{}: {e}", path.display()))
}
