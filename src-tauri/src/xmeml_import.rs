// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Builds a session from Final Cut Pro 7 XML (`xmeml`), the file Premiere Pro, DaVinci Resolve and
//! Final Cut Pro 7 write. Written from the published format description, not from any other
//! program's code.
//!
//! Audio tracks become tracks, and clips keep their place, length and where in the file they
//! start. A stereo file that an editor split onto a left and a right track comes back as one stereo
//! track. Sequence markers become markers. Video, fades, volume, pan, effects, transitions and
//! speed changes are not brought in; the report names what was left out. A clip whose file cannot
//! be found is still placed, so the edit survives and the file can be relinked.

use std::collections::HashMap;
use std::path::Path;

use roxmltree::{Document, Node, ParsingOptions};

use crate::export::interchange::fades_from_points;
use crate::otio_import::{note, samples, url_to_path, OtioError, OtioImported, OtioReport};
use crate::rpp_import::media_for;
use crate::session::model::{
    new_id, ChannelLayout, Clip, Fade, Id, Marker, MarkerKind, Session, Track,
};

fn child<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name(tag))
}

fn text<'a>(n: Node<'a, '_>, tag: &str) -> Option<&'a str> {
    child(n, tag).and_then(|c| c.text()).map(str::trim)
}

fn int(n: Node, tag: &str) -> Option<i64> {
    text(n, tag).and_then(|t| t.parse().ok())
}

/// Frames per second from a `<rate>` element (`timebase` and `ntsc`).
fn fps(n: Node) -> Option<f64> {
    let r = child(n, "rate")?;
    let base = f64::from(i32::try_from(int(r, "timebase")?).ok()?);
    if base <= 0.0 {
        return None;
    }
    let ntsc = text(r, "ntsc").is_some_and(|t| t.eq_ignore_ascii_case("true"));
    Some(if ntsc { base * 1000.0 / 1001.0 } else { base })
}

/// A clip's level from its Audio Levels filter: gain in dB and the length of a fade in and a fade
/// out in seconds. Level changes that are not just fades, and other effects, are left out and
/// named in the report.
fn levels(
    item: Node,
    fps: f64,
    offset_s: f64,
    length_s: f64,
    report: &mut OtioReport,
) -> (f64, f64, f64) {
    let mut gain = 0.0f64;
    let (mut fade_in, mut fade_out) = (0.0, 0.0);
    for filter in item.children().filter(|n| n.has_tag_name("filter")) {
        let Some(effect) = child(filter, "effect") else {
            continue;
        };
        if text(effect, "effectid") != Some("audiolevels") {
            note(&mut report.left_out, "clip effects");
            continue;
        }
        let Some(level) = effect
            .children()
            .find(|p| p.has_tag_name("parameter") && text(*p, "parameterid") == Some("level"))
        else {
            continue;
        };
        let value: f64 = text(level, "value")
            .and_then(|t| t.parse().ok())
            .unwrap_or(1.0);
        let points: Vec<(f64, f64)> = level
            .children()
            .filter(|k| k.has_tag_name("keyframe"))
            .filter_map(|k| {
                let when = int(k, "when")? as f64 / fps - offset_s;
                let v: f64 = text(k, "value")?.parse().ok()?;
                Some((when, v))
            })
            .collect();
        if points.is_empty() {
            gain = to_gain_db(value);
        } else if let Some((top, fi, fo)) = fades_from_points(&points, length_s) {
            gain = to_gain_db(top);
            fade_in = fi;
            fade_out = fo;
        } else {
            gain = to_gain_db(value);
            note(&mut report.left_out, "volume changes over time");
        }
    }
    (gain, fade_in, fade_out)
}

fn to_gain_db(linear: f64) -> f64 {
    if linear <= 1e-5 {
        0.0
    } else {
        20.0 * linear.log10()
    }
}

/// What a `<file>` says about itself; later references carry only the id.
#[derive(Clone, Default)]
struct FileInfo {
    url: String,
    name: String,
    fps: Option<f64>,
}

