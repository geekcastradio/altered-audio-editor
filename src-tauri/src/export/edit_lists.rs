// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Export > Edit Lists: writes the open session's clips and markers as CMX3600 EDLs (one
//! per track), a marker EDL for DaVinci Resolve, or an OpenTimelineIO file, so the cut can move to
//! another editor. Fades, automation and effects do not travel in these formats.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::export::edl::{self, EdlOptions};
use crate::export::interchange::{InClip, InMarker, InSession};
use crate::export::mixdown::{self, MixdownRequest};
use crate::export::otio;
use crate::export::timecode::{timecode_to_frames, FrameRate};
use crate::session::model::{new_id, Clip, Fade, MediaRef, Session, TrackKind};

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
    /// AAF, for editors and mixing programs in film and television.
    Aaf,
    /// DAWproject, an open project format other audio programs read. The audio is inside.
    Dawproject,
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
                media_rate: src_rate,
                fades: (clip.fade_in.length, clip.fade_out.length),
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
    progress: impl FnMut(usize, usize),
) -> Result<(Session, Vec<String>), String> {
    flatten_some(session, media_dir, cancel, progress, |_| true)
}

/// [`flatten_session`] for the clips `take` says yes to. The others stay as they are.
fn flatten_some(
    session: &Session,
    media_dir: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize),
    take: impl Fn(&Clip) -> bool,
) -> Result<(Session, Vec<String>), String> {
    let rate = session.sample_rate;
    let mut out = session.clone();
    let todo: usize = session
        .tracks
        .iter()
        .filter(|t| matches!(t.kind, TrackKind::Audio))
        .map(|t| t.clips.iter().filter(|c| !c.muted && take(c)).count())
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
            if clip.muted || !take(clip) {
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

/// A clip that plays its file in a way the project formats cannot say: stretched, reversed, looped,
/// inverted, with channels moved or with volume or pan drawn on it.
fn plays_oddly(c: &Clip) -> bool {
    (c.stretch_ratio() - 1.0).abs() > 1e-9
        || c.reversed
        || c.inverted
        || c.looped.is_some()
        || c.channel_mix.is_some()
        || c.spectral_mask.is_some()
        || !c.envelopes.is_empty()
}

/// A copy of the session for a project file: clips that play their file oddly are rendered (without
/// Voice Chains and what is on the track), and files of a kind `plain` says no to are written again
/// as WAV. With `one_rate`, so are files at another rate than the session's: programs differ on what
/// a place in such a file is counted in. New files go into `media_dir`.
fn plain_session(
    session: &Session,
    media_dir: &Path,
    cancel: &AtomicBool,
    progress: impl FnMut(usize, usize),
    odd: impl Fn(&Clip) -> bool,
    plain: &[&str],
    one_rate: bool,
) -> Result<Session, String> {
    let mut dry = session.clone();
    for t in &mut dry.tracks {
        t.effects = Default::default();
        t.envelopes.clear();
        for c in &mut t.clips {
            c.effects = Default::default();
        }
    }
    let (mut out, _) = flatten_some(&dry, media_dir, cancel, progress, odd)?;
    let used: std::collections::HashSet<_> = out
        .tracks
        .iter()
        .filter(|t| matches!(t.kind, TrackKind::Audio))
        .flat_map(|t| t.clips.iter().filter(|c| !c.muted).map(|c| c.media_id))
        .collect();
    for m in out.media.iter_mut().filter(|m| used.contains(&m.id)) {
        let ext = m.path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let fine = plain.iter().any(|p| ext.eq_ignore_ascii_case(p)) && m.stream.is_none();
        let to = one_rate.then_some(session.sample_rate);
        let fine = fine && to.is_none_or(|r| r == m.sample_rate);
        if fine || !m.path.is_file() {
            continue;
        }
        std::fs::create_dir_all(media_dir)
            .map_err(|e| format!("Could not create {}: {e}", media_dir.display()))?;
        let stem = m.path.file_stem().unwrap_or_default().to_string_lossy();
        let path = mixdown::unique_path(media_dir, &safe_name(&stem), "wav");
        let rate = as_wav(m, &path, to, cancel)
            .map_err(|e| format!("Could not read {}: {e}", m.path.display()))?;
        m.path = path;
        m.relative_path = None;
        m.stream = None;
        // Clips count their place in the file's own samples.
        let was = m.sample_rate.max(1);
        if was != rate {
            let scale = |n: u64| {
                ((u128::from(n) * u128::from(rate) + u128::from(was) / 2) / u128::from(was)) as u64
            };
            m.length = scale(m.length);
            for t in &mut out.tracks {
                for c in t.clips.iter_mut().filter(|c| c.media_id == m.id) {
                    c.source_in = scale(c.source_in);
                    c.source_out = scale(c.source_out);
                }
            }
        }
        m.sample_rate = rate;
        m.channels = m.channels.clamp(1, 2);
    }
    Ok(out)
}

/// Writes a media file again as a 24-bit WAV, at its own rate or at `at`. Gives the rate.
fn as_wav(m: &MediaRef, to: &Path, at: Option<u32>, cancel: &AtomicBool) -> Result<u32, String> {
    use crate::export::encode::{FormatKind, OutputFormat, Writer};
    let ch = m.channels.clamp(1, 2);
    let mut r = crate::codecs::AudioReader::open_stream(&m.path, usize::from(ch), at, m.stream)
        .map_err(|e| e.to_string())?;
    let rate = r.out_rate();
    let fmt = OutputFormat {
        kind: FormatKind::Wav,
        bit_depth: Some(24),
        ..Default::default()
    };
    let fmt = fmt.resolve(rate, ch, 24).map_err(|e| e.to_string())?;
    let mut w = Writer::create(to, &fmt, rate, ch).map_err(|e| e.to_string())?;
    let mut block = Vec::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Stopped.".into());
        }
        block.clear();
        let more = r.read_into(&mut block).map_err(|e| e.to_string())?;
        w.write(&block).map_err(|e| e.to_string())?;
        if !more {
            break;
        }
    }
    w.finish().map_err(|e| e.to_string())?;
    Ok(rate)
}

