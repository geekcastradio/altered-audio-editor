// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native window's video timings go into Help > Show Log under the web interface's names.

#![cfg(feature = "video")]

use aae_native_ui::perf_log::PerfLog;
use aae_native_ui::video::Timing;

#[test]
fn a_picture_is_logged_under_the_web_names() {
    let mut log = PerfLog::new();
    log.set_active(true, 0.0);
    Timing {
        get_ms: 90.0,
        paint_ms: 2.0,
        took_ms: 95.0,
        budget_ms: 40.0,
        width: 640,
        height: 360,
    }
    .record(&mut log, 1_000.0);
    let text = log.lines(2_000.0).join("\n");
    for want in [
        "Video pictures: 1, average 95 ms",
        "over one frame: 1.",
        "640 x 360",
        "Drawing the video picture get (decode and transfer): 1 times",
        "Drawing the video paint: 1 times",
    ] {
        assert!(text.contains(want), "{want} not in:\n{text}");
    }
}
