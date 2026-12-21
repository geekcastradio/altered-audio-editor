// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The side panels with a session open: the Files panel's session row and the Voice Chain
//! panel's presets, track picker, 16 slots, level boxes and mix control. Measured from the web
//! interface's picture of the demo session (`multitrack-*.png`).

use crate::shell::{r, P};
use crate::theme::*;
use egui::{pos2, Align2, Color32, FontId, Rect, Stroke};

/// The row for the open session in the Files panel.
pub(crate) fn files_session_row(p: &P, rect: Rect) {
    let (x0, x1) = (rect.min.x, rect.max.x);
    let y = rect.min.y + 72.0;
    p.rect(r(x0, y, x1, y + 20.0), SURFACE_1);
    // The page icon.
    p.outline(r(x0 + 9.0, y + 5.0, x0 + 19.0, y + 15.0), TEXT_DIM);
    p.text(x0 + 24.0, y + 10.0, "Untitled Session", FONT_SIZE, VALUE);
    p.p.circle_filled(
        pos2(x0 + 211.0, y + 10.0),
        3.0,
        Color32::from_rgb(0x3d, 0x8f, 0x6a),
    );
    p.text(x0 + 220.0, y + 10.0, "Session", FONT_SIZE_SMALL, TEXT);
}

fn level_box(p: &P, x0: f32, y: f32, label: &str) {
    p.text(x0 + 10.0, y + 9.0, label, FONT_SIZE_SMALL, TEXT_DIM);
    p.p.circle_stroke(
        pos2(x0 + 70.0, y + 9.0),
        7.0,
        Stroke::new(1.5, Color32::from_rgb(0x6d, 0x6d, 0x71)),
    );
    let b = r(x0 + 84.0, y, x0 + 139.0, y + 19.0);
    p.rect(b, Color32::from_rgb(0x1a, 0x1a, 0x1e));
    p.outline(b, BORDER_STRONG);
    p.text_center(b.center().x, b.center().y, "0.0 dB", FONT_SIZE_SMALL, VALUE);
    let m = r(x0 + 143.0, y + 2.0, x0 + 257.0, y + 17.0);
    p.rect(m, Color32::from_rgb(0x1f, 0x1f, 0x23));
}

/// The Voice Chain panel's body with a track chosen.
pub(crate) fn voice_session(p: &P, rect: Rect) {
    let x0 = rect.min.x;
    let top = rect.min.y;
    // Presets row.
    p.text(x0 + 10.0, top + 75.0, "Presets:", FONT_SIZE_SMALL, TEXT_DIM);
    let dd = r(x0 + 56.0, top + 65.0, x0 + 175.0, top + 86.0);
    p.rect(dd, SURFACE_1);
    p.outline(dd, BORDER_STRONG);
    p.text(
        dd.min.x + 7.0,
        dd.center().y,
        "(Choose a preset)",
        FONT_SIZE_SMALL,
        TEXT,
    );
    // Track picker.
    p.text(x0 + 10.0, top + 101.0, "Track", FONT_SIZE_SMALL, TEXT_DIM);
    let sel = r(x0 + 39.0, top + 90.0, x0 + 259.0, top + 112.0);
    p.rect(sel, Color32::from_rgb(0x1f, 0x1f, 0x23));
    p.outline(sel, BORDER_STRONG);
    p.text(sel.min.x + 10.0, sel.center().y, "Host", FONT_SIZE, TEXT);
    // The slots.
    let list = r(x0 + 10.0, top + 122.0, x0 + 259.0, top + 280.0);
    p.rect(list, Color32::from_rgb(0x1f, 0x1f, 0x23));
    for i in 0..7 {
        let y = list.min.y + 1.0 + i as f32 * 24.0;
        if y + 1.0 > list.max.y {
            break;
        }
        if i > 0 {
            p.hline(y - 1.0, list.min.x, list.max.x, BORDER);
        }
        p.text_center(
            x0 + 21.0,
            y + 12.0,
            &format!("{}", i + 1),
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
        p.vline(x0 + 32.0, y, y + 23.0, BORDER);
        p.text_center(list.max.x - 10.0, y + 12.0, "▸", 10.0, TEXT_DIM);
    }
    p.outline(list, BORDER_STRONG);
    // Level boxes.
    p.hline(top + 287.0, rect.min.x, rect.max.x, BORDER);
    level_box(p, x0, top + 293.0, "Input:");
    level_box(p, x0, top + 316.0, "Output:");
    p.text(x0 + 90.0, top + 343.0, "dB", FONT_SIZE_SMALL, TEXT_DIM);
    for (v, x) in [
        ("-48", 168.0),
        ("-36", 190.0),
        ("-24", 208.0),
        ("-12", 230.0),
        ("0", 257.0),
    ] {
        p.text_center(x0 + x, top + 345.0, v, 9.0, TEXT_FAINT);
    }
    // Mix.
    p.text(x0 + 10.0, top + 365.0, "Mix:", FONT_SIZE_SMALL, TEXT_DIM);
    p.text(x0 + 60.0, top + 365.0, "Dry", FONT_SIZE_SMALL, TEXT_FAINT);
    p.hline(top + 365.0, x0 + 80.0, x0 + 175.0, BORDER_STRONG);
    p.p.circle_filled(
        pos2(x0 + 175.0, top + 365.0),
        5.0,
        Color32::from_rgb(0xb4, 0xb4, 0xbc),
    );
    p.text(x0 + 184.0, top + 365.0, "Wet", FONT_SIZE_SMALL, TEXT_FAINT);
    let pct = r(x0 + 208.0, top + 355.0, x0 + 259.0, top + 375.0);
    p.rect(pct, Color32::from_rgb(0x1a, 0x1a, 0x1e));
    p.outline(pct, BORDER_STRONG);
    p.p.text(
        pct.center(),
        Align2::CENTER_CENTER,
        "100 %",
        FontId::proportional(FONT_SIZE_SMALL),
        VALUE,
    );
    // The four buttons along the bottom.
    for (k, on) in [true, true, false, false].iter().enumerate() {
        let b = r(
            x0 + 12.0 + k as f32 * 28.0,
            top + 382.0,
            x0 + 32.0 + k as f32 * 28.0,
            top + 400.0,
        );
        p.outline(b, if *on { ACCENT } else { BORDER });
    }
}
