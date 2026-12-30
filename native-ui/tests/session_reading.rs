// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! A session shows at once with a stand-in for each file, and what is read takes its place.
#![cfg(feature = "media")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aae_native_ui::session_reading::{stand_in, Reading, Waits};
use aae_native_ui::shell::{Scene, View};

fn tone(path: &Path) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for n in 0..44_100 * 3 {
        let x = ((n as f32 * 0.05).sin() * 9_000.0) as i16;
        w.write_sample(x).unwrap();
        w.write_sample(x).unwrap();
    }
    w.finalize().unwrap();
}

fn until(v: &mut View, done: impl Fn(&View) -> bool) {
    let begun = Instant::now();
    while !done(v) {
        assert!(begun.elapsed() < Duration::from_secs(20), "it never came");
        v.session_files_read();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A view that plays `paths`, each behind a stand-in, as just after opening.
fn opened(paths: &[PathBuf]) -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.files.clear();
    v.media.clear();
    let mut files = Vec::new();
    for p in paths {
        let w = Arc::new(stand_in(p, (44_100, 2, 44_100 * 3)));
        v.waits.push(Waits {
            wave: Arc::downgrade(&w),
            path: p.clone(),
            share: 0.0,
        });
        files.push((p.clone(), None, Arc::downgrade(&w)));
        v.media.push(Some(w));
    }
    let names: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    v.list_session_files(&names, &[]);
    v.readings.push(Reading::start(files, Some(48_000), || {}));
    v
}

#[test]
fn files_come_in_behind_the_session() {
    let dir = std::env::temp_dir().join(format!("aae-reading-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b, bad) = (dir.join("a.wav"), dir.join("b.wav"), dir.join("bad.wav"));
    tone(&a);
    tone(&b);
    std::fs::write(&bad, b"this is no sound").unwrap();
    let mut v = opened(&[a.clone(), b, bad]);
    assert!(v.media.iter().flatten().all(|w| w.is_stand_in()));
    assert_eq!(v.files.len(), 3);
    until(&mut v, |v| v.waits.is_empty());
    assert_eq!(v.media.iter().flatten().count(), 2, "one cannot be read");
    assert!(v
        .media
        .iter()
        .flatten()
        .all(|w| !w.is_stand_in() && w.length == 132_300));
    let ready = v
        .files
        .iter()
        .filter(|f| f.error.is_none() && f.doc.is_some());
    assert_eq!(ready.count(), 2);
    assert!(v
        .files
        .iter()
        .any(|f| f.name == "bad.wav" && f.error.is_some()));
    // The rows and the clips share one waveform.
    let row = v
        .files
        .iter()
        .find(|f| f.path.as_ref() == Some(&a))
        .unwrap();
    assert!(Arc::ptr_eq(&row.wave, v.media[0].as_ref().unwrap()));

    // One that is opened too early opens when it is there.
    let mut v = opened(std::slice::from_ref(&a));
    v.open_file(0);
    if v.scene != Scene::Waveform {
        assert!(v.chosen.clone().unwrap().contains("still being read"));
    }
    until(&mut v, |v| v.scene == Scene::Waveform);
    assert!(v.wave_doc.is_some());

    // Stopped: what has no waveform yet is listed as not read.
    let mut v = opened(std::slice::from_ref(&a));
    v.readings.clear();
    assert_eq!(v.stop_session_files(), 1);
    assert!(v.media[0].is_none() && v.files[0].error.is_some());

    // The other missing files are looked for beside the one that was found.
    let gone = PathBuf::from("/nowhere/b.wav");
    v.list_unread(&gone, None, true);
    assert_eq!(v.missing_beside(&a), [(gone, dir.join("b.wav"))]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A session of three files, of which two are gone.
fn session_with_gone(dir: &Path) -> (PathBuf, [PathBuf; 3]) {
    let at = |n: &str| dir.join(n);
    let all = [at("here.wav"), at("gone-1.wav"), at("gone-2.wav")];
    tone(&all[0]);
    (session_of(dir, &all), all)
}

fn session_of(dir: &Path, all: &[PathBuf]) -> PathBuf {
    use aae_native_ui::session::model::{new_id, MediaRef, Session};
    let mut s = Session::new("Episode", 44_100);
    s.media = all
        .iter()
        .map(|p| MediaRef {
            id: new_id(),
            path: p.clone(),
            relative_path: None,
            sample_rate: 44_100,
            channels: 2,
            length: 132_300,
            stream: None,
        })
        .collect();
    let file = dir.join("episode.altaudio");
    std::fs::write(&file, serde_json::to_string_pretty(&s).unwrap()).unwrap();
    file
}

#[test]
fn a_session_says_which_files_are_there_and_reads_its_file_once() {
    let dir = std::env::temp_dir().join(format!("aae-there-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (file, all) = session_with_gone(&dir);
    let s = aae_native_ui::model::load(&file).unwrap();
    assert_eq!(s.media_there, [true, false, false]);
    // The window gets what was read then, and not another look at the disk.
    let one = aae_native_ui::opened::open(&file).unwrap();
    let two = aae_native_ui::opened::open(&file).unwrap();
    assert!(Arc::ptr_eq(&one, &two));
    // Opened again it looks again, and a file that says something else is read again.
    tone(&all[1]);
    let s = aae_native_ui::model::load(&file).unwrap();
    assert_eq!(s.media_there, [true, true, false]);
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("Episode", "Other")).unwrap();
    let three = aae_native_ui::opened::open(&file).unwrap();
    assert_eq!(three.session.name, "Other");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn missing_files_are_listed_and_linked_in_one_box() {
    let dir = std::env::temp_dir().join(format!("aae-missing-{}", std::process::id()));
    let deep = dir.join("moved/deeper");
    std::fs::create_dir_all(&deep).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.files.clear();
    v.tracks.clear();
    let was: Vec<PathBuf> = ["1-host.wav", "2-guest.wav", "Song.mp3"]
        .iter()
        .map(|n| PathBuf::from("/nowhere/Raw Audio").join(n))
        .collect();
    let file = session_of(&dir, &was);
    let s = aae_native_ui::model::load(&file).unwrap();
    v.media = s.media_there.iter().map(|_| None).collect();
    v.session_source = Some((file.clone(), std::fs::read_to_string(&file).unwrap()));
    v.master = s.master;
    v.list_session_files(&s.media_paths, &[]);
    v.ask_missing();
    let words = |v: &View| {
        let p = v.modal_placed(1600.0, 900.0).unwrap();
        let feet = p.feet.buttons().into_iter().map(|b| b.0);
        p.body
            .words()
            .into_iter()
            .chain(feet)
            .collect::<Vec<_>>()
            .join("|")
    };
    let first = words(&v);
    for w in [
        "1-host.wav",
        "2-guest.wav",
        "Song.mp3",
        "Raw Audio",
        "Search a Folder...",
    ] {
        assert!(first.contains(w), "{w}: {first}");
    }
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join("missing.png"), png).unwrap();
    }
    // The second one is picked and linked: its window is asked for, and the box stays.
    v.modal_act("missing:pick:1");
    v.modal_act("missing:link");
    let row = v.want_link.take().unwrap();
    assert_eq!(v.files[row].path.as_ref(), Some(&was[1]));
    let new = dir.join("moved/2-guest.wav");
    tone(&new);
    tone(&dir.join("moved/1-host.wav"));
    // The one beside it comes along.
    let links = v.links_with(was[1].clone(), new.clone());
    assert_eq!(links.len(), 2);
    v.missing_linked(&was[1], &new, None);
    assert!(words(&v).contains("Reading..."));
    let wave = aae_native_ui::media::wave_data(&new).unwrap();
    v.link_file(&was[1], &new, wave, None);
    assert!(!v.still_missing(&was[1]) && v.still_missing(&was[0]));
    let media = v.session_now().unwrap().media;
    assert!(media.iter().any(|m| m.path == new), "the session plays it");
    v.missing_linked(&was[1], &new, Some(true));
    assert!(words(&v).contains("Linked") && v.modal.is_some());
    // The rest is found in a folder, whatever is in it and however the name is written.
    std::fs::write(deep.join("SONG.MP3"), b"x").unwrap();
    let wanted = v.missing_searched_for();
    assert_eq!(wanted, [was[0].clone(), was[2].clone()]);
    let mut found = aae_native_ui::missing_box::search(&dir, &wanted);
    found.sort();
    assert_eq!(found[0], (was[0].clone(), dir.join("moved/1-host.wav")));
    assert_eq!(found[1], (was[2].clone(), deep.join("SONG.MP3")));
    v.missing_found(0);
    assert!(words(&v).contains("None of the missing files"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reading_shows_on_the_clips_and_never_over_the_editor() {
    let dir = std::env::temp_dir().join(format!("aae-share-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.wav");
    tone(&a);
    let mut v = opened(std::slice::from_ref(&a));
    v.readings.clear();
    v.waits[0].share = 0.4;
    v.readings.push(Reading::start(Vec::new(), None, || {}));
    v.session_files_read();
    v.waits.push(Waits {
        wave: Arc::downgrade(v.media[0].as_ref().unwrap()),
        path: a,
        share: 0.4,
    });
    v.auto.read = vec![(Arc::downgrade(v.media[0].as_ref().unwrap()), 0.4)];
    assert_eq!(v.auto.share_of(v.media[0].as_ref().unwrap()), 0.4);
    for t in &mut v.tracks {
        t.clips.iter_mut().for_each(|c| c.media = Some(0));
    }
    let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
    if let Ok(to) = std::env::var("SHOT") {
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join("reading.png"), png).unwrap();
    }
    // The box is there only for those who ask for one. Its cross leaves the reading alone, and its
    // Cancel ends it.
    let (w, h) = (1600.0, 900.0);
    v.size = (w, h);
    let mid = egui::pos2(w / 2.0, h / 2.0);
    let wait = || std::thread::sleep(Duration::from_millis(450));
    aae_native_ui::render_view(1600, 900, 1.0, &v);
    wait();
    let at = |v: &View| v.loading_box().map(|b| (b.min.x, b.max.y));
    assert_eq!(at(&v), None);
    v.prefs.loading_box = true;
    assert_eq!(at(&v), None, "not for what is quick");
    wait();
    let b = v.loading_box().expect("the box");
    assert!(b.contains(mid));
    let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
    if let Ok(to) = std::env::var("SHOT") {
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join("loading.png"), png).unwrap();
    }
    let playhead = v.playhead;
    v.click(w, h, mid);
    assert_eq!(v.playhead, playhead, "nothing under it is pressed");
    v.click(w, h, egui::pos2(b.max.x - 25.0, b.min.y + 21.0));
    assert!(v.loading_box().is_none() && !v.stop_reading);
    v.box_again();
    v.click(w, h, egui::pos2(b.max.x - 50.0, b.max.y - 26.0));
    assert!(v.stop_reading);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A file put on a track is there at once: a row in the Files panel, a clip, and how far it is
/// read. Its length is the file's own once that is known.
#[test]
fn a_file_put_on_a_track_is_listed_at_once_and_read_behind_it() {
    let dir = std::env::temp_dir().join(format!("aae-new-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("video sound.wav");
    tone(&path);
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.files.clear();
    let rows = v.files.len();
    // A header that says a little more than there is.
    let guess = stand_in(&path, (44_100, 2, 44_100 * 3 + 900));
    v.list_read(Some(&path), guess, None, 48_000);
    v.join_imported();
    assert!(v.insert_listed(false, &path, None), "{:?}", v.chosen);
    v.read_new_files(std::slice::from_ref(&path), || {});
    assert_eq!(v.files.len(), rows + 1);
    assert_eq!(v.files[rows].path.as_deref(), Some(path.as_path()));
    let clip = |v: &View| v.tracks.iter().flat_map(|t| &t.clips).next().cloned();
    let first = clip(&v).expect("a clip at once");
    assert_eq!(first.name, "video sound");
    assert!(first.length > 3.01);
    until(&mut v, |v| v.readings.is_empty());
    let now = clip(&v).unwrap();
    assert!((now.length - 3.0).abs() < 0.001, "{}", now.length);
    let wave = v.media[now.media.unwrap()].clone().unwrap();
    assert!(!wave.is_stand_in() && Arc::ptr_eq(&wave, &v.files[rows].wave));
    // Undo takes the clip off and leaves the file.
    v.undo();
    assert!(clip(&v).is_none());
    assert_eq!(v.files.len(), rows + 1);
}

/// A video's sound shows in the Multitrack editor: on a track with
/// nothing on it, where the video starts, and not twice.
#[test]
fn the_sound_of_a_video_goes_on_a_track() {
    let dir = std::env::temp_dir().join(format!("aae-video-sound-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.files.clear();
    let add = |v: &mut View, name: &str| {
        let path = dir.join(name);
        tone(&path);
        v.set_video(path.clone());
        v.list_read(
            Some(&path),
            stand_in(&path, (44_100, 2, 44_100 * 3)),
            None,
            48_000,
        );
        v.join_imported();
        let put = v.insert_video_sound(&path);
        v.read_new_files(std::slice::from_ref(&path), || {});
        assert!(v.plays_file(&path));
        assert!(!v.insert_video_sound(&path), "once is enough");
        put
    };
    let tracks = v.tracks.len().max(1);
    assert!(add(&mut v, "one.wav"));
    assert_eq!(v.tracks.len(), tracks);
    assert_eq!(v.tracks[0].clips.len(), 1);
    // The next video takes the place of the first, and starts where that one did.
    v.set_video_start("2");
    assert!(add(&mut v, "two.wav"));
    // A free track is used before one is added.
    assert_eq!(v.tracks.len(), tracks.max(2));
    let new = v.tracks.iter().skip(1).find(|t| !t.clips.is_empty());
    assert_eq!(new.unwrap().clips[0].start, 2.0);
    assert_eq!(v.files.len(), 2);
    until(&mut v, |v| v.readings.is_empty());
    assert!(v.media.iter().flatten().all(|w| !w.is_stand_in()));
}
