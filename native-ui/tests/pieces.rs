// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A long compressed file is decoded a second at a time as it is read, and gives the same samples
//! as decoding it from its start. A jump into a file lands on the sample asked for.
#![cfg(feature = "media")]

use aae_native_ui::audio::{coded, let_go, Audio};
use aae_native_ui::codecs::AudioReader;
use aae_native_ui::export::encode::{FormatKind, Mp3Mode, OutputFormat, Writer};
use std::path::{Path, PathBuf};

/// The last bit of the resampler's arithmetic.
const SAME: f32 = 1e-6;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aae-pieces-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Something that is never the same twice, so a sample out of place shows.
fn sound(rate: u32, seconds: u32) -> Vec<f32> {
    let mut seed = 77u32;
    let mut low = [0.0f32; 2];
    (0..rate * seconds * 2)
        .map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let v = (seed >> 8) as f32 / 16_777_216.0 - 0.5;
            let l = &mut low[(i % 2) as usize];
            *l += (v - *l) * 0.2;
            *l * 0.8
        })
        .collect()
}

fn write(path: &Path, fmt: &OutputFormat, rate: u32, seconds: u32) {
    let fmt = fmt.resolve(rate, 2, 24).unwrap();
    let mut w = Writer::create(path, &fmt, rate, 2).unwrap();
    for block in sound(rate, seconds).chunks(8192) {
        w.write(block).unwrap();
    }
    w.finish().unwrap();
}

fn read_on(r: &mut AudioReader, samples: usize) -> Vec<f32> {
    let mut all = Vec::new();
    while all.len() < samples && r.read_into(&mut all).unwrap() {}
    all
}

fn whole(path: &Path, rate: u32) -> Vec<f32> {
    read_on(
        &mut AudioReader::open(path, 2, Some(rate)).unwrap(),
        usize::MAX,
    )
}

fn furthest(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

fn kinds() -> [(&'static str, OutputFormat); 3] {
    let of = |kind| OutputFormat {
        kind,
        ..Default::default()
    };
    let vbr = OutputFormat {
        mp3_mode: Mp3Mode::Vbr,
        ..of(FormatKind::Mp3)
    };
    [
        ("cbr.mp3", of(FormatKind::Mp3)),
        ("vbr.mp3", vbr),
        ("a.flac", of(FormatKind::Flac)),
    ]
}

#[test]
fn read_in_pieces_it_is_the_same_sound() {
    let dir = folder("same");
    for (name, fmt) in kinds() {
        for (from, to) in [(48_000, 48_000), (44_100, 48_000)] {
            let path = dir.join(name);
            write(&path, &fmt, from, 125);
            let a = coded(&path, None, to).unwrap_or_else(|| panic!("{name} {from}"));
            assert_eq!(a.weight(), (0, 0));
            let all = whole(&path, to);
            // The resampler leaves a little silence after the end, which is not counted.
            let long = a.frames() as usize * 2;
            assert!(
                long <= all.len() && all.len() - long < 10_000,
                "{name} {from}"
            );
            // Straight through, in steps that do not fit the pieces.
            let mut buf = vec![0.0; 70_002];
            for at in (0..a.frames() as usize).step_by(buf.len() / 2) {
                let n = buf.len().min((a.frames() as usize - at) * 2);
                a.read(at as u64, &mut buf[..n]);
                let far = furthest(&buf[..n], &all[at * 2..]);
                assert!(far <= SAME, "{name} {from} at {at}: {far}");
            }
            // And here and there, back and forth.
            for i in 0..60usize {
                let at = (i * 37 % 60) * (a.frames() as usize / 61) + i;
                let mut buf = vec![0.0; 4096];
                a.read(at as u64, &mut buf);
                let far = furthest(&buf, &all[at * 2..]);
                assert!(far <= SAME, "{name} {from} jump to {at}: {far}");
            }
            // Past the end is silence.
            a.read(a.frames() - 10, &mut buf);
            assert!(buf[20..].iter().all(|v| *v == 0.0));
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_window_of_the_sound_thread_fills_and_a_replaced_file_plays_on() {
    let dir = folder("window");
    let path = dir.join("a.mp3");
    write(&path, &kinds()[0].1, 48_000, 125);
    let a = coded(&path, None, 48_000).unwrap();
    let all = whole(&path, 48_000);
    a.ready(48_000 * 60, 48_000);
    let mut buf = vec![0.0; 1024];
    assert!(a.read_rt(48_000 * 60, &mut buf));
    assert!(furthest(&buf, &all[48_000 * 120..]) <= SAME);
    // Another file takes its place: what was open keeps its sound.
    assert!(let_go(&path).unwrap());
    std::fs::write(&path, b"something else").unwrap();
    a.read(48_000 * 90, &mut buf);
    assert!(furthest(&buf, &all[48_000 * 180..]) <= SAME);
    drop(a);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_short_file_stays_in_memory() {
    let dir = folder("short");
    let path = dir.join("a.mp3");
    write(&path, &kinds()[0].1, 48_000, 20);
    assert!(coded(&path, None, 48_000).is_none());
    let a = aae_native_ui::sound::decode_stream(&path, 48_000, None).unwrap();
    assert!(matches!(a, Audio::Mem(_)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_jump_lands_on_the_sample_asked_for() {
    let dir = folder("jump");
    let ogg = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/tests/fixtures/noise.ogg");
    let mut files = vec![ogg];
    for (name, fmt) in kinds() {
        files.push(dir.join(name));
        write(files.last().unwrap(), &fmt, 44_100, 9);
    }
    for path in files {
        let all = whole(&path, 44_100);
        let mut r = AudioReader::open(&path, 2, None).unwrap();
        for at in [44_100 * 7, 44_100 * 2 + 17, 300, 0, 44_100 * 5] {
            r.seek(at as f64 / 44_100.0).unwrap();
            let got = read_on(&mut r, 20_000);
            let far = furthest(&got[..20_000], &all[at * 2..]);
            assert!(far <= SAME, "{} at {at}: {far}", path.display());
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A damaged stretch is heard as such, and what comes after it stays in its place.
#[test]
fn damage_does_not_move_the_rest() {
    let dir = folder("damage");
    let path = dir.join("a.mp3");
    write(&path, &kinds()[0].1, 44_100, 9);
    let good = whole(&path, 44_100);
    let mut bytes = std::fs::read(&path).unwrap();
    let mid = bytes.len() / 2;
    let head = [bytes[mid..]
        .windows(2)
        .position(|w| w == [0xff, 0xfb])
        .unwrap()
        + mid];
    // One packet's side information, after its header.
    for b in &mut bytes[head[0] + 4..head[0] + 36] {
        *b = 0xff;
    }
    std::fs::write(&path, bytes).unwrap();
    let bad = whole(&path, 44_100);
    assert_eq!(bad.len(), good.len());
    let from = 44_100 * 2 * 6;
    assert!(furthest(&bad[from..], &good[from..]) <= SAME);
    let _ = std::fs::remove_dir_all(dir);
}
