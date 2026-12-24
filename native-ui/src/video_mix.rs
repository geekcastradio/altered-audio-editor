// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Mixdown Into Video: the session's sound from the video's first picture on, written as AAC and
//! put in a copy of the video. The picture is copied, not encoded again.

use crate::export::encode::{self, FormatKind, OutputFormat};
use std::path::Path;

const BLOCK: usize = 4096;

/// Why this cannot be done, before any file is made.
pub fn refuse(video: &Path, offset: f64, out: &Path) -> Option<&'static str> {
    if offset < 0.0 {
        Some("The session starts partway into the video. Move the video so its first picture plays at or after the start of the session, then try again.")
    } else if out == video {
        Some("Pick a new file name. The video cannot be replaced by its own copy.")
    } else {
        None
    }
}

/// Writes `out`, a copy of `video` whose sound is the mix of `sources` (placed at `rate`) from
/// `offset` seconds into the session. Returns the line for the status bar.
pub fn write(
    video: &Path,
    offset: f64,
    sources: &[crate::sound::Source],
    rate: u32,
    out: &Path,
) -> Result<String, String> {
    if let Some(why) = refuse(video, offset, out) {
        return Err(why.into());
    }
    let start = (offset * f64::from(rate)).round() as u64;
    let end = crate::sound::end_frame(sources);
    if end <= start {
        return Err("Nothing in the session plays after the video's first picture.".into());
    }
    let format = OutputFormat {
        kind: FormatKind::M4a,
        ..OutputFormat::default()
    }
    .resolve(rate, 2, 32)
    .map_err(|e| e.to_string())?;
    let stem = out
        .file_stem()
        .map_or_else(|| "video".into(), |s| s.to_string_lossy().into_owned());
    let temp = out.with_file_name(format!("{stem}.audio-tmp.m4a"));
    let made = (|| -> Result<(), String> {
        let mut writer =
            encode::Writer::create(&temp, &format, rate, 2).map_err(|e| e.to_string())?;
        let (mut mix, mut scratch) = (vec![0.0f32; BLOCK * 2], Vec::new());
        let mut at = start;
        while at < end {
            let frames = (end - at).min(BLOCK as u64) as usize;
            mix[..frames * 2].fill(0.0);
            crate::sound::mix_into(sources, at, &mut mix[..frames * 2], &mut scratch, false);
            writer
                .write(&mix[..frames * 2])
                .map_err(|e| e.to_string())?;
            at += frames as u64;
        }
        writer.finish().map_err(|e| e.to_string())?;
        crate::export::mp4mux::mux(video, &temp, out).map_err(|e| e.to_string())?;
        Ok(())
    })();
    let _ = std::fs::remove_file(&temp);
    made.map(|()| format!("Saved {}", out.display()))
}
