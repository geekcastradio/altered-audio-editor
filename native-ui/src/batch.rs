// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Batch Convert panel of the native window: a list of files, an output format, a folder and
//! an optional built-in Voice Chain preset, converted one after another on a worker thread. The
//! conversion is the app's own `export/convert.rs`, and tags and markers carry over through its
//! `batch_carry.rs`. A file that is already there is never replaced: the new one gets a number.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use egui::{Pos2, Rect};

use crate::quickpass::{button, picker};
use crate::shell::{r, View, P};
use crate::theme::*;

pub const FORMATS: [(&str, &str); 5] = [
    ("WAV", "wav"),
    ("MP3", "mp3"),
    ("FLAC", "flac"),
    ("M4A", "m4a"),
    ("AIFF", "aiff"),
];
const ROW: f32 = 20.0;
const FIRST_ROW: f32 = 244.0;
/// The loudness targets offered: podcast stereo, podcast mono and Spotify.
pub const LOUDNESS: [Option<f64>; 4] = [None, Some(-16.0), Some(-19.0), Some(-14.0)];
pub const ENDS: [&str; 3] = ["Leave as they are", "Trim silence", "Trim and short fades"];

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Waiting,
    Running(f64),
    Done(PathBuf),
    Failed(String),
    Stopped,
}

pub struct Item {
    pub source: PathBuf,
    pub state: State,
}

/// What the worker reports: which file, and where it stands.
pub type Report = (usize, State);

#[derive(Default)]
pub struct Panel {
    pub files: Vec<Item>,
    /// Index into `FORMATS`.
    pub format: usize,
    /// 0 is no processing; otherwise a built-in Voice Chain preset.
    pub preset: usize,
    /// Peak normalize each file to -1 dB.
    pub normalize: bool,
    /// Index into `LOUDNESS`.
    pub loudness: usize,
    /// Index into `ENDS`.
    pub ends: usize,
    /// Where the new files go. None: beside each source.
    pub folder: Option<PathBuf>,
    pub scroll: usize,
    pub status: String,
    running: Option<Receiver<Report>>,
    stop: Arc<AtomicBool>,
}

/// The names of the built-in Voice Chain presets, in their file order.
fn presets() -> &'static [(String, serde_json::Value)] {
    static LIST: std::sync::OnceLock<Vec<(String, serde_json::Value)>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        let file: serde_json::Value =
            serde_json::from_str(include_str!("../../src-tauri/data/voice-presets.json"))
                .unwrap_or_default();
        file["builtin"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| Some((e["name"].as_str()?.to_string(), e["chain"].clone())))
            .collect()
    })
}

/// Where `source` converts to: its own name in `folder`, with a number when that is taken.
pub fn destination(source: &Path, folder: Option<&Path>, ext: &str) -> PathBuf {
    let dir = folder.or_else(|| source.parent()).unwrap_or(Path::new("."));
    let stem = source
        .file_stem()
        .map_or_else(|| "audio".to_string(), |s| s.to_string_lossy().into_owned());
    let mut out = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while out.exists() {
        out = dir.join(format!("{stem} {n}.{ext}"));
        n += 1;
    }
    out
}

