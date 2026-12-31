// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Saves the session the native window shows as a session file the app opens: the file that was
//! opened is read with the app's own loader into its own types, the changes made in the window are
//! put in those types (tracks mute, solo, arm and volume; clips moved, cut, deleted, dropped,
//! recorded or run through an effect; tracks added or taken out), and the result is written with
//! the app's own saver. Audio made in the window (a recording, an effect's result) is written as a
//! WAV file in a folder beside the session, since a session file can only point at files.

use crate::audio::Audio;
use crate::multitrack::DemoTrack;
use crate::session::model::{ChannelLayout, Clip, Id, MediaRef, Session, Track};
use std::path::Path;

pub use crate::saving::{mark, Over, Saved};

pub use crate::audio::MediaSrc;

/// What the window knows about the clips' audio.
pub struct MediaUse<'a> {
    /// For each media number a clip holds: where it came from. Numbers below the session's own
    /// media count are the session's files and need no entry.
    pub added: &'a [(usize, MediaSrc)],
    /// The rate the window's audio is held at.
    pub rate: u32,
}

pub fn new_clip(media: Id, name: &str) -> Result<Clip, String> {
    serde_json::from_value(serde_json::json!({
        "id": crate::session::model::new_id(),
        "name": name,
        "media_id": media,
        "start": 0, "source_in": 0, "source_out": 0,
        "gain_db": 0.0, "muted": false, "locked": false, "color": null,
        "fade_in": {"length": 0, "shape": "linear", "curve": 0.0},
        "fade_out": {"length": 0, "shape": "linear", "curve": 0.0},
        "envelopes": [],
        "effects": {"enabled": true, "input_gain_db": 0.0, "output_gain_db": 0.0, "mix": 1.0, "slots": []},
    }))
    .map_err(|e| format!("could not make a clip: {e}"))
}

/// The name of a file in the media folder: letters, digits and a few marks only.
fn safe_name(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(b, _)| b);
    let s: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.trim().is_empty() {
        "audio".into()
    } else {
        s
    }
}

/// Writes in-memory audio as a 32-bit float WAV file at `rate`.
pub(crate) fn write_wav(audio: &Audio, rate: u32, path: &Path) -> Result<(), String> {
    let req = crate::shell::ExportRequest {
        path: path.to_path_buf(),
        what: crate::shell::ExportWhat::Audio(audio.clone()),
        rate,
        cues: Vec::new(),
    };
    crate::media::write_export(&req).map(|_| ())
}

/// Puts a Voice Chain into the app's own chain type: a slot that was in the file keeps everything
/// else it had (sidechain, plug-in state, position) and takes the settings shown; a new one is made.
fn write_chain(
    effects: &mut crate::session::model::EffectChain,
    chain: &[crate::multitrack::Slot],
    levels: crate::multitrack::Levels,
) -> Result<(), String> {
    effects.input_gain_db = f64::from(levels.input_db);
    effects.output_gain_db = f64::from(levels.output_db);
    effects.mix = f64::from(levels.mix);
    effects.enabled = levels.on;
    effects.after_fader = levels.after;
    let was = std::mem::take(&mut effects.slots);
    let mut taken = vec![false; was.len()];
    for slot in chain {
        let same =
            |i: usize, o: &crate::session::model::EffectSlot| !taken[i] && o.effect == slot.effect;
        let mut all = was.iter().enumerate();
        let found = all
            .clone()
            .find(|(i, o)| same(*i, o) && o.id == slot.id.0)
            .or_else(|| all.find(|(i, o)| same(*i, o)))
            .map(|(i, o)| {
                taken[i] = true;
                o.clone()
            });
        let mut e = match found {
            Some(e) => e,
            None => serde_json::from_value(serde_json::json!({
                "id": crate::session::model::new_id(),
                "effect": slot.effect,
                "enabled": true,
                "params": {},
                "preset": null,
            }))
            .map_err(|e| format!("could not make an effect slot: {e}"))?,
        };
        e.id = slot.id.0;
        e.enabled = slot.enabled;
        e.params = slot.params.clone();
        if slot.state.is_some() {
            e.plugin_state = slot.state.clone();
        }
        if slot.data.is_some() {
            e.data = slot.data.as_deref().map(str::to_string);
        }
        e.preset = slot.preset.clone();
        e.position = slot.at;
        effects.slots.push(e);
    }
    Ok(())
}

