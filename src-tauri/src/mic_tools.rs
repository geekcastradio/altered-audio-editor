// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multi-mic tools: Auto Mic Mix (turn each mic down while someone else is talking), Talk Time
//! (how long each voice spoke) and Reduce Bleed (a clip's audio, copied and cleaned against
//! another mic's track). Both interfaces run these. Mixes are read a minute at a time, so a
//! two-hour show does not have to fit in memory. The interface makes the edit, as one undo step.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};

use crate::bleed_copy::clean_wav;
use crate::dsp::automix::{hop_len, mix_from_levels, talk_seconds, track_levels, Settings};
use crate::dsp::bleed;
use crate::dsp::find_music::{Finder, Found, Sense};
use crate::export::mixdown::{self, MixdownRequest};
use crate::export::region;
use crate::session::model::{EnvelopeCurve, EnvelopePoint, Id, Session};

/// Only what `keep` says (a track's clips or one clip), with no Voice
/// Chains and at unity level, so the print is of the raw audio.
pub fn isolate(session: &Session, track: Option<Id>, clip: Option<Id>) -> Session {
    let mut s = session.clone();
    s.strip_effects();
    s.tracks.retain(|t| {
        track.is_none_or(|id| t.id == id)
            && clip.is_none_or(|id| t.clips.iter().any(|c| c.id == id))
    });
    for t in &mut s.tracks {
        t.muted = false;
        t.solo = false;
        t.volume_db = 0.0;
        if let Some(id) = clip {
            t.clips.retain(|c| c.id == id);
        }
    }
    s.master.volume_db = 0.0;
    s
}

pub fn render(session: &Session, start: u64, end: u64) -> Result<Vec<f32>, String> {
    let req = MixdownRequest {
        range: Some((start, end)),
        clip_only: true,
        ..Default::default()
    };
    let mut audio = Vec::with_capacity(((end - start) * 2) as usize);
    mixdown::render_mix(
        session,
        &req,
        &AtomicBool::new(false),
        |_, _| {},
        |block| {
            audio.extend_from_slice(block);
            Ok(())
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(audio)
}

/// Longest tracks the analysis will take, in tracks.
const MAX_TRACKS: usize = 16;
/// How many hops are read at a time (one minute at 10 ms hops).
const CHUNK_HOPS: usize = 6_000;

/// The settings the dialog offers; anything left out takes the default.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MixOptions {
    pub open_db: Option<f32>,
    pub margin_db: Option<f32>,
    pub reduce_db: Option<f32>,
    pub fade_ms: Option<f32>,
    pub attack_ms: Option<f32>,
    pub hold_ms: Option<f32>,
}

impl MixOptions {
    fn settings(&self) -> Settings {
        let d = Settings::default();
        Settings {
            open_db: self.open_db.unwrap_or(d.open_db).clamp(2.0, 30.0),
            margin_db: self.margin_db.unwrap_or(d.margin_db).clamp(0.0, 24.0),
            reduce_db: self.reduce_db.unwrap_or(d.reduce_db).clamp(1.0, 40.0),
            fade_ms: self.fade_ms.unwrap_or(d.fade_ms).clamp(10.0, 1000.0),
            attack_ms: self.attack_ms.unwrap_or(d.attack_ms).clamp(2.0, 500.0),
            hold_ms: self.hold_ms.unwrap_or(d.hold_ms).clamp(0.0, 2000.0),
        }
    }
}

/// One track's result.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMix {
    pub track: Id,
    pub name: String,
    /// Volume points in session samples, ready for a Volume envelope.
    pub points: Vec<EnvelopePoint>,
    /// Seconds this voice was the one talking.
    pub talk_seconds: f32,
    /// Its share of everyone's talk time, 0 to 1.
    pub share: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MixAnalysis {
    pub tracks: Vec<TrackMix>,
    pub total_seconds: f32,
}

/// Where the last clip on any track ends.
fn session_end(session: &Session) -> u64 {
    let rate = session.sample_rate;
    session
        .tracks
        .iter()
        .flat_map(|t| &t.clips)
        .map(|c| {
            let src = session
                .media
                .iter()
                .find(|m| m.id == c.media_id)
                .map_or(rate, |m| m.sample_rate);
            c.start + c.timeline_length(src, rate)
        })
        .max()
        .unwrap_or(0)
}

/// Hop levels for one track, read a chunk at a time.
fn levels_for(session: &Session, track: Id, end: u64) -> Result<Vec<f32>, String> {
    let rate = session.sample_rate;
    let chunk = (hop_len(rate) * CHUNK_HOPS) as u64;
    let only = isolate(session, Some(track), None);
    let mut out = Vec::new();
    let mut at = 0u64;
    while at < end {
        let to = (at + chunk).min(end);
        let stereo = render(&only, at, to)?;
        let mono: Vec<f32> = stereo
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| (f[0] + f[1]) * 0.5)
            .collect();
        out.extend(track_levels(&mono, rate));
        at = to;
    }
    Ok(out)
}

