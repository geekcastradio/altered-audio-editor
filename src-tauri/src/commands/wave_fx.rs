// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Voice Chain in the Waveform editor: the chain plays as a preview on
//! the open file, and Apply writes it into the audio. Apply renders the
//! selection (or the whole file) through the chain into a new file; the
//! interface swaps that stretch in as one undoable edit, like any other
//! destructive edit.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use crate::app_core::AppCore;
use tauri::async_runtime::spawn_blocking;
use tauri::State;

use super::spectral::{by_pairs, render_n, snapshot, write_n, SpectralResult};
use super::wave::OpenWave;
use crate::dsp::effects::{context_wanted, fill_gap, ChainProcessor, FillTexture};
use crate::dsp::roomtone;
use crate::export::mixdown;
use crate::session::model::EffectChain;

/// Audio before the range the chain hears first, so filters and level
/// detectors have settled when the range starts.
pub(super) const WARM_SECONDS: f64 = 0.25;
/// Blend from the untouched audio into the processed audio, and back,
/// at each end of the range, so a change in level there is not a step.
const EDGE_SECONDS: f64 = 0.005;

/// Runs `chain` over timeline samples `start..end` of `audio`, a stereo
/// render that starts `warm` frames before `start` and runs `latency`
/// frames past `end`. Returns the processed range, `end - start` frames.
pub fn process_range(
    chain: &mut ChainProcessor,
    audio: &[f32],
    warm: usize,
    frames: usize,
    edge: usize,
) -> Vec<f32> {
    process_range_with(chain, audio, warm, frames, edge, &mut |_| true).unwrap_or_default()
}

/// [`process_range`], telling `step` how far along it is (0 to 1) after
/// each block. None when `step` answers false, which is how Cancel stops it.
pub fn process_range_with(
    chain: &mut ChainProcessor,
    audio: &[f32],
    warm: usize,
    frames: usize,
    edge: usize,
    step: &mut dyn FnMut(f32) -> bool,
) -> Option<Vec<f32>> {
    let latency = chain.latency();
    let mut wet = audio.to_vec();
    let total = wet.len().max(1) as f32;
    let mut done = 0usize;
    for block in wet.chunks_mut(4096 * 2) {
        chain.process(block);
        done += block.len();
        if !step(done as f32 / total) {
            return None;
        }
    }
    let dry = audio.as_chunks::<2>().0;
    let wet = wet.as_chunks::<2>().0;
    let edge = edge.min(frames / 2);
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let d = dry.get(warm + i).copied().unwrap_or([0.0; 2]);
        let w = wet.get(warm + latency + i).copied().unwrap_or([0.0; 2]);
        let k = if edge == 0 {
            1.0
        } else {
            let from_edge = i.min(frames - 1 - i);
            (from_edge as f32 / edge as f32).min(1.0)
        };
        out.push(d[0] + (w[0] - d[0]) * k);
        out.push(d[1] + (w[1] - d[1]) * k);
    }
    Some(out)
}

