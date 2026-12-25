// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The slow half of the spectrum: the spectrogram, the pitch line and the spectral edits, all made
//! off the window's thread with the app's own `dsp::spectral`. What they are given is what the open
//! file sounds like now, edits and all.

use crate::dsp::spectral::{self, Action, Mask, FFT_SIZE};
use crate::live::LiveTrack;
use crate::multitrack::{Levels, Slot};
use crate::sound::{mix_into, Source};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

/// Reads interleaved stereo from `from`, which may be before the file's start (silence there).
fn read_stereo(sources: &[Source], from: i64, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; frames * 2];
    let skip = (-from).clamp(0, frames as i64) as usize;
    let mut scratch = Vec::new();
    let mut at = from.max(0) as u64;
    for piece in out[skip * 2..].chunks_mut(65_536 * 2) {
        mix_into(sources, at, piece, &mut scratch, false);
        at += piece.len() as u64 / 2;
    }
    out
}

/// One value a frame: the left, the right, or both together.
fn one_side(stereo: &[f32], side: Option<usize>) -> impl Iterator<Item = f32> + '_ {
    stereo.as_chunks::<2>().0.iter().map(move |f| match side {
        Some(k) => f[k.min(1)],
        None => (f[0] + f[1]) * 0.5,
    })
}

/// What to draw a picture of.
#[derive(Clone, Debug)]
pub struct Ask {
    pub rate: u32,
    pub start: u64,
    pub end: u64,
    pub columns: usize,
    /// Each row's edges in hertz, from the top down.
    pub hz: Vec<f32>,
    /// The frame length; 0 picks it from the zoom.
    pub fft: usize,
    pub side: Option<usize>,
    /// Columns to make first: the ones on screen.
    pub first: usize,
}

/// Part of a picture: its first column, how many, and their rows.
pub type Part = (usize, usize, Vec<u8>);

/// Columns made at a time, so a picture can be dropped when the view has moved on.
const AT_ONCE: usize = 256;

/// The spectrogram of columns `c0..c1`. Each column is one frame around its middle, so when the
/// columns are further apart than a frame only those frames are read: a whole long file costs no
/// more than a close-up.
pub fn picture(sources: &[Source], a: &Ask, c0: usize, c1: usize) -> Vec<u8> {
    let span = (a.end - a.start) as f64 / a.columns.max(1) as f64;
    let n = match a.fft {
        0 => spectral::auto_frame(span),
        f => f.clamp(256, 32_768).next_power_of_two(),
    };
    let cols = c1 - c0;
    if span > n as f64 {
        // The frames laid end to end, read back as a view exactly one frame a column.
        let mut mono = Vec::with_capacity(cols * n);
        for c in c0..c1 {
            let middle = (a.start as f64 + (c as f64 + 0.5) * span) as i64;
            let piece = read_stereo(sources, middle - (n / 2) as i64, n);
            mono.extend(one_side(&piece, a.side));
        }
        let end = (cols * n) as u64;
        return spectral::spectrogram_rows(&mono, 0, a.rate, 0, end, cols, &a.hz, n);
    }
    let start = a.start as f64 + c0 as f64 * span;
    let end = a.start as f64 + c1 as f64 * span;
    let from = start as i64 - n as i64;
    let to = end.ceil() as i64 + n as i64;
    let stereo = read_stereo(sources, from, (to - from) as usize);
    let mono: Vec<f32> = one_side(&stereo, a.side).collect();
    spectral::spectrogram_rows(
        &mono,
        from,
        a.rate,
        start.round() as u64,
        (end.round() as u64).max(start.round() as u64 + 1),
        cols,
        &a.hz,
        n,
    )
}

/// Makes the picture on its own thread, a part at a time, the ones on screen first.
pub fn start_picture(
    sources: Vec<Source>,
    ask: Ask,
    stop: Arc<AtomicBool>,
    ctx: egui::Context,
) -> Receiver<Part> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let parts = ask.columns.div_ceil(AT_ONCE);
        let mut order: Vec<usize> = (0..parts).collect();
        order.sort_by_key(|i| (i * AT_ONCE + AT_ONCE / 2).abs_diff(ask.first));
        for i in order {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let c0 = i * AT_ONCE;
            let c1 = (c0 + AT_ONCE).min(ask.columns);
            if tx
                .send((c0, c1 - c0, picture(&sources, &ask, c0, c1)))
                .is_err()
            {
                return;
            }
            ctx.request_repaint();
        }
    });
    rx
}