/// A media entry for audio the window added: the file it is, or a WAV written for it in
/// `media_dir` (a new name each time, so nothing is written over).
pub fn media_ref(src: &MediaSrc, rate: u32, media_dir: &Path) -> Result<MediaRef, String> {
    let mut stream = None;
    let (path, rate, channels, length) = match src {
        MediaSrc::File(p) => {
            let info = crate::codecs::probe(p).map_err(|e| format!("{}: {e}", p.display()))?;
            (p.clone(), info.sample_rate, info.channels, info.length)
        }
        MediaSrc::Stream(p, id) => {
            stream = Some(*id);
            let info = crate::codecs::probe_stream(p, stream);
            let info = info.map_err(|e| format!("{}: {e}", p.display()))?;
            (p.clone(), info.sample_rate, info.channels, info.length)
        }
        MediaSrc::Audio(a, name) => {
            std::fs::create_dir_all(media_dir).map_err(|e| e.to_string())?;
            let mut file = media_dir.join(format!("{}.wav", safe_name(name)));
            let mut n = 1;
            while file.exists() {
                n += 1;
                file = media_dir.join(format!("{} {n}.wav", safe_name(name)));
            }
            write_wav(a, rate, &file)?;
            (file, rate, 2, a.frames())
        }
    };
    Ok(MediaRef {
        id: crate::session::model::new_id(),
        path,
        relative_path: None,
        sample_rate: rate,
        channels,
        length,
        stream,
    })
}