/// One clip as it sits in an XML track, for telling a split stereo pair apart from two tracks.
#[derive(Clone, PartialEq)]
struct Placed {
    file: String,
    start: i64,
    end: i64,
    src: i64,
}

pub fn build(text_in: &str, name: &str, base: &Path) -> Result<OtioImported, OtioError> {
    let opts = ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = Document::parse_with_options(text_in, opts)
        .map_err(|e| OtioError::Parse(format!("This is not a readable XML file: {e}")))?;
    let root = doc.root_element();
    if !root.has_tag_name("xmeml") {
        return Err(OtioError::Parse(
            "This is not Final Cut Pro XML (xmeml). In Premiere Pro, use File > Export > Final Cut Pro XML.".into(),
        ));
    }
    let seq = root
        .descendants()
        .find(|n| n.has_tag_name("sequence"))
        .ok_or_else(|| OtioError::Parse("This file has no sequence.".into()))?;
    let seq_fps = fps(seq).unwrap_or(25.0);
    let rate = seq
        .descendants()
        .find(|n| n.has_tag_name("samplerate"))
        .and_then(|n| n.text())
        .and_then(|t| t.trim().parse::<u32>().ok())
        .unwrap_or(48_000)
        .clamp(8_000, 384_000);
    let mut session = Session::new(name, rate);
    let mut report = OtioReport::default();
    let mut files: HashMap<String, FileInfo> = HashMap::new();
    for f in root.descendants().filter(|n| n.has_tag_name("file")) {
        let Some(id) = f.attribute("id") else {
            continue;
        };
        if let Some(url) = text(f, "pathurl").filter(|u| !u.is_empty()) {
            files.insert(
                id.to_string(),
                FileInfo {
                    url: url.to_string(),
                    name: text(f, "name").unwrap_or("").to_string(),
                    fps: fps(f),
                },
            );
        }
    }
    let mut media_ids: HashMap<String, Id> = HashMap::new();
    let mut missing: Vec<Id> = Vec::new();
    let mut seen_pairs: Vec<Vec<Placed>> = Vec::new();

    let audio = child(seq, "media").and_then(|m| child(m, "audio"));
    if child(seq, "media")
        .and_then(|m| child(m, "video"))
        .is_some_and(|v| v.descendants().any(|n| n.has_tag_name("clipitem")))
    {
        note(&mut report.left_out, "video tracks");
    }
    let Some(audio) = audio else {
        return Err(OtioError::Parse(
            "This sequence has no audio tracks to bring in.".into(),
        ));
    };
    for xml_track in audio.children().filter(|n| n.has_tag_name("track")) {
        let mut placed: Vec<Placed> = Vec::new();
        let mut clips: Vec<Clip> = Vec::new();
        let mut lanes: Vec<i64> = Vec::new();
        for item in xml_track.children().filter(|n| n.has_tag_name("clipitem")) {
            let (Some(start), Some(end)) = (int(item, "start"), int(item, "end")) else {
                continue;
            };
            if start < 0 || end <= start {
                continue;
            }
            let src_in = int(item, "in").unwrap_or(0).max(0);
            let Some(file_node) = child(item, "file") else {
                note(&mut report.left_out, "clips with no media file");
                continue;
            };
            let file_id = file_node.attribute("id").unwrap_or("").to_string();
            let mut info = files.get(&file_id).cloned().unwrap_or_default();
            if info.url.is_empty() {
                if let Some(u) = text(file_node, "pathurl") {
                    info.url = u.to_string();
                }
            }
            if info.url.is_empty() {
                note(&mut report.left_out, "clips with no media file");
                continue;
            }
            let item_fps = fps(item).or(info.fps).unwrap_or(seq_fps);
            let lane = child(item, "sourcetrack")
                .and_then(|s| int(s, "trackindex"))
                .unwrap_or(1);
            lanes.push(lane);
            placed.push(Placed {
                file: info.url.clone(),
                start,
                end,
                src: src_in,
            });
            let (gain_db, fade_in_s, fade_out_s) = {
                let length_s = (end - start) as f64 / seq_fps;
                let offset_s = src_in as f64 / item_fps;
                levels(item, item_fps, offset_s, length_s, &mut report)
            };
            let file = url_to_path(&info.url);
            let position = start as f64 / seq_fps;
            let length = (end - start) as f64 / seq_fps;
            let offset = src_in as f64 / item_fps;
            let media_id = match media_ids.get(&file) {
                Some(id) => *id,
                None => {
                    let need = samples(offset + length, rate);
                    let (m, found) = media_for(&file, base, rate, 2, need);
                    if !found {
                        missing.push(m.id);
                        report.missing_files.push(m.path.clone());
                    }
                    let id = m.id;
                    session.media.push(m);
                    media_ids.insert(file.clone(), id);
                    id
                }
            };
            let (m_rate, m_len) = session
                .media
                .iter()
                .find(|m| m.id == media_id)
                .map_or((rate, u64::MAX), |m| (m.sample_rate, m.length));
            let source_in = samples(offset, m_rate);
            let mut source_out = source_in + samples(length, m_rate).max(1);
            if missing.contains(&media_id) {
                if let Some(m) = session.media.iter_mut().find(|m| m.id == media_id) {
                    m.length = m.length.max(source_out);
                }
            } else if m_len != u64::MAX {
                source_out = source_out.min(m_len);
            }
            if source_out <= source_in {
                continue;
            }
            let clip_name = text(item, "name")
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .or_else(|| Some(info.name.clone()).filter(|n| !n.is_empty()))
                .unwrap_or_else(|| "Clip".into());
            clips.push(Clip {
                extra: Default::default(),
                id: new_id(),
                name: clip_name,
                media_id,
                start: samples(position, rate),
                source_in,
                source_out,
                gain_db,
                muted: text(item, "enabled").is_some_and(|t| t.eq_ignore_ascii_case("false")),
                locked: false,
                color: None,
                fade_in: Fade {
                    length: samples(fade_in_s, rate),
                    ..Fade::default()
                },
                fade_out: Fade {
                    length: samples(fade_out_s, rate),
                    ..Fade::default()
                },
                envelopes: Vec::new(),
                effects: Default::default(),
                group: None,
                looped: None,
                stretch: None,
                audio_type: None,
                channel_mix: None,
                reversed: false,
                inverted: false,
                take: None,
                spectral_mask: None,
            });
        }
        if clips.is_empty() {
            continue;
        }
        // The right half of a stereo file an editor split onto two tracks repeats the left half
        // with the other source channel. Keep one stereo track.
        if lanes.iter().all(|&l| l >= 2) && seen_pairs.contains(&placed) {
            note(
                &mut report.left_out,
                "the right track of each split stereo pair (merged)",
            );
            continue;
        }
        seen_pairs.push(placed);
        let label = text(xml_track, "name")
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Track {}", session.tracks.len() + 1));
        let mut track = Track::new(label, ChannelLayout::Stereo);
        report.clips += clips.len();
        track.clips = clips;
        session.tracks.push(track);
        report.tracks += 1;
    }
    if report.tracks == 0 {
        return Err(OtioError::Parse(
            "This sequence has no audio clips to bring in.".into(),
        ));
    }

    let mut markers: Vec<Marker> = Vec::new();
    for m in seq.children().filter(|n| n.has_tag_name("marker")) {
        let Some(at) = int(m, "in").filter(|v| *v >= 0) else {
            continue;
        };
        let out = int(m, "out").unwrap_or(-1);
        let position = samples(at as f64 / seq_fps, rate);
        let duration = if out > at {
            samples((out - at) as f64 / seq_fps, rate)
        } else {
            0
        };
        markers.push(Marker {
            id: new_id(),
            name: text(m, "name").unwrap_or("").to_string(),
            kind: MarkerKind::Cue,
            position,
            duration,
            description: text(m, "comment").unwrap_or("").to_string(),
            chapter: None,
            contracted_duration: None,
            color: None,
            clip_id: None,
        });
    }
    markers.sort_by_key(|m| m.position);
    report.markers = markers.len();
    session.markers = markers;
    Ok(OtioImported {
        session,
        report,
        missing,
    })
}

