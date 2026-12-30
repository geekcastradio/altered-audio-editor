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
    // The file shows first. Its other streams are listed after it, with it still picked.
    let mut view = aae_native_ui::shell::View::empty();
    let path = std::path::Path::new(&file);
    assert!(!view.list_stream(path, wave.clone(), None, 48_000));
    assert!(view.files.is_empty(), "nothing is listed for a closed file");
    view.list_read(Some(path), main, None, 48_000);
    assert!(view.list_stream(path, wave, None, 48_000));
    assert_eq!((view.files.len(), view.selected_file), (2, Some(0)));
    std::fs::remove_dir_all(&dir).unwrap();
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
