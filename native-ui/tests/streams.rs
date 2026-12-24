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
    std::fs::remove_dir_all(&dir).unwrap();
}