/// The longest stretch the pitch line covers at once, in seconds.
pub const PITCH_SECONDS: u64 = 20 * 60;

/// The pitch line of `start..end`: a value in hertz for each column, 0 where there is none.
pub fn start_pitch(
    sources: Vec<Source>,
    rate: u32,
    (start, end): (u64, u64),
    columns: usize,
    ctx: egui::Context,
) -> Receiver<Vec<f32>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let pad = FFT_SIZE as i64 * 2;
        let from = start as i64 - pad;
        let stereo = read_stereo(&sources, from, (end as i64 + pad - from) as usize);
        let mono: Vec<f32> = one_side(&stereo, None).collect();
        let _ = tx.send(spectral::pitch_track(
            &mono, from, rate, start, end, columns,
        ));
        ctx.request_repaint();
    });
    rx
}

/// What to do inside the selected area.
#[derive(Clone, Debug)]
pub enum Job {
    /// Turn it down by a linear gain (0 removes it).
    Gain(f32),
    /// Fill it from the sound around it, by a strength from 0 to 1.
    Repair(f32),
    /// Run a Voice Chain inside it only.
    Chain(Vec<Slot>, Levels),
    /// Hear only the area, through the Voice Chain when that has something on.
    Play(Vec<Slot>, Levels),
    /// Hear the area with the Voice Chain inside it, and the sound around it as it is.
    Preview(Vec<Slot>, Levels),
}

/// What came of a job.
#[derive(Debug)]
pub enum Done {
    /// The changed stretch, from a frame of the file: interleaved stereo.
    Changed(u64, Vec<f32>),
    /// A file to play, and the frame of the open file it starts at.
    Heard(std::path::PathBuf, u64),
}

/// The longest stretch Play Selected Area and the preview make, in seconds.
const MAX_PLAY_SECONDS: u64 = 300;
/// How much of the sound around the area the preview plays on each side, in seconds.
const CONTEXT_SECONDS: f64 = 2.0;
/// Audio run through the chain before the stretch, so it is settled when the stretch starts.
const WARM_SECONDS: u64 = 2;

fn on(slots: &[Slot]) -> bool {
    slots.iter().any(|s| s.enabled)
}

/// `sources` through a chain, over `from..from + frames` (`from` may be before the start).
fn chained(
    sources: Vec<Source>,
    slots: Vec<Slot>,
    levels: Levels,
    rate: u32,
    from: i64,
    frames: usize,
) -> Vec<f32> {
    let live: Arc<dyn crate::audio::LiveSource> = LiveTrack::new(sources, slots, levels, rate);
    let mut out = vec![0.0f32; frames * 2];
    let skip = (-from).clamp(0, frames as i64) as usize;
    let first = from.max(0) as u64;
    let mut at = first.saturating_sub(WARM_SECONDS * u64::from(rate));
    let mut warm = vec![0.0f32; 65_536 * 2];
    while at < first {
        let n = (first - at).min(65_536) as usize;
        live.read(at, &mut warm[..n * 2]);
        at += n as u64;
    }
    for piece in out[skip * 2..].chunks_mut(65_536 * 2) {
        live.read(at, piece);
        at += piece.len() as u64 / 2;
    }
    out
}

/// Runs `f` over each side on its own. A side that is off is left as it was, and a mono file is
/// worked on once.
fn each_side(
    stereo: &[f32],
    mono: bool,
    sides: [bool; 2],
    mut f: impl FnMut(usize, Vec<f32>) -> Vec<f32>,
) -> Vec<f32> {
    let mut out = stereo.to_vec();
    if mono {
        let done = f(0, one_side(stereo, Some(0)).collect());
        for (frame, v) in out.as_chunks_mut::<2>().0.iter_mut().zip(done) {
            *frame = [v, v];
        }
        return out;
    }
    for (k, on) in sides.into_iter().enumerate() {
        if on {
            let done = f(k, one_side(stereo, Some(k)).collect());
            for (frame, v) in out.as_chunks_mut::<2>().0.iter_mut().zip(done) {
                frame[k] = v;
            }
        }
    }
    out
}

