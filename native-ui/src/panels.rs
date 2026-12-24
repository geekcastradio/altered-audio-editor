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

fn level_box(p: &P, x0: f32, y: f32, label: &str, db: f32, typing: Option<&str>) {
    p.text(x0 + 10.0, y + 9.0, label, FONT_SIZE_SMALL, TEXT_DIM);
    p.p.circle_stroke(
        pos2(x0 + 70.0, y + 9.0),
        7.0,
        Stroke::new(1.5, Color32::from_rgb(0x6d, 0x6d, 0x71)),
    );
    let b = r(x0 + 84.0, y, x0 + 139.0, y + 19.0);
    p.rect(b, Color32::from_rgb(0x1a, 0x1a, 0x1e));
    p.outline(
        b,
        if typing.is_some() {
            TEXT
        } else {
            BORDER_STRONG
        },
    );
    let shown = match typing {
        Some(t) => format!("{t}|"),
        None => format!("{db:.1} dB"),
    };
    p.text_center(b.center().x, b.center().y, &shown, FONT_SIZE_SMALL, VALUE);
    let m = r(x0 + 143.0, y + 2.0, x0 + 257.0, y + 17.0);
    p.rect(m, Color32::from_rgb(0x1f, 0x1f, 0x23));
}

/// The four buttons along the bottom of the Voice Chain panel: all effects, the level
/// controls, before or after the fader, and pre-render.
fn chain_footer(p: &P, x0: f32, top: f32) {
    let icons = ["vc8", "vc9", "vc10", "vc11"];
    for (k, (name, on)) in icons.iter().zip([true, true, false, false]).enumerate() {
        let b = r(
            x0 + 12.0 + k as f32 * 28.0,
            top + 382.0,
            x0 + 32.0 + k as f32 * 28.0,
            top + 400.0,
        );
        p.outline(b, if on { ACCENT } else { BORDER });
        let ink = if on { ACCENT } else { TEXT_FAINT };
        crate::icons::draw(p, name, b.center().x, b.center().y, 12.0, ink);
    }
}

/// The little save (a tray with an arrow down into it) and delete (a bin) buttons beside the Presets box.
fn preset_icon(p: &P, b: Rect, bin: bool, on: bool) {
    let ink = if on { TEXT_DIM } else { TEXT_FAINT };
    let (cx, cy) = (b.center().x, b.center().y);
    let s = Stroke::new(1.3, ink);
    if bin {
        // Lid, handle and the bin.
        p.p.line_segment([pos2(cx - 5.0, cy - 4.0), pos2(cx + 5.0, cy - 4.0)], s);
        p.p.line_segment([pos2(cx - 1.5, cy - 6.0), pos2(cx + 1.5, cy - 6.0)], s);
        p.p.line_segment([pos2(cx - 4.0, cy - 4.0), pos2(cx - 3.0, cy + 6.0)], s);
        p.p.line_segment([pos2(cx + 4.0, cy - 4.0), pos2(cx + 3.0, cy + 6.0)], s);
        p.p.line_segment([pos2(cx - 3.0, cy + 6.0), pos2(cx + 3.0, cy + 6.0)], s);
    } else {
        // An arrow down into a tray.
        p.p.line_segment([pos2(cx, cy - 6.0), pos2(cx, cy + 2.0)], s);
        p.p.line_segment([pos2(cx - 3.5, cy - 1.5), pos2(cx, cy + 2.0)], s);
        p.p.line_segment([pos2(cx + 3.5, cy - 1.5), pos2(cx, cy + 2.0)], s);
        p.p.line_segment([pos2(cx - 5.0, cy + 3.0), pos2(cx - 5.0, cy + 6.0)], s);
        p.p.line_segment([pos2(cx - 5.0, cy + 6.0), pos2(cx + 5.0, cy + 6.0)], s);
        p.p.line_segment([pos2(cx + 5.0, cy + 6.0), pos2(cx + 5.0, cy + 3.0)], s);
    }
}