/// What a project file leaves behind, said once.
fn left_behind(session: &Session, baked: bool) -> Vec<String> {
    let audio = || {
        session
            .tracks
            .iter()
            .filter(|t| matches!(t.kind, TrackKind::Audio))
    };
    let mut out = Vec::new();
    if !baked
        && audio().any(|t| {
            !t.effects.slots.is_empty() || t.clips.iter().any(|c| !c.effects.slots.is_empty())
        })
    {
        out.push("Voice Chain effects are not in the file. Tick the box to bake them in.".into());
    }
    if !baked && audio().any(|t| !t.envelopes.is_empty()) {
        out.push("Track automation is not in the file.".into());
    }
    out
}

/// Writes the chosen edit list(s) for the session into `folder`. Existing files are never
/// overwritten: a numbered name is used instead. `progress` counts the clips that are rendered.
pub fn write_edit_lists(
    session: &Session,
    folder: &Path,
    request: &InterchangeRequest,
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize),
) -> Result<InterchangeResult, String> {
    let whole = session;
    let session = session.clone();
    if !folder.is_dir() {
        return Err("That folder is not there.".to_string());
    }
    let mut bake_notes = Vec::new();
    let session = if request.bake && !matches!(request.kind, InterchangeKind::MarkerEdl) {
        let dir = folder.join(format!("{} Media", safe_name(&session.name)));
        let (flat, notes) = flatten_session(&session, &dir, cancel, &mut progress)?;
        bake_notes = notes;
        flat
    } else {
        session
    };
    if matches!(
        request.kind,
        InterchangeKind::Aaf | InterchangeKind::Dawproject
    ) {
        let (flat, notes) = (&session, bake_notes);
        return write_project(whole, flat, folder, request, notes, cancel, progress);
    }
    let rate = parse_rate(&request.rate).ok_or("Pick a frame rate.")?;
    let start_frames = timecode_to_frames(&request.start, rate)
        .ok_or("The start time must look like 01:00:00:00.")?;
    let (input, mut warnings) = build_in_session(&session);
    warnings.extend(bake_notes);
    let base = safe_name(&session.name);
    let opts = EdlOptions { rate, start_frames };
    let mut written = Vec::new();
    let mut write = |name: String, ext: &str, text: &str| -> Result<(), String> {
        let path = free_path(folder, &name, ext);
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
        // Written by `write_project`, above.
        InterchangeKind::Aaf | InterchangeKind::Dawproject => {}
    }
    if written.is_empty() {
        return Err("There was nothing to write.".to_string());
    }
    Ok(InterchangeResult {
        files: written,
        warnings,
    })
}