/// The open file, as a job needs it.
#[derive(Clone, Debug)]
pub struct Open {
    pub sources: Vec<Source>,
    pub rate: u32,
    pub length: u64,
    pub mono: bool,
    /// Which sides are worked on.
    pub sides: [bool; 2],
}

pub fn run(open: Open, mask: &Mask, job: Job) -> Result<Done, String> {
    let (m0, m1) = mask.span();
    let start = m0.max(0.0) as u64;
    let end = (m1.max(0.0).ceil() as u64).min(open.length);
    if end <= start || mask.data.iter().all(|v| *v == 0) {
        return Err("Select an area of the spectrum first.".into());
    }
    let n = FFT_SIZE as u64;
    let rate = open.rate;
    let hears = matches!(job, Job::Play(..) | Job::Preview(..));
    let around = match job {
        Job::Play(..) => 0,
        Job::Preview(..) => (CONTEXT_SECONDS * f64::from(rate)) as u64,
        _ => n,
    };
    let a = start.saturating_sub(around);
    let b = (end + around).min(open.length);
    if hears && b - a > MAX_PLAY_SECONDS * u64::from(rate) {
        return Err("Select a shorter stretch (up to five minutes) to hear it.".into());
    }
    // One more frame on each side, so the stretch rebuilds fully.
    let from = a as i64 - n as i64;
    let frames = (b - a + 2 * n) as usize;
    let audio = read_stereo(&open.sources, from, frames);
    let origin = from as f64;
    let changed = |action: Action| {
        each_side(&audio, open.mono, open.sides, |_, mut ch| {
            spectral::process_channel(&mut ch, rate, origin, mask, action);
            ch
        })
    };
    let cut = |all: &[f32]| all[n as usize * 2..(n + b - a) as usize * 2].to_vec();
    let within = |slots: Vec<Slot>, levels: Levels| -> Result<Vec<f32>, String> {
        if !on(&slots) {
            return Err(
                "The Voice Chain is empty or switched off, so there is nothing to apply.".into(),
            );
        }
        let wet = chained(open.sources.clone(), slots, levels, rate, from, frames);
        Ok(each_side(&audio, open.mono, open.sides, |k, dry| {
            let wet: Vec<f32> = one_side(&wet, Some(k)).collect();
            spectral::apply_inside(&dry, &wet, rate, origin, mask)
        }))
    };
    match job {
        Job::Gain(g) => Ok(Done::Changed(a, cut(&changed(Action::Gain(g))))),
        Job::Repair(s) => Ok(Done::Changed(a, cut(&changed(Action::Repair(s))))),
        Job::Chain(slots, levels) => Ok(Done::Changed(a, cut(&within(slots, levels)?))),
        Job::Preview(slots, levels) => {
            Ok(Done::Heard(write(&cut(&within(slots, levels)?), rate)?, a))
        }
        Job::Play(slots, levels) => {
            let kept = each_side(&audio, open.mono, [true; 2], |k, ch| {
                if open.sides[k] || open.mono {
                    spectral::keep_inside(&ch, rate, origin, mask)
                } else {
                    vec![0.0; ch.len()]
                }
            });
            let kept = cut(&kept);
            let heard = if on(&slots) {
                let frames = kept.len() / 2;
                let alone = Source::plain(kept.into(), 0, 0, frames as u64, 1.0);
                chained(vec![alone], slots, levels, rate, 0, frames)
            } else {
                kept
            };
            Ok(Done::Heard(write(&heard, rate)?, a))
        }
    }
}

/// Writes what is to be heard to one temporary file, over the last one.
fn write(stereo: &[f32], rate: u32) -> Result<std::path::PathBuf, String> {
    use std::sync::atomic::AtomicU32;
    static TURN: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("aae-native-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Two names in turn: the player may still hold the last one.
    let turn = TURN.fetch_add(1, Ordering::Relaxed) % 2;
    let path = dir.join(format!("selected-area-{turn}.wav"));
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(&path, spec).map_err(|e| e.to_string())?;
    for v in stereo {
        w.write_sample(*v).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn start(open: Open, mask: Mask, job: Job) -> Receiver<Result<Done, String>> {
    let (tx, rx): (Sender<_>, _) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run(open, &mask, job));
    });
    rx
}
