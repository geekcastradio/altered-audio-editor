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
    wave_data_stream(path, None)
}

/// Like `wave_data`, for one audio stream of a file that has several.
pub fn wave_data_stream(path: &Path, stream: Option<u32>) -> Result<WaveData, String> {
    wave_data_told(path, stream, |_| true)
}

/// The same, with the share that is read told to `progress`, which gives false to stop.
pub fn wave_data_told(
    path: &Path,
    stream: Option<u32>,
    progress: impl FnMut(f64) -> bool,
) -> Result<WaveData, String> {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    crate::peaks::with_levels_told(path, stream, progress, |summary, levels| WaveData {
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

/// A file's peaks and, with a rate, its sound at that rate. Both are read at the same time, each on
/// its own thread. `told` hears how much of the two is done, from 0 to 1.
pub fn wave_and_sound(
    path: &Path,
    stream: Option<u32>,
    rate: Option<u32>,
    told: impl Fn(f64),
) -> Result<(WaveData, Option<crate::audio::Audio>), String> {
    let (tx, rx) = std::sync::mpsc::channel::<(usize, f64)>();
    std::thread::scope(|s| {
        let of_wave = tx.clone();
        let wave = s.spawn(move || {
            wave_data_told(path, stream, |v| {
                let _ = of_wave.send((0, v));
                true
            })
        });
        let sound = rate.map(|r| {
            s.spawn(move || {
                crate::sound::decode_told(path, r, stream, |v| {
                    let _ = tx.send((1, v));
                })
            })
        });
        // Ends when both threads have let go of their side.
        let mut done = [0.0, if rate.is_some() { 0.0 } else { 1.0 }];
        for (which, v) in rx {
            done[which] = v;
            told((done[0] + done[1]) / 2.0);
        }
        let stopped = |_| "The file could not be read.".to_string();
        let wave = wave.join().map_err(stopped).and_then(|w| w);
        let sound = sound.map(|s| s.join().map_err(stopped).and_then(|p| p));
        let sound = sound.and_then(|p| {
            p.map_err(|e| eprintln!("Could not play {}: {e}", path.display()))
                .ok()
        });
        Ok((wave?, sound))
    })
}

/// The audio streams of a file beyond the one it plays by default: the other languages or
/// microphones of a video. Each comes with the name to show for it
/// and its size.
pub fn other_streams(path: &Path) -> Vec<(u32, String, (u32, u16, u64))> {
    let streams = crate::codecs::audio_streams(path).unwrap_or_default();
    if streams.len() < 2 {
        return Vec::new();
    }
    let default = streams.iter().position(|s| s.is_default).unwrap_or(0);
    streams
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != default)
        .filter_map(|(_, s)| {
            let i = crate::codecs::probe_stream(path, Some(s.id)).ok()?;
            Some((s.id, s.label(), (i.sample_rate, i.channels, i.length)))
        })
        .collect()
}

/// Writes an export in the format its file extension says (wav, flac, mp3, m4a, aiff, caf or
/// aac), with the app's own writers: WAV as 32-bit float, FLAC, AIFF and CAF at 24 bits, MP3 at
/// 192 kbps. A session is mixed a second at a time as it is written, so a long one needs no
/// big buffer.
/// Writes the file. Gives the highest sample before it was held to full scale: above 1.0 the
/// mix clipped.
pub fn write_export(req: &crate::shell::ExportRequest) -> Result<f32, String> {
    write_as(req, None, None)
}

/// The same at another sample rate and channel count: those of the file it takes the place of.
pub fn write_like(
    req: &crate::shell::ExportRequest,
    rate: u32,
    channels: u16,
) -> Result<f32, String> {
    write_as(req, Some(rate), Some(channels.clamp(1, 2)))
}

fn write_as(
    req: &crate::shell::ExportRequest,
    sample_rate: Option<u32>,
    channels: Option<u16>,
) -> Result<f32, String> {
    use crate::export::encode::{FormatKind, OutputFormat, Writer};
    use crate::shell::ExportWhat;
    let kind = req
        .path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(FormatKind::from_extension)
        .ok_or("this file type is not one the window writes")?;
    let fmt = OutputFormat {
        kind,
        bit_depth: match kind {
            FormatKind::Wav => Some(32),
            FormatKind::Flac | FormatKind::Aiff | FormatKind::Caf => Some(24),
            _ => None,
        },
        sample_rate,
        channels,
        ..OutputFormat::default()
    };
    let resolved = fmt.resolve(req.rate, 2, 32).map_err(|e| e.to_string())?;
    let mut w = Writer::create(&req.path, &resolved, req.rate, 2).map_err(|e| e.to_string())?;
    let mut peak = 0.0f32;
    match &req.what {
        ExportWhat::Audio(audio) => {
            let total = audio.frames();
            let step = u64::from(req.rate.max(1));
            let mut block = vec![0.0f32; step as usize * 2];
            let mut at = 0;
            while at < total {
                let n = step.min(total - at) as usize;
                audio.read(at, &mut block[..n * 2]);
                if fmt.bit_depth != Some(32) {
                    for s in block[..n * 2].iter_mut() {
                        peak = peak.max(s.abs());
                        *s = s.clamp(-1.0, 1.0);
                    }
                }
                w.write(&block[..n * 2]).map_err(|e| e.to_string())?;
                at += n as u64;
            }
        }
        ExportWhat::Mix(sources) => {
            let end = crate::sound::end_frame(sources);
            let chunk = u64::from(req.rate.max(1));
            let mut buf = vec![0.0f32; chunk as usize * 2];
            let mut read = Vec::new();
            let mut at = 0;
            while at < end {
                let frames = chunk.min(end - at) as usize;
                let buf = &mut buf[..frames * 2];
                buf.fill(0.0);
                crate::sound::mix_into(sources, at, buf, &mut read, false);
                for s in buf.iter_mut() {
                    peak = peak.max(s.abs());
                    *s = s.clamp(-1.0, 1.0);
                }
                w.write(buf).map_err(|e| e.to_string())?;
                at += frames as u64;
            }
        }
    }
    w.finish().map_err(|e| e.to_string())?;
    // A WAV keeps its markers inside the file, as cue points.
    if kind == FormatKind::Wav && !req.cues.is_empty() {
        let cues: Vec<crate::codecs::cue::Cue> = req
            .cues
            .iter()
            .map(|(position, length, label)| crate::codecs::cue::Cue {
                position: *position,
                length: *length,
                label: label.clone(),
            })
            .collect();
        crate::codecs::cue::write_cues(&req.path, &cues)
            .map_err(|e| format!("Could not save the markers: {e}"))?;
    }
    Ok(peak)
}

/// What the status line says once a file is written: the web view's clipping warning.
pub fn export_note(path: &std::path::Path, peak: f32) -> String {
    let mut note = format!("Saved {}", path.display());
    if peak > 1.0 {
        note.push_str(&format!(
            ". It clipped (peak +{:.1} dB); turn it down and export again.",
            20.0 * peak.log10()
        ));
    }
    note
}

/// The audio files directly in `dir` (not in subfolders), in name order.
pub fn audio_files_in(dir: &Path) -> Vec<std::path::PathBuf> {
    const TYPES: [&str; 10] = [
        "wav", "mp3", "flac", "m4a", "aac", "ogg", "opus", "aif", "aiff", "caf",
    ];
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| TYPES.iter().any(|t| e.eq_ignore_ascii_case(t)))
        })
        .collect();
    files.sort();
    files
}
