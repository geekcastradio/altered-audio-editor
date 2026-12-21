// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The side panels with a session open: the Files panel's session row and the Voice Chain
//! panel's presets, track picker, 16 slots, level boxes and mix control. Measured from the web
//! interface's picture of the demo session (`multitrack-*.png`).

use crate::shell::{r, P};
use crate::theme::*;
use egui::{pos2, Align2, Color32, FontId, Pos2, Rect, Stroke};

/// The row for the open session in the Files panel.
pub(crate) fn files_session_row(p: &P, rect: Rect, name: &str) {
    let (x0, x1) = (rect.min.x, rect.max.x);
    let y = rect.min.y + 72.0;
    p.rect(r(x0, y, x1, y + 20.0), SURFACE_1);
    // The page icon.
    p.outline(r(x0 + 9.0, y + 5.0, x0 + 19.0, y + 15.0), TEXT_DIM);
    p.text(x0 + 24.0, y + 10.0, name, FONT_SIZE, VALUE);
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
pub(crate) fn voice_session(p: &P, rect: Rect, track: &str) {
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
    p.text(sel.min.x + 10.0, sel.center().y, track, FONT_SIZE, TEXT);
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

/// The Mixer tab of the Editor panel with three track strips and the Master strip. The
/// geometry is measured from the web picture of the demo session (`mixer-*.png`).
pub(crate) fn mixer(p: &P, rect: Rect, tracks: &[crate::multitrack::DemoTrack]) {
    let (x0, x1) = (rect.min.x, rect.max.x);
    p.rect(rect, SURFACE_0);
    p.rect(r(x0, rect.min.y, x1, rect.min.y + 24.0), SURFACE_0);
    let w1 = p.width("Editor - Untitled Session", FONT_SIZE);
    p.text(
        x0 + 5.0,
        rect.min.y + 12.0,
        "Editor - Untitled Session",
        FONT_SIZE,
        TEXT_DIM,
    );
    let mx = x0 + 5.0 + w1 + 10.0;
    let mw = p.width("Mixer", FONT_SIZE);
    p.text(mx, rect.min.y + 12.0, "Mixer", FONT_SIZE, TEXT);
    p.dots(mx + mw + 10.0, rect.min.y + 12.0, TEXT_DIM);
    p.rect(
        r(
            mx - 1.0,
            rect.min.y + 22.0,
            mx + mw + 14.0,
            rect.min.y + 24.0,
        ),
        ACCENT,
    );
    let top = rect.min.y + 28.0;
    let bottom = rect.max.y - 4.0 - 4.0;
    for (i, t) in tracks.iter().take(8).enumerate() {
        strip(
            p,
            x0 + 4.0 + i as f32 * 94.0,
            top,
            bottom,
            &t.name,
            false,
            Some(t),
        );
    }
    strip(p, x1 - 102.0, top, bottom, "Master", true, None);
}

/// Where the fader of a track sits for a volume: 0 dB is 120 px under the top of its slot and a
/// decibel is 10 px down to -12 dB, below that the rest of the slot is shared out to -60 dB.
fn fader_y(ft: f32, fb: f32, db: f32) -> f32 {
    let db = db.clamp(-60.0, 12.0);
    if db >= -12.0 {
        ft + 120.0 - 10.0 * db
    } else {
        let start = ft + 240.0;
        start + (-12.0 - db) / 48.0 * (fb - 10.0 - start)
    }
}

/// The volume a fader height stands for: the other way round from `fader_y`.
fn db_at(ft: f32, fb: f32, y: f32) -> f32 {
    let y = y.clamp(ft, fb - 10.0);
    if y <= ft + 240.0 {
        ((ft + 120.0 - y) / 10.0).clamp(-12.0, 12.0)
    } else {
        let start = ft + 240.0;
        -12.0 - (y - start) / (fb - 10.0 - start) * 48.0
    }
}

/// What a press on the Mixer landed on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MixerHit {
    /// A strip's button: the track, then 0 for M, 1 for S, 2 for R.
    Button(usize, usize),
    /// A strip's fader, with the volume the press points at.
    Fader(usize, f32),
}

/// What is under `at` on the Mixer tab of the Editor panel `rect`.
pub fn mixer_hit(rect: Rect, count: usize, at: Pos2) -> Option<MixerHit> {
    let top = rect.min.y + 28.0;
    let bottom = rect.max.y - 8.0;
    let ft = top + 122.0;
    let fb = bottom - 24.0;
    for i in 0..count.min(8) {
        let x = rect.min.x + 4.0 + i as f32 * 94.0;
        let by = (top + 99.0)..(top + 115.0);
        if by.contains(&at.y) {
            // M, S, MO, R: the third has no state yet.
            for (k, which) in [(0, Some(0)), (1, Some(1)), (3, Some(2))] {
                let bx = x + 6.0 + k as f32 * 23.5;
                if let Some(w) = which {
                    if (bx..bx + 20.0).contains(&at.x) {
                        return Some(MixerHit::Button(i, w));
                    }
                }
            }
        }
        if (x + 26.0..x + 58.0).contains(&at.x) && (ft..fb).contains(&at.y) {
            return Some(MixerHit::Fader(i, db_at(ft, fb, at.y - 5.0)));
        }
    }
    None
}

/// The volume for a pointer height while a fader of the Mixer is dragged.
pub fn mixer_drag_db(rect: Rect, at: Pos2) -> f32 {
    let top = rect.min.y + 28.0;
    let ft = top + 122.0;
    let fb = rect.max.y - 8.0 - 24.0;
    db_at(ft, fb, at.y - 5.0)
}

fn strip(
    p: &P,
    x: f32,
    top: f32,
    bottom: f32,
    name: &str,
    master: bool,
    track: Option<&crate::multitrack::DemoTrack>,
) {
    let card = r(x, top, x + 92.0, bottom);
    p.rect(card, SURFACE_1);
    p.outline(card, BORDER);
    p.text_center(x + 46.0, top + 15.0, name, FONT_SIZE_SMALL, TEXT);
    let sel = r(x + 6.0, top + 31.0, x + 88.0, top + 47.0);
    p.rect(
        sel,
        if master {
            SURFACE_3
        } else {
            Color32::from_rgb(0x6b, 0x6b, 0x6b)
        },
    );
    p.outline(
        sel,
        if master {
            BORDER_STRONG
        } else {
            Color32::from_rgb(0x85, 0x85, 0x85)
        },
    );
    if master {
        p.text_center(sel.center().x, sel.center().y, "MONO", 9.0, TEXT_DIM);
    } else {
        p.text(sel.min.x + 6.0, sel.center().y, "To Master", 9.0, TEXT);
        p.chevron(sel.max.x - 8.0, sel.center().y, TEXT);
        p.text(x + 6.0, top + 57.0, "No buses yet", 9.0, TEXT_DIM);
        p.hline(top + 76.0, x + 10.0, x + 82.0, BORDER_STRONG);
        p.p.circle_filled(pos2(x + 50.0, top + 77.0), 3.5, ACCENT);
        p.text_center(x + 50.0, top + 86.0, "C", 9.0, TEXT_DIM);
        for (k, l) in ["M", "S", "MO", "R"].iter().enumerate() {
            let bx = x + 6.0 + k as f32 * 23.5;
            let on = track.is_some_and(|t| match k {
                0 => t.muted,
                1 => t.solo,
                3 => t.armed,
                _ => false,
            });
            let kind = [0, 1, 9, 2][k];
            crate::multitrack::toggle(
                p,
                bx,
                top + 99.0,
                if k == 2 { 22.0 } else { 20.0 },
                16.0,
                l,
                kind,
                on,
            );
        }
    }
    // Fader and meter.
    let ft = top + 122.0;
    let fb = bottom - 24.0;
    let (fx, mx0) = if master {
        (x + 42.0, x + 56.0)
    } else {
        (x + 42.0, x + 59.0)
    };
    p.rect(
        r(fx - 3.0, ft, fx + 4.0, fb),
        Color32::from_rgb(0x1f, 0x1f, 0x23),
    );
    p.rect(
        r(mx0, ft, mx0 + 5.0, fb),
        Color32::from_rgb(0x1f, 0x1f, 0x23),
    );
    p.rect(
        r(mx0 + 6.0, ft, mx0 + 11.0, fb),
        Color32::from_rgb(0x1f, 0x1f, 0x23),
    );
    let hy = if master {
        top + 183.0
    } else {
        fader_y(ft, fb, track.map_or(0.0, |t| t.volume_db)) - 5.0
    };
    let h = r(fx - 12.0, hy, fx + 10.0, hy + 10.0);
    p.rect(h, Color32::from_rgb(0x35, 0x35, 0x3c));
    p.outline(h, BORDER_STRONG);
    p.hline(
        hy + 5.0,
        fx - 6.0,
        fx + 4.0,
        Color32::from_rgb(0xa6, 0xa6, 0xae),
    );
    p.p.text(
        pos2(x + 46.0, bottom - 12.0),
        Align2::CENTER_CENTER,
        crate::multitrack::volume_text(track.map_or(0.0, |t| t.volume_db)),
        FontId::new(10.0, egui::FontFamily::Monospace),
        VALUE,
    );
    if master {
        for (l, dy) in [
            ("+12", 54.0),
            ("+6", 121.0),
            ("0", 188.0),
            ("-6", 256.0),
            ("-12", 323.0),
            ("-24", 457.0),
            ("-48", 572.0),
        ] {
            p.text_center(x + 27.0, top + dy, l, 8.0, TEXT_FAINT);
        }
    }
}