/// The app's session for what the window shows: `base` (the file that was opened, or an empty
/// session) with the window's changes put in. `file_of` gives the media entry for audio the window
/// added.
pub fn build(
    base: &Session,
    tracks: &[DemoTrack],
    master: &crate::multitrack::Master,
    media: &MediaUse,
    file_of: &mut dyn FnMut(usize, &MediaSrc) -> Result<MediaRef, String>,
) -> Result<Session, String> {
    // After an edit by the app's own operations, the window's session is what that left.
    let base = master.base.as_deref().unwrap_or(base);
    let mut s = base.clone();
    let known = |idx: usize| -> Option<Id> {
        let (_, id) = master.media_ids.iter().find(|(i, _)| *i == idx)?;
        id.parse().ok()
    };
    let session_media = if master.base.is_some() {
        0
    } else {
        base.media.len()
    };
    // The media the clips made in the window need: one entry each.
    let mut ids: Vec<Option<Id>> = (0..session_media).map(|i| Some(base.media[i].id)).collect();
    ids.resize(
        ids.len()
            .max(media.added.iter().map(|(i, _)| i + 1).max().unwrap_or(0)),
        None,
    );
    for (idx, id) in &master.media_ids {
        if ids.len() <= *idx {
            ids.resize(*idx + 1, None);
        }
        ids[*idx] = id.parse().ok();
    }
    for (idx, src) in media.added {
        // A file the session already names is where the session says it is now: Collect
        // Session Media may have pointed it at a copy.
        if matches!(src, MediaSrc::File(_) | MediaSrc::Stream(..)) {
            if let Some(id) = known(*idx).filter(|id| s.media.iter().any(|m| m.id == *id)) {
                ids[*idx] = Some(id);
                continue;
            }
        }
        let mut entry = file_of(*idx, src)?;
        // Audio the session already names keeps its name there; only where it is stored is new.
        if let Some(id) = known(*idx) {
            entry.id = id;
            s.media.retain(|m| m.id != id);
        }
        ids[*idx] = Some(entry.id);
        s.media.push(entry);
    }
    let rate_of = |id: Id| {
        s.media
            .iter()
            .find(|m| m.id == id)
            .map_or(media.rate, |m| m.sample_rate)
    };
    let session_rate = f64::from(base.sample_rate);
    write_chain(&mut s.master.effects, &master.chain, master.levels)?;
    // A bus is made, renamed and routed by the app's own operations; its fader, pan and chain are
    // moved in the window.
    for shown in &master.buses {
        let Some(b) = s.buses.iter_mut().find(|b| b.id.to_string() == shown.id) else {
            continue;
        };
        if b.volume_db as f32 != shown.volume_db {
            b.volume_db = f64::from(shown.volume_db);
        }
        if b.pan as f32 != shown.pan {
            b.pan = f64::from(shown.pan);
        }
        write_chain(&mut b.effects, &shown.chain, shown.levels)?;
    }
    // Markers: one that was in the file keeps everything the window does not show; a new one is
    // made with the app's own type.
    let session_rate_f = f64::from(base.sample_rate);
    let mut markers = Vec::new();
    for k in &master.markers {
        let kind = match k.kind {
            crate::multitrack::MarkKind::Cue => crate::session::model::MarkerKind::Cue,
            crate::multitrack::MarkKind::Subclip => crate::session::model::MarkerKind::Subclip,
            crate::multitrack::MarkKind::Chapter => crate::session::model::MarkerKind::Chapter,
            crate::multitrack::MarkKind::AdSlot => crate::session::model::MarkerKind::AdSlot,
            crate::multitrack::MarkKind::SocialClip => {
                crate::session::model::MarkerKind::SocialClip
            }
            crate::multitrack::MarkKind::CdTrack => crate::session::model::MarkerKind::CdTrack,
            crate::multitrack::MarkKind::CartTimer => crate::session::model::MarkerKind::CartTimer,
        };
        let samples = |v: f32| (f64::from(v) * session_rate_f).round().max(0.0) as u64;
        let mut m = base
            .markers
            .iter()
            .find(|o| o.id.to_string() == k.id)
            .cloned()
            .unwrap_or_else(|| crate::session::model::Marker {
                id: crate::session::model::new_id(),
                name: String::new(),
                kind,
                position: 0,
                duration: 0,
                description: String::new(),
                chapter: None,
                contracted_duration: None,
                color: None,
                clip_id: None,
            });
        m.name = k.name.clone();
        m.kind = kind;
        m.clip_id = k.clip.parse().ok();
        m.description = k.description.clone();
        let colour = m.color.as_deref().and_then(crate::model::parse_hex);
        if colour != k.colour {
            m.color = k.colour.map(|c| {
                let [r, g, b, _] = c.to_srgba_unmultiplied();
                format!("#{r:02x}{g:02x}{b:02x}")
            });
        }
        let part = |t: &str| (!t.is_empty()).then(|| t.to_string());
        if m.chapter.is_some() || !k.url.is_empty() || !k.image.is_empty() {
            let c = m.chapter.get_or_insert_default();
            c.url = part(&k.url);
            c.image = part(&k.image);
        }
        // A position the window did not move stays exactly as the file had it (seconds as f32
        // cannot hold every sample of a long session).
        let same = |v: u64, shown: f32| (v as f64 / session_rate_f) as f32 == shown;
        if !same(m.position, k.position) {
            m.position = samples(k.position);
        }
        if !same(m.duration, k.duration) {
            m.duration = samples(k.duration);
        }
        let agreed = m.contracted_duration;
        if agreed.is_some() != k.contracted.is_some()
            || agreed.zip(k.contracted).is_some_and(|(v, s)| !same(v, s))
        {
            m.contracted_duration = k.contracted.map(samples);
        }
        markers.push(m);
    }
    // The playlist names markers by id: a marker made in the window keeps the id it was given here.
    let ids_now: std::collections::HashMap<String, crate::session::model::Id> = master
        .markers
        .iter()
        .zip(&markers)
        .map(|(k, m)| (k.id.clone(), m.id))
        .collect();
    s.playlist = master
        .playlist
        .iter()
        .filter_map(|id| ids_now.get(id).copied())
        .collect();
    if s.master.volume_db as f32 != master.volume_db {
        s.master.volume_db = f64::from(master.volume_db);
    }
    s.markers = markers;
    s.video = master
        .video
        .as_ref()
        .map(|v| crate::session::model::VideoRef {
            path: v.path.clone(),
            offset: v.offset,
        });
    let mut out_tracks: Vec<Track> = Vec::new();
    let mut used = std::collections::HashSet::new();
    let mut used_tracks = std::collections::HashSet::new();
    let mut named = std::collections::HashSet::new();
    let in_file = |id: &crate::session::model::Id| {
        let mut all = base.tracks.iter().flat_map(|t| &t.clips);
        all.any(|c| c.id == *id)
    };
    for shown in tracks {
        let mut t = match shown.origin.and_then(|i| base.tracks.get(i)) {
            Some(orig) => {
                let mut t = orig.clone();
                t.clips.clear();
                if !used_tracks.insert(shown.origin) {
                    t.id = crate::session::model::new_id();
                    for c in &mut t.midi_clips {
                        c.id = crate::session::model::new_id();
                    }
                }
                t
            }
            None if shown.auto.one_side => Track::new(shown.name.clone(), ChannelLayout::Mono),
            None => Track::new(shown.name.clone(), ChannelLayout::Stereo),
        };
        t.name = shown.name.clone();
        let profile = (!shown.profile.is_empty()).then(|| shown.profile.clone());
        if t.host_profile_id.clone().filter(|p| !p.is_empty()) != profile {
            use crate::session::model::TrackRole;
            t.role = if shown.profile == "remote-guest" {
                TrackRole::Guest
            } else {
                TrackRole::Standard
            };
            t.host_profile_id = profile;
        }
        t.muted = shown.muted;
        t.solo = shown.solo;
        t.record_armed = shown.armed;
        if t.volume_db as f32 != shown.volume_db {
            t.volume_db = f64::from(shown.volume_db);
        }
        if t.pan as f32 != shown.pan {
            t.pan = f64::from(shown.pan);
        }
        t.mono = shown.mono;
        write_row(&mut t, &shown.row);
        write_chain(&mut t.effects, &shown.chain, shown.levels)?;
        if let Some(m) = &shown.midi {
            let made = m.instrument.first().map(crate::chain::effect_slot);
            let was = t.instrument.take();
            t.instrument = made.transpose()?;
            // What the window does not show stays as it was in the file.
            if let (Some(now), Some(was)) = (t.instrument.as_mut(), was) {
                if now.effect == was.effect {
                    now.sidechain = now.sidechain.or(was.sidechain);
                    now.position = now.position.or(was.position);
                }
            }
        }
        for c in &shown.clips {
            let media_id = c
                .media
                .and_then(|i| ids.get(i).copied().flatten())
                .ok_or_else(|| format!("clip \"{}\" plays audio that is not a file yet", c.name))?;
            let mut clip = match c
                .origin
                .and_then(|(ti, ci)| base.tracks.get(ti)?.clips.get(ci))
            {
                Some(orig) => {
                    let mut k = orig.clone();
                    // The second half of a cut clip is a clip of its own.
                    if !used.insert(c.origin) {
                        k.id = crate::session::model::new_id();
                    }
                    k
                }
                None => {
                    let mut k = new_clip(media_id, &c.name)?;
                    // One a marker goes with was given its id in the window.
                    if let Some(id) = c
                        .more
                        .id
                        .parse()
                        .ok()
                        .filter(|id| !in_file(id) && named.insert(*id))
                    {
                        k.id = id;
                    }
                    k
                }
            };
            let rate = f64::from(rate_of(media_id));
            write_chain(&mut clip.effects, &c.chain, c.levels)?;
            clip.media_id = media_id;
            // What the window did not change stays to the sample: seconds as f32 cannot hold every
            // sample of a long session.
            let put = |v: &mut u64, shown: f32, rate: f64| {
                if (*v as f64 / rate) as f32 != shown {
                    *v = (f64::from(shown) * rate).round().max(0.0) as u64;
                }
            };
            put(&mut clip.start, c.start, session_rate);
            if let Some((from, long)) = c.looped {
                let mut region = clip.source_out.saturating_sub(clip.source_in);
                put(&mut clip.source_in, from, rate);
                put(&mut region, long, rate);
                clip.source_out = clip.source_in + region;
                let mut l = clip.looped.unwrap_or(crate::session::model::ClipLoop {
                    length: 0,
                    phase: 0,
                });
                put(&mut l.length, c.length, session_rate);
                let mut left = clip.source_in + l.phase;
                put(&mut left, c.offset, rate);
                l.phase = left.saturating_sub(clip.source_in) % region.max(1);
                clip.looped = Some(l);
            } else {
                let was = clip.source_out.saturating_sub(clip.source_in);
                let was_ratio = clip.stretch_ratio();
                put(&mut clip.source_in, c.offset, rate);
                let shown_was = (was as f64 / rate) as f32 * was_ratio as f32;
                let region = if clip.looped.is_none() && shown_was == c.length {
                    was
                } else {
                    (f64::from(c.natural()) * rate).round().max(0.0) as u64
                };
                clip.source_out = clip.source_in + region;
                clip.looped = None;
            }
            clip.stretch = c.stretch.map(|s| crate::session::model::ClipStretch {
                ratio: s.ratio,
                keep_pitch: s.keep_pitch,
                pitch: s.pitch,
                polyphonic: s.polyphonic,
                rendered: s.rendered,
                advanced: s.advanced.map(|a| crate::session::model::StretchAdvanced {
                    window_ms: a.0,
                    transient_sensitivity: a.1,
                    preserve_formants: a.2,
                    high_precision: a.3,
                }),
            });
            use crate::session::model::EnvelopeTarget;
            write_line(
                &mut clip.envelopes,
                EnvelopeTarget::Volume,
                &c.more.volume,
                session_rate,
            );
            write_line(
                &mut clip.envelopes,
                EnvelopeTarget::Pan,
                &c.more.pan,
                session_rate,
            );
            for l in &c.more.fx {
                let target = EnvelopeTarget::EffectParam {
                    slot_id: l.slot,
                    param: l.param.clone(),
                };
                write_line(&mut clip.envelopes, target, &l.points, session_rate);
            }
            // One undone before it was ever saved is not there any more.
            clip.envelopes.retain(|e| match &e.target {
                EnvelopeTarget::EffectParam { slot_id, param } if e.enabled => c
                    .more
                    .fx
                    .iter()
                    .any(|l| l.slot == *slot_id && l.param == *param),
                _ => true,
            });
            clip.reversed = c.more.reversed;
            clip.spectral_mask = mask_of(&c.more.mask, session_rate);
            clip.muted = c.muted;
            clip.locked = c.locked;
            clip.inverted = c.inverted;
            clip.audio_type = {
                use crate::multitrack::ClipKind;
                use crate::session::model::AudioType;
                match c.kind {
                    ClipKind::None => None,
                    ClipKind::Dialogue => Some(AudioType::Dialogue),
                    ClipKind::Music => Some(AudioType::Music),
                    ClipKind::Sfx => Some(AudioType::Sfx),
                    ClipKind::Ambience => Some(AudioType::Ambience),
                }
            };
            // The clip's gain and fades: what the file held stays exactly as it was unless the
            // window changed it (a cut gives each half only its own fade).
            if clip.gain_db as f32 != c.look.gain_db {
                clip.gain_db = f64::from(c.look.gain_db);
            }
            for (dst, src) in [
                (&mut clip.fade_in, c.look.fade_in),
                (&mut clip.fade_out, c.look.fade_out),
            ] {
                if (dst.length as f64 / session_rate) as f32 != src.length {
                    dst.length = (f64::from(src.length) * session_rate).round().max(0.0) as u64;
                }
                let shape = match src.shape {
                    crate::multitrack::FadeShape::Linear => {
                        crate::session::model::FadeShape::Linear
                    }
                    crate::multitrack::FadeShape::Logarithmic => {
                        crate::session::model::FadeShape::Logarithmic
                    }
                    crate::multitrack::FadeShape::Cosine => {
                        crate::session::model::FadeShape::Cosine
                    }
                    crate::multitrack::FadeShape::Exponential => {
                        crate::session::model::FadeShape::Exponential
                    }
                    crate::multitrack::FadeShape::EqualPower => {
                        crate::session::model::FadeShape::EqualPower
                    }
                };
                if dst.length > 0 {
                    dst.shape = shape;
                    if dst.curve as f32 != src.curve {
                        dst.curve = f64::from(src.curve);
                    }
                }
            }
            t.clips.push(clip);
        }
        out_tracks.push(t);
    }
    s.tracks = out_tracks;
    Ok(s)
}

