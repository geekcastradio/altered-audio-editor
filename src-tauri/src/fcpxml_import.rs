// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Builds a session from a Final Cut Pro `.fcpxml` file. Written from the published format
//! description. The first project in the file is read. Clips on the main storyline become one
//! track, and clips connected on a lane become a track per lane. Each clip keeps its place, length
//! and where in its file it starts; markers come across too. Video-only clips, effects, volume,
//! fades, transitions, speed changes and compound clips are not brought in, and the report names
//! what was left out. A clip whose file cannot be found is still placed, so the edit survives.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use roxmltree::{Document, Node, ParsingOptions};

use crate::export::interchange::fades_from_points;
use crate::otio_import::{note, samples, url_to_path, OtioError, OtioImported, OtioReport};
use crate::rpp_import::media_for;
use crate::session::model::{
    new_id, ChannelLayout, Clip, Fade, Id, Marker, MarkerKind, Session, Track,
};

/// Seconds from `3/25s`, `5s` or `0s`.
fn secs(text: Option<&str>) -> Option<f64> {
    let t = text?.trim().strip_suffix('s')?;
    match t.split_once('/') {
        Some((n, d)) => {
            let (n, d): (f64, f64) = (n.parse().ok()?, d.parse().ok()?);
            (d != 0.0).then_some(n / d)
        }
        None => t.parse().ok(),
    }
}

struct Asset {
    url: String,
    name: String,
    start: f64,
    has_audio: bool,
}

struct Ctx<'a> {
    assets: HashMap<&'a str, Asset>,
    lanes: BTreeMap<i64, Vec<Item>>,
    markers: Vec<(f64, f64, String, String)>,
    report: OtioReport,
}

struct Item {
    name: String,
    asset: String,
    at: f64,
    source_start: f64,
    length: f64,
    enabled: bool,
    gain_db: f64,
    fade_in: f64,
    fade_out: f64,
}

fn db(text: &str) -> Option<f64> {
    text.trim().strip_suffix("dB")?.trim().parse().ok()
}

/// A clip's volume: gain in dB and the length of a fade in and a fade out in seconds. Level
/// changes that are not just fades are left out and named in the report.
fn volume(n: Node, start: f64, length: f64, report: &mut OtioReport) -> (f64, f64, f64) {
    let Some(v) = n.children().find(|c| c.has_tag_name("adjust-volume")) else {
        return (0.0, 0.0, 0.0);
    };
    let gain = v.attribute("amount").and_then(db).unwrap_or(0.0);
    let points: Vec<(f64, f64)> = v
        .descendants()
        .filter(|k| k.has_tag_name("keyframe"))
        .filter_map(|k| {
            let t = secs(k.attribute("time"))? - start;
            let d = db(k.attribute("value")?)?;
            Some((t, 10f64.powf(d / 20.0)))
        })
        .collect();
    if points.is_empty() {
        return (gain, 0.0, 0.0);
    }
    match fades_from_points(&points, length) {
        Some((top, fi, fo)) => (20.0 * top.log10(), fi, fo),
        None => {
            note(&mut report.left_out, "volume changes over time");
            (gain, 0.0, 0.0)
        }
    }
}

