// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Batch Convert in the native window, run on a real file.
#![cfg(feature = "media")]

use aae_native_ui::batch::{Panel, State};

#[test]
fn a_file_converts_through_every_built_in_preset() {
    let dir = std::env::temp_dir().join(format!("aae-batch-run-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("talk.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&src, spec).unwrap();
    for i in 0..24000 {
        w.write_sample((i % 100) as i16 * 100).unwrap();
    }
    w.finalize().unwrap();
    let mut panel = Panel::default();
    panel.add([src.clone(), src.clone()]);
    assert_eq!(panel.files.len(), 1);
    for preset in 0.. {
        panel.preset = preset;
        if preset > 0 && panel.preset_name() == "None" {
            break;
        }
        panel.start();
        panel.wait();
        match &panel.files[0].state {
            State::Done(out) => {
                assert_ne!(out, &src);
                assert!(std::fs::metadata(out).unwrap().len() > 1000);
            }
            other => panic!("{}: {other:?}", panel.preset_name()),
        }
    }
    // Every loudness target and end setting writes a file too.
    panel.preset = 0;
    for (loudness, ends) in [(1, 1), (2, 2), (3, 0)] {
        panel.loudness = loudness;
        panel.ends = ends;
        panel.start();
        panel.wait();
        assert!(matches!(panel.files[0].state, State::Done(_)));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
