// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Rust small text rules must agree with `shared-fixtures/app-text.json`, the same
//! file the TypeScript test reads.

use altered_audio_editor_lib::app_text::*;
use serde_json::Value;

fn fixture() -> Value {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared-fixtures/app-text.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

fn opt(v: &Value) -> Option<&str> {
    v.as_str()
}

fn platform(id: &str) -> Platform {
    match id {
        "windows" => Platform::Windows,
        "macos" => Platform::Macos,
        _ => Platform::Linux,
    }
}

#[test]
fn close_question_and_help() {
    let fx = fixture();
    for c in fx["save"].as_array().unwrap() {
        assert_eq!(
            offer_save_all(c["n"].as_u64().unwrap() as u32),
            c["out"].as_bool().unwrap()
        );
    }
    for c in fx["help"].as_array().unwrap() {
        assert_eq!(effect_help(s(&c["e"]), opt(&c["d"])), s(&c["out"]), "{c}");
    }
}

#[test]
fn release_note_changes() {
    let fx = fixture();
    for c in fx["changes"].as_array().unwrap() {
        let got: Vec<(String, String)> = parse_changes(opt(&c["md"]))
            .into_iter()
            .map(|x| (x.kind.id().to_string(), x.text))
            .collect();
        let want: Vec<(String, String)> = c["out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| (s(&x["kind"]).to_string(), s(&x["text"]).to_string()))
            .collect();
        assert_eq!(got, want, "{}", c["md"]);
    }
    assert_eq!(ChangeKind::Inside.label(), "Under the hood");
    assert_eq!(ChangeKind::Added.label(), "New");
}

#[test]
fn platform_names() {
    let fx = fixture();
    for c in fx["plat"].as_array().unwrap() {
        assert_eq!(detect_platform(s(&c["ua"])).id(), s(&c["out"]), "{c}");
    }
    for c in fx["names"].as_array().unwrap() {
        let p = platform(s(&c["p"]));
        assert_eq!(file_manager_name(p), s(&c["fm"]));
        assert_eq!(reveal_label(p), s(&c["rv"]));
        assert_eq!(paths_ignore_case(p), c["ic"].as_bool().unwrap());
    }
}

fn colors(v: &Value) -> AppColors {
    let g = |k: &str| s(&v[k]).to_string();
    AppColors {
        wave: g("wave"),
        playhead: g("playhead"),
        accent: g("accent"),
        lane_selected: g("laneSelected"),
        editor_bg: g("editorBg"),
        selection_bg: g("selectionBg"),
        selection_wave: g("selectionWave"),
        spectrum_low: g("spectrumLow"),
        spectrum_high: g("spectrumHigh"),
        spectrum_scheme: g("spectrumScheme"),
        phase_low: g("phaseLow"),
        phase_high: g("phaseHigh"),
    }
}

#[test]
fn theme_files() {
    let fx = fixture();
    for c in fx["toText"].as_array().unwrap() {
        assert_eq!(
            theme_to_text(s(&c["base"]), &colors(&c["colors"])),
            s(&c["out"])
        );
    }
    for c in fx["theme"].as_array().unwrap() {
        let got = theme_from_text(s(&c["text"]));
        if c["out"].is_null() {
            assert!(got.is_none(), "{}", c["text"]);
        } else {
            let t = got.unwrap_or_else(|| panic!("{}", c["text"]));
            assert_eq!(t.base, s(&c["out"]["base"]));
            assert_eq!(t.colors, colors(&c["out"]["colors"]), "{}", c["text"]);
        }
    }
}

#[test]
fn amp_summaries() {
    let fx = fixture();
    for c in fx["amp"].as_array().unwrap() {
        let got = amp_summary(opt(&c["data"]));
        let want = &c["out"];
        match (&got.model, &want["model"]) {
            (None, Value::Null) => {}
            (Some(m), w) => {
                assert_eq!(m.name, s(&w["name"]));
                assert_eq!(m.kind, s(&w["kind"]));
                assert_eq!(m.rate, w["rate"].as_f64());
                assert_eq!(m.gear, s(&w["gear"]));
                assert_eq!(m.detail, s(&w["detail"]));
            }
            (g, w) => panic!("model {g:?} vs {w} for {}", c["data"]),
        }
        match (&got.ir, &want["ir"]) {
            (None, Value::Null) => {}
            (Some(i), w) => {
                assert_eq!(i.name, s(&w["name"]));
                assert_eq!(i.rate, w["rate"].as_f64().unwrap());
                assert_eq!(i.ms, w["ms"].as_f64().unwrap());
            }
            (g, w) => panic!("ir {g:?} vs {w} for {}", c["data"]),
        }
        assert_eq!(
            got.problem.as_deref(),
            opt(&want["problem"]),
            "{}",
            c["data"]
        );
    }
}
