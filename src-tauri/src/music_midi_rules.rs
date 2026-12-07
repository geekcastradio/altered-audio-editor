// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Remove Music wording and progress, and the notes of a MIDI track, in Rust.
//!
//! They mirror `src/app/music-remover.ts` and `src/app/midi-file.ts` and are tested against
//! `shared-fixtures/music-midi.json`, which the TypeScript test reads too. Which clips can be
//! split is the same rule as for Reduce Bleed (`bleed_notice::bleed_work`).

/// Which part of the recording to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    Voice,
    Music,
}

impl Keep {
    pub fn from_id(id: &str) -> Option<Keep> {
        match id {
            "voice" => Some(Keep::Voice),
            "music" => Some(Keep::Music),
            _ => None,
        }
    }

    fn kept_and_removed(self) -> &'static str {
        match self {
            Keep::Voice => "the voice kept and the music taken out",
            Keep::Music => "the music kept and the voice taken out",
        }
    }
}

/// The title the progress card shows for a step that has no percentage.
pub fn stage_title(stage: &str, file: Option<u32>, total: u32) -> String {
    let of = match file {
        Some(f) if total > 1 => format!(" {} of {}", f + 1, total),
        _ => String::new(),
    };
    match stage {
        "preparing" => {
            format!("Reading recording{of} for the separator (a long episode takes a few minutes)")
        }
        "saving" => format!("Saving recording{of} in its new format"),
        _ => "Splitting a recording into voice and music".to_string(),
    }
}

/// What the new file for a clip is called.
pub fn result_name(clip_name: &str, keep: Keep) -> String {
    let tail = match keep {
        Keep::Voice => "Voice Only",
        Keep::Music => "Music Only",
    };
    format!("{clip_name} {tail}")
}

fn left_alone(locked: usize, unsuitable: usize) -> String {
    let mut notes: Vec<String> = Vec::new();
    if locked > 0 {
        let verb = if locked == 1 {
            "clip was"
        } else {
            "clips were"
        };
        notes.push(format!("{locked} locked {verb} left alone"));
    }
    if unsuitable > 0 {
        let verb = if unsuitable == 1 {
            "clip was"
        } else {
            "clips were"
        };
        notes.push(format!(
            "{unsuitable} looped or stretched {verb} left alone"
        ));
    }
    if notes.is_empty() {
        String::new()
    } else {
        format!(" {}.", notes.join(", "))
    }
}

/// The notice after a run on clips.
pub fn remover_summary(done: usize, keep: Keep, locked: usize, unsuitable: usize) -> String {
    let noun = if done == 1 { "clip" } else { "clips" };
    format!(
        "Split {done} {noun}, with {}. One undo puts the originals back. Listen all the way through before you keep it.{}",
        keep.kept_and_removed(),
        left_alone(locked, unsuitable)
    )
}

/// A progress fraction for the card, counting finished clips and how far the running one is.
pub fn overall_progress(finished: f64, total: f64, running: f64) -> f64 {
    if total <= 0.0 {
        return 0.0;
    }
    ((finished + running.clamp(0.0, 1.0)) / total).min(1.0)
}

/// What a run on whole files gave.
#[derive(Clone, Debug, Default)]
pub struct RemoverFiles {
    pub done: usize,
    /// (file name, reason)
    pub failed: Vec<(String, String)>,
    /// Cancel ended the list early.
    pub stopped: bool,
}

/// The notice after Remove Music from Files. `format` is "wav", "flac", "mp3" or "m4a".
pub fn files_summary(r: &RemoverFiles, keep: Keep, folder: &str, format: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    if r.done > 0 {
        let noun = if r.done == 1 {
            "recording"
        } else {
            "recordings"
        };
        lines.push(format!(
            "Split {} {noun}, with {}. The new {} files are in {folder}. Your originals were not changed. Listen all the way through before you use them.",
            r.done,
            keep.kept_and_removed(),
            format.to_uppercase()
        ));
    }
    if r.stopped {
        lines.push(if r.done > 0 {
            "You stopped the list, so the rest were not split.".to_string()
        } else {
            "Stopped. Nothing was made.".to_string()
        });
    }
    for (name, reason) in &r.failed {
        lines.push(format!("{name}: {reason}"));
    }
    if lines.is_empty() {
        return "Nothing was split.".to_string();
    }
    lines.join("\n")
}

/// A note, in beats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub pitch: u8,
    pub velocity: u8,
    pub start: f64,
    pub length: f64,
}

/// A MIDI clip on a track, in beats from the session start.
#[derive(Clone, Debug)]
pub struct MidiClip {
    pub start: f64,
    pub length: f64,
    pub muted: bool,
    pub notes: Vec<Note>,
}

/// The notes of a track's unmuted clips, placed in beats from the session start. Notes past a
/// clip's end are not played, so they are left out.
pub fn track_notes(clips: &[MidiClip]) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::new();
    for c in clips.iter().filter(|c| !c.muted) {
        for n in c.notes.iter().filter(|n| n.start < c.length) {
            out.push(Note {
                pitch: n.pitch,
                velocity: n.velocity,
                start: c.start + n.start,
                length: n.length.min(c.length - n.start),
            });
        }
    }
    out.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.pitch.cmp(&b.pitch))
    });
    out
}

/// Length of a clip that holds the notes, rounded up to whole beats (at least one).
pub fn clip_length_for(notes: &[Note]) -> f64 {
    let end = notes.iter().fold(0.0_f64, |e, n| e.max(n.start + n.length));
    (end - 1e-9).ceil().max(1.0)
}
