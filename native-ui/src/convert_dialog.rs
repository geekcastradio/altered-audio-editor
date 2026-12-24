// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Convert Sample Type: the Sample Settings choices, applied to the open file as a new file
//! beside it. The original is not touched.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::form::Form;
use crate::modal::Kind;
use crate::modal_start::Start;
use crate::shell::{Scene, View};
use crate::theme::*;

const NAMES: f32 = 110.0;
const RATES: [u32; 9] = [
    8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000,
];
const QUALITY: [&str; 4] = [
    "Draft (fastest)",
    "Good",
    "Best (default)",
    "Highest (slowest)",
];
const DITHER: [&str; 4] = [
    "Triangular (standard)",
    "Rectangular (quietest)",
    "Gaussian (most natural)",
    "None",
];
const AMOUNTS: [(f32, &str); 4] = [
    (0.5, "Half (0.5 step)"),
    (1.0, "Standard (1 step)"),
    (1.5, "More (1.5 steps)"),
    (2.0, "Most (2 steps)"),
];
const SHAPING: [&str; 3] = ["None", "Light", "Strong"];
/// Name, rate, channels, bit depth.
const PRESETS: [(&str, u32, u16, u16); 7] = [
    ("CD audio (44.1 kHz, 16-bit stereo)", 44_100, 2, 16),
    ("Podcast mono (44.1 kHz, 16-bit)", 44_100, 1, 16),
    ("Podcast stereo (44.1 kHz, 16-bit)", 44_100, 2, 16),
    ("Video and broadcast (48 kHz, 24-bit)", 48_000, 2, 24),
    ("High resolution (96 kHz, 24-bit)", 96_000, 2, 24),
    ("Voice only (22.05 kHz mono, 16-bit)", 22_050, 1, 16),
    ("Telephone (8 kHz mono, 16-bit)", 8_000, 1, 16),
];

/// What the dialog holds. None keeps what the file has.
#[derive(Clone, Debug, PartialEq)]
pub struct Convert {
    pub source: PathBuf,
    pub rate: Option<u32>,
    /// Index into `QUALITY`.
    pub quality: usize,
    pub channels: Option<u16>,
    /// Percent of each side in a mono file.
    pub left: u32,
    pub right: u32,
    pub depth: Option<u16>,
    /// Index into `DITHER`.
    pub dither: usize,
    /// Index into `AMOUNTS`.
    pub amount: usize,
    /// Index into `SHAPING`.
    pub shaping: usize,
}

/// The extension the converted copy gets: the source's when the app writes it, else WAV.
fn extension_for(source: &Path) -> &'static str {
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "flac" => "flac",
        "aif" | "aiff" => "aiff",
        "caf" => "caf",
        "mp3" => "mp3",
        "m4a" => "m4a",
        _ => "wav",
    }
}

/// "<name> (converted).<ext>" beside the source.
pub fn destination(source: &Path) -> PathBuf {
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    source.with_file_name(format!("{stem} (converted).{}", extension_for(source)))
}

impl Convert {
    fn new(source: PathBuf) -> Self {
        Self {
            source,
            rate: None,
            quality: 2,
            channels: None,
            left: 50,
            right: 50,
            depth: None,
            dither: 0,
            amount: 1,
            shaping: 0,
        }
    }

