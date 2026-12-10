// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Spectral view and spectral edits on the Waveform editor's file.
//! Both render the edit list first, so they see exactly what plays.

use std::sync::atomic::AtomicBool;

use crate::app_core::AppCore;
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Response;
use tauri::State;

use super::wave::OpenWave;
use crate::dsp::spectral::{self, Action, Mask, FFT_SIZE};
use crate::export::mixdown::{self, MixdownRequest};
use crate::session::model::{new_id, ChannelLayout, ChannelMix, ChannelSend, MediaRef, Session};

/// Longest stretch the view draws at once. Zoom in for longer files.
pub const MAX_VIEW_SECONDS: u64 = 20 * 60;

/// Renders `from..to` (timeline samples, `from` may be negative) as
/// stereo interleaved, with silence where there is no audio.
pub(crate) fn render(session: &Session, from: i64, to: i64) -> Vec<f32> {
    let len = (to - from).max(0) as usize;
    let mut out = vec![0f32; len * 2];
    let a = from.max(0) as u64;
    let b = to.max(0) as u64;
    if b <= a {
        return out;
    }
    let req = MixdownRequest {
        range: Some((a, b)),
        clip_only: true,
        ..Default::default()
    };
    let mut at = ((a as i64 - from) as usize) * 2;
    let _ = mixdown::render_mix(
        session,
        &req,
        &AtomicBool::new(false),
        |_, _| {},
        |block| {
            let end = (at + block.len()).min(out.len());
            out[at..end].copy_from_slice(&block[..end - at]);
            at = end;
            Ok(())
        },
    );
    out
}

/// The open file's edit list, without the Voice Chain being previewed
/// on it: edits see the file as it is, not as the preview sounds.
pub(crate) fn snapshot(wave: &State<'_, OpenWave>) -> Result<Session, String> {
    let w = wave.0.lock().map_err(|e| e.to_string())?;
    Ok(super::wave::without_effects(
        w.as_ref()
            .ok_or("No file is open in the Waveform editor.")?
            .session
            .clone(),
    ))
}

/// Channels in the open file: 1, 2, or more for a multichannel file (up to 64).
pub(crate) fn file_channels(session: &Session) -> usize {
    if is_mono(session) {
        1
    } else {
        session
            .media
            .first()
            .map_or(2, |m| usize::from(m.channels).clamp(2, 64))
    }
}

/// The session with every clip playing only its file's channel `k`, on
/// the left (silence for clips whose file has no such channel).
fn isolate_channel(session: &Session, k: usize) -> Session {
    let mut s = session.clone();
    let counts: std::collections::HashMap<_, _> = s
        .media
        .iter()
        .map(|m| (m.id, usize::from(m.channels)))
        .collect();
    for t in &mut s.tracks {
        for c in &mut t.clips {
            let n = counts.get(&c.media_id).copied().unwrap_or(2).max(1);
            c.channel_mix = Some(ChannelMix {
                sends: (0..n)
                    .map(|j| ChannelSend {
                        left: if j == k { 1.0 } else { 0.0 },
                        right: 0.0,
                    })
                    .collect(),
            });
        }
    }
    s
}

/// Renders `from..to` in the file's own channels, interleaved: mono
/// files as one channel, multichannel files one channel at a time.
/// Returns the audio and its channel count.
pub(crate) fn render_n(session: &Session, from: i64, to: i64) -> (Vec<f32>, usize) {
    let n = file_channels(session);
    match n {
        1 => (
            render(session, from, to)
                .as_chunks::<2>()
                .0
                .iter()
                .map(|f| (f[0] + f[1]) * 0.5)
                .collect(),
            1,
        ),
        2 => (render(session, from, to), 2),
        _ => {
            let parts: Vec<Vec<f32>> = (0..n)
                .map(|k| render(&isolate_channel(session, k), from, to))
                .collect();
            let frames = parts[0].len() / 2;
            let mut out = Vec::with_capacity(frames * n);
            for i in 0..frames {
                for p in &parts {
                    out.push(p[i * 2]);
                }
            }
            (out, n)
        }
    }
}

