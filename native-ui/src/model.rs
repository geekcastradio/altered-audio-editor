// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reads a session file (`.altaudio`, versioned JSON) into what the Multitrack view draws:
//! track names, colours, and clip positions. Only the fields the view needs are read; the rest of
//! the file is ignored, so older and newer files both load. Times are in samples in the file and
//! in seconds here. Waveforms are not read from the media yet: clips draw the synthetic file.

use crate::multitrack::{DemoClip, DemoTrack};
use egui::Color32;
use serde::Deserialize;

#[derive(Deserialize, Default)]
struct FileSession {
    #[serde(default)]
    name: String,
    #[serde(default)]
    sample_rate: Option<f64>,
    #[serde(default)]
    tracks: Vec<FileTrack>,
    #[serde(default)]
    media: Vec<FileMedia>,
    #[serde(default)]
    view: FileView,
}

#[derive(Deserialize, Default)]
struct FileMedia {
    #[serde(default)]
    id: String,
    #[serde(default)]
    path: String,
}

#[derive(Deserialize, Default)]
struct FileView {
    #[serde(default)]
    playhead: f64,
}

#[derive(Deserialize, Default)]
struct FileTrack {
    #[serde(default)]
    name: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    clips: Vec<FileClip>,
    #[serde(default)]
    muted: bool,
    #[serde(default)]
    solo: bool,
    #[serde(default)]
    record_armed: bool,
    #[serde(default)]
    volume_db: f64,
}

#[derive(Deserialize, Default)]
struct FileClip {
    #[serde(default)]
    name: String,
    #[serde(default)]
    start: f64,
    #[serde(default)]
    source_in: f64,
    #[serde(default)]
    source_out: f64,
    #[serde(default)]
    media_id: String,
}

/// A session ready to draw.
pub struct Loaded {
    pub name: String,
    pub tracks: Vec<DemoTrack>,
    pub playhead: f32,
    /// Seconds from the start to the end of the last clip.
    pub end: f32,
    /// The audio files the clips play, by the index a clip's `media` holds.
    pub media_paths: Vec<String>,
}

/// The colours the web page gives a track of base colour `c`, on a header or lane of `bg`.
fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * k).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

const PALETTE: [Color32; 4] = [
    Color32::from_rgb(0x3d, 0x8f, 0x6a),
    Color32::from_rgb(0x4a, 0x7f, 0xc4),
    Color32::from_rgb(0xb0, 0x7a, 0x3a),
    Color32::from_rgb(0xa0, 0x5c, 0x9c),
];

/// Reads the JSON text of a session file.
pub fn parse(text: &str) -> Result<Loaded, String> {
    let f: FileSession =
        serde_json::from_str(text).map_err(|e| format!("not a session file: {e}"))?;
    let rate = f.sample_rate.filter(|r| *r > 0.0).unwrap_or(48_000.0);
    let secs = |v: f64| (v / rate) as f32;
    let mut end = 0.0_f32;
    let tracks = f
        .tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let colour = t
                .color
                .as_deref()
                .and_then(parse_hex)
                .unwrap_or(PALETTE[i % PALETTE.len()]);
            let odd = i % 2 == 0;
            let (head, lane) = if odd {
                (
                    Color32::from_rgb(0x30, 0x30, 0x36),
                    Color32::from_rgb(0x23, 0x23, 0x28),
                )
            } else {
                (
                    Color32::from_rgb(0x37, 0x37, 0x3e),
                    Color32::from_rgb(0x2b, 0x2b, 0x31),
                )
            };
            let clips = t
                .clips
                .iter()
                .map(|c| {
                    let length = secs((c.source_out - c.source_in).max(0.0));
                    end = end.max(secs(c.start) + length);
                    DemoClip {
                        start: secs(c.start),
                        length,
                        name: c.name.clone(),
                        offset: secs(c.source_in),
                        media: f.media.iter().position(|m| m.id == c.media_id),
                    }
                })
                .collect();
            DemoTrack {
                name: t.name.clone(),
                colour,
                bar: mix(head, colour, 0.62),
                fill: mix(lane, colour, 0.2),
                wave: mix(colour, Color32::WHITE, 0.55),
                clips,
                muted: t.muted,
                solo: t.solo,
                armed: t.record_armed,
                volume_db: t.volume_db as f32,
            }
        })
        .collect();
    Ok(Loaded {
        name: if f.name.is_empty() {
            "Untitled Session".into()
        } else {
            f.name
        },
        tracks,
        playhead: secs(f.view.playhead),
        end,
        media_paths: f.media.iter().map(|m| m.path.clone()).collect(),
    })
}

/// Reads a session file from disk.
pub fn load(path: &std::path::Path) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tracks_and_clips_in_seconds() {
        let json = r##"{"name":"Ep 1","sample_rate":48000,"tracks":[
            {"name":"Host","color":"#3d8f6a","clips":[{"name":"a","start":24000,"source_in":0,"source_out":288000}]},
            {"name":"Guest","color":null,"clips":[]}],
            "view":{"playhead":153600},"unknown":1}"##;
        let s = parse(json).unwrap();
        assert_eq!(s.name, "Ep 1");
        assert_eq!(s.tracks.len(), 2);
        assert!((s.tracks[0].clips[0].start - 0.5).abs() < 1e-6);
        assert!((s.tracks[0].clips[0].length - 6.0).abs() < 1e-6);
        assert!((s.playhead - 3.2).abs() < 1e-6);
        assert!((s.end - 6.5).abs() < 1e-6);
        // The derived colours match the web page's for the Host track.
        assert_eq!(s.tracks[0].fill, Color32::from_rgb(0x28, 0x39, 0x35));
        assert_eq!(s.tracks[0].bar, Color32::from_rgb(0x38, 0x6b, 0x56));
    }

    #[test]
    fn rejects_text_that_is_not_json() {
        assert!(parse("nope").is_err());
    }
}