    fn depths(&self) -> &'static [(u16, &'static str)] {
        match extension_for(&self.source) {
            "mp3" | "m4a" => &[],
            "wav" => &[
                (4, "4-bit ADPCM (smallest, lossy)"),
                (8, "8-bit"),
                (16, "16-bit"),
                (24, "24-bit"),
                (32, "32-bit float"),
            ],
            _ => &[(16, "16-bit"), (24, "24-bit")],
        }
    }

    pub(crate) fn body(&self, f: &mut Form) {
        let b = f.row("Preset", NAMES);
        f.pick(b, "Pick a starting point\u{2026}", true, "list:preset");
        let b = f.row("Sample rate", NAMES);
        let rate = self
            .rate
            .map_or_else(|| "Same as each file".into(), |r| format!("{r} Hz"));
        f.pick(b, &rate, true, "list:rate");
        let b = f.row("Quality", NAMES);
        f.pick(
            b,
            QUALITY[self.quality],
            self.rate.is_some(),
            "list:quality",
        );
        let b = f.row("Channels", NAMES);
        let ch = match self.channels {
            Some(1) => "Mono",
            Some(_) => "Stereo",
            None => "Same as each file",
        };
        f.pick(b, ch, true, "list:channels");
        if self.channels == Some(1) {
            let b = f.row("Left in mono, %", NAMES);
            f.field(b, &self.left.to_string(), "number:left");
            let b = f.row("Right in mono, %", NAMES);
            f.field(b, &self.right.to_string(), "number:right");
        }
        let depths = self.depths();
        let b = f.row("Bit depth", NAMES);
        let shown = match self.depth.and_then(|d| depths.iter().find(|x| x.0 == d)) {
            Some(x) => x.1,
            None if depths.is_empty() => "Set by the format",
            None => "Same as each file",
        };
        f.pick(b, shown, !depths.is_empty(), "list:depth");
        if !depths.is_empty() {
            let b = f.row("Dither", NAMES);
            f.pick(b, DITHER[self.dither], true, "list:dither");
            let on = self.dither < 3;
            let b = f.row("Amount", NAMES);
            f.pick(b, AMOUNTS[self.amount].1, on, "list:amount");
            let b = f.row("Noise shaping", NAMES);
            f.pick(b, SHAPING[self.shaping], on, "list:shaping");
        }
        let dest = destination(&self.source);
        let name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("");
        f.para(
            &format!("Saved as {name} beside the original, which is not touched."),
            TEXT_DIM,
        );
    }

    pub(crate) fn list(&self, which: &str) -> Vec<(String, String)> {
        let same = |act: &str| ("Same as each file".to_string(), format!("{act}:"));
        let numbered = |names: &[&str], act: &str| {
            names
                .iter()
                .enumerate()
                .map(|(i, n)| (n.to_string(), format!("{act}:{i}")))
                .collect::<Vec<_>>()
        };
        match which {
            "preset" => numbered(&PRESETS.map(|p| p.0), "preset"),
            "rate" => std::iter::once(same("rate"))
                .chain(
                    RATES
                        .iter()
                        .map(|r| (format!("{r} Hz"), format!("rate:{r}"))),
                )
                .collect(),
            "quality" => numbered(&QUALITY, "quality"),
            "channels" => vec![
                same("channels"),
                ("Mono".into(), "channels:1".into()),
                ("Stereo".into(), "channels:2".into()),
            ],
            "depth" => std::iter::once(same("depth"))
                .chain(
                    self.depths()
                        .iter()
                        .map(|d| (d.1.to_string(), format!("depth:{}", d.0))),
                )
                .collect(),
            "dither" => numbered(&DITHER, "dither"),
            "amount" => numbered(&AMOUNTS.map(|a| a.1), "amount"),
            "shaping" => numbered(&SHAPING, "shaping"),
            _ => Vec::new(),
        }
    }

    pub(crate) fn typed(&mut self, what: &str, text: &str) {
        let percent = || text.trim().parse::<u32>().map_or(50, |v| v.min(100));
        match what {
            "left" => self.left = percent(),
            "right" => self.right = percent(),
            _ => {}
        }
    }

    pub(crate) fn choose(&mut self, what: &str, rest: &str) {
        let index = |max: usize| rest.parse::<usize>().ok().filter(|i| *i < max);
        match what {
            "preset" => {
                if let Some((_, rate, channels, depth)) = index(PRESETS.len()).map(|i| PRESETS[i]) {
                    self.rate = Some(rate);
                    self.channels = Some(channels);
                    self.depth = self.depths().iter().any(|d| d.0 == depth).then_some(depth);
                    // The CD preset also sets light noise shaping.
                    if rest == "0" {
                        self.dither = 0;
                        self.shaping = 1;
                    }
                }
            }
            "rate" => self.rate = rest.parse().ok(),
            "channels" => self.channels = rest.parse().ok(),
            "depth" => self.depth = rest.parse().ok(),
            "quality" => self.quality = index(QUALITY.len()).unwrap_or(self.quality),
            "dither" => self.dither = index(DITHER.len()).unwrap_or(self.dither),
            "amount" => self.amount = index(AMOUNTS.len()).unwrap_or(self.amount),
            "shaping" => self.shaping = index(SHAPING.len()).unwrap_or(self.shaping),
            _ => {}
        }
    }
}

#[cfg(all(feature = "media", not(test)))]
fn convert(c: &Convert, dest: &Path) -> Result<PathBuf, String> {
    use crate::export::convert::{convert_with, Converted, Shaping};
    use crate::export::encode::{
        DitherKind, FormatKind, NoiseShaping, OutputFormat, ResampleQuality,
    };
    let kind = FormatKind::from_extension(extension_for(&c.source))
        .ok_or("That format cannot be written.")?;
    let format = OutputFormat {
        kind,
        sample_rate: c.rate,
        channels: c.channels,
        bit_depth: c.depth,
        resample_quality: [
            ResampleQuality::Draft,
            ResampleQuality::Good,
            ResampleQuality::Best,
            ResampleQuality::Highest,
        ][c.quality],
        mix_left: c.left as f32 / 100.0,
        mix_right: c.right as f32 / 100.0,
        dither: c.dither < 3,
        dither_kind: [
            DitherKind::Triangular,
            DitherKind::Rectangular,
            DitherKind::Gaussian,
            DitherKind::Triangular,
        ][c.dither],
        dither_amount: AMOUNTS[c.amount].0,
        noise_shaping: [
            NoiseShaping::None,
            NoiseShaping::Light,
            NoiseShaping::Strong,
        ][c.shaping],
        ..OutputFormat::default()
    };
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
