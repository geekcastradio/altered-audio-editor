// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Final Cut Pro's own interchange format (`fcpxml`, version 1.9), written from the published
//! format description. One project with a single gap as the spine and every clip connected to it
//! on a lane per session track. A stereo file is one clip (Final Cut keeps its channels
//! together). Times are exact fractions of a second on whole frames of the chosen rate, so
//! positions are rounded to frames. Markers go on the gap. Clip gain is written as the clip's volume and fades as volume keyframes. Pan, effects and speed
//! changes are not carried.

use std::collections::HashMap;

use crate::export::edl::{EdlOptions, Report};
use crate::export::interchange::InSession;
use crate::export::otio::target_url;
use crate::export::timecode::{samples_to_frames, FrameRate};
use crate::export::xmeml::esc;

/// `n/ds` for a count of frames at the rate. Zero is `0s`.
fn time(frames: u64, rate: FrameRate) -> String {
    let (fps_num, fps_den) = rate.fraction();
    let num = frames * fps_den;
    if num == 0 {
        "0s".to_string()
    } else {
        format!("{num}/{fps_num}s")
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

pub fn fcpxml(session: &InSession, opts: &EdlOptions) -> (String, Report) {
    let rate = opts.rate;
    let sr = session.sample_rate;
    let f = |samples: u64| samples_to_frames(samples, sr, rate);
    let mut report = Report::default();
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

    let (fps_num, fps_den) = rate.fraction();
    let mut assets: Vec<(String, String, u64, u16)> = Vec::new(); // path, name, frames, channels
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut end_frames = 1u64;
    for c in &session.clips {
        let len = f(c.length).max(1);
        let src = f(c.source_start);
        let file_len = c.media_length.map(f).unwrap_or(src + len).max(src + len);
        if !ids.contains_key(&c.path) {
            ids.insert(c.path.clone(), assets.len());
            assets.push((
                c.path.clone(),
                file_name(&c.path).to_string(),
                file_len,
                c.channels.clamp(1, 2),
            ));
        }
        end_frames = end_frames.max(f(c.start) + len);
    }

    let mut resources = format!(
        "<format id=\"r1\" name=\"FFVideoFormat1080p\" frameDuration=\"{fps_den}/{fps_num}s\" width=\"1920\" height=\"1080\"/>\n"
    );
    for (i, (path, name, frames, ch)) in assets.iter().enumerate() {
        resources.push_str(&format!(
            "<asset id=\"a{}\" name=\"{}\" start=\"0s\" duration=\"{}\" hasAudio=\"1\" audioSources=\"1\" audioChannels=\"{ch}\" audioRate=\"{sr}\">\n<media-rep kind=\"original-media\" src=\"{}\"/>\n</asset>\n",
            i + 1,
            esc(name),
            time(*frames, rate),
            esc(&target_url(path))
        ));
    }

    let mut inner = String::new();
    for c in &session.clips {
        let id = ids[&c.path] + 1;
        let role = "dialogue";
        let level = if c.level_points.is_empty() && c.gain_db.abs() < 0.005 {
            String::new()
        } else {
            let mut keys = String::new();
            if !c.level_points.is_empty() {
                keys.push_str("<param name=\"amount\">\n<keyframeAnimation>\n");
                for (off, db) in &c.level_points {
                    keys.push_str(&format!(
                        "<keyframe time=\"{}\" value=\"{db:.2}dB\"/>\n",
                        time(f(c.source_start) + f(*off), rate)
                    ));
                }
                keys.push_str("</keyframeAnimation>\n</param>\n");
            }
            format!(
                "<adjust-volume amount=\"{:.2}dB\">\n{keys}</adjust-volume>\n",
                c.gain_db
            )
        };
        let head = format!(
            "<asset-clip ref=\"a{id}\" lane=\"{}\" offset=\"{}\" name=\"{}\" start=\"{}\" duration=\"{}\" audioRole=\"{role}\"",
            c.track + 1,
            time(f(c.start), rate),
            esc(&c.name),
            time(f(c.source_start), rate),
            time(f(c.length).max(1), rate)
        );
        if level.is_empty() {
            inner.push_str(&format!("{head}/>\n"));
        } else {
            inner.push_str(&format!("{head}>\n{level}</asset-clip>\n"));
        }
    }
    for m in &session.markers {
        let dur = if m.length > 0 {
            f(m.start + m.length).saturating_sub(f(m.start)).max(1)
        } else {
            1
        };
        inner.push_str(&format!(
            "<marker start=\"{}\" duration=\"{}\" value=\"{}\"/>\n",
            time(f(m.start), rate),
            time(dur, rate),
            esc(&m.name)
        ));
    }

    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.9\">\n<resources>\n{resources}</resources>\n<library>\n<event name=\"{title}\">\n<project name=\"{title}\">\n<sequence format=\"r1\" duration=\"{dur}\" tcStart=\"{tc}\" tcFormat=\"{tcf}\" audioLayout=\"stereo\" audioRate=\"{ar}\">\n<spine>\n<gap name=\"Gap\" offset=\"0s\" start=\"0s\" duration=\"{dur}\">\n{inner}</gap>\n</spine>\n</sequence>\n</project>\n</event>\n</library>\n</fcpxml>\n",
        title = esc(&session.title),
        dur = time(end_frames, rate),
        tc = time(opts.start_frames, rate),
        tcf = if rate.is_drop() { "DF" } else { "NDF" },
        ar = if sr >= 44_100 { "48k" } else { "44.1k" },
    );
    (text, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::interchange::{InClip, InMarker};

    fn session() -> InSession {
        let clip = |track, name: &str, path: &str, start, src, len, ch| InClip {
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
        };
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
    fn it_is_well_formed_with_exact_times() {
        let (text, _) = fcpxml(&session(), &EdlOptions::new(FrameRate::F25));
        let opts = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        let doc = roxmltree::Document::parse_with_options(&text, opts).expect("well formed");
        let b = doc
            .descendants()
            .find(|n| n.has_tag_name("asset-clip") && n.attribute("name") == Some("b"))
            .unwrap();
        assert_eq!(b.attribute("offset"), Some("150/25s"));
        assert_eq!(b.attribute("start"), Some("25/25s"));
        assert_eq!(b.attribute("duration"), Some("50/25s"));
        assert_eq!(b.attribute("lane"), Some("1"));
        assert_eq!(
            doc.descendants()
                .filter(|n| n.has_tag_name("asset"))
                .count(),
            2
        );
        assert!(text.contains("file:///C:/Audio/guest%201.wav"));
    }

    #[test]
    fn ntsc_times_use_the_real_rate_and_markers_are_written() {
        let (text, _) = fcpxml(&session(), &EdlOptions::new(FrameRate::F23_976));
        assert!(text.contains("frameDuration=\"1001/24000s\""));
        assert!(text.contains("<marker start=\""));
        assert!(text.contains("value=\"Intro\""));
    }
}
