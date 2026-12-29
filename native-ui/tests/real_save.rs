// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Save writes over the session that was opened, and never at the cost of what was in it.
#![cfg(feature = "media")]

use aae_native_ui::audio::MediaSrc;
use aae_native_ui::session::file;
use aae_native_ui::session::model::{ChannelLayout, Session, Track};
use aae_native_ui::session_backups::list;
use aae_native_ui::session_save::{save, MediaUse, Saved};
use aae_native_ui::shell::{Scene, View};
use std::path::{Path, PathBuf};

fn wav(path: &Path, level: i16) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    (0..48_000).for_each(|_| w.write_sample(level).unwrap());
    w.finalize().unwrap();
}

/// A session with one empty track in a folder of its own, open in a window.
fn opened(name: &str) -> (PathBuf, PathBuf, View) {
    let dir = std::env::temp_dir().join(format!("aae-real-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new("Episode", 48_000);
    s.tracks.push(Track::new("Host", ChannelLayout::Stereo));
    let show = dir.join("Episode.altaudio");
    file::save(&s, &show, &[]).unwrap();
    let mut v = View::empty();
    open(&mut v, &show);
    (dir, show, v)
}

fn open(v: &mut View, show: &Path) {
    let s = aae_native_ui::model::load(show).unwrap();
    v.tracks = s.tracks;
    v.master = s.master;
    v.name = "Episode".into();
    v.scene = Scene::Multitrack;
    v.history.clear(Some("Open"));
    v.session_source = Some((show.to_path_buf(), std::fs::read_to_string(show).unwrap()));
}

/// File > Save, as the window does it.
fn press_save(v: &mut View) -> Result<Saved, String> {
    v.save_session();
    let req = v.session_save.take().expect("a save");
    let used = MediaUse {
        added: &req.added,
        rate: req.rate,
    };
    let saved = save(
        &req.original,
        &req.target,
        &req.tracks,
        &req.master,
        &used,
        req.over,
    )?;
    v.session_saved(&req.target, &saved);
    Ok(saved)
}

fn add(v: &mut View, file: &Path, at: f32) {
    let wave = aae_native_ui::media::wave_data(file).unwrap();
    let pcm = aae_native_ui::sound::decode(file, 48_000).unwrap();
    v.playhead = at;
    v.selected_track = Some(0);
    v.pending_src = Some(MediaSrc::File(file.to_path_buf()));
    assert!(v.insert_audio(false, wave, Some((pcm, 48_000))));
}

#[test]
fn a_save_writes_the_file_that_was_opened_and_keeps_it_as_it_was() {
    let (dir, show, mut v) = opened("over");
    let before = std::fs::read(&show).unwrap();
    v.tracks[0].muted = true;
    let saved = press_save(&mut v).unwrap();
    assert!(saved.problems.is_empty() && !saved.had_changed);
    assert!(file::open(&show).unwrap().session.tracks[0].muted);
    let kept = list(&show);
    assert_eq!(kept.len(), 1, "with no older copies asked for, one is kept");
    assert_eq!(std::fs::read(&kept[0].path).unwrap(), before);
    assert!(!dir.join("Episode (native edit).altaudio").exists());
    // The next save has the original safe already.
    v.tracks[0].muted = false;
    press_save(&mut v).unwrap();
    assert!(!file::open(&show).unwrap().session.tracks[0].muted);
    assert_eq!(list(&show).len(), 1);
    assert!(!v.session_dirty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn audio_added_between_saves_stays_with_its_own_clip() {
    let (dir, show, mut v) = opened("clips");
    let files = [
        dir.join("one.wav"),
        dir.join("two.wav"),
        dir.join("three.wav"),
    ];
    for (i, f) in files.iter().enumerate() {
        wav(f, 1000 * (i as i16 + 1));
        add(&mut v, f, i as f32 * 2.0);
        press_save(&mut v).unwrap();
        let s = file::open(&show).unwrap().session;
        assert_eq!(s.media.len(), i + 1);
        let mut clips = s.tracks[0].clips.clone();
        clips.sort_by_key(|c| c.start);
        let plays: Vec<_> = clips
            .iter()
            .map(|c| &s.media.iter().find(|m| m.id == c.media_id).unwrap().path)
            .collect();
        assert_eq!(plays, files[..=i].iter().collect::<Vec<_>>());
    }
    // A clip taken out and put back, each saved.
    v.selected_clip = Some((0, 1));
    v.choose("Edit > Delete", 1600.0, 900.0);
    press_save(&mut v).unwrap();
    assert_eq!(file::open(&show).unwrap().session.tracks[0].clips.len(), 2);
    v.undo();
    press_save(&mut v).unwrap();
    let s = file::open(&show).unwrap().session;
    assert_eq!(s.tracks[0].clips.len(), 3);
    assert!(s.media.iter().any(|m| m.path == files[1]));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_something_else_changed_is_kept_before_it_is_written_over() {
    let (dir, show, mut v) = opened("changed");
    v.tracks[0].muted = true;
    press_save(&mut v).unwrap();
    // The same session, edited elsewhere.
    let mut other = file::open(&show).unwrap().session;
    other.tracks[0].name = "Guest".into();
    file::save(&other, &show, &[]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    v.tracks[0].muted = false;
    let saved = press_save(&mut v).unwrap();
    assert!(saved.had_changed);
    let names: Vec<_> = list(&show)
        .iter()
        .map(|b| file::open(&b.path).unwrap().session.tracks[0].name.clone())
        .collect();
    assert!(names.contains(&"Guest".to_string()), "{names:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn nothing_is_written_when_the_original_cannot_be_kept() {
    let (dir, show, mut v) = opened("nocopy");
    let before = std::fs::read(&show).unwrap();
    // A file where the Backups folder would be.
    std::fs::write(dir.join("Backups"), "in the way").unwrap();
    v.tracks[0].muted = true;
    let said = press_save(&mut v).unwrap_err();
    assert!(said.contains("nothing was written"), "{said}");
    assert_eq!(std::fs::read(&show).unwrap(), before);
    assert!(v.save_to.is_none(), "Save tries the same file again");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_session_reopened_after_a_save_goes_on_from_there() {
    let (dir, show, mut v) = opened("again");
    let f = dir.join("one.wav");
    wav(&f, 900);
    add(&mut v, &f, 0.0);
    press_save(&mut v).unwrap();
    let first = file::open(&show).unwrap().session;
    let mut w = View::empty();
    open(&mut w, &show);
    w.tracks[0].solo = true;
    press_save(&mut w).unwrap();
    let mut second = file::open(&show).unwrap().session;
    assert!(second.tracks[0].solo);
    second.tracks[0].solo = false;
    assert_eq!(first.tracks[0].clips, second.tracks[0].clips);
    assert_eq!(first.media, second.media);
    let _ = std::fs::remove_dir_all(dir);
}
