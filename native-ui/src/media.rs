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

/// Writes an export as a 32-bit float stereo WAV file. A session is mixed a second at a time as
/// it is written, so a long one needs no big buffer.
pub fn write_wav(req: &crate::shell::ExportRequest) -> Result<(), String> {
    use crate::shell::ExportWhat;
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: req.rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(&req.path, spec).map_err(|e| e.to_string())?;
    match &req.what {
        ExportWhat::Audio(pcm) => {
            for s in pcm.iter() {
                w.write_sample(*s).map_err(|e| e.to_string())?;
            }
        }
        ExportWhat::Mix(sources) => {
            let end = crate::sound::end_frame(sources);
            let chunk = u64::from(req.rate.max(1));
            let mut buf = vec![0.0f32; chunk as usize * 2];
            let mut at = 0;
            while at < end {
                let frames = chunk.min(end - at) as usize;
                let buf = &mut buf[..frames * 2];
                buf.fill(0.0);
                crate::sound::mix_into(sources, at, buf);
                for s in buf.iter() {
                    w.write_sample(s.clamp(-1.0, 1.0))
                        .map_err(|e| e.to_string())?;
                }
                at += frames as u64;
            }
        }
    }
    w.finalize().map_err(|e| e.to_string())
}
