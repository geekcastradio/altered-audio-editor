// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Convert Sample Type: the Sample Settings choices, applied to the open file as a new file
//! beside it. The original is not touched.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::form::Form;
use crate::format_fields as fields;
use crate::modal::Kind;
use crate::modal_start::Start;
use crate::output_format::{OutputFormat, DEFAULT_FORMAT};
use crate::shell::{Scene, View};

/// What keeping the file's own value is called.
const SAME: &str = "Same as each file";

/// What the dialog holds.
#[derive(Clone, Debug)]
pub struct Convert {
    pub source: PathBuf,
    pub format: OutputFormat,
    open: fields::Unfolded,
}

/// "<name> (converted).wav" beside the source.
pub fn destination(source: &Path) -> PathBuf {
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    source.with_file_name(format!("{stem} (converted).wav"))
}

impl Convert {
    fn new(source: PathBuf) -> Self {
        Self {
            source,
            format: DEFAULT_FORMAT,
            open: Default::default(),
        }
    }

    pub(crate) fn body(&self, f: &mut Form) {
        fields::sample(&self.format, SAME, self.open, f);
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let all = fields::sample_rows(&self.format, SAME, which);
        let row = |(i, n): (usize, String)| (n, format!("{which}:{i}"));
        all.into_iter().enumerate().map(row).collect()
    }

    pub(crate) fn choose(&mut self, what: &str, rest: &str) {
        let Ok(n) = rest.parse::<usize>() else { return };
        match what {
            "unfold" => self.open[n.min(1)] = !self.open[n.min(1)],
            _ => {
                fields::picked(&mut self.format, what, n);
            }
        }
    }
}

#[cfg(all(feature = "media", not(test)))]
fn convert(c: &Convert, dest: &Path) -> Result<PathBuf, String> {
    use crate::export::convert::{convert_with, Converted, Shaping};
    let format = crate::export_run::encoder_format(&c.format)?;
    let shape = Shaping {
        normalize_db: None,
        loudness_lufs: None,
        ceiling_db: None,
        trim_db: None,
        trim_keep_ms: 0.0,
        fade_in_ms: 0.0,
        fade_out_ms: 0.0,
    };
    let stop = std::sync::atomic::AtomicBool::new(false);
    match convert_with(
        &c.source,
        dest,
        &format,
        false,
        None,
        &shape,
        &stop,
        |_, _| {},
    ) {
        Ok(Converted::Done { .. }) => Ok(dest.to_path_buf()),
        Ok(Converted::Cancelled) => Err("Conversion stopped.".into()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(all(feature = "media", not(test))))]
fn convert(_c: &Convert, _dest: &Path) -> Result<PathBuf, String> {
    Err("This build cannot convert audio.".into())
}

/// A conversion at work.
pub type Running = Receiver<Result<PathBuf, String>>;

impl View {
    /// The file the open Waveform audio was read from.
    fn open_path(&self) -> Option<PathBuf> {
        self.files
            .iter()
            .find(|f| std::sync::Arc::ptr_eq(&f.wave, &self.wave))
            .and_then(|f| f.path.clone())
    }

    /// The Convert Sample Type dialog, or why it cannot open.
    pub(crate) fn convert_dialog(&mut self) -> Option<Kind> {
        if self.scene != Scene::Waveform {
            self.chosen = Some("Open a file in the Waveform editor first".into());
            return None;
        }
        let Some(source) = self.open_path() else {
            self.chosen = Some("Save the file first, then convert it".into());
            return None;
        };
        // The conversion reads the file on disk, so edits not saved would be left out.
        if self.history.snapshot().can_undo {
            self.chosen = Some("Use Save Audio As first, then convert the saved file".into());
            return None;
        }
        Some(Kind::Start(Start::Convert(Convert::new(source))))
    }

    /// Starts the conversion off the window's thread.
    pub(crate) fn start_convert(&mut self, c: Convert) {
        if self.converting.is_some() {
            self.chosen = Some("A conversion is already running".into());
            return;
        }
        let dest = destination(&c.source);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(convert(&c, &dest));
        });
        self.converting = Some(rx);
        self.chosen = Some("Converting\u{2026}".into());
    }

    /// Takes the finished conversion. True while it is still at work.
    pub fn poll_convert(&mut self) -> bool {
        let Some(rx) = self.converting.as_ref() else {
            return false;
        };
        let done = match rx.try_recv() {
            Err(TryRecvError::Empty) => return true,
            Ok(done) => done,
            Err(TryRecvError::Disconnected) => Err("The conversion stopped.".into()),
        };
        self.converting = None;
        match done {
            Ok(path) => {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                self.chosen = Some(format!("Saved {name}. The original is untouched."));
                self.want_converted = Some(path);
            }
            Err(e) => self.went_wrong(&format!("The file could not be converted: {e}")),
        }
        false
    }

    /// Waits for the conversion (tests).
    pub fn wait_convert(&mut self) {
        while self.poll_convert() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}
