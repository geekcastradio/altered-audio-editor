// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Videos and other files with more than one audio stream (issue #493).
#![cfg(feature = "media")]

use aae_native_ui::media;

#[test]
fn a_session_keeps_the_stream_each_file_plays() {
    let text = r#"{"name":"E","sample_rate":48000,"media":[
        {"id":"a","path":"v.mkv","stream":2},{"id":"b","path":"w.wav"}],"tracks":[]}"#;
    let s = aae_native_ui::model::parse(text).unwrap();
    assert_eq!(s.media_streams, vec![Some(2), None]);
}

#[test]
fn the_other_streams_of_a_file_are_read_on_their_own() {
    // Made with ffmpeg when it is there; skipped on a machine without it.
    let dir = std::env::temp_dir().join(format!("aae-streams-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("two.mkv");
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=300:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=900:duration=2",
            "-map",
            "0",
            "-map",
            "1",
            "-c:a",
            "flac",
            "-metadata:s:a:1",
            "title=Deutsch",
            "-disposition:a:0",
            "default",
            "-y",
        ])
        .arg(&file)
        .status();
    if !matches!(made, Ok(s) if s.success()) {
        eprintln!("no ffmpeg here: skipped");
        return;
    }
    let others = media::other_streams(&file);
    assert_eq!(others.len(), 1, "{others:?}");
    assert_eq!(others[0].1, "Deutsch");
    let main = media::wave_data(&file).unwrap();
    let other = media::wave_data_stream(&file, Some(others[0].0)).unwrap();
    assert!(
        other.length > main.length,
        "{} {}",
        other.length,
        main.length
    );
    // The waveform and the sound read side by side are what each is alone.
    let told = std::cell::RefCell::new(Vec::new());
    let id = Some(others[0].0);
    let (wave, sound) =
        media::wave_and_sound(&file, id, Some(48_000), |v| told.borrow_mut().push(v)).unwrap();
    assert_eq!((wave.length, wave.rate), (other.length, other.rate));
    assert!(wave.levels == other.levels, "the same peaks");
    assert!(sound.is_some_and(|s| s.frames() >= 2 * 48_000 - 64));
    assert!(told.borrow().iter().all(|v| (0.0..=1.0).contains(v)));
    // Without a sound output there is only the waveform, and it does not wait for more.
    let (_, none) = media::wave_and_sound(&file, id, None, |_| {}).unwrap();
    assert!(none.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every audio track of a video is listed under it, read when it is used, saved as that track of
/// the video and not as a copy, and there again when the session opens.
#[test]
fn a_videos_audio_tracks_are_listed_under_it_and_used_as_they_are() {
    use aae_native_ui::shell::{Scene, View};
    let (w, h) = (1600.0, 900.0);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = file.join("../src-tauri/tests/fixtures/two-audio.mkv");
    let others = media::other_streams(&file);
    assert_eq!(others.len(), 1, "{others:?}");
    let mut v = View::demo(Scene::Multitrack);
    v.size = (w, h);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.files.clear();
    v.list_streams(&file, &others);
    assert!(v.files.is_empty(), "nothing is listed for a closed file");
    let main = media::wave_data(&file).unwrap();
    let other = std::path::Path::new("/z/another.wav");
    v.list_read(Some(&file), main, None, 48_000);
    let wave = aae_native_ui::media_less_wave("another.wav", 48_000, 48_000);
    v.list_read(Some(other), wave, None, 48_000);
    v.list_streams(&file, &others);
    v.list_streams(&file, &others);
    assert_eq!(v.files.len(), 3, "once is enough");
    // Right under its file, and not among those that were never saved.
    let order: Vec<_> = v
        .shown_files()
        .iter()
        .map(|i| v.files[*i].name.clone())
        .collect();
    assert_eq!(order[0], "two-audio.mkv");
    assert_eq!(order[1], format!("two-audio.mkv - {}", others[0].1));
    let row = v.files.iter().position(|f| f.stream.is_some()).unwrap();
    assert!(v.waits.is_empty() && v.files[row].wave.is_stand_in());
    // Put on a track it is there at once, and is read then.
    v.files.remove(1);
    let row = v.files.iter().position(|f| f.stream.is_some()).unwrap();
    v.pick_files(&[row]);
    v.choose("Multitrack > Insert Selected Files as Tracks", w, h);
    let clip = v.tracks.iter().flat_map(|t| &t.clips).next().cloned();
    let clip = clip.unwrap_or_else(|| panic!("no clip: {:?}", v.chosen));
    v.read_wanted_streams(|| {});
    let begun = std::time::Instant::now();
    while !v.readings.is_empty() {
        assert!(begun.elapsed().as_secs() < 20, "it never came");
        v.session_files_read();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let read = v.media[clip.media.unwrap()].clone().unwrap();
    let alone = media::wave_data_stream(&file, Some(others[0].0)).unwrap();
    assert!(
        !read.is_stand_in() && read.levels == alone.levels,
        "the right track"
    );
    let s = v.session_now().unwrap();
    let kept: Vec<_> = s.media.iter().map(|m| (m.path.clone(), m.stream)).collect();
    assert!(
        kept.contains(&(file.clone(), Some(others[0].0))),
        "{kept:?}"
    );
    // The file is closed: the track a clip plays stays, one that nothing uses goes.
    v.files.retain(|f| f.stream.is_some());
    v.drop_lost_streams();
    assert_eq!(v.files.len(), 1);
    v.undo();
    v.drop_lost_streams();
    assert!(
        v.files.iter().all(|f| f.stream.is_none()),
        "{:?}",
        v.files.len()
    );
}

/// The sound of an AVI or WMV comes from the system. Elsewhere than on Windows that is said.
#[test]
fn files_only_the_system_can_decode_are_known() {
    use aae_native_ui::system_decode::{clean_name, convert, needs_system};
    let dir = std::env::temp_dir().join(format!("aae-system-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(needs_system(&dir.join("Old.AVI")) && needs_system(&dir.join("a.wmv")));
    assert!(!needs_system(&dir.join("a.mp4")) && !needs_system(&dir.join("a.wav")));
    let named_wrong = dir.join("clip.bin");
    std::fs::write(&named_wrong, b"RIFF\x10\0\0\0AVI LIST\0\0\0\0").unwrap();
    assert!(needs_system(&named_wrong));
    assert!(convert(&named_wrong, &dir.join("streams")).is_err());
    assert_eq!(clean_name("a/b: c."), "a_b_ c");
}

#[test]
fn a_file_that_is_not_there_is_an_error_and_not_a_wait() {
    let no = std::path::Path::new("/no/such/file.mkv");
    assert!(media::wave_and_sound(no, None, Some(48_000), |_| {}).is_err());
}

#[test]
#[ignore = "needs a long file: AAE_LONG_VIDEO=/path"]
fn how_long_a_video_takes_to_show() {
    let file = std::env::var("AAE_LONG_VIDEO").unwrap();
    let t = std::time::Instant::now();
    let read = media::wave_and_sound(std::path::Path::new(&file), None, Some(48_000), |_| {});
    assert!(read.is_ok());
    eprintln!("{file}: {:?}", t.elapsed());
}
