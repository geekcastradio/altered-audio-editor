// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Batch Convert: converts a list of files one after another on a worker
//! thread, reporting each file's progress as `batch-progress` events. A
//! file that fails is reported and the rest carry on.
//!
//! Tags: with `copy_tags`, each file's tags and markers carry over (WAV cue
//! points, and the chapters of MP3, FLAC and M4A files, into any of those
//! formats); a job's own `tags` go on top.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::app_core::AppCore;
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::State;

pub use crate::batch_carry::BatchJob;
use crate::batch_carry::{carry, finish_tags};
use crate::export::convert::{convert_with, Converted, Shaping};
use crate::export::encode::OutputFormat;
use crate::session::model::EffectChain;

/// Set to stop the running batch after the current file.
#[derive(Default)]
pub struct BatchCancel(pub Arc<AtomicBool>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchProgress {
    id: String,
    /// "running", "done", "failed" or "stopped".
    status: &'static str,
    /// What is happening to the file now, for the Stage column.
    stage: &'static str,
    /// 0 to 1 while running.
    progress: f64,
    error: Option<String>,
    dest: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchSummary {
    pub done: usize,
    pub failed: usize,
    pub stopped: bool,
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn batch_convert(
    app: State<'_, AppCore>,
    cancel: State<'_, BatchCancel>,
    jobs: Vec<BatchJob>,
    format: OutputFormat,
    overwrite: bool,
    copy_tags: Option<bool>,
    process: Option<EffectChain>,
    shape: Option<Shaping>,
    numbered: Option<bool>,
) -> Result<BatchSummary, String> {
    let app = app.inner().clone();
    let shape = shape.unwrap_or_default();
    let copy = copy_tags.unwrap_or(false);
    let numbered = numbered.unwrap_or(false);
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    spawn_blocking(move || {
        let mut summary = BatchSummary {
            done: 0,
            failed: 0,
            stopped: false,
        };
        for mut job in jobs {
            // A name that is taken gets a number ("name 2") instead of a refusal.
            if numbered && !overwrite && job.dest.exists() {
                if let (Some(dir), Some(stem), Some(ext)) = (
                    job.dest.parent(),
                    job.dest
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned()),
                    job.dest
                        .extension()
                        .map(|e| e.to_string_lossy().into_owned()),
                ) {
                    job.dest = crate::export::mixdown::unique_path(dir, &stem, &ext);
                }
            }
            if flag.load(Ordering::Relaxed) {
                summary.stopped = true;
                break;
            }
            let working = if process.is_some() || shape != Shaping::default() {
                "Processing"
            } else {
                "Converting"
            };
            let send = |status: &'static str, progress: f64, error: Option<String>| {
                let stage = match status {
                    "running" => working,
                    "done" => "Saved",
                    "failed" => "Not saved",
                    _ => "",
                };
                let _ = app.emit(
                    "batch-progress",
                    BatchProgress {
                        id: job.id.clone(),
                        status,
                        stage,
                        progress,
                        error,
                        dest: job.dest.clone(),
                    },
                );
            };
            send("running", 0.0, None);
            let carried = carry(&job, copy);
            let mut last = 0.0;
            let r = convert_with(
                &job.source,
                &job.dest,
                &format,
                overwrite,
                process.as_ref(),
                &shape,
                &flag,
                |d, t| {
                    let p = if t > 0 { d as f64 / t as f64 } else { 0.0 };
                    if p - last >= 0.02 {
                        last = p;
                        send("running", p, None);
                    }
                },
            );
            match r {
                Ok(Converted::Done { .. }) => {
                    summary.done += 1;
                    // A tag problem is a note on a finished file, not a failure.
                    send("done", 1.0, finish_tags(&job, carried).err());
                }
                Ok(Converted::Cancelled) => {
                    summary.stopped = true;
                    send("stopped", 0.0, None);
                    break;
                }
                Err(e) => {
                    summary.failed += 1;
                    send("failed", 0.0, Some(e));
                }
            }
        }
        summary
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn batch_cancel(cancel: State<'_, BatchCancel>) {
    cancel.0.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codecs::cue::read_cues;
    use crate::export::chapters::{read_chapters, Chapter};
    use std::path::Path;

    fn wav(path: &Path) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..8000 * 30 {
            w.write_sample((i % 50) as i16 * 100).unwrap();
        }
        w.finalize().unwrap();
    }

    fn job(source: PathBuf, dest: PathBuf) -> BatchJob {
        BatchJob {
            id: "1".into(),
            source,
            dest,
            tags: None,
        }
    }

    #[test]
    fn chapters_follow_a_file_from_any_format_to_any_other() {
        let dir = tempfile::tempdir().unwrap();
        let mp3 = dir.path().join("a.mp3");
        std::fs::write(&mp3, [0xffu8, 0xfb, 0x90, 0x00, 1, 2, 3, 4]).unwrap();
        let ch = vec![
            Chapter {
                title: "Intro".into(),
                start_ms: 0,
                end_ms: None,
                url: None,
                image: None,
            },
            Chapter {
                title: "Talk".into(),
                start_ms: 12_500,
                end_ms: None,
                url: None,
                image: None,
            },
        ];
        crate::export::chapters::embed_mp3(&mp3, &ch, 30_000).unwrap();

        // MP3 chapters into a WAV as cue points.
        let out = dir.path().join("b.wav");
        wav(&out);
        let j = job(mp3.clone(), out.clone());
        finish_tags(&j, carry(&j, true)).unwrap();
        let cues = read_cues(&out);
        assert_eq!(cues.len(), 2);
        assert_eq!(
            (cues[1].position, cues[1].label.as_str()),
            (12_500 * 8, "Talk")
        );

        // And those cue points on into an M4A-style chapter list? Not here (no encoder in a test);
        // a WAV's cue points reach a FLAC as chapter comments.
        let flac = dir.path().join("c.flac");
        let mut f = b"fLaC".to_vec();
        f.extend_from_slice(&[0x80, 0, 0, 34]);
        f.extend_from_slice(&[0u8; 34]);
        f.extend_from_slice(&[1, 2, 3, 4]);
        std::fs::write(&flac, f).unwrap();
        let j = job(out, flac.clone());
        finish_tags(&j, carry(&j, true)).unwrap();
        let got = read_chapters(&flac);
        assert_eq!(got.len(), 2);
        assert_eq!((got[1].start_ms, got[1].title.as_str()), (12_500, "Talk"));

        // Copying is off: nothing is carried.
        let none = dir.path().join("d.flac");
        std::fs::copy(&flac, &none).unwrap();
        crate::export::chapters::embed_flac(&none, &[]).unwrap();
        let j = job(mp3, none.clone());
        finish_tags(&j, carry(&j, false)).unwrap();
        assert!(read_chapters(&none).is_empty());
    }
}
