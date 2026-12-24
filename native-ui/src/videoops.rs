// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The session's reference video in the native window: attaching it, where it starts, and what
//! time of it plays at the playhead. The rules are the web interface's (`src/app/video.ts`).

use crate::multitrack::SessionVideo;
use crate::shell::{Scene, View};
use egui::{pos2, Rect};
use std::path::PathBuf;

/// The prompt that asks where the video starts.
pub const STARTS_PROMPT: &str = "prompt:video-starts";
/// The menu row that writes the session's sound into a copy of the video.
pub const MIXDOWN: &str = "File > Export > Mixdown Into Video...";

/// The time in the video that plays at `at` seconds of the session, or `None` before the video
/// has started and after it has ended (show black, not a stale picture).
pub fn video_time(at: f64, offset: f64, duration: f64) -> Option<f64> {
    let t = at - offset;
    if !t.is_finite() || t < 0.0 || (duration > 0.0 && t > duration) {
        return None;
    }
    Some(t)
}

/// Why there is no picture at `at`, or `None` when the video is showing.
pub fn waiting(at: f64, offset: f64, duration: f64) -> Option<&'static str> {
    if video_time(at, offset, duration).is_some() {
        None
    } else if at < offset {
        Some("The video starts later than the playhead.")
    } else {
        Some("The playhead is past the end of the video.")
    }
}

/// Hours:minutes:seconds:frames, the way picture editors read time.
pub fn timecode(seconds: f64, fps: f64) -> String {
    let rate = if fps > 0.0 { fps } else { 25.0 };
    let whole = (seconds * rate).round().max(0.0) as u64;
    let base = (rate.round() as u64).max(1);
    let secs = whole / base;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        whole % base
    )
}

/// Open (or Change), Starts At and Remove, along the bottom of the Video tab.
pub fn buttons(panel: Rect) -> [Rect; 3] {
    let y = panel.max.y - 26.0;
    let wide = (panel.width() - 16.0) / 3.0;
    [0.0, 1.0, 2.0].map(|i| {
        let x = panel.min.x + 6.0 + i * (wide + 2.0);
        Rect::from_min_max(pos2(x, y), pos2(x + wide, y + 20.0))
    })
}

impl View {
    /// Makes `path` the session's video, as one undo step. The same video again changes nothing.
    pub fn set_video(&mut self, path: PathBuf) -> bool {
        if self.scene != Scene::Multitrack
            || self.master.video.as_ref().is_some_and(|v| v.path == path)
        {
            return false;
        }
        self.change_video("Open Video", Some(SessionVideo { path, offset: 0.0 }));
        true
    }

    pub(crate) fn change_video(&mut self, label: &'static str, after: Option<SessionVideo>) {
        let before = self.master.video.clone();
        if before == after {
            return;
        }
        self.edit(crate::edits::Edit::Video {
            before,
            after,
            label,
        });
    }

    /// A button of the Video tab.
    pub fn video_button(&mut self, which: usize) {
        if self.scene != Scene::Multitrack {
            self.chosen = Some("Open a session in the Multitrack editor to set its video".into());
            return;
        }
        match which {
            0 => self.want_video_file = true,
            1 => {
                if let Some(v) = &self.master.video {
                    let now = format!("{}", v.offset);
                    self.ask_text(
                        STARTS_PROMPT,
                        "Video Starts At",
                        "Seconds into the session",
                        "Set",
                        now,
                    );
                }
            }
            _ => self.change_video("Remove Video", None),
        }
    }

    /// What was typed in the Starts At box. Words that are not a number change nothing.
    pub fn set_video_start(&mut self, text: &str) {
        let Some(mut v) = self.master.video.clone() else {
            return;
        };
        match text.trim().parse::<f64>() {
            Ok(offset) if offset.is_finite() => {
                v.offset = offset;
                self.change_video("Move Video", Some(v));
            }
            _ => self.chosen = Some("Type the start as a number of seconds".into()),
        }
    }
}
