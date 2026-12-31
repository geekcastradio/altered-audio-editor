// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! AAF for a session: the format film and television programs hand sound over in. Tracks, clips,
//! clip gain, fades (as gain that moves) and markers; the audio stays in its own WAV or AIFF files
//! and the AAF points at them. The file itself is written by `craft-aaf` (MIT or Apache-2.0).
//!
//! Most readers hold one channel on a track, so a stereo clip goes on a left and a right one, and
//! clips that overlap go on a track of their own.

use std::collections::HashMap;

use craft_aaf::aaf::WriteOptions;
use craft_aaf::model::{CClip, CItem, CKind, CMarker, CTrack, Composition, Document, Gain, Source};
use craft_aaf::time::{FrameRate as Rate, Tick};
use craft_aaf::Identity;

use super::edl::EdlOptions;
use super::interchange::{lane_name, lanes, InClip, InSession};
use super::timecode::FrameRate;

const PRODUCT: [u8; 16] = *b"AlteredAudioEdit";

fn picture_rate(r: FrameRate) -> (Rate, bool) {
    match r {
        FrameRate::F23_976 => (Rate::FPS_23_976, false),
        FrameRate::F24 => (Rate::FPS_24, false),
        FrameRate::F25 => (Rate::FPS_25, false),
        FrameRate::F29_97Ndf => (Rate::FPS_29_97, false),
        FrameRate::F29_97Df => (Rate::FPS_29_97, true),
        FrameRate::F30 => (Rate::FPS_30, false),
    }
}

/// The level of a clip: steady, moving with its fades, or none.
fn gain(c: &InClip, ticks: impl Fn(u64) -> Tick) -> Option<Gain> {
    let linear = |db: f64| {
        if db <= -96.0 {
            0.0
        } else {
            10f64.powf(db / 20.0)
        }
    };
    if c.level_points.is_empty() {
        return (c.gain_db != 0.0).then(|| Gain::Constant(linear(c.gain_db)));
    }
    let mut points: Vec<(Tick, f64)> = Vec::new();
    let (first, last) = (c.level_points[0], c.level_points[c.level_points.len() - 1]);
    if first.0 > 0 {
        points.push((Tick::ZERO, linear(first.1)));
    }
    points.extend(c.level_points.iter().map(|p| (ticks(p.0), linear(p.1))));
    if last.0 < c.length {
        points.push((ticks(c.length), linear(last.1)));
    }
    Some(Gain::Varying {
        linear: true,
        points,
    })
}

/// The bytes of an AAF file. What it could not carry goes into `warnings`.
pub fn aaf(
    session: &InSession,
    opts: &EdlOptions,
    warnings: &mut Vec<String>,
) -> Result<Vec<u8>, String> {
    let rate = i64::from(session.sample_rate.max(1));
    let ticks = |n: u64| Tick::from_units(n as i64, rate);
    let (picture, drop) = picture_rate(opts.rate);
    let mut sources: Vec<Source> = Vec::new();
    let mut known: HashMap<(String, u32), usize> = HashMap::new();
    let mut source = |c: &InClip, channel: u32| -> usize {
        let count = u32::from(c.channels.max(1));
        let channel = channel.min(count - 1);
        *known.entry((c.path.clone(), channel)).or_insert_with(|| {
            let bits = crate::codecs::probe(std::path::Path::new(&c.path))
                .ok()
                .and_then(|p| p.bit_depth)
                .and_then(|b| u16::try_from(b).ok());
            let file = c.path.replace('\\', "/");
            let name = file.rsplit('/').next().unwrap_or(&file).to_string();
            sources.push(Source {
                key: c.path.clone(),
                name,
                kind: CKind::Sound,
                path: Some(c.path.clone()),
                channel: (count > 1).then_some(channel),
                channels: 1,
                file_channels: count,
                width: 0,
                height: 0,
                frame_rate: picture,
                sample_rate: c.media_rate.max(1),
                bits: bits.unwrap_or(24),
                length: ticks(c.media_length.unwrap_or(c.source_start + c.length)),
                offset: Tick::ZERO,
                start_tc: None,
                tc_rate: picture,
                embedded: None,
                markers: Vec::new().into(),
                nested: None,
            });
            sources.len() - 1
        })
    };
    let mut tracks: Vec<CTrack> = Vec::new();
    let mut split = false;
    for (t, name) in session.track_names.iter().enumerate() {
        for (n, lane) in lanes(&session.clips, t).into_iter().enumerate() {
            let label = lane_name(name, n);
            let stereo = lane.iter().any(|c| c.channels > 1);
            split |= stereo;
            for channel in 0..if stereo { 2 } else { 1 } {
                let mut items = Vec::new();
                let mut at = 0u64;
                for c in &lane {
                    if c.start > at {
                        items.push(CItem::Filler(ticks(c.start) - ticks(at)));
                    }
                    at = c.start + c.length;
                    items.push(CItem::Clip(CClip {
                        len: ticks(at) - ticks(c.start),
                        source: source(c, channel),
                        start: ticks(c.source_start),
                        gain: gain(c, ticks),
                        name: c.name.clone(),
                    }));
                }
                tracks.push(CTrack {
                    kind: CKind::Sound,
                    name: match (stereo, channel) {
                        (true, 0) => format!("{label} L"),
                        (true, _) => format!("{label} R"),
                        _ => label.clone(),
                    },
                    number: tracks.len() as u32 + 1,
                    channels: 1,
                    items,
                });
            }
        }
    }
    if split {
        warnings.push("Stereo clips are on a left and a right track.".into());
    }
    warnings
        .push("Track volume and pan are not in the file. Set them in the other program.".into());
    let markers = session.markers.iter().map(|m| CMarker {
        start: ticks(m.start),
        duration: ticks(m.length),
        name: m.name.clone(),
        comment: String::new(),
        color: None,
    });
    let doc = Document {
        compositions: vec![Composition {
            name: session.title.clone(),
            aaf_mob_id: None,
            rate: picture,
            sample_rate: session.sample_rate,
            width: 1920,
            height: 1080,
            start_tc: opts.start_frames as i64,
            drop,
            tracks,
            markers: markers.collect(),
        }],
        sources,
        nested: Vec::new(),
    };
    let opts = WriteOptions {
        identity: Identity {
            company: "The GeekCast Radio Network",
            product: "Altered Audio Editor",
            version: super::interchange::PROGRAM_VERSION,
            platform: std::env::consts::OS,
            product_id: PRODUCT,
        },
        small_sectors: true,
    };
    // Its own notes are about rounding to whole samples, which is what we want.
    let mut report = craft_aaf::Report::default();
    craft_aaf::aaf::write(&doc, &opts, &mut report).map_err(|e| e.to_string())
}
