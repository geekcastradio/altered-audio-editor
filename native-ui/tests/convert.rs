// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Convert Sample Type saves a converted copy beside the open file.
#![cfg(feature = "media")]

use aae_native_ui::shell::{Scene, View};

/// A tenth of a second of 16-bit stereo quiet at 48 kHz.
fn wav() -> Vec<u8> {
    let data = vec![0u8; 4800 * 4];
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(48_000u32.to_le_bytes());
    out.extend(192_000u32.to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

#[test]
fn a_converted_copy_is_saved_beside_the_original() {
    let dir = std::env::temp_dir().join(format!("aae-convert-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("take.wav");
    std::fs::write(&source, wav()).unwrap();
    let mut v = View::demo(Scene::Waveform);
    let data = aae_native_ui::waveedit::wave_data("take.wav", &[0.0; 9600], 48_000, 2);
    v.add_file(data);
    v.files.last_mut().unwrap().path = Some(source.clone());
    v.choose("File > Convert Sample Type...", 1600.0, 900.0);
    assert!(v.modal.is_some(), "{:?}", v.chosen);
    v.modal_act("rate:22050");
    v.modal_act("channels:1");
    v.modal_act("apply");
    v.wait_convert();
    let made = dir.join("take (converted).wav");
    assert_eq!(
        v.want_converted.as_deref(),
        Some(made.as_path()),
        "{:?}",
        v.chosen
    );
    let bytes = std::fs::read(&made).unwrap();
    // Channels and rate, from the "fmt " chunk wherever the writer put it.
    let at = bytes.windows(4).position(|w| w == b"fmt ").unwrap() + 8;
    assert_eq!(u16::from_le_bytes([bytes[at + 2], bytes[at + 3]]), 1);
    let rate = [bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]];
    assert_eq!(u32::from_le_bytes(rate), 22_050);
    assert_eq!(std::fs::read(&source).unwrap(), wav());
    let _ = std::fs::remove_dir_all(&dir);
}