impl Panel {
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for source in paths {
            if !self.files.iter().any(|f| f.source == source) {
                self.files.push(Item {
                    source,
                    state: State::Waiting,
                });
            }
        }
        self.status.clear();
    }

    pub fn preset_name(&self) -> &str {
        match self.preset.checked_sub(1).and_then(|i| presets().get(i)) {
            Some((name, _)) => name,
            None => "None",
        }
    }

    /// Starts converting every file in the list.
    pub fn start(&mut self) {
        if self.busy() {
            return;
        }
        if self.files.is_empty() {
            self.status = "Add files first.".into();
            return;
        }
        for f in &mut self.files {
            f.state = State::Waiting;
        }
        let chain = self
            .preset
            .checked_sub(1)
            .and_then(|i| presets().get(i))
            .map(|(_, c)| c.clone());
        let job = Job {
            sources: self.files.iter().map(|f| f.source.clone()).collect(),
            folder: self.folder.clone(),
            ext: FORMATS[self.format % FORMATS.len()].1,
            chain,
            normalize: self.normalize,
            loudness: LOUDNESS[self.loudness % LOUDNESS.len()],
            ends: self.ends % ENDS.len(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        self.stop = Arc::new(AtomicBool::new(false));
        let stop = self.stop.clone();
        self.status.clear();
        self.running = Some(rx);
        std::thread::spawn(move || run(job, &stop, &tx));
    }

    pub fn cancel(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    fn take(&mut self, (i, state): Report) {
        if let Some(f) = self.files.get_mut(i) {
            f.state = state;
        }
    }

    fn finish(&mut self) {
        self.running = None;
        let done = self
            .files
            .iter()
            .filter(|f| matches!(f.state, State::Done(_)))
            .count();
        let failed = self
            .files
            .iter()
            .filter(|f| matches!(f.state, State::Failed(_)))
            .count();
        self.status = format!("{done} converted, {failed} failed");
    }

    /// Takes what the worker has reported. True while it is still at work.
    pub fn poll(&mut self) -> bool {
        loop {
            let Some(rx) = self.running.as_ref() else {
                return false;
            };
            match rx.try_recv() {
                Ok(report) => self.take(report),
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => self.finish(),
            }
        }
    }

    /// Waits for the whole run (tests and picture rendering).
    pub fn wait(&mut self) {
        while let Some(rx) = self.running.as_ref() {
            match rx.recv() {
                Ok(report) => self.take(report),
                Err(_) => self.finish(),
            }
        }
    }
}

struct Job {
    sources: Vec<PathBuf>,
    folder: Option<PathBuf>,
    ext: &'static str,
    chain: Option<serde_json::Value>,
    normalize: bool,
    loudness: Option<f64>,
    ends: usize,
}

#[cfg(all(feature = "media", not(test)))]
fn whole(mut chain: serde_json::Value) -> serde_json::Value {
    let blank = |v: &mut serde_json::Value, key: &str, with: serde_json::Value| {
        if v.get(key).is_none() {
            v[key] = with;
        }
    };
    blank(&mut chain, "enabled", true.into());
    for slot in chain["slots"].as_array_mut().into_iter().flatten() {
        blank(slot, "id", uuid::Uuid::new_v4().to_string().into());
        blank(slot, "enabled", true.into());
        blank(slot, "params", serde_json::json!({}));
        blank(slot, "preset", serde_json::Value::Null);
    }
    chain
}

#[cfg(all(feature = "media", not(test)))]
fn run(job: Job, stop: &AtomicBool, tx: &std::sync::mpsc::Sender<Report>) {
    use crate::batch_carry::{carry, finish_tags, BatchJob};
    use crate::export::convert::{convert_with, Converted, Shaping};
    use crate::export::encode::{FormatKind, OutputFormat};
    let chain = match job.chain {
        // The preset file leaves out what a chain in a session needs: ids and the slot switches.
        Some(v) => match serde_json::from_value::<crate::session::model::EffectChain>(whole(v)) {
            Ok(c) => Some(c),
            Err(e) => {
                let why = format!("The preset could not be read: {e}");
                for i in 0..job.sources.len() {
                    let _ = tx.send((i, State::Failed(why.clone())));
                }
                return;
            }
        },
        None => None,
    };
    let Some(kind) = FormatKind::from_extension(job.ext) else {
        return;
    };
    let format = OutputFormat {
        kind,
        ..OutputFormat::default()
    };
    // Trim level and kept pause are the app's own Batch Convert defaults (batch_rules.rs).
    let fade = if job.ends == 2 { 10.0 } else { 0.0 };
    let shape = Shaping {
        // A loudness target sets the level itself, with its own -1 dB ceiling.
        normalize_db: (job.normalize && job.loudness.is_none()).then_some(-1.0),
        loudness_lufs: job.loudness,
        ceiling_db: job.loudness.map(|_| -1.0),
        trim_db: (job.ends > 0).then_some(-50.0),
        trim_keep_ms: 150.0,
        fade_in_ms: fade,
        fade_out_ms: fade,
    };
    for (i, source) in job.sources.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            let _ = tx.send((i, State::Stopped));
            continue;
        }
        let _ = tx.send((i, State::Running(0.0)));
        let one = BatchJob {
            id: i.to_string(),
            source: source.clone(),
            dest: destination(source, job.folder.as_deref(), job.ext),
            tags: None,
        };
        let carried = carry(&one, true);
        let mut last = 0.0;
        let result = convert_with(
            &one.source,
            &one.dest,
            &format,
            false,
            chain.as_ref(),
            &shape,
            stop,
            |d, t| {
                let p = if t > 0 { d as f64 / t as f64 } else { 0.0 };
                if p - last >= 0.02 {
                    last = p;
                    let _ = tx.send((i, State::Running(p)));
                }
            },
        );
        let state = match result {
            Ok(Converted::Done { .. }) => {
                // A tag problem is a note on a finished file, not a failure.
                let _ = finish_tags(&one, carried);
                State::Done(one.dest)
            }
            Ok(Converted::Cancelled) => State::Stopped,
            Err(e) => State::Failed(e.to_string()),
        };
        let _ = tx.send((i, state));
    }
}