/// Runs a stereo process `f` over `n`-channel audio: mono through both
/// sides and back, stereo as it is, more channels a pair at a time (1-2,
/// 3-4...; an odd last channel with silence beside it). Each pair gets a
/// fresh call. Every result must have the same length.
pub(crate) fn by_pairs(
    audio: &[f32],
    n: usize,
    mut f: impl FnMut(&[f32]) -> Result<Vec<f32>, String>,
) -> Result<Vec<f32>, String> {
    match n {
        0 | 1 => {
            let st: Vec<f32> = audio.iter().flat_map(|v| [*v, *v]).collect();
            Ok(f(&st)?
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| (p[0] + p[1]) * 0.5)
                .collect())
        }
        2 => f(audio),
        _ => {
            let frames = audio.len() / n;
            let mut out: Vec<f32> = Vec::new();
            let mut len = 0;
            for p in 0..n.div_ceil(2) {
                let (a, b) = (2 * p, 2 * p + 1);
                let st: Vec<f32> = (0..frames)
                    .flat_map(|i| [audio[i * n + a], if b < n { audio[i * n + b] } else { 0.0 }])
                    .collect();
                let r = f(&st)?;
                if p == 0 {
                    len = r.len() / 2;
                    out = vec![0.0; len * n];
                }
                for (i, fr) in r.as_chunks::<2>().0.iter().take(len).enumerate() {
                    out[i * n + a] = fr[0];
                    if b < n {
                        out[i * n + b] = fr[1];
                    }
                }
            }
            Ok(out)
        }
    }
}

/// Writes `frames` frames of `n`-channel interleaved `audio`, from frame
/// `skip`, to a new float WAV in `dir`. The media ref for the replace op.
pub(crate) fn write_n(
    dir: &std::path::Path,
    name: &str,
    audio: &[f32],
    n: usize,
    skip: usize,
    frames: usize,
    rate: u32,
) -> Result<MediaRef, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = mixdown::unique_path(dir, name, "wav");
    let n = n.max(1);
    let spec = hound::WavSpec {
        channels: n as u16,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut w = hound::WavWriter::create(&path, spec).map_err(|e| e.to_string())?;
    let all = audio.len() / n;
    let end = (skip + frames).min(all);
    for v in &audio[skip.min(end) * n..end * n] {
        w.write_sample(*v).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())?;
    Ok(MediaRef {
        id: new_id(),
        path,
        relative_path: None,
        sample_rate: rate,
        channels: n as u16,
        length: (end - skip.min(end)) as u64,
        stream: None,
    })
}

/// True when the open file is mono.
pub(crate) fn is_mono(session: &Session) -> bool {
    session
        .tracks
        .first()
        .is_some_and(|t| t.channels == ChannelLayout::Mono)
        || session.media.first().is_some_and(|m| m.channels == 1)
}

/// Which sides of a stereo file are on, from the editor's channel switches.
/// No flags, or too few, mean both.
fn sides(channels: Option<&[bool]>) -> (bool, bool) {
    match channels {
        Some([l, r, ..]) if *l || *r => (*l, *r),
        _ => (true, true),
    }
}

/// One sample of the sides that are on: the left, the right, or their average.
fn side_mix(frame: &[f32; 2], use_l: bool, use_r: bool) -> f32 {
    match (use_l, use_r) {
        (true, false) => frame[0],
        (false, true) => frame[1],
        _ => (frame[0] + frame[1]) * 0.5,
    }
}

/// Splits a view into pieces of at most `max` samples that each cover a whole number of
/// columns: `(start, end, columns)`. A view that fits is one piece.
fn view_pieces(start: u64, end: u64, columns: usize, max: u64) -> Vec<(u64, u64, usize)> {
    let span = end.saturating_sub(start);
    if span <= max || columns <= 1 {
        return vec![(start, end, columns)];
    }
    // Columns per piece, so that a piece's samples stay under the limit.
    let per = (((max as u128) * columns as u128) / span as u128).max(1) as usize;
    let at = |c: usize| start + ((span as u128 * c as u128) / columns as u128) as u64;
    let mut out = Vec::new();
    let mut c = 0;
    while c < columns {
        let k = per.min(columns - c);
        out.push((at(c), at(c + k), k));
        c += k;
    }
    out
}

