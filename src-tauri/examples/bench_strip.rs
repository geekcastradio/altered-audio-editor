// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Times reading a short stretch of a long file at different places, the way a
//! Spectrum strip does. Run in release mode from `src-tauri`:
//!
//! ```text
//! cargo run --release --example bench_strip -- path/to/long.mp3 [seconds_per_read]
//! ```

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use altered_audio_editor_lib::export::mixdown::{render_mix, MixdownRequest};
use altered_audio_editor_lib::session::model::{new_id, ChannelLayout, MediaRef, Session, Track};
use altered_audio_editor_lib::session::ops::{apply, ClipSpec, Op};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = std::path::PathBuf::from(args.first().expect("path to an audio file"));
    let secs: u64 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(6);
    let info = altered_audio_editor_lib::codecs::probe(&path).expect("probe");
    let rate = info.sample_rate;
    let length = info.length;
    let mut s = Session::new("bench", rate);
    let m = MediaRef {
        id: new_id(),
        path,
        relative_path: None,
        sample_rate: rate,
        channels: info.channels,
        length,
        stream: None,
    };
    let mid = m.id;
    s.media.push(m);
    let t = Track::new("T", ChannelLayout::Mono);
    let tid = t.id;
    s.tracks.push(t);
    apply(
        &mut s,
        &Op::AddClips {
            track_id: tid,
            clips: vec![ClipSpec {
                id: new_id(),
                name: "long".into(),
                media_id: mid,
                start: 0,
                source_in: 0,
                source_out: length,
            }],
        },
    )
    .expect("add clip");
    let total = length as f64 / f64::from(rate);
    println!("{total:.0} s file, reading {secs} s at a time");
    for frac in [0.0, 0.1, 0.35, 0.6, 0.9] {
        let a = (total * frac * f64::from(rate)) as u64;
        let b = a + secs * u64::from(rate);
        let req = MixdownRequest {
            range: Some((a, b)),
            clip_only: true,
            ..Default::default()
        };
        let t0 = Instant::now();
        let mut got = 0usize;
        render_mix(
            &s,
            &req,
            &AtomicBool::new(false),
            |_, _| {},
            |block| {
                got += block.len();
                Ok(())
            },
        )
        .expect("render");
        println!(
            "at {:>5.0} s: {:>7.1} ms ({} frames)",
            total * frac,
            t0.elapsed().as_secs_f64() * 1000.0,
            got / 2
        );
    }
}