/// How a track's row shows, and what else its header sets.
fn write_row(t: &mut Track, row: &crate::rows::RowLook) {
    use crate::session::model::{Output, RecordMode};
    if t.height as f32 != row.height {
        t.height = row.height.round().max(0.0) as u32;
    }
    t.collapsed = row.folded;
    t.hidden = row.hidden;
    t.monitor_input = row.monitor;
    t.sync_lock = row.sync_lock;
    t.pre_render = row.pre_render;
    t.polarity_inverted = row.inverted;
    t.input = (!row.input.is_empty()).then(|| row.input.clone());
    match row.output.as_str() {
        "" => t.output = Output::Master,
        "none" => t.output = Output::None,
        id => {
            if let Ok(bus_id) = id.parse() {
                t.output = Output::Bus { bus_id };
            }
        }
    }
    let mode = match row.auto.as_str() {
        "write" => Some(RecordMode::Write),
        "latch" => Some(RecordMode::Latch),
        "touch" => Some(RecordMode::Touch),
        _ => None,
    };
    let was_off = !t.envelopes.is_empty() && t.envelopes.iter().all(|e| !e.enabled);
    if (row.auto == "off") != (was_off && t.record_mode.is_none()) {
        for e in &mut t.envelopes {
            e.enabled = row.auto != "off";
        }
    }
    t.record_mode = mode;
}

