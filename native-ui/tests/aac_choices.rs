// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The program's build choices for AAC have to reach the native interface, which has its own copy
//! of the readers and writers. Without them it read HE-AAC at half its rate.

#![cfg(all(feature = "pure-aac", feature = "pure-he-aac"))]

use aae_native_ui::{codecs, export};

#[test]
fn he_aac_is_read_at_its_own_rate() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../src-tauri/tests/fixtures/he-aac-48k.m4a"
    );
    let info = codecs::probe(file.as_ref()).unwrap();
    assert_eq!(
        (info.sample_rate, info.codec.as_str()),
        (48_000, "AAC (HE)")
    );
}

#[test]
fn aac_can_be_written_on_every_system() {
    assert!(export::aac::AVAILABLE);
    let dir = std::env::temp_dir().join(format!("aac-choices-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("tone.m4a");
    let mut w = export::aac::AacWriter::create(&file, 48_000, 2, 128).unwrap();
    let tone: Vec<i16> = (0..96_000)
        .map(|i| (((i / 2) as f32 * 0.0576).sin() * 16_000.0) as i16)
        .collect();
    w.write(&tone).unwrap();
    w.finish().unwrap();
    let info = codecs::probe(&file).unwrap();
    assert_eq!((info.sample_rate, info.channels), (48_000, 2));
    std::fs::remove_dir_all(&dir).unwrap();
}
