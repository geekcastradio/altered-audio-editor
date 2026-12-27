// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Save in the Waveform editor: the open file is written over as it was, after the questions that
//! Settings and the session ask for.
#![cfg(feature = "media")]

use aae_native_ui::codecs::probe;
use aae_native_ui::shell::{Scene, View};
use std::path::{Path, PathBuf};

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// Four seconds of a tone at 44.1 kHz, mono, 24-bit.
fn wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for i in 0..44_100 * 4 {
        let s = (i as f32 * 0.03).sin() * 0.3;
        w.write_sample((s * 8_388_607.0) as i32).unwrap();
    }
    w.finalize().unwrap();
}

/// A window with the file open in the Waveform editor, and its folder.
fn setup(name: &str, settings: serde_json::Value) -> (PathBuf, PathBuf, View) {
    let dir = std::env::temp_dir().join(format!("aae-over-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("talk.wav");
    wav(&path);
    let mut v = View::empty();
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    v.save_value("app.settings", settings);
    open(&mut v, &path);
    (dir, path, v)
}

fn open(v: &mut View, path: &Path) {
    let wave = aae_native_ui::media::wave_data(path).unwrap();
    let pcm = aae_native_ui::sound::decode(path, 48_000).unwrap();
    v.add_file(wave);
    let i = v.files.len() - 1;
    v.files[i].path = Some(path.to_path_buf());
    let open = v.wave.clone();
    v.open_audio(&open, pcm, 48_000);
    v.files[i].path = Some(path.to_path_buf());
    v.selected_file = Some(i);
    assert!(v.scene == Scene::Waveform);
}

/// Takes the first second out.
fn cut(v: &mut View) {
    v.selection = Some((0.0, 44_100.0));
    v.choose("Edit > Delete", W, H);
}

fn save(v: &mut View) {
    v.choose("File > Save Audio", W, H);
    work(v);
}

fn work(v: &mut View) {
    for _ in 0..4000 {
        if !v.modal_tick() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the save did not end");
}

fn asked(v: &View) -> String {
    v.dialog.clone().unwrap_or_default()
}

/// The buttons of the open question.
fn buttons(v: &View) -> Vec<String> {
    let d = aae_native_ui::dialogs::dialog_for(v.scene, &asked(v)).expect("a question");
    let label = |o: &aae_native_ui::dialogs::Op| match o {
        aae_native_ui::dialogs::Op::Button { label, .. } => Some(label.clone()),
        _ => None,
    };
    d.ops.iter().filter_map(label).collect()
}

#[test]
fn a_file_is_written_over_as_it_was() {
    let (dir, path, mut v) = setup("plain", serde_json::json!({}));
    let said = aae_native_ui::export::tags::Tags {
        title: Some("Episode 12".into()),
        ..Default::default()
    };
    aae_native_ui::export::tags::write_tags(&path, &said).unwrap();
    cut(&mut v);
    save(&mut v);
    assert!(
        v.chosen.as_deref().unwrap().starts_with("Saved talk.wav"),
        "{:?}",
        v.chosen
    );
    let now = probe(&path).unwrap();
    assert_eq!(
        (now.sample_rate, now.channels, now.bit_depth),
        (44_100, 1, Some(24))
    );
    assert!(now.length.abs_diff(44_100 * 3) < 8, "{}", now.length);
    let title = || aae_native_ui::export::tags::read_tags(&path).title;
    assert_eq!(title().as_deref(), Some("Episode 12"));
    assert!(!v.file_dirty(0));
    // The edit can still be undone and saved again.
    assert!(v.undo().is_some());
    save(&mut v);
    assert!(probe(&path).unwrap().length.abs_diff(44_100 * 4) < 8);
    assert_eq!(title().as_deref(), Some("Episode 12"));
    let left = std::fs::read_dir(&dir).unwrap().flatten();
    let odd = left.filter(|e| e.file_name().to_string_lossy().contains(".saving"));
    assert_eq!(odd.count(), 0, "nothing is left beside it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_can_ask_first_and_cancel_writes_nothing() {
    let (dir, path, mut v) = setup("ask", serde_json::json!({ "askBeforeSave": true }));
    let before = std::fs::read(&path).unwrap();
    cut(&mut v);
    save(&mut v);
    assert!(
        asked(&v).starts_with("ask:save-over:Original"),
        "{}",
        asked(&v)
    );
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join("save-over.png"), png).unwrap();
    }
    v.save_answer("Cancel");
    work(&mut v);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    save(&mut v);
    v.save_answer("Save");
    work(&mut v);
    assert_ne!(std::fs::read(&path).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clips_that_play_the_file_are_asked_about_and_play_what_was_saved() {
    let (dir, path, mut v) = setup("clips", serde_json::json!({}));
    v.choose("View > Multitrack Editor", W, H);
    v.new_session("Show").unwrap();
    v.add_track();
    v.selected_track = Some(0);
    let i = v
        .files
        .iter()
        .position(|f| f.path.as_deref() == Some(path.as_path()))
        .unwrap();
    v.pick_files(&[i]);
    v.context_act("insert:here", W, H);
    assert_eq!(v.tracks[0].clips.len(), 1, "{:?}", v.chosen);
    v.selected_file = Some(i);
    v.open_file(i);
    cut(&mut v);
    save(&mut v);
    assert!(
        asked(&v).starts_with("ask:save-over:Clips"),
        "{}",
        asked(&v)
    );
    v.save_answer("Save");
    work(&mut v);
    let m = v.tracks[0].clips[0].media.unwrap();
    let long = v.media[m].as_ref().unwrap().length;
    assert!(long.abs_diff(44_100 * 3) < 8, "{long}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_written_as_it_was_goes_to_save_as() {
    let (dir, path, mut v) = setup("odd", serde_json::json!({}));
    let other = dir.join("talk.ogg");
    std::fs::rename(&path, &other).unwrap();
    v.files[0].path = Some(other);
    v.choose("File > Save Audio", W, H);
    assert!(v.export_box().is_some(), "{:?}", v.chosen);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Closing with several edited files: Save All covers every one after the first answer.
#[test]
fn save_all_writes_every_edited_file_and_then_leaves() {
    let (dir, path, mut v) = setup("all", serde_json::json!({}));
    cut(&mut v);
    let second = dir.join("second.wav");
    wav(&second);
    open(&mut v, &second);
    cut(&mut v);
    v.leave(aae_native_ui::window_commands::After::Exit);
    assert!(asked(&v).starts_with(aae_native_ui::window_commands::CLOSE_PROMPT));
    let words = buttons(&v);
    let has = |t: &str| words.iter().any(|w| w == t);
    assert!(has("Save All") && has("Don't Save Any"), "{words:?}");
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(W as usize, H as usize, 1.0, &v);
        let png = aae_native_ui::encode_png(W as u32, H as u32, &c.to_rgba());
        std::fs::write(Path::new(&to).join("saveall.png"), png).unwrap();
    }
    v.answer_leave("Save All");
    for _ in 0..4 {
        work(&mut v);
    }
    assert!(v.want_exit, "{:?} {:?}", v.dialog, v.chosen);
    for p in [&path, &second] {
        assert!(probe(p).unwrap().length.abs_diff(44_100 * 3) < 8);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn one_edited_file_is_saved_where_it_is_and_can_be_left() {
    let (dir, path, mut v) = setup("one", serde_json::json!({}));
    cut(&mut v);
    v.leave(aae_native_ui::window_commands::After::Exit);
    assert!(!buttons(&v).iter().any(|b| b == "Save All"));
    v.answer_leave("Save");
    work(&mut v);
    assert!(v.want_exit);
    assert!(probe(&path).unwrap().length.abs_diff(44_100 * 3) < 8);
    // Closing the place question without an answer keeps the program open.
    v.want_exit = false;
    cut(&mut v);
    v.files[0].path = None;
    v.leave(aae_native_ui::window_commands::After::Exit);
    v.answer_leave("Save");
    assert!(v.modal.is_some(), "it asks where");
    v.modal_act("close");
    assert!(!v.want_exit && v.leaving.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// A click on another row of the Files panel only picks it: Save still writes the open file.
#[test]
fn save_writes_the_open_file_whatever_row_is_picked() {
    let (dir, path, mut v) = setup("picked", serde_json::json!({}));
    let second = dir.join("second.wav");
    wav(&second);
    open(&mut v, &second);
    cut(&mut v);
    v.selected_file = Some(0);
    save(&mut v);
    assert!(probe(&path).unwrap().length == 44_100 * 4, "not touched");
    assert!(probe(&second).unwrap().length.abs_diff(44_100 * 3) < 8);
    // Closing the picked row leaves the open file where it is.
    v.selected_file = Some(0);
    v.leave(aae_native_ui::window_commands::After::CloseFile);
    assert_eq!(v.files.len(), 1);
    assert!(v.scene == Scene::Waveform && v.wave_doc.is_some());
    assert_eq!(v.open_file_path(), Some(second.as_path()));
    let _ = std::fs::remove_dir_all(dir);
}

/// A closed file's audio leaves memory: the program keeps only what is open.
#[test]
fn the_audio_of_a_closed_file_goes() {
    use aae_native_ui::window_commands::After;
    let (dir, _, mut v) = setup("lets-go", serde_json::json!({}));
    let second = dir.join("second.wav");
    wav(&second);
    open(&mut v, &second);
    assert_eq!(v.pcm.len(), 2);
    let first = std::sync::Arc::downgrade(&v.files[0].wave);
    v.selected_file = Some(0);
    v.leave(After::CloseFile);
    assert_eq!(v.pcm.len(), 1);
    assert!(first.upgrade().is_none(), "nothing else holds it");
    let last = std::sync::Arc::downgrade(&v.files[0].wave);
    v.selected_file = Some(0);
    v.leave(After::CloseFile);
    assert!(v.files.is_empty() && v.pcm.is_empty());
    assert!(last.upgrade().is_none(), "nothing else holds it");
    let _ = std::fs::remove_dir_all(dir);
}
