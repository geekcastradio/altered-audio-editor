// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust Remove Music and MIDI rules must agree with `shared-fixtures/music-midi.json`,
//! the same file the TypeScript test reads.

use altered_audio_editor_lib::music_midi_rules::*;
use serde_json::Value;

fn fixture() -> Value {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/music-midi.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn keep(v: &Value) -> Keep {
    Keep::from_id(s(v)).unwrap()
}

fn note(v: &Value) -> Note {
    Note {
        pitch: v["pitch"].as_u64().unwrap() as u8,
        velocity: v["velocity"].as_u64().unwrap() as u8,
        start: f(&v["start"]),
        length: f(&v["length"]),
    }
}

#[test]
fn wording_and_progress() {
    let fx = fixture();
    for c in fx["stage"].as_array().unwrap() {
        let file = c["f"].as_u64().map(|x| x as u32);
        assert_eq!(
            stage_title(s(&c["s"]), file, c["t"].as_u64().unwrap() as u32),
            s(&c["out"]),
            "{c}"
        );
    }
    for c in fx["prog"].as_array().unwrap() {
        let got = overall_progress(f(&c["a"]), f(&c["b"]), f(&c["c"]));
        assert!((got - f(&c["out"])).abs() < 1e-12, "{c}");
    }
    for c in fx["names"].as_array().unwrap() {
        assert_eq!(result_name(s(&c["n"]), keep(&c["k"])), s(&c["out"]));
    }
    for c in fx["sums"].as_array().unwrap() {
        let got = remover_summary(
            c["done"].as_u64().unwrap() as usize,
            keep(&c["k"]),
            c["l"].as_u64().unwrap() as usize,
            c["u"].as_u64().unwrap() as usize,
        );
        assert_eq!(got, s(&c["out"]), "{c}");
    }
    for c in fx["files"].as_array().unwrap() {
        let r = RemoverFiles {
            done: c["r"]["done"].as_array().unwrap().len(),
            failed: c["r"]["failed"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| (s(&x["name"]).to_string(), s(&x["reason"]).to_string()))
                .collect(),
            stopped: c["r"]["stopped"].as_bool().unwrap(),
        };
        assert_eq!(
            files_summary(&r, keep(&c["k"]), s(&c["folder"]), s(&c["fmt"])),
            s(&c["out"]),
            "{c}"
        );
    }
}

#[test]
fn midi_notes() {
    let fx = fixture();
    for c in fx["lens"].as_array().unwrap() {
        let notes: Vec<Note> = c["notes"].as_array().unwrap().iter().map(note).collect();
        assert_eq!(clip_length_for(&notes), f(&c["out"]), "{c}");
    }
    for c in fx["notes"].as_array().unwrap() {
        let clips: Vec<MidiClip> = c["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| MidiClip {
                start: f(&x["start"]),
                length: f(&x["length"]),
                muted: x["muted"].as_bool().unwrap_or(false),
                notes: x["notes"].as_array().unwrap().iter().map(note).collect(),
            })
            .collect();
        let got = track_notes(&clips);
        let want: Vec<Note> = c["out"].as_array().unwrap().iter().map(note).collect();
        assert_eq!(got.len(), want.len(), "{c}");
        for (g, w) in got.iter().zip(&want) {
            assert_eq!((g.pitch, g.velocity), (w.pitch, w.velocity));
            assert!(
                (g.start - w.start).abs() < 1e-12 && (g.length - w.length).abs() < 1e-12,
                "{c}"
            );
        }
    }
}