/// A clip's mask in session samples. A box the clip was cut away from stays as one sample, so
/// the chain does not start to act on the whole clip.
fn mask_of(
    parts: &[crate::multitrack::MaskPart],
    rate: f64,
) -> Option<crate::session::model::ClipMask> {
    let at = |s: f64| (s.max(0.0) * rate).round() as u64;
    let boxes: Vec<_> = parts
        .iter()
        .map(|m| crate::session::model::MaskBox {
            start: at(m.from),
            end: at(m.to).max(at(m.from) + 1),
            low_hz: m.low,
            high_hz: m.high,
        })
        .collect();
    (!boxes.is_empty()).then_some(crate::session::model::ClipMask { boxes })
}

/// A clip's automation line, when the window changed it: a cut clip has its own part of the line.
fn write_line(
    lines: &mut Vec<crate::session::model::Envelope>,
    target: crate::session::model::EnvelopeTarget,
    shown: &[(f32, f64)],
    rate: f64,
) {
    let at = lines.iter().position(|l| l.target == target);
    let secs =
        |p: &crate::session::model::EnvelopePoint| ((p.position as f64 / rate) as f32, p.value);
    match at {
        Some(i) => {
            let l = &mut lines[i];
            if !l.enabled || l.points.iter().map(secs).eq(shown.iter().copied()) {
                return;
            }
            l.points = points_of(shown, rate);
        }
        None if shown.is_empty() => {}
        None => lines.push(crate::session::model::Envelope {
            id: crate::session::model::new_id(),
            target,
            enabled: true,
            points: points_of(shown, rate),
            height: None,
        }),
    }
}

