// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Export > Edit Lists: writes the open session's clips and markers as CMX3600 EDLs (one
//! per track), a marker EDL for DaVinci Resolve, or an OpenTimelineIO file, so the cut can move to
//! another editor. Fades, automation and effects do not travel in these formats.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::async_runtime::spawn_blocking;
use tauri::State;

use crate::commands::export::ExportCancel;
use crate::commands::session::OpenSession;
use crate::export::edl::{self, EdlOptions};
use crate::export::interchange::{InClip, InMarker, InSession};
use crate::export::mixdown::{self, MixdownRequest};
use crate::export::otio;
use crate::export::timecode::{timecode_to_frames, FrameRate};
use crate::session::model::{new_id, Fade, MediaRef, Session, TrackKind};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InterchangeKind {
    /// One CMX3600 EDL per track.
    Edl,
    /// DaVinci Resolve marker EDL.
    MarkerEdl,
    /// OpenTimelineIO JSON.
    Otio,
    /// Final Cut Pro 7 XML, which Premiere Pro and Resolve also open.
    Xmeml,
    /// Final Cut Pro's own format.
    Fcpxml,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InterchangeRequest {
    pub kind: InterchangeKind,
    /// `23.976`, `24`, `25`, `29.97`, `29.97df` or `30`.
    pub rate: String,
    /// Timecode of the session start, for example `01:00:00:00`.
    pub start: String,
    /// Resolve marker color name. Only the marker EDL uses it.
    pub color: String,
    /// Renders every playing clip, with its Voice Chains, fades and gain, to its own audio file
    /// in a media folder, and points the edit list at those files.
    #[serde(default)]
    pub bake: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterchangeResult {
    /// Full paths of the files written.
    pub files: Vec<PathBuf>,
    /// Things the format could not carry.
    pub warnings: Vec<String>,
}

fn parse_rate(text: &str) -> Option<FrameRate> {
    match text {
        "23.976" => Some(FrameRate::F23_976),
        "24" => Some(FrameRate::F24),
        "25" => Some(FrameRate::F25),
        "29.97" => Some(FrameRate::F29_97Ndf),
        "29.97df" => Some(FrameRate::F29_97Df),
        "30" => Some(FrameRate::F30),
        _ => None,
    }
}

/// Plain file-name text: no separators or characters Windows refuses.
fn safe_name(text: &str) -> String {
    let s: String = text
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        "Session".into()
    } else {
        s
    }
}

/// A path in `dir` for `name.ext` that does not exist yet: `name.ext`, `name 2.ext`, and so on.
fn free_path(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{name}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..10_000)
        .map(|n| dir.join(format!("{name} {n}.{ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// Builds the plain values the writers take. Audio tracks only, counted from zero in order.
/// Muted clips are left out and counted in the warnings.
pub fn build_in_session(session: &Session) -> (InSession, Vec<String>) {
    let rate = session.sample_rate;
    let mut warnings = Vec::new();
    let mut track_names = Vec::new();
    let mut clips = Vec::new();
    let (mut muted, mut looped, mut reversed) = (0usize, 0usize, 0usize);
    for track in session
        .tracks
        .iter()
        .filter(|t| matches!(t.kind, TrackKind::Audio))
    {
        let index = track_names.len();
        track_names.push(track.name.clone());
        for clip in &track.clips {
            if clip.muted {
                muted += 1;
                continue;
            }
            let Some(media) = session.media.iter().find(|m| m.id == clip.media_id) else {
                warnings.push(format!(
                    "{}: its audio file is missing, left out",
                    clip.name
                ));
                continue;
            };
            let src_rate = if media.sample_rate == 0 {
                rate
            } else {
                media.sample_rate
            };
            let to_session = |n: u64| -> u64 {
                if src_rate == rate {
                    n
                } else {
                    ((u128::from(n) * u128::from(rate) + u128::from(src_rate) / 2)
                        / u128::from(src_rate)) as u64
                }
            };
            if clip.looped.is_some() {
                looped += 1;
            }
            if clip.reversed {
                reversed += 1;
            }
            clips.push(InClip {
                track: index,
                name: clip.name.clone(),
                path: media.path.to_string_lossy().into_owned(),
                start: clip.start,
                source_start: to_session(clip.source_in),
                length: clip.timeline_length(src_rate, rate),
                media_length: Some(to_session(media.length)),
                stretch: clip.stretch_ratio(),
                channels: media.channels,
                gain_db: clip.gain_db,
                level_points: level_points(clip, src_rate, rate),
            });
        }
    }
    if muted > 0 {
        warnings.push(format!("{muted} muted clip(s) left out."));
    }
    if looped > 0 {
        warnings.push(format!(
            "{looped} looped clip(s) are written as one region the length of the loop."
        ));
    }
    if reversed > 0 {
        warnings.push(format!("{reversed} reversed clip(s) are written forwards."));
    }
    let markers = session
        .markers
        .iter()
        .map(|m| InMarker {
            name: m.name.clone(),
            start: m.position,
            length: m.duration,
        })
        .collect();
    (
        InSession {
            title: session.name.clone(),
            sample_rate: rate,
            track_names,
            clips,
            markers,
        },
        warnings,
    )
}

/// A copy of the session whose clips play files with everything on them already applied: each
/// playing clip is rendered with its own and its track's Voice Chains, gain, fades and
/// automation into `media_dir`, and the copy's clip plays that file untouched. Track volume,
/// pan and the Master are left out, as in Merge Clips. Muted clips and clips with missing audio
/// are left as they are (the writers skip them). Returns the copy and a note when track levels
/// were left out.
pub fn flatten_session(
    session: &Session,
    media_dir: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize),
) -> Result<(Session, Vec<String>), String> {
    let rate = session.sample_rate;
    let mut out = session.clone();
    let todo: usize = session
        .tracks
        .iter()
        .filter(|t| matches!(t.kind, TrackKind::Audio))
        .map(|t| t.clips.iter().filter(|c| !c.muted).count())
        .sum();
    if todo == 0 {
        return Ok((out, Vec::new()));
    }
    std::fs::create_dir_all(media_dir)
        .map_err(|e| format!("Could not create {}: {e}", media_dir.display()))?;
    let mut done = 0usize;
    let mut media: Vec<MediaRef> = Vec::new();
    for (ti, track) in session.tracks.iter().enumerate() {
        if !matches!(track.kind, TrackKind::Audio) {
            continue;
        }
        for (ci, clip) in track.clips.iter().enumerate() {
            if clip.muted {
                continue;
            }
            let Some(src) = session.media.iter().find(|m| m.id == clip.media_id) else {
                continue;
            };
            let src_rate = if src.sample_rate == 0 {
                rate
            } else {
                src.sample_rate
            };
            let len = clip.timeline_length(src_rate, rate);
            if len == 0 {
                continue;
            }
            if cancel.load(Ordering::Relaxed) {
                return Err("Stopped.".into());
            }
            let name = format!(
                "{:02} {} {}",
                ti + 1,
                safe_name(&track.name),
                safe_name(&clip.name)
            );
            let path = mixdown::unique_path(media_dir, &name, "wav");
            let req = MixdownRequest {
                range: Some((clip.start, clip.start + len)),
                clips: Some(vec![clip.id]),
                bit_depth: Some(24),
                clip_only: true,
                channels: Some(if src.channels == 1 { 1 } else { 2 }),
                ..Default::default()
            };
            let r = mixdown::mixdown(session, &req, &path, cancel, |_, _| {})
                .map_err(|e| format!("Could not render {}: {e}", clip.name))?;
            if r.cancelled {
                return Err("Stopped.".into());
            }
            let id = new_id();
            media.push(MediaRef {
                id,
                path,
                relative_path: None,
                sample_rate: rate,
                channels: if src.channels == 1 { 1 } else { 2 },
                length: r.frames,
                stream: None,
            });
            let c = &mut out.tracks[ti].clips[ci];
            c.media_id = id;
            c.source_in = 0;
            c.source_out = r.frames;
            c.gain_db = 0.0;
            c.fade_in = Fade {
                length: 0,
                ..c.fade_in
            };
            c.fade_out = Fade {
                length: 0,
                ..c.fade_out
            };
            c.envelopes.clear();
            c.effects = Default::default();
            c.looped = None;
            c.stretch = None;
            c.reversed = false;
            c.inverted = false;
            c.channel_mix = None;
            c.spectral_mask = None;
            done += 1;
            progress(done, todo);
        }
    }
    out.media.extend(media);
    let mut notes = Vec::new();
    let levels = session
        .tracks
        .iter()
        .any(|t| matches!(t.kind, TrackKind::Audio) && (t.volume_db != 0.0 || t.pan != 0.0))
        || session.master.volume_db != 0.0;
    if levels {
        notes.push(
            "Track volume, pan and Master volume are not applied to these files. Set the levels in the other editor."
                .to_string(),
        );
    }
    Ok((out, notes))
}

/// Writes the chosen interchange file(s) for the open session into `folder`. Existing files are
/// never overwritten: a numbered name is used instead.
#[tauri::command]
pub async fn export_interchange(
    open: State<'_, OpenSession>,
    cancel: State<'_, ExportCancel>,
    folder: PathBuf,
    request: InterchangeRequest,
) -> Result<InterchangeResult, String> {
    let session = open.0.lock().map_err(|e| e.to_string())?.session.clone();
    let flag = cancel.0.clone();
    flag.store(false, Ordering::Relaxed);
    spawn_blocking(move || {
        if !folder.is_dir() {
            return Err("That folder is not there.".to_string());
        }
        let mut bake_notes = Vec::new();
        let session = if request.bake && !matches!(request.kind, InterchangeKind::MarkerEdl) {
            let dir = folder.join(format!("{} Media", safe_name(&session.name)));
            let (flat, notes) = flatten_session(&session, &dir, &flag, |_, _| {})?;
            bake_notes = notes;
            flat
        } else {
            session
        };
        let rate = parse_rate(&request.rate).ok_or("Pick a frame rate.")?;
        let start_frames = timecode_to_frames(&request.start, rate)
            .ok_or("The start time must look like 01:00:00:00.")?;
        let (input, mut warnings) = build_in_session(&session);
        warnings.extend(bake_notes);
        let base = safe_name(&session.name);
        let opts = EdlOptions { rate, start_frames };
        let mut written = Vec::new();
        let mut write = |name: String, ext: &str, text: &str| -> Result<(), String> {
            let path = free_path(&folder, &name, ext);
            std::fs::write(&path, text.as_bytes())
                .map_err(|e| format!("Could not write {}: {e}", path.display()))?;
            written.push(path);
            Ok(())
        };
        match request.kind {
            InterchangeKind::Edl => {
                let (files, report) = edl::edls(&input, &opts);
                warnings.extend(report.warnings);
                for f in files {
                    let label = input
                        .track_names
                        .get(f.track)
                        .cloned()
                        .unwrap_or_else(|| format!("Track {}", f.track + 1));
                    write(format!("{base} - {}", safe_name(&label)), "edl", &f.text)?;
                }
            }
            InterchangeKind::MarkerEdl => {
                if input.markers.is_empty() {
                    return Err("The session has no markers.".to_string());
                }
                let (text, report) = edl::marker_edl(&input, &opts, &request.color);
                warnings.extend(report.warnings);
                write(format!("{base} markers"), "edl", &text)?;
            }
            InterchangeKind::Otio => {
                if input.clips.is_empty() {
                    return Err("The session has no clips.".to_string());
                }
                write(base, "otio", &otio::otio_string(&input))?;
            }
            InterchangeKind::Xmeml => {
                if input.clips.is_empty() {
                    return Err("The session has no clips.".to_string());
                }
                let (text, report) = crate::export::xmeml::xmeml(&input, &opts);
                warnings.extend(report.warnings);
                write(base, "xml", &text)?;
            }
            InterchangeKind::Fcpxml => {
                if input.clips.is_empty() {
                    return Err("The session has no clips.".to_string());
                }
                let (text, report) = crate::export::fcpxml::fcpxml(&input, &opts);
                warnings.extend(report.warnings);
                write(base, "fcpxml", &text)?;
            }
        }
        if written.is_empty() {
            return Err("There was nothing to write.".to_string());
        }
        Ok(InterchangeResult {
            files: written,
            warnings,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Level changes over a clip from its fades, as `(offset in session samples, dB)`. Empty when it
/// has no fades. A fade is written as five points along its curve.
fn level_points(clip: &crate::session::model::Clip, src_rate: u32, rate: u32) -> Vec<(u64, f64)> {
    use crate::engine::plan::fade_curve;
    use crate::export::interchange::to_db;
    let gain = clip.gain_db;
    let total = clip.timeline_length(src_rate, rate);
    let fi = clip.fade_in.length.min(total);
    let fo = clip.fade_out.length.min(total.saturating_sub(fi));
    let mut points: Vec<(u64, f64)> = Vec::new();
    if fi > 0 {
        let look = (clip.fade_in.shape, clip.fade_in.curve as f32);
        for k in 0..=4u64 {
            let g = f64::from(fade_curve(look, k as f32 / 4.0));
            points.push((fi * k / 4, gain + to_db(g)));
        }
    }
    if fo > 0 {
        let look = (clip.fade_out.shape, clip.fade_out.curve as f32);
        for k in 0..=4u64 {
            let g = f64::from(fade_curve(look, 1.0 - k as f32 / 4.0));
            points.push((total - fo + fo * k / 4, gain + to_db(g)));
        }
    }
    points.sort_by_key(|p| p.0);
    points.dedup_by_key(|p| p.0);
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lose_path_characters() {
        assert_eq!(safe_name("Ep 12: A/B?"), "Ep 12 A B");
        assert_eq!(safe_name("  "), "Session");
    }

    fn tone(dir: &Path) -> PathBuf {
        let path = dir.join("a.wav");
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for _ in 0..48_000 {
            w.write_sample(8_192i16).unwrap();
        }
        w.finalize().unwrap();
        path
    }

    #[test]
    fn baking_renders_each_clip_with_its_gain_and_points_the_copy_at_the_new_file() {
        use crate::session::model::{ChannelLayout, Track};
        use crate::session::ops::{apply, ClipSpec, Op};
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new("Show", 48_000);
        let m = MediaRef {
            id: new_id(),
            path: tone(dir.path()),
            relative_path: None,
            sample_rate: 48_000,
            channels: 1,
            length: 48_000,
            stream: None,
        };
        let mid = m.id;
        s.media.push(m);
        let mut t = Track::new("Host", ChannelLayout::Mono);
        t.volume_db = -6.0;
        let tid = t.id;
        s.tracks.push(t);
        apply(
            &mut s,
            &Op::AddClips {
                track_id: tid,
                clips: vec![ClipSpec {
                    id: new_id(),
                    name: "Intro".into(),
                    media_id: mid,
                    start: 96_000,
                    source_in: 0,
                    source_out: 24_000,
                }],
            },
        )
        .unwrap();
        s.tracks[0].clips[0].gain_db = -6.0206;
        let media_dir = dir.path().join("Show Media");
        let (flat, notes) =
            flatten_session(&s, &media_dir, &AtomicBool::new(false), |_, _| {}).unwrap();
        // The original is untouched and the copy plays a new, untouched file at the same spot.
        assert_eq!(s.tracks[0].clips[0].source_in, 0);
        let fc = &flat.tracks[0].clips[0];
        assert_eq!(
            (fc.start, fc.gain_db, fc.source_in, fc.source_out),
            (96_000, 0.0, 0, 24_000)
        );
        let fm = flat.media.iter().find(|m| m.id == fc.media_id).unwrap();
        assert!(fm.path.starts_with(&media_dir));
        let r = hound::WavReader::open(&fm.path).unwrap();
        assert_eq!(r.len(), 24_000);
        // The clip gain is in the file (0.25 at -6 dB is 0.125). The track fader is not, and a note says so.
        let first = r.into_samples::<i32>().next().unwrap().unwrap();
        let v = f64::from(first) / 8_388_608.0;
        assert!((v - 0.125).abs() < 0.002, "{v}");
        assert!(notes.iter().any(|n| n.contains("Track volume")));
        let (input, _) = build_in_session(&flat);
        assert_eq!(input.clips[0].path, fm.path.to_string_lossy());
        assert_eq!(input.clips[0].gain_db, 0.0);
    }

    #[test]
    fn rates_parse() {
        assert_eq!(parse_rate("29.97df"), Some(FrameRate::F29_97Df));
        assert_eq!(parse_rate("60"), None);
    }
}