#[cfg(not(all(feature = "media", not(test))))]
fn run(job: Job, _stop: &AtomicBool, tx: &std::sync::mpsc::Sender<Report>) {
    let _ = (job.folder, job.ext, job.chain, job.normalize);
    let _ = (job.loudness, job.ends);
    for i in 0..job.sources.len() {
        let _ = tx.send((i, State::Failed("This build cannot convert audio.".into())));
    }
}

/// The parts of the panel that take a press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    AddFiles,
    AddFolder,
    Clear,
    Format,
    Preset,
    Normalize,
    Loudness,
    Ends,
    Folder,
    Run,
    Row(usize),
}

fn boxed(rect: Rect, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    r(
        rect.min.x + x0,
        rect.min.y + y0,
        rect.min.x + x1,
        rect.min.y + y1,
    )
}

/// Where a part of the panel is.
pub fn place(rect: Rect, hit: Hit) -> Rect {
    let b = |x0, y0, x1, y1| boxed(rect, x0, y0, x1, y1);
    match hit {
        Hit::AddFiles => b(6.0, 30.0, 88.0, 51.0),
        Hit::AddFolder => b(92.0, 30.0, 188.0, 51.0),
        Hit::Clear => b(192.0, 30.0, 262.0, 51.0),
        Hit::Format => b(80.0, 57.0, 258.0, 79.0),
        Hit::Preset => b(80.0, 84.0, 258.0, 106.0),
        Hit::Normalize => b(80.0, 111.0, 258.0, 133.0),
        Hit::Loudness => b(80.0, 138.0, 258.0, 160.0),
        Hit::Ends => b(80.0, 165.0, 258.0, 187.0),
        Hit::Folder => b(80.0, 192.0, 258.0, 214.0),
        Hit::Run => b(6.0, 219.0, 70.0, 240.0),
        Hit::Row(i) => {
            let y = FIRST_ROW + ROW * i as f32;
            b(0.0, y, rect.width(), y + ROW)
        }
    }
}