/// Walks one level. `abs` is where the parent starts on the timeline and `local` is the parent's
/// own `start`, since connected clips and markers are timed against the parent's inside time.
fn walk<'a>(parent: Node<'a, '_>, abs: f64, local: f64, lane_of_parent: i64, ctx: &mut Ctx<'a>) {
    for n in parent.children().filter(Node::is_element) {
        let tag = n.tag_name().name();
        let offset = secs(n.attribute("offset"));
        let start = secs(n.attribute("start")).unwrap_or(0.0);
        let dur = secs(n.attribute("duration")).unwrap_or(0.0);
        let at = offset.map(|o| abs + (o - local));
        match tag {
            "marker" | "chapter-marker" => {
                let t = abs + (start - local);
                ctx.markers.push((
                    t,
                    if tag == "marker" { dur } else { 0.0 },
                    n.attribute("value").unwrap_or("").to_string(),
                    n.attribute("note").unwrap_or("").to_string(),
                ));
            }
            "asset-clip" | "clip" | "video" | "audio" | "sync-clip" | "gap" | "mc-clip"
            | "ref-clip" | "title" => {
                let lane = n
                    .attribute("lane")
                    .and_then(|l| l.parse::<i64>().ok())
                    .unwrap_or(lane_of_parent);
                let Some(at) = at else {
                    continue;
                };
                if tag == "asset-clip" {
                    let asset = n.attribute("ref").unwrap_or("");
                    match ctx.assets.get(asset) {
                        Some(a) if a.has_audio => {
                            let name = n
                                .attribute("name")
                                .filter(|s| !s.is_empty())
                                .unwrap_or(&a.name)
                                .to_string();
                            let (gain_db, fade_in, fade_out) =
                                volume(n, start, dur, &mut ctx.report);
                            ctx.lanes.entry(lane).or_default().push(Item {
                                name,
                                asset: asset.to_string(),
                                at,
                                source_start: (start - a.start).max(0.0),
                                length: dur,
                                enabled: n.attribute("enabled") != Some("0"),
                                gain_db,
                                fade_in,
                                fade_out,
                            });
                        }
                        Some(_) => note(&mut ctx.report.left_out, "video-only clips"),
                        None => note(&mut ctx.report.left_out, "clips with no media file"),
                    }
                } else if matches!(tag, "clip" | "sync-clip" | "mc-clip" | "ref-clip") {
                    note(&mut ctx.report.left_out, "compound and multicam clips");
                } else if tag == "title" {
                    note(&mut ctx.report.left_out, "titles");
                }
                if n.descendants().any(|d| {
                    d.is_element()
                        && matches!(
                            d.tag_name().name(),
                            "filter-audio"
                                | "filter-video"
                                | "adjust-volume"
                                | "audio-channel-source"
                        )
                }) && tag == "asset-clip"
                {
                    note(&mut ctx.report.left_out, "clip effects");
                }
                walk(n, at, start, lane, ctx);
            }
            _ => {}
        }
    }
}

