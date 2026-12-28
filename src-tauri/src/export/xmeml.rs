// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Final Cut Pro 7 XML (the `xmeml` format), which Premiere Pro, DaVinci Resolve and others also
//! read and write. Written from the published format description. One sequence with the session's
//! audio tracks: each clip keeps its place, the part of its file that plays and its media link;
//! markers go on the sequence. A stereo file is placed on a left and a right track, as these
//! editors lay out stereo audio. Positions are whole frames at the chosen rate, so they are
//! rounded; clip gain and fades are written as an Audio Levels filter (level keyframes); pan, effects and
//! speed changes are not carried.

use std::collections::HashMap;

use crate::export::edl::{EdlOptions, Report};
use crate::export::interchange::{InClip, InSession};
use crate::export::otio::target_url;
use crate::export::timecode::{frames_to_timecode, samples_to_frames, FrameRate};

pub fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

fn is_ntsc(rate: FrameRate) -> bool {
    matches!(
        rate,
        FrameRate::F23_976 | FrameRate::F29_97Ndf | FrameRate::F29_97Df
    )
}

fn rate_xml(rate: FrameRate) -> String {
    format!(
        "<rate><timebase>{}</timebase><ntsc>{}</ntsc></rate>",
        rate.nominal(),
        if is_ntsc(rate) { "TRUE" } else { "FALSE" }
    )
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The Audio Levels filter for a clip's gain and fades, or nothing when the level is plain.
/// Levels are linear, 1.0 is no change. Keyframe times are frames of the media file.
fn levels_xml(c: &InClip, rate: FrameRate, sr: u32) -> String {
    if c.level_points.is_empty() && c.gain_db.abs() < 0.005 {
        return String::new();
    }
    let lin = |db: f64| (10f64.powf(db / 20.0)).clamp(0.0, 3.98109);
    let mut keys = String::new();
    for (off, db) in &c.level_points {
        let when = samples_to_frames(c.source_start + off, sr, rate);
        keys.push_str(&format!(
            "<keyframe><when>{when}</when><value>{:.5}</value></keyframe>\n",
            lin(*db)
        ));
    }
    format!(
        "<filter>\n<effect>\n<name>Audio Levels</name>\n<effectid>audiolevels</effectid>\n<effectcategory>audiolevels</effectcategory>\n<effecttype>audiolevels</effecttype>\n<mediatype>audio</mediatype>\n<parameter>\n<parameterid>level</parameterid>\n<name>Level</name>\n<valuemin>0</valuemin>\n<valuemax>3.98109</valuemax>\n<value>{:.5}</value>\n{keys}</parameter>\n</effect>\n</filter>\n",
        lin(c.gain_db)
    )
}

/// The sequence file, and what it could not carry.
pub fn xmeml(session: &InSession, opts: &EdlOptions) -> (String, Report) {
    let rate = opts.rate;
    let sr = session.sample_rate;
    let f = |samples: u64| samples_to_frames(samples, sr, rate);
    let mut report = Report::default();
    let mut file_ids: HashMap<String, usize> = HashMap::new();
    let mut next_clip = 0usize;
    let mut end_frames = 0u64;
    let mut tracks_xml = String::new();
    let stretched = session
        .clips
        .iter()
        .filter(|c| (c.stretch - 1.0).abs() > 1e-9)
        .count();
    if stretched > 0 {
        report.warnings.push(format!(
            "{stretched} stretched clip(s) are written at their normal speed."
        ));
    }
    report
        .warnings
        .push("Positions are rounded to whole frames at the chosen rate.".into());

    for (index, _name) in session.track_names.iter().enumerate() {
        let mine: Vec<&InClip> = session.clips.iter().filter(|c| c.track == index).collect();
        let lanes = mine
            .iter()
            .map(|c| c.channels)
            .max()
            .unwrap_or(1)
            .clamp(1, 2);
        for lane in 0..lanes {
            tracks_xml.push_str("<track>\n");
            for c in mine.iter().filter(|c| c.channels.clamp(1, 2) > lane) {
                let start = f(c.start);
                let len = f(c.length).max(1);
                let src = f(c.source_start);
                end_frames = end_frames.max(start + len);
                next_clip += 1;
                let known = file_ids.contains_key(&c.path);
                let id = {
                    let n = file_ids.len() + 1;
                    *file_ids.entry(c.path.clone()).or_insert(n)
                };
                let file_len = c.media_length.map(f).unwrap_or(src + len).max(src + len);
                tracks_xml.push_str(&format!(
                    "<clipitem id=\"clipitem-{next_clip}\">\n<name>{}</name>\n<enabled>TRUE</enabled>\n<duration>{file_len}</duration>\n{}\n<start>{start}</start>\n<end>{}</end>\n<in>{src}</in>\n<out>{}</out>\n",
                    esc(&c.name),
                    rate_xml(rate),
                    start + len,
                    src + len
                ));
                if known {
                    tracks_xml.push_str(&format!("<file id=\"file-{id}\"/>\n"));
                } else {
                    tracks_xml.push_str(&format!(
                        "<file id=\"file-{id}\">\n<name>{}</name>\n<pathurl>{}</pathurl>\n{}\n<duration>{file_len}</duration>\n<media><audio><samplecharacteristics><depth>16</depth><samplerate>{sr}</samplerate></samplecharacteristics><channelcount>{}</channelcount></audio></media>\n</file>\n",
                        esc(file_name(&c.path)),
                        esc(&target_url(&c.path)),
                        rate_xml(rate),
                        c.channels.clamp(1, 2)
                    ));
                }
                tracks_xml.push_str(&format!(
                    "<sourcetrack><mediatype>audio</mediatype><trackindex>{}</trackindex></sourcetrack>\n",
                    lane + 1
                ));
                tracks_xml.push_str(&levels_xml(c, rate, sr));
                tracks_xml.push_str("</clipitem>\n");
            }
            tracks_xml.push_str("</track>\n");
        }
    }

    let mut markers_xml = String::new();
    for m in &session.markers {
        let a = f(m.start);
        let out = if m.length > 0 {
            f(m.start + m.length) as i64
        } else {
            -1
        };
        markers_xml.push_str(&format!(
            "<marker>\n<name>{}</name>\n<comment></comment>\n<in>{a}</in>\n<out>{out}</out>\n</marker>\n",
            esc(&m.name)
        ));
    }

    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE xmeml>\n<xmeml version=\"4\">\n<sequence id=\"sequence-1\">\n<name>{}</name>\n<duration>{end_frames}</duration>\n{}\n<timecode>\n{}\n<string>{}</string>\n<frame>{}</frame>\n<displayformat>{}</displayformat>\n</timecode>\n<media>\n<audio>\n<numOutputChannels>2</numOutputChannels>\n<format><samplecharacteristics><depth>16</depth><samplerate>{sr}</samplerate></samplecharacteristics></format>\n{tracks_xml}</audio>\n</media>\n{markers_xml}</sequence>\n</xmeml>\n",
        esc(&session.title),
        rate_xml(rate),
        rate_xml(rate),
        frames_to_timecode(opts.start_frames, rate),
        opts.start_frames,
        if rate.is_drop() { "DF" } else { "NDF" },
    );
    (text, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::interchange::InMarker;

    fn clip(
        track: usize,
        name: &str,
        path: &str,
        start: u64,
        src: u64,
        len: u64,
        ch: u16,
    ) -> InClip {
        InClip {
            track,
            name: name.into(),
            path: path.into(),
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

    fn parse(text: &str) -> roxmltree::Document<'_> {
        let opts = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        roxmltree::Document::parse_with_options(text, opts).expect("well formed")
    }

    fn session() -> InSession {
        InSession {
            title: "Ep & 1".into(),
            sample_rate: 48_000,
            track_names: vec!["Host".into(), "Guest".into()],
            clips: vec![
                clip(0, "a", "C:\\Audio\\host.wav", 0, 0, 48_000 * 5, 2),
                clip(
                    0,
                    "b",
                    "C:\\Audio\\host.wav",
                    48_000 * 6,
                    48_000,
                    48_000 * 2,
                    2,
                ),
                clip(1, "g", "C:\\Audio\\guest 1.wav", 48_000, 0, 48_000 * 3, 1),
            ],
            markers: vec![InMarker {
                name: "Intro".into(),
                start: 48_000 * 10,
                length: 0,
            }],
        }
    }

    #[test]
    fn it_is_well_formed_and_places_clips_in_frames() {
        let (text, _) = xmeml(&session(), &EdlOptions::new(FrameRate::F25));
        let doc = parse(&text);
        let seq = doc
            .descendants()
            .find(|n| n.has_tag_name("sequence"))
            .unwrap();
        let name = seq.children().find(|n| n.has_tag_name("name")).unwrap();
        assert_eq!(name.text(), Some("Ep & 1"));
        // Host is stereo (two tracks), Guest is mono (one).
        let tracks = doc
            .descendants()
            .filter(|n| n.has_tag_name("track"))
            .count();
        assert_eq!(tracks, 3);
        let b = doc
            .descendants()
            .find(|n| {
                n.has_tag_name("clipitem")
                    && n.children()
                        .any(|c| c.has_tag_name("name") && c.text() == Some("b"))
            })
            .unwrap();
        let get = |tag: &str| {
            b.children()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
                .unwrap()
                .to_string()
        };
        assert_eq!(get("start"), "150");
        assert_eq!(get("end"), "200");
        assert_eq!(get("in"), "25");
        assert_eq!(get("out"), "75");
    }

    #[test]
    fn a_file_is_described_once_and_linked_after() {
        let (text, _) = xmeml(&session(), &EdlOptions::new(FrameRate::F25));
        assert_eq!(text.matches("<pathurl>").count(), 2);
        assert!(text.contains("file:///C:/Audio/guest%201.wav"));
        assert!(text.contains("<file id=\"file-1\"/>"));
    }

    #[test]
    fn markers_and_ntsc_flag_are_written() {
        let (text, _) = xmeml(&session(), &EdlOptions::new(FrameRate::F23_976));
        assert!(text.contains("<ntsc>TRUE</ntsc>"));
        assert!(text.contains("<name>Intro</name>"));
        assert!(text.contains("<out>-1</out>"));
    }
}
