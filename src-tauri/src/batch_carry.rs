// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What a batch conversion carries from each source file into the new one: tags, WAV cue points
//! and chapters. Shared by the web interface's Batch Convert command and the native window.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::codecs::cue::{read_cues, write_cues, Cue};
use crate::export::chapters::{embed_chapters, read_chapters, Chapter};
use crate::export::tags::{read_tags, write_tags, Tags};

#[derive(Debug, Clone, Deserialize)]
pub struct BatchJob {
    pub id: String,
    pub source: PathBuf,
    pub dest: PathBuf,
    /// Tags to write, over any copied from the source.
    #[serde(default)]
    pub tags: Option<Tags>,
}

pub(crate) fn is_wav(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("wave"))
}

/// What carries over from a source file, read before it converts (with
/// Replace on, the output can take the source's place).
pub(crate) struct Carry {
    tags: Tags,
    cues: Vec<Cue>,
    rate: Option<u32>,
    /// The same markers in milliseconds, for files that keep chapters.
    chapters: Vec<Chapter>,
}

fn wav_rate(p: &Path) -> Option<u32> {
    hound::WavReader::open(p).ok().map(|r| r.spec().sample_rate)
}

pub(crate) fn carry(job: &BatchJob, copy: bool) -> Carry {
    if !copy {
        return Carry {
            tags: Tags::default(),
            cues: Vec::new(),
            rate: None,
            chapters: Vec::new(),
        };
    }
    let wav = is_wav(&job.source);
    let cues = if wav {
        read_cues(&job.source)
    } else {
        Vec::new()
    };
    let rate = if wav { wav_rate(&job.source) } else { None };
    let chapters = match (wav, rate) {
        (true, Some(r)) => cues
            .iter()
            .map(|c| Chapter {
                title: c.label.clone(),
                start_ms: c.position * 1000 / u64::from(r.max(1)),
                end_ms: None,
                url: None,
                image: None,
            })
            .collect(),
        (true, None) => Vec::new(),
        (false, _) => read_chapters(&job.source),
    };
    Carry {
        tags: read_tags(&job.source),
        cues,
        rate,
        chapters,
    }
}

/// Writes the tags and copied markers into a converted file. Says why
/// when they could not go in; the audio is fine either way.
pub(crate) fn finish_tags(job: &BatchJob, carried: Carry) -> Result<(), String> {
    let tags = match &job.tags {
        Some(t) => carried.tags.overlay(t),
        None => carried.tags,
    };
    let wrote = write_tags(&job.dest, &tags).map_err(|e| format!("Tags not written: {e}"))?;
    if !wrote && !tags.is_empty() {
        let ext = job
            .dest
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("this format");
        return Err(format!(
            "Converted. Tags are not written to {ext} files yet."
        ));
    }
    if !carried.cues.is_empty() && is_wav(&job.dest) {
        let (Some(from), Some(to)) = (carried.rate, wav_rate(&job.dest)) else {
            return Ok(());
        };
        let scale = |n: u64| (n as f64 * f64::from(to) / f64::from(from)).round() as u64;
        let moved: Vec<Cue> = carried
            .cues
            .into_iter()
            .map(|c| Cue {
                position: scale(c.position),
                length: scale(c.length),
                ..c
            })
            .collect();
        write_cues(&job.dest, &moved).map_err(|e| format!("Markers not copied: {e}"))?;
    } else if !carried.chapters.is_empty() {
        embed_chapters(&job.dest, &carried.chapters)
            .map_err(|e| format!("Markers not copied: {e}"))?;
    }
    Ok(())
}
