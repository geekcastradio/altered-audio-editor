// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Batch Convert in the native window, run on real files.
#![cfg(feature = "media")]

use aae_native_ui::batch::{Panel, Status, ID};
use aae_native_ui::shell::{Scene, View};
use std::path::{Path, PathBuf};

const W: f32 = 1600.0;
const H: f32 = 1400.0;

fn wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..9_600 {
        w.write_sample((i % 100) as i16 * 100).unwrap();
    }
    w.finalize().unwrap();
}

fn setup(name: &str) -> (PathBuf, View) {
    let dir = std::env::temp_dir().join(format!("aae-batch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("in")).unwrap();
    for n in ["one.wav", "two.wav"] {
        wav(&dir.join("in").join(n));
    }
    let mut v = View::empty();
    v.settings_dir = Some(dir.clone());
    v.size = (W, H);
    v.new_session("Show").unwrap();
    v.scene = Scene::Multitrack;
    v.show_panel(ID);
    (dir, v)
}

fn shot(v: &View, name: &str) {
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(W as usize, H as usize, 1.0, v);
        let png = aae_native_ui::encode_png(W as u32, H as u32, &c.to_rgba());
        std::fs::write(Path::new(&to).join(name), png).unwrap();
    }
}

fn press(v: &mut View, act: &str) {
    let form = v.small_form(ID, v.dock.rect(W, H, ID));
    let at = form.hits_of(act).unwrap_or_else(|| panic!("no {act}"));
    v.click(W, H, at.center());
}

/// Picks a row of an open list, turning the wheel until it shows.
fn pick(v: &mut View, list: &str, act: &str) {
    press(v, &format!("list:bc-{list}"));
    let (_, from, rows) = v.small.list.clone().expect("a list");
    let n = rows.iter().position(|r| r.1 == act).expect(act);
    let b = aae_native_ui::small_panels::list_box(from, rows.len(), H);
    let shown = ((b.height() - 4.0) / 20.0) as usize;
    let mut first = 0;
    while n >= first + shown {
        v.wheel(W, H, b.center(), -1.0);
        first = (first + 3).min(rows.len() - shown);
    }
    v.click(
        W,
        H,
        egui::pos2(b.center().x, b.min.y + 12.0 + 20.0 * (n - first) as f32),
    );
}

#[test]
fn a_folder_converts_through_a_chain_and_a_name_pattern() {
    let (dir, mut v) = setup("run");
    v.batch_add(vec![dir.join("in")]);
    assert_eq!(v.batch.files.len(), 2);
    v.batch_add(vec![dir.join("in/one.wav")]);
    assert_eq!(v.batch.files.len(), 2);
    // A WAV beside a WAV of the same name would replace it, so nothing can start yet.
    assert_eq!(v.batch.problems().len(), 2);
    pick(&mut v, "chains", "chain:Podcast, -16 LUFS");
    assert!(
        v.batch.summary().contains("-16 LUFS"),
        "{}",
        v.batch.summary()
    );
    shot(&v, "bc-list.png");
    press(&mut v, "output:");
    v.modal_typed("words:suffix", " done");
    v.modal_act("format:2");
    v.batch_into(&dir.join("out"));
    assert_eq!(v.batch_output().unwrap().example(), "one done.mp3");
    v.modal_act("apply:");
    assert_eq!(v.batch.problems().len(), 0);
    press(&mut v, "run:");
    v.batch_wait();
    assert!(
        v.batch.files.iter().all(|f| f.status == Status::Done),
        "{:?}",
        v.batch.files
    );
    assert_eq!(v.chosen.as_deref(), Some("Converted 2 files."));
    assert!(dir.join("out/one done.mp3").is_file());
    press(&mut v, "clear:");
    assert!(v.batch.files.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_preset_that_is_offered_runs() {
    let (dir, mut v) = setup("presets");
    v.batch_add(vec![dir.join("in/one.wav")]);
    let mut n = 0;
    for (_, all) in Panel::presets(Vec::new()) {
        for p in all {
            let name = p["name"].as_str().unwrap().to_string();
            v.batch.settings.process = Some(name.clone());
            v.batch.settings.suffix = format!(" {n}");
            v.batch.files[0].status = Status::Ready;
            press(&mut v, "run:");
            v.batch_wait();
            let f = &v.batch.files[0];
            assert_eq!(f.status, Status::Done, "{name}: {:?}", f.note);
            n += 1;
        }
    }
    assert!(n > 40, "{n}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn steps_are_typed_and_kept_under_a_name() {
    let (dir, mut v) = setup("steps");
    press(&mut v, "steps:");
    press(&mut v, "trim:");
    press(&mut v, "number:trimDb");
    v.small.typing.as_mut().unwrap().2 = "-42".into();
    v.small_commit();
    assert_eq!(v.batch.settings.level.trim_db, -42.0);
    shot(&v, "bc-steps.png");
    pick(&mut v, "process", "process:Hum Cut 60 Hz (US)");
    let at = v.dock.rect(W, H, ID).center();
    v.wheel(W, H, at, -40.0);
    v.batch.name = "Mine".into();
    v.wheel(W, H, at, -40.0);
    let form = v.small_form(ID, v.dock.rect(W, H, ID));
    assert!(form.hits_of("save:").is_some());
    press(&mut v, "save:");
    assert_eq!(v.batch.picked, "Mine");
    // Another window has the settings, the chain and the open steps.
    let mut again = View::empty();
    again.settings_dir = Some(dir.clone());
    again.batch_kept();
    assert_eq!(again.batch.settings, v.batch.settings);
    assert_eq!(again.batch.chains, v.batch.chains);
    assert!(again.batch.steps);
    press(&mut v, "delete:");
    assert!(v.batch.chains.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn files_dropped_on_the_panel_are_listed_and_delete_takes_them_off() {
    let (dir, mut v) = setup("drop");
    let rect = v.dock.rect(W, H, ID);
    assert!(!v.batch_drop(&[dir.join("in")], egui::pos2(W / 2.0, 200.0)));
    assert!(v.batch_drop(&[dir.join("in")], rect.center()));
    let id = v.batch.files[0].id.clone();
    press(&mut v, &format!("row:{id}"));
    let key = aae_native_ui::keys::Press {
        key: "Delete".into(),
        ..Default::default()
    };
    v.key_pressed(&key, W, H);
    assert_eq!(v.batch.files.len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}