/// Reads an `.xml` file and builds a session.
pub fn import(path: &Path) -> Result<OtioImported, OtioError> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}');
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Imported Timeline".into());
    build(text, &name, path.parent().unwrap_or(Path::new("")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::edl::EdlOptions;
    use crate::export::interchange::{InClip, InMarker, InSession};
    use crate::export::timecode::FrameRate;
    use crate::export::xmeml::xmeml;

    fn clip(track: usize, name: &str, start: u64, src: u64, len: u64, ch: u16) -> InClip {
        InClip {
            track,
            name: name.into(),
            path: format!("/nowhere/{name}.wav"),
            start,
            source_start: src,
            length: len,
            media_length: Some(48_000 * 60),
            stretch: 1.0,
            channels: ch,
            gain_db: 0.0,
            level_points: Vec::new(),
            ..Default::default()
        }
    }

    #[test]
    fn our_own_file_comes_back_with_places_and_a_merged_stereo_pair() {
        let s = InSession {
            title: "T".into(),
            sample_rate: 48_000,
            track_names: vec!["Host".into(), "Guest".into()],
            clips: vec![
                clip(0, "a", 0, 0, 48_000 * 5, 2),
                clip(0, "b", 48_000 * 6, 48_000, 48_000 * 2, 2),
                clip(1, "g", 48_000, 0, 48_000 * 3, 1),
            ],
            markers: vec![InMarker {
                name: "Intro".into(),
                start: 48_000 * 10,
                length: 0,
            }],
        };
        let (text, _) = xmeml(&s, &EdlOptions::new(FrameRate::F25));
        let got = build(&text, "T", Path::new("")).expect("import");
        assert_eq!(got.report.tracks, 2, "the split stereo pair is one track");
        assert_eq!(got.report.clips, 3);
        let host = &got.session.tracks[0];
        assert_eq!(host.clips.len(), 2);
        assert_eq!(host.clips[1].start, 48_000 * 6);
        assert_eq!(host.clips[1].source_in, 48_000);
        assert_eq!(got.session.tracks[1].clips[0].start, 48_000);
        assert_eq!(got.session.markers.len(), 1);
        assert_eq!(got.session.markers[0].position, 48_000 * 10);
        // The files do not exist here, so the clips are placed and reported as missing.
        assert!(!got.report.missing_files.is_empty());
    }

    #[test]
    fn other_xml_is_refused_with_a_hint() {
        let e = build("<a/>", "x", Path::new("")).expect_err("refused");
        assert!(e.to_string().contains("Final Cut Pro XML"));
    }

    #[test]
    fn gain_and_fades_come_back() {
        let mut c = clip(0, "a", 0, 0, 48_000 * 5, 2);
        c.gain_db = -3.0;
        c.level_points = vec![
            (0, -99.0),
            (12_000, -15.0),
            (24_000, -9.0),
            (36_000, -5.5),
            (48_000, -3.0),
            (192_000, -3.0),
            (204_000, -5.5),
            (216_000, -9.0),
            (228_000, -15.0),
            (240_000, -99.0),
        ];
        let s = InSession {
            title: "Ep".into(),
            sample_rate: 48_000,
            track_names: vec!["A".into()],
            clips: vec![c],
            markers: vec![],
        };
        let r = {
            let (text, _) = xmeml(&s, &EdlOptions::new(FrameRate::F25));
            build(&text, "Ep", Path::new("")).expect("imports")
        };
        let k = &r.session.tracks[0].clips[0];
        assert!((k.gain_db + 3.0).abs() < 0.2, "{}", k.gain_db);
        assert!(
            (k.fade_in.length as f64 - 48_000.0).abs() < 1_000.0,
            "{}",
            k.fade_in.length
        );
        assert!(
            (k.fade_out.length as f64 - 48_000.0).abs() < 1_000.0,
            "{}",
            k.fade_out.length
        );
    }
}