/// What is under `at`.
pub fn hit(rect: Rect, at: Pos2) -> Option<Hit> {
    [
        Hit::AddFiles,
        Hit::AddFolder,
        Hit::Clear,
        Hit::Format,
        Hit::Preset,
        Hit::Normalize,
        Hit::Loudness,
        Hit::Ends,
        Hit::Folder,
        Hit::Run,
    ]
    .into_iter()
    .find(|h| place(rect, *h).contains(at))
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

pub(crate) fn draw(p: &P, rect: Rect, panel: &Panel) {
    let free = !panel.busy();
    let label = |y: f32, text: &str| {
        p.text(
            rect.min.x + 8.0,
            rect.min.y + y,
            text,
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
    };
    button(p, place(rect, Hit::AddFiles), "Add Files", free, false);
    button(p, place(rect, Hit::AddFolder), "Add Folder", free, false);
    button(
        p,
        place(rect, Hit::Clear),
        "Clear",
        free && !panel.files.is_empty(),
        false,
    );
    label(68.0, "Format");
    picker(
        p,
        place(rect, Hit::Format),
        FORMATS[panel.format % FORMATS.len()].0,
    );
    label(95.0, "Run");
    picker(p, place(rect, Hit::Preset), panel.preset_name());
    label(122.0, "Peak");
    let peak = if LOUDNESS[panel.loudness % LOUDNESS.len()].is_some() {
        "Set by loudness"
    } else if panel.normalize {
        "Normalize to -1 dB"
    } else {
        "Leave as it is"
    };
    picker(p, place(rect, Hit::Normalize), peak);
    label(149.0, "Loudness");
    let loud = LOUDNESS[panel.loudness % LOUDNESS.len()]
        .map_or_else(|| "Leave as it is".to_string(), |v| format!("{v:.0} LUFS"));
    picker(p, place(rect, Hit::Loudness), &loud);
    label(176.0, "Ends");
    picker(p, place(rect, Hit::Ends), ENDS[panel.ends % ENDS.len()]);
    label(203.0, "Save to");
    let folder = panel
        .folder
        .as_deref()
        .map_or_else(|| "Beside each file".to_string(), name_of);
    picker(p, place(rect, Hit::Folder), &folder);
    let run = if free { "Start" } else { "Stop" };
    button(p, place(rect, Hit::Run), run, true, true);
    let rows = ((rect.height() - FIRST_ROW - 24.0) / ROW).max(0.0) as usize;
    for (i, f) in panel.files.iter().skip(panel.scroll).take(rows).enumerate() {
        let row = place(rect, Hit::Row(i));
        let y = row.center().y;
        let state = match &f.state {
            State::Waiting => "Waiting".to_string(),
            State::Running(v) => format!("{:.0}%", v * 100.0),
            State::Done(_) => "Done".to_string(),
            State::Failed(_) => "Failed".to_string(),
            State::Stopped => "Stopped".to_string(),
        };
        p.text(rect.min.x + 8.0, y, &state, FONT_SIZE_SMALL, TEXT_DIM);
        let clipped = P {
            p: &p.p.with_clip_rect(row),
        };
        clipped.text(
            rect.min.x + 66.0,
            y,
            &name_of(&f.source),
            FONT_SIZE_SMALL,
            TEXT,
        );
    }
    let foot = rect.max.y - 24.0;
    p.hline(foot, rect.min.x, rect.max.x, BORDER);
    let why = panel.files.iter().find_map(|f| match &f.state {
        State::Failed(e) => Some(e.as_str()),
        _ => None,
    });
    let text = if !free {
        "Converting...".to_string()
    } else if let Some(e) = why {
        e.to_string()
    } else if !panel.status.is_empty() {
        panel.status.clone()
    } else {
        "A file that is already there is never replaced.".to_string()
    };
    let clipped = P {
        p: &p.p.with_clip_rect(rect),
    };
    clipped.text(
        rect.min.x + 8.0,
        foot + 12.0,
        &text,
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
}

impl View {
    /// A press on the panel. The dialogs are the window's, so the three that need one only ask.
    pub(crate) fn batch_click(&mut self, rect: Rect, at: Pos2) {
        let Some(hit) = hit(rect, at) else {
            return;
        };
        let b = &mut self.batch;
        if b.busy() && hit != Hit::Run {
            return;
        }
        match hit {
            Hit::AddFiles => self.want_batch_files = true,
            Hit::AddFolder => self.want_batch_folder = true,
            Hit::Folder => self.want_batch_output = true,
            Hit::Clear => {
                b.files.clear();
                b.scroll = 0;
                b.status.clear();
            }
            Hit::Format => b.format = (b.format + 1) % FORMATS.len(),
            Hit::Preset => b.preset = (b.preset + 1) % (presets().len() + 1),
            Hit::Normalize => b.normalize = !b.normalize,
            Hit::Loudness => b.loudness = (b.loudness + 1) % LOUDNESS.len(),
            Hit::Ends => b.ends = (b.ends + 1) % ENDS.len(),
            Hit::Run if b.busy() => b.cancel(),
            Hit::Run => b.start(),
            Hit::Row(_) => {}
        }
    }

    /// The wheel over the list.
    pub(crate) fn batch_wheel(&mut self, lines: f32) {
        let b = &mut self.batch;
        let step = if lines > 0.0 { -1 } else { 1 };
        b.scroll = b
            .scroll
            .saturating_add_signed(step)
            .min(b.files.len().saturating_sub(1));
    }
}
