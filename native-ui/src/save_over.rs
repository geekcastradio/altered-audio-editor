// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Save in the Waveform editor: the open file is written over, in the kind, rate, channels
//! and bit depth it has, through a file beside it that takes its place when it is whole. What
//! would lose something is asked about first, as on the web page. A file that cannot be written as
//! it was goes to Save Audio As.

use std::path::{Path, PathBuf};

use crate::export::encode::{FormatKind, OutputFormat};
use crate::shell::{Scene, View};

pub(crate) const PROMPT: &str = "ask:save-over";

/// What may have to be asked before a save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Question {
    /// Settings: ask before the original is written over.
    Original,
    /// Settings: ask before an MP3 is encoded again.
    Reencode,
    /// Clips of the session play the file.
    Clips,
}

/// Whether Save can write this kind of file.
fn writable(path: &Path) -> bool {
    let kinds = ["wav", "flac", "mp3"];
    path.extension()
        .is_some_and(|e| kinds.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

fn is_mp3(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mp3"))
}

/// The format that writes the file at `path` again as it is. None when this window cannot.
fn format_of(path: &Path) -> Option<OutputFormat> {
    let was = crate::codecs::probe(path).ok()?;
    if was.channels > 2 {
        return None;
    }
    let kind = FormatKind::from_extension(path.extension()?.to_str()?)?;
    let depth = u16::try_from(was.bit_depth.unwrap_or(32)).unwrap_or(32);
    Some(OutputFormat {
        kind,
        bit_depth: match kind {
            FormatKind::Wav => Some(depth.max(16)),
            FormatKind::Flac => Some(depth.clamp(16, 24)),
            _ => None,
        },
        sample_rate: Some(was.sample_rate),
        channels: Some(was.channels.max(1)),
        ..OutputFormat::default()
    })
}

impl View {
    /// The file Save writes over, when it can.
    fn over_path(&self) -> Option<PathBuf> {
        if self.scene != Scene::Waveform || self.wave_doc.is_none() {
            return None;
        }
        let f = self.files.get(self.selected_file?)?;
        let path = f.path.clone()?;
        (writable(&path) && path.is_file()).then_some(path)
    }

    /// File > Save in the Waveform editor. False when Save has to ask for a place.
    pub(crate) fn save_open_file(&mut self) -> bool {
        let Some(path) = self.over_path() else {
            return false;
        };
        if format_of(&path).is_none() {
            return false;
        }
        self.save_yes.clear();
        self.save_or_ask();
        true
    }

    /// Asks the next question there is, or saves.
    fn save_or_ask(&mut self) {
        let Some(path) = self.over_path() else {
            return;
        };
        let app = self.saved_value("app.settings");
        let mp3 = is_mp3(&path);
        // A clip's part is a file of its own, made to be edited: its clip is meant to change.
        let part = crate::clip_parts::in_parts(&path);
        let needs = [
            (Question::Original, !mp3 && app["askBeforeSave"] == true),
            (Question::Reencode, mp3 && app["askBeforeReencode"] != false),
            (Question::Clips, !part && self.clips_play(&path)),
        ];
        let next = needs
            .into_iter()
            .find(|(q, on)| *on && !self.save_yes.contains(q));
        let Some((question, _)) = next else {
            self.save_yes.clear();
            return self.write_over_open(path);
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let (title, message, yes) = match question {
            Question::Original => (
                "Save over the original?",
                format!("Saving writes your changes into {name}. Use Save Audio As to keep the original."),
                "Save",
            ),
            Question::Reencode => (
                "Re-encode the MP3?",
                format!("Saving {name} encodes it as MP3 again, which loses a little quality each time. Use Save Audio As and pick WAV or FLAC to keep full quality."),
                "Save MP3",
            ),
            Question::Clips => (
                "Save over the original?",
                format!("Clips in the session play {name}, so saving changes them too. To keep them as they are, cancel and use Clip > Make Unique Copy first, or use Save As."),
                "Save",
            ),
        };
        let key = format!("{PROMPT}:{question:?}:{name}");
        crate::dialogs::ask(&key, title, &message, &["Cancel", yes]);
        self.save_asks = Some(question);
        self.dialog = Some(key);
    }

    /// The button pressed under one of the questions.
    pub fn save_answer(&mut self, label: &str) {
        self.dialog = None;
        let Some(question) = self.save_asks.take() else {
            return;
        };
        if label.starts_with("Save") {
            self.save_yes.push(question);
            self.save_or_ask();
        } else {
            // Nothing is saved, so nothing closes.
            self.leaving = None;
            self.save_yes.clear();
        }
    }

    /// Whether a clip of the open session plays the file.
    fn clips_play(&self, path: &Path) -> bool {
        let Ok(s) = self.session_now() else {
            return false;
        };
        let clips = || s.tracks.iter().flat_map(|t| &t.clips);
        let mut media = s.media.iter().filter(|m| m.path == path);
        media.any(|m| clips().any(|c| c.media_id == m.id))
    }

    fn write_over_open(&mut self, path: PathBuf) {
        let Some(format) = format_of(&path) else {
            return self.went_wrong("The file could not be read, so it was not saved.");
        };
        self.press(crate::shell::Transport::Stop);
        self.save_wave_over(path, format);
    }
}