fn points_of(shown: &[(f32, f64)], rate: f64) -> Vec<crate::session::model::EnvelopePoint> {
    let point = |p: &(f32, f64)| crate::session::model::EnvelopePoint {
        position: (f64::from(p.0) * rate).round().max(0.0) as u64,
        value: p.1,
        curve: crate::session::model::EnvelopeCurve::Linear,
    };
    shown.iter().map(point).collect()
}

/// Audio in the folder a new session is made in, which is a temporary one the system empties, is
/// copied into `media_dir` beside the session. A copy that is there already is used again.
fn bring_in(s: &mut Session, media_dir: &Path) -> Result<(), String> {
    let temp = std::env::temp_dir();
    for m in &mut s.media {
        let mut inside = m
            .path
            .strip_prefix(&temp)
            .into_iter()
            .flat_map(Path::components);
        let passing = inside
            .next()
            .is_some_and(|c| c.as_os_str().to_string_lossy().starts_with("aae-new-"));
        let Some(name) = m.path.file_name().filter(|_| passing && m.path.is_file()) else {
            continue;
        };
        let size = |p: &Path| std::fs::metadata(p).ok().map(|d| d.len());
        let name = Path::new(name);
        let stem = name.file_stem().unwrap_or_default().to_string_lossy();
        let ext = name.extension().unwrap_or_default().to_string_lossy();
        let mut to = media_dir.join(name);
        let mut n = 1;
        while to.exists() && size(&to) != size(&m.path) {
            n += 1;
            to = media_dir.join(format!("{stem} {n}.{ext}"));
        }
        if !to.exists() {
            std::fs::create_dir_all(media_dir).map_err(|e| e.to_string())?;
            std::fs::copy(&m.path, &to).map_err(|e| {
                let _ = std::fs::remove_file(&to);
                format!(
                    "{} could not be copied beside the session: {e}",
                    name.display()
                )
            })?;
        }
        (m.path, m.relative_path) = (to, None);
    }
    Ok(())
}