/// Where these tracks have music in them, each track by itself. `step` hears how far it is and says
/// whether to go on; when it says no, nothing is given.
pub fn find_music(
    session: &Session,
    tracks: &[Id],
    sense: Sense,
    mut step: impl FnMut(f32) -> bool,
) -> Result<Vec<(Id, Found)>, String> {
    let rate = session.sample_rate;
    let end = session_end(session);
    if end == 0 {
        return Err("There is no audio to work from.".into());
    }
    let chunk = u64::from(rate) * 30;
    let whole = (end * tracks.len().max(1) as u64) as f32;
    let mut out = Vec::new();
    for (n, id) in tracks.iter().enumerate() {
        let only = isolate(session, Some(*id), None);
        let mut finder = Finder::new(rate);
        let mut at = 0u64;
        while at < end {
            let to = (at + chunk).min(end);
            finder.push(&mono(&render(&only, at, to)?));
            at = to;
            if !step((n as u64 * end + at) as f32 / whole) {
                return Ok(Vec::new());
            }
        }
        out.extend(finder.finish(sense).into_iter().map(|f| (*id, f)));
    }
    out.sort_by(|a, b| a.1.start.total_cmp(&b.1.start));
    Ok(out)
}

/// Works out the mix and the talk time for these tracks (two or more).
pub fn analyze(
    session: &Session,
    tracks: &[Id],
    options: MixOptions,
    step: impl Fn(f32),
) -> Result<MixAnalysis, String> {
    if tracks.len() < 2 {
        return Err("Pick at least two tracks, one for each mic.".into());
    }
    if tracks.len() > MAX_TRACKS {
        return Err(format!("That is more than {MAX_TRACKS} tracks."));
    }
    let rate = session.sample_rate;
    let end = session_end(session);
    if end == 0 {
        return Err("There is no audio to work from.".into());
    }
    let settings = options.settings();
    let mut lv = Vec::new();
    let mut names = Vec::new();
    for id in tracks {
        let t = session
            .tracks
            .iter()
            .find(|t| t.id == *id)
            .ok_or("A picked track is gone.")?;
        names.push(t.name.clone());
        lv.push(levels_for(session, *id, end)?);
        step(lv.len() as f32 / tracks.len() as f32);
    }
    let curves = mix_from_levels(&lv, rate, end as usize, &settings)
        .ok_or("Pick at least two tracks, one for each mic.")?;
    let talk = talk_seconds(&lv, &settings);
    let total: f32 = talk.iter().sum();
    let tracks = tracks
        .iter()
        .zip(names)
        .zip(curves)
        .zip(talk)
        .map(|(((id, name), curve), secs)| TrackMix {
            track: *id,
            name,
            points: curve
                .into_iter()
                .map(|p| EnvelopePoint {
                    position: p.sample as u64,
                    value: f64::from(p.gain_db),
                    curve: EnvelopeCurve::Linear,
                })
                .collect(),
            talk_seconds: secs,
            share: if total > 0.0 { secs / total } else { 0.0 },
        })
        .collect();
    Ok(MixAnalysis {
        tracks,
        total_seconds: end as f32 / rate as f32,
    })
}