/// The Voice Chain panel's body with a track chosen.
#[allow(clippy::too_many_arguments)]
pub(crate) fn voice_session(
    p: &P,
    rect: Rect,
    track: &str,
    chain: &[crate::multitrack::Slot],
    selected: Option<usize>,
    levels: crate::multitrack::Levels,
    preset: Option<&str>,
    typing: Option<(bool, &str)>,
    icons: (bool, bool),
) {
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
        preset.unwrap_or("(Choose a preset)"),
        FONT_SIZE_SMALL,
        TEXT,
    );
    // Save the chain as a preset, and delete the preset shown (when it is the person's own).
    preset_icon(
        p,
        r(x0 + 183.0, top + 66.0, x0 + 203.0, top + 85.0),
        false,
        icons.0,
    );
    preset_icon(
        p,
        r(x0 + 207.0, top + 66.0, x0 + 227.0, top + 85.0),
        true,
        icons.1,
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
        if let Some(slot) = chain.get(i) {
            if selected == Some(i) {
                p.rect(r(x0 + 33.0, y, list.max.x - 1.0, y + 23.0), ACCENT_DIM);
            }
            let ink = if slot.enabled { TEXT } else { TEXT_FAINT };
            p.text(
                x0 + 40.0,
                y + 12.0,
                &slot_label(&slot.effect),
                FONT_SIZE_SMALL,
                ink,
            );
            if !slot.enabled {
                p.text(
                    list.max.x - 52.0,
                    y + 12.0,
                    "off",
                    FONT_SIZE_SMALL,
                    TEXT_FAINT,
                );
            }
        }
        p.text_center(list.max.x - 10.0, y + 12.0, "▸", 10.0, TEXT_DIM);
    }
    p.outline(list, BORDER_STRONG);
    // Level boxes.
    p.hline(top + 287.0, rect.min.x, rect.max.x, BORDER);
    level_box(
        p,
        x0,
        top + 293.0,
        "Input:",
        levels.input_db,
        typing.filter(|t| t.0).map(|t| t.1),
    );
    level_box(
        p,
        x0,
        top + 316.0,
        "Output:",
        levels.output_db,
        typing.filter(|t| !t.0).map(|t| t.1),
    );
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
        pos2(x0 + 80.0 + 95.0 * levels.mix.clamp(0.0, 1.0), top + 365.0),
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
        format!("{:.0} %", levels.mix * 100.0),
        FontId::proportional(FONT_SIZE_SMALL),
        VALUE,
    );
    chain_footer(p, x0, top);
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
    /// The name area of a track's strip: picks the track for the Voice Chain panel.
    Pick(usize),
    /// The name area of the Master strip.
    Master,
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
            // M, S, MO, R.
            for (k, which) in [(0, Some(0)), (1, Some(1)), (2, Some(3)), (3, Some(2))] {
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
        if (x..x + 92.0).contains(&at.x) && (top..top + 60.0).contains(&at.y) {
            return Some(MixerHit::Pick(i));
        }
    }
    let mx = rect.max.x - 102.0;
    if (mx..mx + 92.0).contains(&at.x) && (top..top + 60.0).contains(&at.y) {
        return Some(MixerHit::Master);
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
        p.p.circle_filled(
            pos2(x + 46.0 + 0.36 * track.map_or(0.0, |t| t.pan), top + 77.0),
            3.5,
            ACCENT,
        );
        p.text_center(
            x + 50.0,
            top + 86.0,
            &crate::dials::pan_text(track.map_or(0.0, |t| t.pan)),
            9.0,
            TEXT_DIM,
        );
        for (k, l) in ["M", "S", "MO", "R"].iter().enumerate() {
            let bx = x + 6.0 + k as f32 * 23.5;
            let on = track.is_some_and(|t| match k {
                0 => t.muted,
                1 => t.solo,
                2 => t.mono,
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

/// The Voice Chain panel's body for a file in the Waveform editor: a preview chain, not a track's.
pub(crate) fn voice_wave(p: &P, rect: Rect, selection: bool) {
    let x0 = rect.min.x;
    let top = rect.min.y;
    p.text(x0 + 10.0, top + 42.0, "Presets:", FONT_SIZE_SMALL, TEXT_DIM);
    let dd = r(x0 + 56.0, top + 32.0, x0 + 175.0, top + 53.0);
    p.rect(dd, SURFACE_1);
    p.outline(dd, BORDER_STRONG);
    p.text(
        dd.min.x + 7.0,
        dd.center().y,
        "(Choose a preset)",
        FONT_SIZE_SMALL,
        TEXT,
    );
    p.text(
        x0 + 10.0,
        top + 65.0,
        "Preview on the open file",
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
    let list = r(x0 + 10.0, top + 83.0, x0 + 259.0, top + 197.0);
    p.rect(list, Color32::from_rgb(0x1f, 0x1f, 0x23));
    for i in 0..5 {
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
        p.text_center(list.max.x - 10.0, y + 12.0, "\u{25b8}", 10.0, TEXT_DIM);
    }
    p.outline(list, BORDER_STRONG);
    p.hline(top + 204.0, rect.min.x, rect.max.x, BORDER);
    level_box(p, x0, top + 209.0, "Input:", 0.0, None);
    level_box(p, x0, top + 231.0, "Output:", 0.0, None);
    p.text(x0 + 90.0, top + 262.0, "dB", FONT_SIZE_SMALL, TEXT_DIM);
    for (v, x) in [
        ("-48", 160.0),
        ("-36", 182.0),
        ("-24", 207.0),
        ("-12", 230.0),
        ("0", 257.0),
    ] {
        p.text_center(x0 + x, top + 263.0, v, 9.0, TEXT_FAINT);
    }
    p.text(x0 + 10.0, top + 282.0, "Mix:", FONT_SIZE_SMALL, TEXT_DIM);
    p.text(x0 + 60.0, top + 282.0, "Dry", FONT_SIZE_SMALL, TEXT_FAINT);
    p.hline(top + 282.0, x0 + 80.0, x0 + 175.0, BORDER_STRONG);
    p.p.circle_filled(
        pos2(x0 + 175.0, top + 282.0),
        5.0,
        Color32::from_rgb(0xb4, 0xb4, 0xbc),
    );
    p.text(x0 + 184.0, top + 282.0, "Wet", FONT_SIZE_SMALL, TEXT_FAINT);
    let pct = r(x0 + 208.0, top + 272.0, x0 + 259.0, top + 292.0);
    p.rect(pct, Color32::from_rgb(0x1a, 0x1a, 0x1e));
    p.outline(pct, BORDER_STRONG);
    p.p.text(
        pct.center(),
        Align2::CENTER_CENTER,
        "100 %",
        FontId::proportional(FONT_SIZE_SMALL),
        VALUE,
    );
    for (k, line) in [
        "You hear this chain when you play the file. The file",
        "changes only when you apply it, and Undo takes it",
        "back.",
    ]
    .iter()
    .enumerate()
    {
        p.text(
            x0 + 10.0,
            top + 307.0 + k as f32 * 17.0,
            line,
            FONT_SIZE_SMALL,
            TEXT_FAINT,
        );
    }
    let apply = r(x0 + 10.0, top + 354.0, x0 + 115.0, top + 375.0);
    p.rect(apply, Color32::from_rgb(0x32, 0x63, 0x88));
    p.text_center(
        apply.center().x,
        apply.center().y,
        if selection {
            "Apply to Selection"
        } else {
            "Apply to Whole File"
        },
        FONT_SIZE_SMALL,
        Color32::from_rgb(0xc4, 0xd4, 0xe2),
    );
    let clear = r(x0 + 119.0, top + 354.0, x0 + 198.0, top + 375.0);
    p.rect(clear, Color32::from_rgb(0x24, 0x24, 0x29));
    p.outline(clear, BORDER);
    p.text_center(
        clear.center().x,
        clear.center().y,
        "Clear Preview",
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
    chain_footer(p, x0, top);
}

/// The four strength groups of the Audio FX panel for a file in the Waveform editor.
pub const FX_GROUPS: [&str; 4] = ["Restoration", "Level", "Clarity", "Polish"];
const FX_STEPS: [&str; 4] = ["Off", "Light", "Medium", "Strong"];

/// The strength chosen in each group (an index into Off, Light, Medium, Strong) and Auto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FxState {
    pub strength: [usize; 4],
    pub auto: bool,
}

impl Default for FxState {
    fn default() -> Self {
        FxState {
            strength: [0; 4],
            auto: true,
        }
    }
}

/// What a press on the Audio FX panel landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxHit {
    /// A segment: the group, then the step.
    Segment(usize, usize),
    Auto,
}

fn fx_segment(rect: Rect, group: usize, step: usize) -> Rect {
    let y = rect.min.y + 94.0 + group as f32 * 49.0;
    let x = rect.min.x + 9.0 + step as f32 * 62.0;
    r(x, y, x + 62.0, y + 20.0)
}

/// What is under `at` in the Audio FX panel `rect`.
pub fn fx_hit(rect: Rect, at: Pos2) -> Option<FxHit> {
    for g in 0..4 {
        for s in 0..4 {
            if fx_segment(rect, g, s).contains(at) {
                return Some(FxHit::Segment(g, s));
            }
        }
    }
    let auto = r(
        rect.min.x + 10.0,
        rect.min.y + 316.0,
        rect.min.x + 60.0,
        rect.min.y + 336.0,
    );
    auto.contains(at).then_some(FxHit::Auto)
}

/// The Audio FX panel for a file in the Waveform editor (the sound type, then four strengths).
pub(crate) fn fx_wave(p: &P, rect: Rect, fx: &FxState) {
    let x0 = rect.min.x;
    p.text(x0 + 8.0, rect.min.y + 41.0, "DIALOGUE", 10.0, TEXT_FAINT);
    p.text_family(
        x0 + 8.0,
        rect.min.y + 55.0,
        "the open file (preview)",
        FONT_SIZE,
        TEXT,
        true,
    );
    for (g, name) in FX_GROUPS.iter().enumerate() {
        let y = rect.min.y + 82.0 + g as f32 * 49.0;
        p.text_family(x0 + 8.0, y, name, FONT_SIZE, TEXT, true);
        for (s, label) in FX_STEPS.iter().enumerate() {
            let b = fx_segment(rect, g, s);
            let on = fx.strength[g] == s;
            p.rect(b, if on { ACCENT } else { SURFACE_2 });
            p.outline(b, BORDER);
            p.text_center(
                b.center().x,
                b.center().y,
                label,
                FONT_SIZE,
                if on { Color32::WHITE } else { TEXT },
            );
        }
    }
    // Auto, and the Remove button (off until something is set).
    let cb = r(x0 + 12.0, rect.min.y + 316.0, x0 + 26.0, rect.min.y + 330.0);
    p.rect(
        cb,
        if fx.auto {
            Color32::from_rgb(0x99, 0xc8, 0xff)
        } else {
            SURFACE_0
        },
    );
    p.outline(cb, BORDER_STRONG);
    if fx.auto {
        p.p.line_segment(
            [
                pos2(cb.min.x + 3.0, cb.center().y),
                pos2(cb.min.x + 6.0, cb.max.y - 3.5),
            ],
            Stroke::new(1.8, Color32::from_rgb(0x1a, 0x1a, 0x1e)),
        );
        p.p.line_segment(
            [
                pos2(cb.min.x + 6.0, cb.max.y - 3.5),
                pos2(cb.max.x - 3.0, cb.min.y + 3.0),
            ],
            Stroke::new(1.8, Color32::from_rgb(0x1a, 0x1a, 0x1e)),
        );
    }
    p.text(x0 + 32.0, cb.center().y, "Auto", FONT_SIZE, TEXT_DIM);
    let rm = r(
        x0 + 59.0,
        rect.min.y + 315.0,
        x0 + 126.0,
        rect.min.y + 335.0,
    );
    p.rect(rm, SURFACE_1);
    p.outline(rm, BORDER);
    p.text_center(
        rm.center().x,
        rm.center().y,
        "Remove",
        FONT_SIZE,
        TEXT_FAINT,
    );
}

/// A row of the Files panel for an audio file that was added: a note mark and its name, and its
/// state. The one selected is lit.
pub(crate) fn files_list_row(p: &P, rect: Rect, i: usize, name: &str, selected: bool, open: bool) {
    let (x0, x1) = (rect.min.x, rect.max.x);
    let y = rect.min.y + 92.0 + i as f32 * 20.0;
    if y + 20.0 > rect.max.y - 46.0 {
        return;
    }
    p.rect(
        r(x0, y, x1, y + 20.0),
        if selected { SURFACE_3 } else { SURFACE_1 },
    );
    let ink = if open { VALUE } else { TEXT };
    p.text(x0 + 8.0, y + 10.0, "\u{266a}", FONT_SIZE, ink);
    p.text(x0 + 19.0, y + 10.0, name, FONT_SIZE, ink);
    p.p.circle_filled(
        pos2(x0 + 211.0, y + 10.0),
        3.0,
        Color32::from_rgb(0x3d, 0x8f, 0x6a),
    );
    p.text(
        x0 + 220.0,
        y + 10.0,
        if open { "New" } else { "Ready" },
        FONT_SIZE_SMALL,
        TEXT,
    );
}

/// The History panel: the base state and every edit, the current one lit, the undone ones dim.
pub(crate) fn history(p: &P, rect: Rect, snap: &crate::undo_history::Snapshot) {
    let top = rect.min.y + 24.0 + 4.0;
    let bar = r(rect.min.x, rect.max.y - 22.0, rect.max.x, rect.max.y);
    let label = |i: usize| -> &str {
        if i == 0 {
            &snap.base_label
        } else {
            &snap.entries[i - 1].label
        }
    };
    for i in 0..=snap.entries.len() {
        let y = top + i as f32 * 22.0;
        if y + 22.0 > bar.min.y {
            break;
        }
        let row = r(rect.min.x, y, rect.max.x, y + 22.0);
        let (ink, italic) = if i == snap.position {
            p.rect(row, ACCENT_DIM);
            (Color32::WHITE, false)
        } else if i > snap.position {
            (TEXT_FAINT, true)
        } else {
            (TEXT, false)
        };
        let _ = italic;
        p.text(rect.min.x + 12.0, y + 11.0, label(i), FONT_SIZE, ink);
    }
    p.rect(bar, SURFACE_2);
    p.hline(bar.min.y, bar.min.x, bar.max.x, BORDER);
    p.text(
        rect.min.x + 12.0,
        bar.center().y,
        &format!(
            "{} {}",
            snap.entries.len(),
            if snap.entries.len() == 1 {
                "Undo"
            } else {
                "Undos"
            }
        ),
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
}

/// The name an effect is shown by in a slot: the app's own name for it, or its id when the build
/// has no effect list.
pub(crate) fn slot_label(effect: &str) -> String {
    #[cfg(all(feature = "media", not(test)))]
    if let Some(n) = crate::chain::effect_name(effect) {
        return n.to_string();
    }
    effect.trim_start_matches("altaudio.").replace('_', " ")
}

/// The markers the Markers tab lists: in time order, and only those whose name has `query` in it
/// (any case).
pub fn visible_markers<'a>(
    list: &'a [crate::multitrack::DemoMarker],
    query: &str,
) -> Vec<&'a crate::multitrack::DemoMarker> {
    let q = query.trim().to_lowercase();
    let mut v: Vec<&crate::multitrack::DemoMarker> = list
        .iter()
        .filter(|m| q.is_empty() || m.name.to_lowercase().contains(&q))
        .collect();
    v.sort_by(|a, b| a.position.total_cmp(&b.position));
    v
}

/// What the Markers tab is showing besides the list: the search text and whether it has the
/// keyboard, and a name being typed.
pub struct MarkersState<'a> {
    pub query: &'a str,
    pub searching: bool,
    /// The marker whose name is being typed, and the text so far.
    pub editing: Option<(&'a str, &'a str)>,
    pub range_ok: bool,
}

/// The Markers tab: a toolbar, a search box and a list of the markers with their start and type.
pub(crate) fn markers(
    p: &P,
    rect: Rect,
    list: &[crate::multitrack::DemoMarker],
    picked: &[String],
    st: &MarkersState,
) {
    let (x0, x1) = (rect.min.x, rect.max.x);
    let ty = rect.min.y + 24.0 + 4.0;
    let mut x = x0 + 6.0;
    for (label, w, on) in [
        ("+ Cue", 46.0, true),
        ("+ Range", 58.0, st.range_ok),
        ("Delete", 52.0, !picked.is_empty()),
        ("Delete All", 70.0, !list.is_empty()),
    ] {
        let b = r(x, ty, x + w, ty + 20.0);
        p.rect(b, SURFACE_3);
        p.outline(b, BORDER_STRONG);
        p.text_center(
            b.center().x,
            b.center().y,
            label,
            FONT_SIZE_SMALL,
            if on { TEXT } else { TEXT_FAINT },
        );
        x += w + 4.0;
    }
    let search = r(x0 + 6.0, ty + 26.0, x1 - 6.0, ty + 46.0);
    p.rect(search, Color32::from_rgb(0x1f, 0x1f, 0x23));
    p.outline(search, if st.searching { TEXT } else { BORDER_STRONG });
    if st.query.is_empty() && !st.searching {
        p.text(
            search.min.x + 6.0,
            search.center().y,
            "Search",
            FONT_SIZE_SMALL,
            TEXT_FAINT,
        );
    } else {
        let shown = if st.searching {
            format!("{}|", st.query)
        } else {
            st.query.to_string()
        };
        p.text(
            search.min.x + 6.0,
            search.center().y,
            &shown,
            FONT_SIZE_SMALL,
            TEXT,
        );
    }
    p.hline(ty + 50.0, x0, x1, BORDER);
    if list.is_empty() {
        p.text_center(
            (x0 + x1) / 2.0,
            ty + 74.0,
            "No markers yet. Add one at the playhead with Edit > Markers.",
            FONT_SIZE_SMALL,
            TEXT_FAINT,
        );
        return;
    }
    let head = r(x0, ty + 51.0, x1, ty + 73.0);
    p.rect(head, SURFACE_2);
    for (label, dx) in [("Name", 26.0), ("Start", 130.0), ("Type", 184.0)] {
        p.text(x0 + dx, head.center().y, label, FONT_SIZE_SMALL, TEXT_DIM);
    }
    for (i, m) in visible_markers(list, st.query).iter().enumerate() {
        let y = head.max.y + i as f32 * 22.0;
        if y + 22.0 > rect.max.y {
            break;
        }
        let row = r(x0, y, x1, y + 22.0);
        if picked.contains(&m.id) {
            p.rect(row, ACCENT_DIM);
        }
        p.rect(r(x0 + 6.0, y + 5.0, x0 + 20.0, y + 17.0), m.shown_colour());
        match st.editing {
            Some((id, text)) if id == m.id => {
                let box_ = r(x0 + 24.0, y + 2.0, x0 + 126.0, y + 20.0);
                p.rect(box_, Color32::from_rgb(0x1f, 0x1f, 0x23));
                p.outline(box_, TEXT);
                p.text(
                    x0 + 28.0,
                    y + 11.0,
                    &format!("{text}|"),
                    FONT_SIZE_SMALL,
                    TEXT,
                );
            }
            _ => {
                p.text(x0 + 26.0, y + 11.0, &m.name, FONT_SIZE_SMALL, TEXT);
            }
        }
        p.text(
            x0 + 130.0,
            y + 11.0,
            &crate::shell::clock(m.position),
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
        p.text(
            x0 + 184.0,
            y + 11.0,
            m.kind.label(),
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
        p.text_center(x1 - 12.0, y + 11.0, "×", FONT_SIZE, TEXT_DIM);
    }
}

/// What a press on the Markers tab landed on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkersHit {
    AddCue,
    AddRange,
    Delete,
    DeleteAll,
    Search,
    /// A row's id: pick it.
    Row(String),
    /// A row's type: the next type.
    Type(String),
    /// A row's × button.
    Remove(String),
}

/// Where a press at `at` in the Markers tab `rect` landed (the list is shown in time order, and
/// filtered by `query`).
pub fn markers_hit(
    rect: Rect,
    list: &[crate::multitrack::DemoMarker],
    query: &str,
    at: Pos2,
) -> Option<MarkersHit> {
    let ty = rect.min.y + 24.0 + 4.0;
    if (ty..ty + 20.0).contains(&at.y) {
        let mut x = rect.min.x + 6.0;
        for (w, hit) in [
            (46.0, MarkersHit::AddCue),
            (58.0, MarkersHit::AddRange),
            (52.0, MarkersHit::Delete),
            (70.0, MarkersHit::DeleteAll),
        ] {
            if (x..x + w).contains(&at.x) {
                return Some(hit);
            }
            x += w + 4.0;
        }
        return None;
    }
    if (ty + 26.0..ty + 46.0).contains(&at.y) && at.x >= rect.min.x + 6.0 && at.x < rect.max.x - 6.0
    {
        return Some(MarkersHit::Search);
    }
    let first = ty + 73.0;
    if at.y < first || at.x < rect.min.x || at.x >= rect.max.x {
        return None;
    }
    let shown = visible_markers(list, query);
    let m = shown.get(((at.y - first) / 22.0).floor() as usize)?;
    if at.x >= rect.max.x - 24.0 {
        Some(MarkersHit::Remove(m.id.clone()))
    } else if at.x >= rect.min.x + 184.0 {
        Some(MarkersHit::Type(m.id.clone()))
    } else {
        Some(MarkersHit::Row(m.id.clone()))
    }
}