/// The spectrogram of `start..end`: `rows` rows of `columns` bytes, top
/// row the highest frequency, each 0 (silent) to 255 (full scale).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn wave_spectrogram(
    wave: State<'_, OpenWave>,
    start: u64,
    end: u64,
    columns: u32,
    rows: u32,
    hz: Option<Vec<f32>>,
    fft: Option<u32>,
    channels: Option<Vec<bool>>,
) -> Result<Response, String> {
    let session = snapshot(&wave)?;
    let rate = session.sample_rate;
    let columns = columns.clamp(1, 4096) as usize;
    let rows = rows.clamp(1, 1024) as usize;
    // 0 or none: pick the frame length from the zoom, so a close-up is not smeared across time.
    let n = match fft {
        Some(f) if f > 0 => (f as usize).clamp(256, 32_768).next_power_of_two(),
        _ => spectral::auto_frame((end - start) as f64 / columns as f64),
    };
    // The view's own axis (a zoomed range, a linear or log scale), or the edits' log axis.
    let nyquist = rate as f32 / 2.0;
    let hz: Vec<f32> = match hz {
        Some(h) if h.len() >= 2 && h.len() <= 1025 => {
            h.into_iter().map(|v| v.clamp(0.0, nyquist)).collect()
        }
        _ => (0..=rows)
            .map(|r| spectral::freq_at(1.0 - r as f32 / rows as f32, nyquist))
            .collect(),
    };
    let bytes = spawn_blocking(move || {
        let (use_l, use_r) = sides(channels.as_deref());
        let rows = hz.len().saturating_sub(1);
        // A long view is drawn in pieces of at most MAX_VIEW_SECONDS, each into its own share of
        // the columns, so the whole file fits on screen without holding all of it in memory.
        let pieces = view_pieces(start, end, columns, u64::from(rate) * MAX_VIEW_SECONDS);
        let mut out = vec![0u8; columns * rows];
        let mut col = 0usize;
        for (a, b, cols) in pieces {
            let pad = n as i64;
            let from = a as i64 - pad;
            let stereo = render(&session, from, b as i64 + pad);
            let mono: Vec<f32> = stereo
                .as_chunks::<2>()
                .0
                .iter()
                .map(|f| side_mix(f, use_l, use_r))
                .collect();
            drop(stereo);
            let part = spectral::spectrogram_rows(&mono, from, rate, a, b, cols, &hz, n);
            for r in 0..rows {
                out[r * columns + col..r * columns + col + cols]
                    .copy_from_slice(&part[r * cols..(r + 1) * cols]);
            }
            col += cols;
        }
        out
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

/// Where a spectral edit's result lives, for the replace op.
#[derive(Debug, Serialize)]
pub struct SpectralResult {
    pub media: MediaRef,
    /// Timeline range the new file replaces.
    pub start: u64,
    pub end: u64,
}

/// What a spectral edit does inside its mask.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpectralMode {
    /// Turn down by `gain_db` (-120 or lower removes).
    Gain,
    /// Fill from the audio around it.
    Repair,
}

/// Applies a spectral edit inside `mask` (painted, drawn or boxed in the
/// view) and writes the changed stretch to a new file in the app's
/// cache folder. The edit list is not touched here: the interface swaps
/// the stretch for the new file as one undoable op.
#[tauri::command]
pub async fn wave_spectral_edit(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    mask: Mask,
    mode: SpectralMode,
    gain_db: Option<f32>,
    strength: Option<f32>,
) -> Result<SpectralResult, String> {
    let session = snapshot(&wave)?;
    let (m0, m1) = mask.span();
    if m1 <= m0 || mask.data.iter().all(|v| *v == 0) {
        return Err("Select an area of the spectrum first.".into());
    }
    let start = m0.max(0.0) as u64;
    let end = m1.max(0.0).ceil() as u64;
    let dir = app.cache_root()?.join("spectral");
    spawn_blocking(move || -> Result<SpectralResult, String> {
        let rate = session.sample_rate;
        let total = mixdown::session_end(&session);
        let n = FFT_SIZE as u64;
        // The changed stretch: the mask plus one frame each side.
        let a = start.saturating_sub(n);
        let b = (end + n).min(total.max(end));
        // Render one more frame each side so the stretch rebuilds fully.
        let from = a as i64 - n as i64;
        let to = b as i64 + n as i64;
        let (audio, n) = render_n(&session, from, to);
        let action = match mode {
            SpectralMode::Repair => Action::Repair(strength.unwrap_or(1.0)),
            SpectralMode::Gain => {
                let db = gain_db.unwrap_or(-120.0);
                Action::Gain(if db <= -120.0 {
                    0.0
                } else {
                    10f32.powf(db / 20.0)
                })
            }
        };
        let origin = from as f64;
        let frames = audio.len() / n;
        let mut out = audio.clone();
        for c in 0..n {
            let mut ch: Vec<f32> = audio.iter().skip(c).step_by(n).copied().collect();
            spectral::process_channel(&mut ch, rate, origin, &mask, action);
            for (i, v) in ch.into_iter().enumerate().take(frames) {
                out[i * n + c] = v;
            }
        }
        let skip = (a as i64 - from) as usize;
        let keep = (b - a) as usize;
        let media = write_n(&dir, "spectral-edit", &out, n, skip, keep, rate)?;
        Ok(SpectralResult {
            media,
            start: a,
            end: a + keep as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Runs the Voice Chain over the stretch the mask covers and keeps the result only inside the
/// mask: each time and frequency cell moves from the original toward the processed sound by its
/// weight, so the rest of the file is left as it was. Returns a rendered stretch for the interface
/// to swap in, like `wave_spectral_edit`. `channels` switches off a side of a stereo file.
#[tauri::command]
pub async fn wave_spectral_chain(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    mask: Mask,
    chain: crate::session::model::EffectChain,
    channels: Option<Vec<bool>>,
) -> Result<SpectralResult, String> {
    let session = snapshot(&wave)?;
    let (m0, m1) = mask.span();
    if m1 <= m0 || mask.data.iter().all(|v| *v == 0) {
        return Err("Select an area of the spectrum first.".into());
    }
    let start = m0.max(0.0) as u64;
    let end = m1.max(0.0).ceil() as u64;
    let dir = app.cache_root()?.join("spectral");
    spawn_blocking(move || -> Result<SpectralResult, String> {
        let total = mixdown::session_end(&session);
        let n = FFT_SIZE as u64;
        let a = start.saturating_sub(n);
        let b = (end + n).min(total.max(end));
        let media = chain_in_mask(
            &session,
            &mask,
            &chain,
            channels.as_deref(),
            a,
            b,
            &dir,
            "spectral-fx",
        )?;
        Ok(SpectralResult {
            media,
            start: a,
            end: b,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Renders `a..b` of the file with `chain` applied only inside `mask` (the rest as it was) and
/// writes it as a temporary file in `dir`. Shared by Apply Voice Chain to Selected Area and the
/// in-context preview. Returns the written media.
#[allow(clippy::too_many_arguments)]
fn chain_in_mask(
    session: &crate::session::model::Session,
    mask: &Mask,
    chain: &crate::session::model::EffectChain,
    channels: Option<&[bool]>,
    a: u64,
    b: u64,
    dir: &std::path::Path,
    prefix: &str,
) -> Result<MediaRef, String> {
    let rate = session.sample_rate;
    let n = FFT_SIZE as u64;
    let from = a as i64 - n as i64;
    let to = b as i64 + n as i64;
    // Audio before the stretch warms the chain up, the way Apply does.
    let warm = (f64::from(rate) * super::wave_fx::WARM_SECONDS) as usize;
    let (audio, ch) = render_n(session, from - warm as i64, to);
    let have = audio.len() / ch;
    if have <= warm {
        return Err("Nothing to process there.".into());
    }
    let frames = have - warm;
    let processed = super::wave_fx::chain_over_range(chain, &audio, ch, rate, warm, frames)?
        .ok_or("The Voice Chain is empty or bypassed, so there is nothing to apply.")?;
    let original = &audio[warm * ch..];
    let (use_l, use_r) = sides(channels);
    let mut out = original.to_vec();
    for c in 0..ch {
        if ch == 2 && ((c == 0 && !use_l) || (c == 1 && !use_r)) {
            continue;
        }
        let o: Vec<f32> = original.iter().skip(c).step_by(ch).copied().collect();
        let p: Vec<f32> = processed.iter().skip(c).step_by(ch).copied().collect();
        let len = o.len().min(p.len());
        let done = spectral::apply_inside(&o[..len], &p[..len], rate, from as f64, mask);
        for (i, v) in done.into_iter().enumerate() {
            out[i * ch + c] = v;
        }
    }
    let skip = (a as i64 - from) as usize;
    let keep = (b - a) as usize;
    write_n(dir, prefix, &out, ch, skip, keep, rate)
}

/// Builds a temporary file for the preview player: the stretch around the selected area with the
/// Voice Chain applied only inside the area, and the sound around it left as it is, so the change
/// is heard in context. `context_seconds` of the untouched sound lead in and out. Nothing in the
/// open file changes.
#[tauri::command]
pub async fn wave_spectral_preview(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    mask: Mask,
    chain: crate::session::model::EffectChain,
    channels: Option<Vec<bool>>,
    context_seconds: f64,
) -> Result<SpectralPlay, String> {
    let session = snapshot(&wave)?;
    let (m0, m1) = mask.span();
    if m1 <= m0 || mask.data.iter().all(|v| *v == 0) {
        return Err("Select an area of the spectrum first.".into());
    }
    let rate = session.sample_rate;
    let start = m0.max(0.0) as u64;
    let end = m1.max(0.0).ceil() as u64;
    let context = (context_seconds.clamp(0.0, 10.0) * f64::from(rate)) as u64;
    let a = start.saturating_sub(context);
    let b = (end + context).min(mixdown::session_end(&session).max(end));
    if (b.saturating_sub(a)) as f64 / f64::from(rate) > MAX_PLAY_SECONDS {
        return Err("Select a shorter stretch (up to five minutes) to preview it.".into());
    }
    let dir = app.cache_root()?.join("spectral");
    spawn_blocking(move || -> Result<SpectralPlay, String> {
        let media = chain_in_mask(
            &session,
            &mask,
            &chain,
            channels.as_deref(),
            a,
            b,
            &dir,
            "spectral-preview",
        )?;
        let rate = session.sample_rate;
        Ok(SpectralPlay {
            path: media.path,
            seconds: media.length as f64 / f64::from(rate),
            start: a,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The longest stretch Play Selected Area will build, in seconds.
const MAX_PLAY_SECONDS: f64 = 300.0;

/// What Play Selected Area made: a file with only the selected part of the spectrum.
#[derive(Debug, Serialize)]
pub struct SpectralPlay {
    pub path: std::path::PathBuf,
    pub seconds: f64,
    /// The file sample the played file starts at, so the interface can draw the playing line.
    pub start: u64,
}

/// Builds a temporary file holding only what is inside `mask` (the sound of the
/// selected area), over the stretch the mask covers, for the preview player.
/// Nothing in the open file changes.
#[tauri::command]
pub async fn wave_spectral_play(
    app: State<'_, AppCore>,
    wave: State<'_, OpenWave>,
    mask: Mask,
    channels: Option<Vec<bool>>,
    chain: Option<crate::session::model::EffectChain>,
) -> Result<SpectralPlay, String> {
    let session = snapshot(&wave)?;
    let (m0, m1) = mask.span();
    if m1 <= m0 || mask.data.iter().all(|v| *v == 0) {
        return Err("Select an area of the spectrum first.".into());
    }
    let rate = session.sample_rate;
    let start = m0.max(0.0) as u64;
    let end = m1.max(0.0).ceil() as u64;
    if (end.saturating_sub(start)) as f64 / f64::from(rate) > MAX_PLAY_SECONDS {
        return Err("Select a shorter stretch (up to five minutes) to play it.".into());
    }
    let dir = app.cache_root()?.join("spectral");
    spawn_blocking(move || -> Result<SpectralPlay, String> {
        let n = FFT_SIZE as u64;
        // One frame of room each side so the ends rebuild fully.
        let from = start as i64 - n as i64;
        let to = end as i64 + n as i64;
        let (audio, ch) = render_n(&session, from, to);
        let frames = audio.len() / ch;
        let mut out = audio.clone();
        for c in 0..ch {
            let chan: Vec<f32> = audio.iter().skip(c).step_by(ch).copied().collect();
            let kept = spectral::keep_inside(&chan, rate, from as f64, &mask);
            for (i, v) in kept.into_iter().enumerate().take(frames) {
                out[i * ch + c] = v;
            }
        }
        // With one side of a stereo file switched off, that side stays silent.
        if ch == 2 {
            let (use_l, use_r) = sides(channels.as_deref());
            for frame in out.as_chunks_mut::<2>().0.iter_mut() {
                if !use_l {
                    frame[0] = 0.0;
                }
                if !use_r {
                    frame[1] = 0.0;
                }
            }
        }
        let skip = (start as i64 - from) as usize;
        let keep = (end - start) as usize;
        // The Voice Chain, when it has something switched on, runs over just this
        // stretch, so the area is heard with the filters the project lead set up.
        if let Some(chain) = chain.as_ref() {
            if let Some(done) = super::wave_fx::chain_over_range(chain, &out, ch, rate, skip, keep)?
            {
                let media = write_n(&dir, "spectral-play", &done, ch, 0, keep, rate)?;
                return Ok(SpectralPlay {
                    path: media.path,
                    seconds: media.length as f64 / f64::from(rate),
                    start,
                });
            }
        }
        let media = write_n(&dir, "spectral-play", &out, ch, skip, keep, rate)?;
        Ok(SpectralPlay {
            path: media.path,
            seconds: media.length as f64 / f64::from(rate),
            start,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The pitch line for `start..end`: one value per column, in Hz, 0 where
/// there is no clear pitch.
#[tauri::command]
pub async fn wave_pitch(
    wave: State<'_, OpenWave>,
    start: u64,
    end: u64,
    columns: u32,
) -> Result<Vec<f32>, String> {
    let session = snapshot(&wave)?;
    let rate = session.sample_rate;
    if end.saturating_sub(start) > MAX_VIEW_SECONDS * u64::from(rate) {
        return Err(format!(
            "Pitch shows up to {} minutes at a time. Zoom in until the view is shorter than that.",
            MAX_VIEW_SECONDS / 60
        ));
    }
    let columns = columns.clamp(1, 2048) as usize;
    spawn_blocking(move || {
        let pad = FFT_SIZE as i64 * 2;
        let from = start as i64 - pad;
        let stereo = render(&session, from, end as i64 + pad);
        let mono: Vec<f32> = stereo
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| (f[0] + f[1]) * 0.5)
            .collect();
        spectral::pitch_track(&mono, from, rate, start, end, columns)
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod channel_tests {
    use super::*;

    #[test]
    fn sides_follow_the_switches() {
        assert_eq!(sides(None), (true, true));
        assert_eq!(sides(Some(&[true, false])), (true, false));
        assert_eq!(sides(Some(&[false, true])), (false, true));
        // Never both off.
        assert_eq!(sides(Some(&[false, false])), (true, true));
        assert_eq!(sides(Some(&[true])), (true, true));
    }

    #[test]
    fn side_mix_picks_the_side() {
        let f = [1.0, -0.5];
        assert_eq!(side_mix(&f, true, false), 1.0);
        assert_eq!(side_mix(&f, false, true), -0.5);
        assert_eq!(side_mix(&f, true, true), 0.25);
    }
}

#[cfg(test)]
mod view_piece_tests {
    use super::view_pieces;

    #[test]
    fn a_short_view_is_one_piece() {
        assert_eq!(view_pieces(0, 100, 10, 1000), vec![(0, 100, 10)]);
    }

    #[test]
    fn a_long_view_is_cut_into_pieces_that_cover_every_column_once() {
        let pieces = view_pieces(1000, 1000 + 10_000, 100, 1_500);
        assert!(pieces.len() > 1);
        assert_eq!(pieces.iter().map(|p| p.2).sum::<usize>(), 100);
        assert_eq!(pieces[0].0, 1000);
        assert_eq!(pieces.last().unwrap().1, 11_000);
        for w in pieces.windows(2) {
            assert_eq!(w[0].1, w[1].0);
        }
        assert!(pieces.iter().all(|p| p.1 - p.0 <= 1_500));
    }
}