/// Writes the session as a project file. `flat` is `whole` with its Voice Chains baked in when that
/// was asked for, and the same session when not.
fn write_project(
    whole: &Session,
    flat: &Session,
    folder: &Path,
    request: &InterchangeRequest,
    mut warnings: Vec<String>,
    cancel: &AtomicBool,
    progress: impl FnMut(usize, usize),
) -> Result<InterchangeResult, String> {
    let name = safe_name(&whole.name);
    let media = folder.join(format!("{name} Media"));
    warnings.extend(left_behind(whole, request.bake));
    let (path, temp) = if matches!(request.kind, InterchangeKind::Aaf) {
        let rate = parse_rate(&request.rate).ok_or("Pick a frame rate.")?;
        let start_frames = timecode_to_frames(&request.start, rate)
            .ok_or("The start time must look like 01:00:00:00.")?;
        let opts = EdlOptions { rate, start_frames };
        let kinds = ["wav", "wave", "aif", "aiff"];
        let plain = plain_session(flat, &media, cancel, progress, plays_oddly, &kinds, true)?;
        let (input, more) = build_in_session(&plain);
        warnings.extend(more);
        if input.clips.is_empty() {
            return Err("The session has no clips.".into());
        }
        let bytes = crate::export::aaf::aaf(&input, &opts, &mut warnings)?;
        let path = free_path(folder, &name, "aaf");
        std::fs::write(&path, bytes)
            .map_err(|e| format!("Could not write {}: {e}", path.display()))?;
        (Ok(path), None)
    } else {
        // The format has no place for a clip's gain, so clips with one are rendered too.
        let odd = |c: &Clip| plays_oddly(c) || c.gain_db != 0.0;
        // Everything goes inside the file, so new audio only lives until it is packed.
        let temp = folder.join(format!(".{name}.dawproject-audio"));
        let kinds = ["wav", "wave", "aif", "aiff", "flac"];
        let done =
            plain_session(flat, &temp, cancel, progress, odd, &kinds, false).and_then(|plain| {
                let (input, more) = build_in_session(&plain);
                warnings.extend(more);
                if input.clips.is_empty() {
                    return Err("The session has no clips.".into());
                }
                let path = free_path(folder, &name, "dawproject");
                crate::export::dawproject::write(&plain, &input, &path, cancel)?;
                Ok(path)
            });
        (done, Some(temp))
    };
    if let Some(temp) = temp {
        let _ = std::fs::remove_dir_all(temp);
    }
    Ok(InterchangeResult {
        files: vec![path?],
        warnings,
    })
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

    /// Two overlapping clips, one with gain, and one on a stereo file reversed; a marker.
    fn show(dir: &Path) -> Session {
        use crate::session::model::{ChannelLayout, Marker, MarkerKind, Track};
        use crate::session::ops::{apply, ClipSpec, Op};
        let mut s = Session::new("Show 1", 48_000);
        let stereo = dir.join("b.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&stereo, spec).unwrap();
        for i in 0..88_200 {
            w.write_sample((i % 200) as i16 * 100).unwrap();
            w.write_sample(-4_000i16).unwrap();
        }
        w.finalize().unwrap();
        for (path, channels, sample_rate, length) in
            [(tone(dir), 1, 48_000, 48_000), (stereo, 2, 44_100, 88_200)]
        {
            s.media.push(MediaRef {
                id: new_id(),
                path,
                relative_path: None,
                sample_rate,
                channels,
                length,
                stream: None,
            });
        }
        let (a, b) = (s.media[0].id, s.media[1].id);
        for (name, clips) in [
            ("Host", vec![(a, 0, 0, 24_000), (a, 12_000, 6_000, 30_000)]),
            ("Music", vec![(b, 48_000, 44_100, 88_200)]),
        ] {
            let t = Track::new(name, ChannelLayout::Stereo);
            let track_id = t.id;
            s.tracks.push(t);
            let clips = clips
                .into_iter()
                .enumerate()
                .map(|(i, (media_id, start, source_in, source_out))| ClipSpec {
                    id: new_id(),
                    name: format!("{name} {}", i + 1),
                    media_id,
                    start,
                    source_in,
                    source_out,
                })
                .collect();
            apply(&mut s, &Op::AddClips { track_id, clips }).unwrap();
        }
        s.tracks[0].volume_db = -3.0;
        s.tracks[1].pan = -50.0;
        s.tracks[0].clips[0].fade_in.length = 4_800;
        s.tracks[0].clips[1].gain_db = -6.0;
        s.markers.push(Marker {
            id: new_id(),
            name: "Ad break".into(),
            kind: MarkerKind::Cue,
            position: 24_000,
            duration: 0,
            description: String::new(),
            chapter: None,
            contracted_duration: None,
            color: None,
            clip_id: None,
        });
        s
    }

    fn ask(kind: InterchangeKind) -> InterchangeRequest {
        InterchangeRequest {
            kind,
            rate: "25".into(),
            start: "01:00:00:00".into(),
            color: "Blue".into(),
            bake: false,
        }
    }

    #[test]
    fn a_dawproject_file_opens_again_with_everything_in_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let s = show(dir.path());
        let out = dir.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let stop = AtomicBool::new(false);
        let r = write_edit_lists(
            &s,
            &out,
            &ask(InterchangeKind::Dawproject),
            &stop,
            |_, _| {},
        )
        .unwrap();
        assert_eq!(r.files, [out.join("Show 1.dawproject")]);
        // The audio is inside: nothing else is left in the folder.
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 1);
        let back = crate::dawproject_import::import(&r.files[0]).unwrap();
        assert!(back.missing.is_empty());
        let t = &back.session.tracks;
        let names: Vec<&str> = t.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            ["Host", "Host 2", "Music"],
            "overlapping clips get a lane"
        );
        assert!((t[0].volume_db + 3.0).abs() < 0.01 && (t[1].volume_db + 3.0).abs() < 0.01);
        assert!((t[2].pan + 50.0).abs() < 0.01);
        let at = |c: &Clip| (c.start, c.source_in, c.source_out);
        assert_eq!(at(&t[0].clips[0]), (0, 0, 24_000));
        assert_eq!(t[0].clips[0].fade_in.length, 4_800);
        // The gain is in the audio of the second one.
        assert_eq!(at(&t[1].clips[0]), (12_000, 0, 24_000));
        assert_eq!(at(&t[2].clips[0]), (48_000, 44_100, 88_200));
        assert_eq!(back.session.markers[0].position, 24_000);
        assert_eq!(back.session.markers[0].name, "Ad break");
        let quiet = &back
            .session
            .media
            .iter()
            .find(|m| m.id == t[1].clips[0].media_id);
        let mut w = hound::WavReader::open(&quiet.unwrap().path).unwrap();
        let v = f64::from(w.samples::<i32>().nth(100).unwrap().unwrap()) / 8_388_608.0;
        assert!((v - 0.25 * 0.501).abs() < 0.002, "{v}");
    }

    #[test]
    fn an_aaf_file_opens_again_with_everything_in_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let s = show(dir.path());
        let out = dir.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let stop = AtomicBool::new(false);
        let r = write_edit_lists(&s, &out, &ask(InterchangeKind::Aaf), &stop, |_, _| {}).unwrap();
        assert_eq!(r.files, [out.join("Show 1.aaf")]);
        let back = crate::aaf_import::import(&r.files[0]).unwrap();
        assert!(back.missing.is_empty(), "{:?}", back.report);
        let t = &back.session.tracks;
        let names: Vec<&str> = t.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Host", "Host 2", "Music L", "Music R"]);
        let at = |c: &Clip| (c.start, c.source_in, c.source_out);
        assert_eq!(at(&t[0].clips[0]), (0, 0, 24_000));
        assert_eq!(at(&t[1].clips[0]), (12_000, 6_000, 30_000));
        assert!((t[1].clips[0].gain_db + 6.0).abs() < 0.01);
        // The 44.1 kHz file was written again at the session's rate.
        assert_eq!(at(&t[2].clips[0]), (48_000, 48_000, 96_000));
        assert_eq!(at(&t[3].clips[0]), (48_000, 48_000, 96_000));
        assert_eq!(back.session.markers[0].name, "Ad break");
        // Markers lie on whole pictures: 12.5 of them is 13.
        assert_eq!(back.session.markers[0].position, 24_960);
    }

    #[test]
    fn rates_parse() {
        assert_eq!(parse_rate("29.97df"), Some(FrameRate::F29_97Df));
        assert_eq!(parse_rate("60"), None);
    }
}
