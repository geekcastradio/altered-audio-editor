// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Effects > Generate: writes a tone or noise as a new WAV file that the
//! interface then places on a track. A new file keeps the multitrack
//! non-destructive: nothing existing is touched.

use std::path::PathBuf;

use tauri::async_runtime::spawn_blocking;

pub use crate::dsp::generate::{samples, GenerateKind, GenerateRequest};

/// Writes the signal to `path` as a 32-bit float WAV. Returns the path.
#[tauri::command]
pub async fn generate_audio(path: PathBuf, request: GenerateRequest) -> Result<PathBuf, String> {
    spawn_blocking(move || {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("Could not make the folder: {e}"))?;
        }
        let spec = hound::WavSpec {
            channels: request.channels.clamp(1, 2),
            sample_rate: request.sample_rate.clamp(8_000, 192_000),
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&path, spec)
            .map_err(|e| format!("Could not write the file: {e}"))?;
        for v in samples(&request) {
            w.write_sample(v)
                .map_err(|e| format!("Could not write the file: {e}"))?;
        }
        w.finalize()
            .map_err(|e| format!("Could not write the file: {e}"))?;
        Ok(path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(kind: GenerateKind, level_db: f64) -> GenerateRequest {
        GenerateRequest {
            kind,
            seconds: 1.0,
            frequency: 1_000.0,
            level_db,
            sample_rate: 48_000,
            channels: 2,
        }
    }

    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn tone_hits_its_peak_and_length() {
        let s = samples(&req(GenerateKind::Tone, -6.0));
        assert_eq!(s.len(), 96_000);
        let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!((peak - 0.501).abs() < 0.01, "peak {peak}");
        assert_eq!(s[0], 0.0, "starts from silence, no click");
    }

    #[test]
    fn noise_sits_near_its_level() {
        for kind in [GenerateKind::White, GenerateKind::Pink] {
            let s = samples(&req(kind, -20.0));
            let db = 20.0 * rms(&s).log10();
            assert!((db + 20.0).abs() < 3.0, "{kind:?}: {db} dB");
        }
        assert!(samples(&req(GenerateKind::Silence, -6.0))
            .iter()
            .all(|v| *v == 0.0));
    }
}
