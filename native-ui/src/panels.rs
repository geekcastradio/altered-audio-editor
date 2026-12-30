// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The side panels with a session open: the Files panel's session row and the Voice Chain
//! panel's presets, track picker, 16 slots, level boxes and mix control. Measured from the web
//! interface's picture of the demo session (`multitrack-*.png`).

use crate::shell::{r, P};
use crate::theme::*;
use egui::{pos2, Color32, Rect};

/// The Files panel's row for a file open in the Waveform editor: a note mark, its name, and "New".
pub(crate) fn files_wave_row(p: &P, rect: Rect, name: &str) {
    let (x0, x1) = (rect.min.x, rect.max.x);
    let y = rect.min.y + 72.0;
    p.rect(r(x0, y, x1, y + 20.0), SURFACE_1);
    p.text(x0 + 8.0, y + 10.0, "\u{266a}", FONT_SIZE, VALUE);
    p.text(x0 + 19.0, y + 10.0, name, FONT_SIZE, VALUE);
    p.p.circle_filled(
        pos2(x0 + 211.0, y + 10.0),
        3.0,
        Color32::from_rgb(0x3d, 0x8f, 0x6a),
    );
    p.text(x0 + 220.0, y + 10.0, "New", FONT_SIZE_SMALL, TEXT);
}

/// A file of the list, `top` under the panel's. One that was never saved has a note mark and says
/// so, with its name lit while it is the one in the Waveform editor. The selected ones are lit. An
/// audio stream listed `under` its file has only its own name.
pub(crate) fn files_list_row(
    p: &P,
    (rect, split): (Rect, f32),
    top: f32,
    file: &crate::shell::FileRow,
    selected: bool,
    open: bool,
    (read, under): (Option<u32>, bool),
) {
    let bad = file.error.is_some();
    let new = file.path.is_none() && file.stream.is_none() && !bad;
    let (x0, x1) = (rect.min.x, rect.max.x);
    let y = rect.min.y + top;
    if y > rect.max.y - 46.0 || y + 20.0 < rect.min.y + 72.0 {
        return;
    }
    let seen = p.p.with_clip_rect(
        p.p.clip_rect()
            .intersect(crate::shell::View::files_box(rect)),
    );
    let p = &P { p: &seen };
    p.rect(
        r(x0, y, x1, y + 20.0),
        if selected { ACCENT_DIM } else { SURFACE_1 },
    );
    p.hline(y + 19.0, x0, x1, SURFACE_0);
    let ground = p;
    let held =
        p.p.with_clip_rect(p.p.clip_rect().intersect(r(x0, y, split - 3.0, y + 20.0)));
    let p = &P { p: &held };
    if new {
        p.text(x0 + 6.0, y + 10.0, "\u{266a}", FONT_SIZE, TEXT_DIM);
        if open {
            p.strong(x0 + 18.0, y + 10.0, &file.name, FONT_SIZE, ACCENT);
        } else {
            p.text(x0 + 18.0, y + 10.0, &file.name, FONT_SIZE, TEXT_DIM);
        }
    } else if let Some(s) = file.stream.as_ref().filter(|_| under) {
        // An elbow from the file above.
        p.vline(x0 + 16.0, y + 3.0, y + 11.0, TEXT_FAINT);
        p.hline(y + 10.0, x0 + 16.0, x0 + 24.0, TEXT_FAINT);
        p.text(x0 + 30.0, y + 10.0, &s.label, FONT_SIZE, TEXT);
    } else {
        p.text(x0 + 6.0, y + 10.0, &file.name, FONT_SIZE, TEXT);
    }
    let p = ground;
    p.p.circle_filled(
        pos2(split + 11.0, y + 10.0),
        3.0,
        if bad {
            DANGER
        } else {
            Color32::from_rgb(0x3d, 0x8f, 0x6a)
        },
    );
    p.text(
        split + 20.0,
        y + 10.0,
        &match (bad, new, read) {
            (true, ..) => "Error".to_string(),
            (_, true, _) => "New".to_string(),
            (_, _, Some(n)) if n > 0 => format!("{n}%"),
            _ if file.stream.is_some() => "Ready".to_string(),
            _ if file.wave.is_stand_in() => "Reading".to_string(),
            _ => "Ready".to_string(),
        },
        FONT_SIZE_SMALL,
        match (bad, selected) {
            (true, true) => Color32::from_rgb(0xff, 0xd0, 0xcc),
            (true, _) => DANGER,
            _ => TEXT,
        },
    );
}