/// The chain's look-ahead once its plug-ins have settled. Some plug-ins
/// report a delay at load and a different one after they have started
/// processing (or only then), so a few blocks of silence go through a
/// throwaway copy first, and the answer is read after they are done.
fn settled_latency(chain: &EffectChain, rate: u32) -> Option<usize> {
    let mut c = ChainProcessor::new(chain, rate)?;
    if chain
        .slots
        .iter()
        .any(|s| s.enabled && crate::plugins::is_plugin(&s.effect))
    {
        let mut silence = vec![0f32; 4096 * 2];
        for _ in 0..4 {
            silence.fill(0.0);
            c.process(&mut silence);
        }
        // A plug-in tells the host about a changed delay on its own thread.
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    Some(c.latency())
}

/// Runs `chain` over the `frames` frames of `audio` (`n` channels at `rate`)
/// that start `skip` frames in, the way Apply does, and returns just that
/// stretch. The audio before it warms the chain up; a few frames of silence
/// are added after it for the chain's look-ahead. None when the chain is
/// empty or bypassed, so the caller keeps the audio as it is.
pub(crate) fn chain_over_range(
    chain: &EffectChain,
    audio: &[f32],
    n: usize,
    rate: u32,
    skip: usize,
    frames: usize,
) -> Result<Option<Vec<f32>>, String> {
    let Some(latency) = settled_latency(chain, rate) else {
        return Ok(None);
    };
    let mut padded = audio.to_vec();
    padded.resize(audio.len() + latency * n.max(1), 0.0);
    let edge = (f64::from(rate) * EDGE_SECONDS) as usize;
    by_pairs(&padded, n, |st| {
        let mut c = ChainProcessor::new(chain, rate)
            .ok_or("The Voice Chain is empty or bypassed, so there is nothing to apply.")?;
        process_range_with(&mut c, st, skip, frames, edge, &mut |_| true)
            .ok_or_else(|| "Cancelled.".to_string())
    })
    .map(Some)
}

/// Renders `start..end` of the open file through `chain` into a new
/// file in the app's cache folder, for the interface to swap in.
#[tauri::command]
pub async fn wave_apply_chain(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    cancel: State<'_, super::export::ExportCancel>,
    chain: EffectChain,
    start: u64,
    end: u64,
) -> Result<SpectralResult, String> {
    let session = snapshot(&wave)?;
    let dir = app.cache_root()?.join("wave-fx");
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    let progress = app.inner().clone();
    spawn_blocking(move || -> Result<SpectralResult, String> {
        let rate = session.sample_rate;
        let total = mixdown::session_end(&session);
        let end = end.min(total);
        if end <= start {
            return Err("Select some audio first, or apply to the whole file.".into());
        }
        let empty = || "The Voice Chain is empty or bypassed, so there is nothing to apply.";
        let latency = settled_latency(&chain, rate).ok_or(empty())?;
        let warm = (f64::from(rate) * WARM_SECONDS) as usize;
        let from = start as i64 - warm as i64;
        let to = end as i64 + latency as i64;
        let (audio, n) = render_n(&session, from, to);
        let frames = (end - start) as usize;
        let edge = (f64::from(rate) * EDGE_SECONDS) as usize;
        // A multichannel file goes through the chain a pair of channels at a time.
        // Progress runs 0 to 1 across all the channel pairs, as "export-progress".
        let pairs = n.div_ceil(2).max(1);
        let pair = AtomicUsize::new(0);
        let mut last = -1.0f32;
        let out = by_pairs(&audio, n, |st| {
            let mut c = ChainProcessor::new(&chain, rate).ok_or(empty())?;
            let p = pair.fetch_add(1, Ordering::Relaxed);
            process_range_with(&mut c, st, warm, frames, edge, &mut |f| {
                if flag.load(Ordering::Relaxed) {
                    return false;
                }
                let whole = (p as f32 + f) / pairs as f32;
                if whole - last >= 0.01 || whole >= 1.0 {
                    last = whole;
                    let _ = progress.emit(
                        "export-progress",
                        serde_json::json!({ "done": (whole * 1000.0) as u64, "total": 1000u64 }),
                    );
                }
                true
            })
            .ok_or_else(|| "Cancelled.".to_string())
        })?;
        let media = write_n(&dir, "voice-chain", &out, n, 0, frames, rate)?;
        Ok(SpectralResult { media, start, end })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The most audio a picture of the previewed chain is made for at once (five minutes).
const PREVIEW_MAX_SECONDS: f64 = 300.0;

/// The newest waveform preview asked for. An older one that still runs sees that it is not the
/// newest and stops, so changing a setting quickly does not pile up work.
static PREVIEW_RUN: AtomicU64 = AtomicU64::new(0);

/// Stops the waveform preview that is being made, when it is not wanted any more.
#[tauri::command]
pub fn wave_preview_cancel() {
    PREVIEW_RUN.fetch_add(1, Ordering::SeqCst);
}

/// What the previewed Voice Chain makes of `start..end` of the open file, as the lowest and
/// highest sample of each of `columns` equal slices per channel, for drawing the waveform as it
/// will sound. Nothing is written. Little-endian: a u32 channel count, a u32 column count, then
/// per column and channel a lowest and a highest f32. Empty when the chain is empty or bypassed,
/// or the stretch is longer than five minutes.
#[tauri::command]
pub async fn wave_preview_columns(
    wave: State<'_, OpenWave>,
    chain: EffectChain,
    start: u64,
    end: u64,
    columns: u32,
) -> Result<tauri::ipc::Response, String> {
    let session = snapshot(&wave)?;
    let mine = PREVIEW_RUN.fetch_add(1, Ordering::SeqCst) + 1;
    let wanted = move || PREVIEW_RUN.load(Ordering::SeqCst) == mine;
    spawn_blocking(move || -> Result<Vec<u8>, String> {
        let rate = session.sample_rate;
        let total = mixdown::session_end(&session);
        let end = end.min(total);
        let columns = columns.clamp(1, 8192) as usize;
        if end <= start || (end - start) as f64 > PREVIEW_MAX_SECONDS * f64::from(rate) {
            return Ok(Vec::new());
        }
        if !wanted() {
            return Ok(Vec::new());
        }
        let Some(latency) = settled_latency(&chain, rate) else {
            return Ok(Vec::new());
        };
        let warm = (f64::from(rate) * WARM_SECONDS) as usize;
        let from = start as i64 - warm as i64;
        let to = end as i64 + latency as i64;
        let (audio, n) = render_n(&session, from, to);
        let frames = (end - start) as usize;
        let edge = (f64::from(rate) * EDGE_SECONDS) as usize;
        let out = by_pairs(&audio, n, |st| {
            let mut c = ChainProcessor::new(&chain, rate).ok_or("The Voice Chain is empty.")?;
            process_range_with(&mut c, st, warm, frames, edge, &mut |_| wanted())
                .ok_or_else(|| "Cancelled.".to_string())
        })?;
        Ok(preview_bytes(&out, n, columns))
    })
    .await
    .map_err(|e| e.to_string())?
    .map(tauri::ipc::Response::new)
}

/// Lowest and highest sample per column and channel of interleaved `audio`, as the bytes
/// `wave_preview_columns` returns.
fn preview_bytes(audio: &[f32], n: usize, columns: usize) -> Vec<u8> {
    let n = n.max(1);
    let frames = audio.len() / n;
    let mut bytes = Vec::with_capacity(8 + columns * n * 8);
    bytes.extend_from_slice(&(n as u32).to_le_bytes());
    bytes.extend_from_slice(&(columns as u32).to_le_bytes());
    for j in 0..columns {
        let a = j * frames / columns;
        let b = ((j + 1) * frames / columns).max(a + 1).min(frames);
        for c in 0..n {
            let (mut lo, mut hi) = (0f32, 0f32);
            for f in a..b {
                let v = audio[f * n + c];
                lo = lo.min(v);
                hi = hi.max(v);
            }
            bytes.extend_from_slice(&lo.to_le_bytes());
            bytes.extend_from_slice(&hi.to_le_bytes());
        }
    }
    bytes
}

/// Fill with Room Tone: what it made, and where the tone came from.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomToneResult {
    pub media: crate::session::model::MediaRef,
    pub start: u64,
    pub end: u64,
    /// Timeline sample where the room tone was taken from.
    pub source_start: u64,
    /// Level of that tone, dBFS RMS.
    pub source_db: f64,
}

/// A quiet room is quieter than this. Anything louder is speech or music, not a floor.
const ROOM_TONE_CEILING_DB: f64 = -40.0;

/// Windows rendered per pass while looking for room tone (30 seconds).
const SCAN_WINDOWS: usize = 600;

/// Waveform editor Fill with Room Tone on `start..end`: finds the quietest
/// second of the file outside that range, builds room tone of the same level
/// and tone from it, and writes it over the range. The interface swaps the
/// result in; Undo takes it back.
#[tauri::command]
pub async fn wave_room_tone(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    cancel: State<'_, super::export::ExportCancel>,
    start: u64,
    end: u64,
) -> Result<RoomToneResult, String> {
    let session = snapshot(&wave)?;
    let dir = app.cache_root()?.join("wave-fx");
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    let progress = app.inner().clone();
    spawn_blocking(move || -> Result<RoomToneResult, String> {
        let rate = session.sample_rate;
        let total = mixdown::session_end(&session);
        let end = end.min(total);
        if end <= start {
            return Err("Select the part to fill first.".into());
        }
        let win = ((f64::from(rate) * roomtone::WINDOW_SECONDS) as usize).max(1);
        let windows = total as usize / win;
        // Keep the tone away from the part being replaced and its edges.
        let guard = 2 * win as u64;
        let (lo, hi) = (start.saturating_sub(guard), end + guard);
        let mut powers: Vec<Option<f64>> = Vec::with_capacity(windows);
        let mut w0 = 0usize;
        while w0 < windows {
            if flag.load(Ordering::Relaxed) {
                return Err("Cancelled.".into());
            }
            let w1 = (w0 + SCAN_WINDOWS).min(windows);
            let (audio, n) = render_n(&session, (w0 * win) as i64, (w1 * win) as i64);
            for w in w0..w1 {
                let from = (w * win) as u64;
                let to = from + win as u64;
                let a = (w - w0) * win * n;
                let slice = audio.get(a..a + win * n);
                let usable = from >= hi || to <= lo;
                powers.push(match slice {
                    Some(s) if usable && !s.is_empty() => {
                        let p = s.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / s.len() as f64;
                        (p >= roomtone::SILENT_POWER).then_some(p)
                    }
                    _ => None,
                });
            }
            let _ = progress.emit(
                "export-progress",
                serde_json::json!({ "done": w1 as u64, "total": windows as u64 }),
            );
            w0 = w1;
        }
        let run = roomtone::quietest_run(&powers, roomtone::SOURCE_WINDOWS).ok_or(
            "There is no quiet stretch of room tone to copy. Record a few seconds of the room, then try again.",
        )?;
        let mean = powers[run..run + roomtone::SOURCE_WINDOWS]
            .iter()
            .flatten()
            .sum::<f64>()
            / roomtone::SOURCE_WINDOWS as f64;
        let source_db = 10.0 * mean.log10();
        if source_db > ROOM_TONE_CEILING_DB {
            return Err(format!(
                "The quietest second of this file is {source_db:.0} dBFS, too loud to be room tone. Record a few seconds of the room, then try again."
            ));
        }
        let from = (run * win) as i64;
        let (src, n) = render_n(&session, from, from + (roomtone::SOURCE_WINDOWS * win) as i64);
        let frames = (end - start) as usize;
        let seed = start ^ (end << 21) ^ 0x9E37_79B9;
        let fill = by_pairs(&src, n, |st| {
            roomtone::synthesize(st, frames, rate, seed)
                .ok_or_else(|| "The room tone is too short to copy.".to_string())
        })?;
        let (orig, _) = render_n(&session, start as i64, end as i64);
        let edge = (f64::from(rate) * 0.01) as usize;
        let out = roomtone::blend(&orig, &fill, n, edge);
        let media = write_n(&dir, "room-tone", &out, n, 0, frames, rate)?;
        Ok(RoomToneResult {
            media,
            start,
            end,
            source_start: from as u64,
            source_db,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The longest stretch Fill Single Click will fill. Two clicks close together
/// (about 40 ms) go in one selection.
const FILL_CLICK_LONGEST_SECONDS: f64 = 0.100;

/// Waveform editor Fill Single Click on `start..end`: replaces the selected
/// stretch with a fill built from the audio on each side (a short model of
/// that sound, plus noise at its level), on every channel. The interface
/// swaps the result in as one undoable edit.
#[tauri::command]
pub async fn wave_fill_click(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    start: u64,
    end: u64,
    texture: Option<String>,
) -> Result<SpectralResult, String> {
    let session = snapshot(&wave)?;
    let dir = app.cache_root()?.join("wave-fx");
    let texture = FillTexture::from_name(texture.as_deref());
    spawn_blocking(move || -> Result<SpectralResult, String> {
        let rate = session.sample_rate;
        let total = mixdown::session_end(&session);
        let end = end.min(total);
        if end <= start {
            return Err("Select the click first.".into());
        }
        if (end - start) as f64 > f64::from(rate) * FILL_CLICK_LONGEST_SECONDS {
            return Err(
                "Fill Single Click is for one click at a time. Select 100 ms or less around it."
                    .into(),
            );
        }
        let want = context_wanted(rate, (end - start) as usize) as u64;
        let lead = start.min(want);
        let tail = (total - end).min(want);
        if lead < 2 || tail < 2 {
            return Err("The click is too close to the start or end of the file to fill.".into());
        }
        let (from, to) = (start - lead, end + tail);
        let (audio, n) = render_n(&session, from as i64, to as i64);
        let frames = audio.len() / n.max(1);
        if frames < (to - from) as usize {
            return Err("Could not read the audio around the click.".into());
        }
        let (s, e) = (lead as usize, lead as usize + (end - start) as usize);
        let mut out = audio.clone();
        for c in 0..n {
            let mut ch: Vec<f32> = audio.iter().skip(c).step_by(n).copied().collect();
            // The same selection always gives the same fill; each channel draws its own noise.
            let seed = start ^ (c as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            if !fill_gap(&mut ch, s, e, rate, seed, texture) {
                return Err(
                    "The click is too close to the start or end of the file to fill.".into(),
                );
            }
            for (i, v) in ch.into_iter().enumerate().take(frames) {
                out[i * n + c] = v;
            }
        }
        let media = write_n(&dir, "fill-click", &out, n, s, e - s, rate)?;
        Ok(SpectralResult { media, start, end })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Stretches `audio` (stereo interleaved) to exactly `frames` frames,
/// keeping its pitch.
pub fn stretch_to(audio: &[f32], frames: usize, rate: u32) -> Vec<f32> {
    let have = audio.len() / 2;
    if have == 0 || frames == 0 {
        return vec![0.0; frames * 2];
    }
    let ratio = frames as f64 / have as f64;
    let mut st = crate::dsp::stretch::Stretcher::new(ratio, rate);
    let mut out = Vec::with_capacity(frames * 2 + 8192);
    for block in audio.chunks(8192 * 2) {
        st.push(block);
        st.pull(&mut out);
    }
    st.finish();
    st.pull(&mut out);
    out.resize(frames * 2, 0.0);
    out
}

/// Waveform editor Stretch: makes `start..end` of the open file last
/// `frames` frames, keeping its pitch (a 31.3 second spot read in 30).
/// The interface swaps the result in and moves what follows.
#[tauri::command]
pub async fn wave_stretch(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    start: u64,
    end: u64,
    frames: u64,
) -> Result<SpectralResult, String> {
    let session = snapshot(&wave)?;
    let dir = app.cache_root()?.join("wave-fx");
    spawn_blocking(move || -> Result<SpectralResult, String> {
        let rate = session.sample_rate;
        let end = end.min(mixdown::session_end(&session));
        if end <= start {
            return Err("Select some audio first, or stretch the whole file.".into());
        }
        let len = end - start;
        let ratio = frames as f64 / len as f64;
        if !(0.25..=4.0).contains(&ratio) {
            return Err("Stretch works from a quarter to four times the length.".into());
        }
        let (audio, n) = render_n(&session, start as i64, end as i64);
        let out = by_pairs(&audio, n, |st| Ok(stretch_to(st, frames as usize, rate)))?;
        let media = write_n(&dir, "stretch", &out, n, 0, frames as usize, rate)?;
        Ok(SpectralResult { media, start, end })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The result of Pitch Tune or Pitch Curve: the new stretch, and what was found in it.
#[derive(Debug, serde::Serialize)]
pub struct PitchEditResult {
    pub media: crate::session::model::MediaRef,
    pub start: u64,
    pub end: u64,
    pub report: crate::dsp::pitchedit::Report,
}

/// Waveform editor Pitch Tune and Pitch Curve on `start..end`: corrects the pitch of a voice
/// toward a key, or bends it along a drawn line. Parts with no clear pitch are left as they
/// are. The interface swaps the result in; Undo takes it back.
#[tauri::command]
pub async fn wave_pitch_edit(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    start: u64,
    end: u64,
    edit: crate::dsp::pitchedit::Edit,
) -> Result<PitchEditResult, String> {
    let session = snapshot(&wave)?;
    let dir = app.cache_root()?.join("wave-fx");
    spawn_blocking(move || -> Result<PitchEditResult, String> {
        let rate = session.sample_rate;
        let end = end.min(mixdown::session_end(&session));
        if end <= start {
            return Err("Select some audio first, or use the whole file.".into());
        }
        let (audio, n) = render_n(&session, start as i64, end as i64);
        let (out, report) = crate::dsp::pitchedit::apply(&audio, n, rate, &edit);
        if report.voiced == 0 {
            return Err("No clear pitch was found in this audio. Select a stretch of a single voice or instrument.".into());
        }
        let frames = (end - start) as usize;
        let media = write_n(&dir, "pitch", &out, n, 0, frames, rate)?;
        Ok(PitchEditResult { media, start, end, report })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Reverse (play backwards) or invert (flip polarity) audio of `n` interleaved channels.
fn reverse_or_invert(audio: &[f32], n: usize, mode: &str) -> Result<Vec<f32>, String> {
    let n = n.max(1);
    match mode {
        "invert" => Ok(audio.iter().map(|v| -v).collect()),
        "reverse" => Ok(audio.chunks_exact(n).rev().flatten().copied().collect()),
        _ => Err("Unknown edit.".into()),
    }
}

/// Waveform editor Reverse and Invert on `start..end` (mode "reverse" or
/// "invert"). The interface swaps the result in; Undo takes it back.
#[tauri::command]
pub async fn wave_reverse_invert(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    start: u64,
    end: u64,
    mode: String,
) -> Result<SpectralResult, String> {
    let session = snapshot(&wave)?;
    let dir = app.cache_root()?.join("wave-fx");
    spawn_blocking(move || -> Result<SpectralResult, String> {
        let rate = session.sample_rate;
        let end = end.min(mixdown::session_end(&session));
        if end <= start {
            return Err("Select some audio first, or use the whole file.".into());
        }
        let (audio, n) = render_n(&session, start as i64, end as i64);
        let out = reverse_or_invert(&audio, n, &mode)?;
        let frames = (end - start) as usize;
        let media = write_n(&dir, &mode, &out, n, 0, frames, rate)?;
        Ok(SpectralResult { media, start, end })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Where one output channel of a one-channel edit comes from: the file
/// before the edit or after it, and which of its channels (from 0).
#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct ChannelSource {
    pub after: bool,
    pub channel: u8,
}

/// Builds `take.len()` channels from two renders of `n` interleaved
/// channels, each output channel as `take` says.
pub fn merge_channels(before: &[f32], after: &[f32], n: usize, take: &[ChannelSource]) -> Vec<f32> {
    let n = n.max(1);
    let frames = before.len() / n;
    let mut out = Vec::with_capacity(frames * take.len());
    for i in 0..frames {
        for t in take {
            let src = if t.after { after } else { before };
            let c = usize::from(t.channel).min(n - 1);
            out.push(src.get(i * n + c).copied().unwrap_or(0.0));
        }
    }
    out
}

/// An edit limited to one channel of a stereo file in the Waveform
/// editor: `op` is applied to a copy, `start..end` of the copy and of the
/// file as it is are rendered, and each output channel is taken from one
/// of them as `take` says. The interface swaps the result in, so the
/// other channel keeps exactly what it had.
#[tauri::command]
pub async fn wave_channel_edit(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    op: crate::session::ops::Op,
    start: u64,
    end: u64,
    take: Vec<ChannelSource>,
) -> Result<SpectralResult, String> {
    let before = snapshot(&wave)?;
    let dir = app.cache_root()?.join("wave-fx");
    spawn_blocking(move || -> Result<SpectralResult, String> {
        let end = end.min(mixdown::session_end(&before));
        if end <= start {
            return Err("Select some audio first.".into());
        }
        let mut after = before.clone();
        crate::session::ops::apply(&mut after, &op).map_err(|e| e.to_string())?;
        let (a, n) = render_n(&before, start as i64, end as i64);
        let (b, _) = render_n(&after, start as i64, end as i64);
        if take.len() != n {
            return Err("The channel buttons don't match the file. Open it again.".into());
        }
        let out = merge_channels(&a, &b, n, &take);
        let frames = (end - start) as usize;
        let media = write_n(&dir, "channel-edit", &out, n, 0, frames, before.sample_rate)?;
        Ok(SpectralResult { media, start, end })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::model::EffectSlot;

    fn gain_chain(db: f64) -> EffectChain {
        let mut c = EffectChain::default();
        c.slots.push(EffectSlot {
            id: crate::session::model::new_id(),
            effect: "altaudio.gain".into(),
            enabled: true,
            params: [("gain".to_string(), db)].into_iter().collect(),
            preset: None,
            sidechain: None,
            plugin_state: None,
            data: None,
            position: None,
        });
        c
    }

    #[test]
    fn a_range_runs_through_the_chain_and_an_empty_chain_leaves_it_alone() {
        let rate = 48_000u32;
        let tone: Vec<f32> = (0..rate as usize * 2)
            .flat_map(|i| {
                let v = (i as f32 * 0.05).sin() * 0.1;
                [v, v]
            })
            .collect();
        let (skip, frames) = (12_000usize, 48_000usize);
        // +6 dB roughly doubles the stretch, and only that stretch comes back.
        let out = chain_over_range(&gain_chain(6.0), &tone, 2, rate, skip, frames)
            .unwrap()
            .expect("an active chain");
        assert_eq!(out.len(), frames * 2);
        let mid = frames / 2;
        let (a, b) = (tone[(skip + mid) * 2], out[mid * 2]);
        assert!((b / a - 1.995).abs() < 0.02, "{a} became {b}");
        // Mono runs through both sides and back.
        let mono: Vec<f32> = tone.iter().step_by(2).copied().collect();
        let m = chain_over_range(&gain_chain(6.0), &mono, 1, rate, skip, frames)
            .unwrap()
            .unwrap();
        assert_eq!(m.len(), frames);
        // No slots, or a bypassed chain, changes nothing.
        let empty = EffectChain::default();
        assert!(chain_over_range(&empty, &tone, 2, rate, skip, frames)
            .unwrap()
            .is_none());
        let mut off = gain_chain(6.0);
        off.enabled = false;
        assert!(chain_over_range(&off, &tone, 2, rate, skip, frames)
            .unwrap()
            .is_none());
    }

    #[test]
    fn multichannel_audio_runs_a_pair_at_a_time() {
        // Three channels, two frames: pairs 1-2 and 3 (with silence beside it).
        let audio = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut calls = 0;
        let out = by_pairs(&audio, 3, |st| {
            calls += 1;
            Ok(st.iter().map(|v| v * 10.0).collect())
        })
        .unwrap();
        assert_eq!(calls, 2, "a fresh run for each pair");
        assert_eq!(out, vec![10.0, 20.0, 30.0, 40.0, 50.0, 60.0]);
        // Mono goes through both sides and back.
        let mono = by_pairs(&[0.5, 0.25], 1, |st| Ok(st.to_vec())).unwrap();
        assert_eq!(mono, vec![0.5, 0.25]);
    }

    #[test]
    fn merges_channels_from_before_and_after() {
        let before = vec![1.0f32, 2.0, 3.0, 4.0];
        let after = vec![10.0f32, 20.0, 30.0, 40.0];
        let left_edit = [
            ChannelSource {
                after: true,
                channel: 0,
            },
            ChannelSource {
                after: false,
                channel: 1,
            },
        ];
        assert_eq!(
            merge_channels(&before, &after, 2, &left_edit),
            vec![10.0, 2.0, 30.0, 4.0]
        );
        // Left copied onto the right.
        let copy = [
            ChannelSource {
                after: false,
                channel: 0,
            },
            ChannelSource {
                after: true,
                channel: 0,
            },
        ];
        assert_eq!(
            merge_channels(&before, &after, 2, &copy),
            vec![1.0, 10.0, 3.0, 30.0]
        );
    }

    #[test]
    fn reverse_and_invert() {
        let audio = vec![0.1f32, -0.1, 0.2, -0.2, 0.3, -0.3];
        let r = reverse_or_invert(&audio, 2, "reverse").unwrap();
        assert_eq!(r, vec![0.3, -0.3, 0.2, -0.2, 0.1, -0.1]);
        let i = reverse_or_invert(&audio, 2, "invert").unwrap();
        assert_eq!(i, vec![-0.1, 0.1, -0.2, 0.2, -0.3, 0.3]);
        assert!(reverse_or_invert(&audio, 2, "x").is_err());
    }

    #[test]
    fn stretch_to_hits_the_length_and_keeps_the_pitch() {
        let rate = 48_000;
        let tone: Vec<f32> = (0..rate as usize)
            .flat_map(|i| {
                let v = (std::f32::consts::TAU * 220.0 * i as f32 / rate as f32).sin() * 0.5;
                [v, v]
            })
            .collect();
        let out = stretch_to(&tone, 45_600, rate);
        assert_eq!(out.len(), 45_600 * 2);
        let mid = &out[10_000 * 2..30_000 * 2];
        let crossings = mid
            .chunks(2)
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| (w[0][0] < 0.0) != (w[1][0] < 0.0))
            .count();
        // 20,000 frames of 220 Hz cross zero about 183 times, stretched or not.
        assert!((170..=196).contains(&crossings), "{crossings}");
    }

    #[test]
    fn processes_the_range_and_blends_at_the_edges() {
        let mut c = ChainProcessor::new(&gain_chain(-6.0206), 48_000).unwrap();
        let audio = vec![1.0f32; 300 * 2];
        let out = process_range(&mut c, &audio, 100, 100, 10);
        assert_eq!(out.len(), 200);
        assert!((out[0] - 1.0).abs() < 1e-6, "starts as it was");
        assert!((out[100] - 0.5).abs() < 1e-3, "middle is processed");
        assert!((out[199] - 1.0).abs() < 0.06, "ends close to as it was");
    }

    #[test]
    fn look_ahead_is_trimmed_so_audio_stays_in_place() {
        let mut lim = EffectChain::default();
        lim.slots.push(EffectSlot {
            id: crate::session::model::new_id(),
            effect: "altaudio.limiter".into(),
            enabled: true,
            params: [("ceiling".to_string(), 0.0), ("lookahead".to_string(), 5.0)]
                .into_iter()
                .collect(),
            preset: None,
            sidechain: None,
            plugin_state: None,
            data: None,
            position: None,
        });
        let mut c = ChainProcessor::new(&lim, 48_000).unwrap();
        let lat = c.latency();
        assert!(lat > 0);
        // A click 50 frames into the range.
        let warm = 1_000;
        let frames = 2_000;
        let mut audio = vec![0f32; (warm + frames + lat) * 2];
        audio[(warm + 50) * 2] = 0.5;
        let out = process_range(&mut c, &audio, warm, frames, 0);
        let at = out.iter().step_by(2).position(|v| v.abs() > 0.4);
        assert_eq!(at, Some(50));
    }
}

#[cfg(test)]
mod preview_tests {
    use super::preview_bytes;

    #[test]
    fn columns_hold_the_lowest_and_highest_sample_of_each_slice() {
        // Mono ramp -1..1 over 8 frames, 4 columns of 2 frames each.
        let audio: Vec<f32> = (0..8).map(|i| -1.0 + i as f32 * (2.0 / 7.0)).collect();
        let bytes = preview_bytes(&audio, 1, 4);
        let head = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        assert_eq!((head(0), head(4)), (1, 4));
        let v: Vec<f32> = bytes[8..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        assert_eq!(v.len(), 8);
        assert!((v[0] + 1.0).abs() < 1e-6 && v[1] <= 0.0, "{v:?}");
        assert!((v[7] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn two_channels_are_kept_apart() {
        let audio = [0.5f32, -0.25, 0.5, -0.25];
        let bytes = preview_bytes(&audio, 2, 1);
        let v: Vec<f32> = bytes[8..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        assert_eq!(v, vec![0.0, 0.5, -0.25, 0.0]);
    }
}