/// What the app's own checks say about a session.
fn faults(s: &Session) -> Vec<String> {
    crate::session::validate::validate(s)
        .into_iter()
        .map(|i| format!("{}: {}", i.location, i.message))
        .collect()
}

/// The session as it was opened, in a file of its own in the temporary folder. The window's tracks
/// and clips are told apart by what the opened file held, so once that file is written over, later
/// saves start from this copy.
fn keep_opened(original: &Path) -> Result<std::path::PathBuf, String> {
    let opened = crate::session::file::open(original).map_err(|e| e.to_string())?;
    let dir = std::env::temp_dir().join(format!("aae-new-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let to = dir.join(format!("{}.altaudio", crate::session::model::new_id()));
    crate::session::file::save(&opened.session, &to, &[]).map_err(|e| e.to_string())?;
    Ok(to)
}

/// Keeps a copy of the file at `target` before it is written over. The first save over a file, and
/// one over a file that something else changed, always leaves a copy: when it cannot be made,
/// nothing is written. Returns whether the file had changed.
fn keep_copy(target: &Path, over: Over) -> Result<bool, String> {
    if !target.exists() {
        return Ok(false);
    }
    let now = chrono::Local::now();
    let older = crate::session::file::older_than_current(target);
    let text = std::fs::read_to_string(target).map_err(|e| e.to_string())?;
    let changed = over.known.is_some_and(|k| k != mark(&text));
    let must = over.known.is_none()
        || changed
        || older.is_some()
        || crate::session_backups::list(target).is_empty();
    if !must && over.keep == 0 {
        return Ok(false);
    }
    // One that must be kept does not push others out when none are asked for.
    let keep = if over.keep == 0 {
        usize::MAX
    } else {
        over.keep
    };
    match crate::session_backups::backup_previous(target, keep, now, older) {
        Err(e) if must => Err(format!(
            "a copy of the file as it was could not be made first ({e}), so nothing was written. Save As puts your work in another file"
        )),
        Err(e) => {
            eprintln!("session backup skipped: {e}");
            Ok(changed)
        }
        Ok(()) => Ok(changed),
    }
}

/// Saves the session in the window to `target`: `original`, the file that was opened, or another.
pub fn save(
    original: &Path,
    target: &Path,
    tracks: &[DemoTrack],
    master: &crate::multitrack::Master,
    media: &MediaUse,
    over: Over,
) -> Result<Saved, String> {
    let base = crate::session::file::open(original)
        .map_err(|e| e.to_string())?
        .session;
    let dir = target.parent().unwrap_or(Path::new("."));
    let media_dir = dir.join(format!(
        "{} media",
        target.file_stem().map_or_else(
            || "session".to_string(),
            |x| x.to_string_lossy().into_owned()
        )
    ));
    let rate = media.rate;
    let mut s = build(&base, tracks, master, media, &mut |_, src| {
        media_ref(src, rate, &media_dir)
    })?;
    bring_in(&mut s, &media_dir)?;
    // A file that is there is only written over by a session the app would open again.
    let problems = faults(&s);
    let was = faults(&base);
    if target.exists() && problems.iter().any(|p| !was.contains(p)) {
        return Err(format!(
            "the app's check found: {}. Nothing was written. Save As puts your work in another file",
            problems.join("; ")
        ));
    }
    let opened = match original == target {
        true => Some(keep_opened(original)?),
        false => None,
    };
    let had_changed = keep_copy(target, over)?;
    // Written beside it and read back before it takes the file's place.
    crate::session::file::save_verified(&s, target, &[]).map_err(|e| e.to_string())?;
    Ok(Saved {
        problems,
        opened,
        had_changed,
    })
}