pub fn build(text_in: &str, name: &str, base: &Path) -> Result<OtioImported, OtioError> {
    let opts = ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = Document::parse_with_options(text_in, opts)
        .map_err(|e| OtioError::Parse(format!("This is not a readable XML file: {e}")))?;
    let root = doc.root_element();
    if !root.has_tag_name("fcpxml") {
        return Err(OtioError::Parse(
            "This is not a Final Cut Pro file (.fcpxml). In Final Cut Pro, use File > Export XML."
                .into(),
        ));
    }
    let mut assets: HashMap<&str, Asset> = HashMap::new();
    for a in root.descendants().filter(|n| n.has_tag_name("asset")) {
        let Some(id) = a.attribute("id") else {
            continue;
        };
        let src = a
            .children()
            .find(|c| c.has_tag_name("media-rep"))
            .and_then(|c| c.attribute("src"))
            .or_else(|| a.attribute("src"));
        let Some(src) = src else {
            continue;
        };
        assets.insert(
            id,
            Asset {
                url: src.to_string(),
                name: a.attribute("name").unwrap_or("").to_string(),
                start: secs(a.attribute("start")).unwrap_or(0.0),
                has_audio: a.attribute("hasAudio") != Some("0"),
            },
        );
    }
    let seq = root
        .descendants()
        .find(|n| n.has_tag_name("sequence"))
        .ok_or_else(|| OtioError::Parse("This file has no project to bring in.".into()))?;
    let rate = seq
        .attribute("audioRate")
        .and_then(|r| {
            let r = r.trim();
            r.strip_suffix('k')
                .and_then(|k| k.parse::<f64>().ok())
                .map(|k| (k * 1000.0) as u32)
                .or_else(|| r.parse().ok())
        })
        .unwrap_or(48_000)
        .clamp(8_000, 384_000);
    let spine = seq
        .children()
        .find(|n| n.has_tag_name("spine"))
        .ok_or_else(|| OtioError::Parse("This project has no timeline.".into()))?;

    let mut ctx = Ctx {
        assets,
        lanes: BTreeMap::new(),
        markers: Vec::new(),
        report: OtioReport::default(),
    };
    walk(spine, 0.0, 0.0, 0, &mut ctx);

    let mut session = Session::new(name, rate);
    let mut missing: Vec<Id> = Vec::new();
    let mut media_ids: HashMap<String, Id> = HashMap::new();
    let lanes = std::mem::take(&mut ctx.lanes);
    for (lane, items) in lanes {
        let mut clips: Vec<Clip> = Vec::new();
        for it in items {
            if it.length <= 0.0 {
                continue;
            }
            let Some(asset) = ctx.assets.get(it.asset.as_str()) else {
                continue;
            };
            let file = url_to_path(&asset.url);
            let media_id = match media_ids.get(&file) {
                Some(id) => *id,
                None => {
                    let need = samples(it.source_start + it.length, rate);
                    let (m, found) = media_for(&file, base, rate, 2, need);
                    if !found {
                        missing.push(m.id);
                        ctx.report.missing_files.push(m.path.clone());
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
            let source_in = samples(it.source_start, m_rate);
            let mut source_out = source_in + samples(it.length, m_rate).max(1);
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
            clips.push(Clip {
                extra: Default::default(),
                id: new_id(),
                name: if it.name.is_empty() {
                    "Clip".into()
                } else {
                    it.name
                },
                media_id,
                start: samples(it.at.max(0.0), rate),
                source_in,
                source_out,
                gain_db: it.gain_db,
                muted: !it.enabled,
                locked: false,
                color: None,
                fade_in: Fade {
                    length: samples(it.fade_in, rate),
                    ..Fade::default()
                },
                fade_out: Fade {
                    length: samples(it.fade_out, rate),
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
        clips.sort_by_key(|c| c.start);
        let label = if lane == 0 {
            "Main".to_string()
        } else {
            format!("Lane {lane}")
        };
        let mut track = Track::new(label, ChannelLayout::Stereo);
        ctx.report.clips += clips.len();
        track.clips = clips;
        session.tracks.push(track);
        ctx.report.tracks += 1;
    }
    if ctx.report.tracks == 0 {
        return Err(OtioError::Parse(
            "This project has no audio clips to bring in.".into(),
        ));
    }
    let mut markers: Vec<Marker> = ctx
        .markers
        .iter()
        .filter(|m| m.0 >= 0.0)
        .map(|(t, d, value, comment)| Marker {
            id: new_id(),
            name: value.clone(),
            kind: MarkerKind::Cue,
            position: samples(*t, rate),
            duration: if *d > 0.05 { samples(*d, rate) } else { 0 },
            description: comment.clone(),
            chapter: None,
            contracted_duration: None,
            color: None,
            clip_id: None,
        })
        .collect();
    markers.sort_by_key(|m| m.position);
    ctx.report.markers = markers.len();
    session.markers = markers;
    Ok(OtioImported {
        session,
        report: ctx.report,
        missing,
    })
}

/// Reads a `.fcpxml` file and builds a session.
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
    use crate::export::fcpxml::fcpxml;
    use crate::export::interchange::{InClip, InMarker, InSession};
    use crate::export::timecode::FrameRate;

    fn clip(track: usize, name: &str, start: u64, src: u64, len: u64) -> InClip {
        InClip {
            track,
            name: name.into(),
            path: format!("/nowhere/{name}.wav"),
            start,
            source_start: src,
            length: len,
            media_length: Some(48_000 * 60),
            stretch: 1.0,
            channels: 2,
            gain_db: 0.0,
            level_points: Vec::new(),
            ..Default::default()
        }
    }

    #[test]
    fn our_own_file_comes_back_with_places_lanes_and_markers() {
        let s = InSession {
            title: "Ep".into(),
            sample_rate: 48_000,
            track_names: vec!["A".into(), "B".into()],
            clips: vec![
                clip(0, "a", 0, 0, 48_000 * 5),
                clip(0, "b", 48_000 * 6, 48_000, 48_000 * 2),
                clip(1, "g", 48_000, 0, 48_000 * 3),
            ],
            markers: vec![InMarker {
                name: "Intro".into(),
                start: 48_000 * 10,
                length: 0,
            }],
        };
        let (text, _) = fcpxml(&s, &EdlOptions::new(FrameRate::F25));
        let r = build(&text, "Ep", Path::new("")).expect("imports");
        assert_eq!(r.report.tracks, 2);
        assert_eq!(r.report.clips, 3);
        assert_eq!(r.report.markers, 1);
        let t = &r.session.tracks[0];
        assert_eq!(t.clips[1].start, 48_000 * 6);
        assert_eq!(t.clips[1].source_in, 48_000);
        assert_eq!(t.clips[1].source_out - t.clips[1].source_in, 96_000);
        assert_eq!(r.session.markers[0].position, 48_000 * 10);
        assert_eq!(r.session.tracks[1].clips[0].start, 48_000);
    }

    #[test]
    fn other_xml_is_refused_with_a_hint() {
        let e = build("<xmeml/>", "x", Path::new("")).expect_err("refused");
        assert!(e.to_string().contains("Final Cut Pro"));
    }

    #[test]
    fn gain_and_fades_come_back() {
        let mut c = clip(0, "a", 0, 0, 48_000 * 5);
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
            let (text, _) = fcpxml(&s, &EdlOptions::new(FrameRate::F25));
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