/// What the interface can set. Anything left out takes the default.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BleedSettings {
    pub filter_ms: Option<f32>,
    pub step: Option<f32>,
    pub max_bleed_db: Option<f32>,
    pub quiet_db: Option<f32>,
}

impl BleedSettings {
    fn settings(&self) -> bleed::Settings {
        let d = bleed::Settings::default();
        bleed::Settings {
            filter_ms: self.filter_ms.unwrap_or(d.filter_ms).clamp(2.0, 100.0),
            step: self.step.unwrap_or(d.step).clamp(0.01, 1.0),
            max_bleed_db: self
                .max_bleed_db
                .unwrap_or(d.max_bleed_db)
                .clamp(-40.0, 0.0),
            quiet_db: self.quiet_db.unwrap_or(d.quiet_db).clamp(-120.0, -20.0),
        }
    }
}

#[derive(Serialize)]
pub struct BleedCopy {
    pub path: PathBuf,
    /// How much quieter the clip became overall, in dB.
    pub removed_db: f32,
}

/// Stereo frames to mono.
fn mono(stereo: &[f32]) -> Vec<f32> {
    stereo
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| (f[0] + f[1]) * 0.5)
        .collect()
}

/// Copies the clip's audio to a new file in `folder` and takes the reference track's sound out
/// of it. The clip must play its file at normal speed, at the session's sample rate.
pub fn clean_clip(
    session: &Session,
    clip_id: Id,
    reference_track: Id,
    folder: &Path,
    name: &str,
    settings: &BleedSettings,
) -> Result<BleedCopy, String> {
    let (track, clip) = session
        .tracks
        .iter()
        .find_map(|t| t.clips.iter().find(|c| c.id == clip_id).map(|c| (t, c)))
        .ok_or("The clip is gone.")?;
    if track.id == reference_track {
        return Err("A mic cannot be cleaned against itself.".to_string());
    }
    if clip.looped.is_some() || clip.stretch.is_some() {
        return Err(format!(
            "\"{}\" is looped or stretched. Reduce Bleed needs a clip that plays its file at normal speed.",
            clip.name
        ));
    }
    let media = session
        .media
        .iter()
        .find(|m| m.id == clip.media_id)
        .ok_or("The file for this clip is missing from the session.")?;
    if media.sample_rate != session.sample_rate {
        return Err(format!(
            "\"{}\" is at {} Hz but the session is at {} Hz. Reduce Bleed needs them to match.",
            clip.name, media.sample_rate, session.sample_rate
        ));
    }
    if !session.tracks.iter().any(|t| t.id == reference_track) {
        return Err("The other mic's track is gone.".into());
    }
    let length = clip.timeline_length(media.sample_rate, session.sample_rate);
    let reference = mono(&render(
        &isolate(session, Some(reference_track), None),
        clip.start,
        clip.start + length,
    )?);
    std::fs::create_dir_all(folder)
        .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
    let path = mixdown::unique_path(folder, name, "wav");
    region::copy_region(&media.path, clip.source_in, clip.source_out, &path)
        .map_err(|e| e.to_string())?;
    match clean_wav(&path, &reference, &settings.settings()) {
        Ok(removed_db) => Ok(BleedCopy { path, removed_db }),
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_clamped_and_default() {
        let s = MixOptions::default().settings();
        assert_eq!(s, Settings::default());
        let wild = MixOptions {
            reduce_db: Some(500.0),
            hold_ms: Some(-5.0),
            ..Default::default()
        }
        .settings();
        assert_eq!(wild.reduce_db, 40.0);
        assert_eq!(wild.hold_ms, 0.0);
    }

    #[test]
    fn an_empty_session_has_no_end() {
        assert_eq!(session_end(&Session::new("t", 48_000)), 0);
    }
}
