// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Multitrack editor with a small demo session: track headers (name, M, S, R), lanes with
//! clips and their waveforms, and the playhead. It draws over the empty editor frame
//! (`shell::editor_frame`). The geometry follows the web page's CSS (header column 214 px, 3 px
//! gaps between tracks); it has not been compared with a web picture yet, because the pretend
//! core does not serve a session. See `docs/native-interface-plan.md` for what is not matched.

use crate::shell::{r, P};
use crate::theme::*;
use egui::{pos2, Color32, Rect, Stroke};

/// One clip: start and length in seconds, a name and a seed for its drawn waveform.
pub struct DemoClip {
    pub start: f32,
    pub length: f32,
    pub name: &'static str,
    pub seed: f32,
}

/// One track.
pub struct DemoTrack {
    pub name: &'static str,
    pub colour: Color32,
    pub clips: Vec<DemoClip>,
}

/// Three tracks of voice with a music bed, enough to see headers, lanes, clips and the playhead.
pub fn demo() -> Vec<DemoTrack> {
    vec![
        DemoTrack {
            name: "Host",
            colour: Color32::from_rgb(0x3d, 0x8f, 0x6a),
            clips: vec![
                DemoClip {
                    start: 0.5,
                    length: 6.0,
                    name: "host-intro",
                    seed: 1.0,
                },
                DemoClip {
                    start: 8.0,
                    length: 7.5,
                    name: "host-main",
                    seed: 2.0,
                },
            ],
        },
        DemoTrack {
            name: "Guest",
            colour: Color32::from_rgb(0x4a, 0x7f, 0xc4),
            clips: vec![DemoClip {
                start: 5.0,
                length: 9.0,
                name: "guest-answer",
                seed: 3.0,
            }],
        },
        DemoTrack {
            name: "Music",
            colour: Color32::from_rgb(0xb0, 0x7a, 0x3a),
            clips: vec![DemoClip {
                start: 0.0,
                length: 16.0,
                name: "theme-bed",
                seed: 4.0,
            }],
        },
    ]
}

const HEADER_W: f32 = 214.0;
const TRACK_H: f32 = 96.0;
const GAP: f32 = 3.0;
const PX_PER_SECOND: f32 = 46.9;

fn tint(c: Color32, k: f32) -> Color32 {
    let m = |v: u8| (f32::from(v) * k).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

/// Draws the tracks into the lanes area of the Editor panel `rect`.
pub(crate) fn tracks(p: &P, rect: Rect, tracks: &[DemoTrack], playhead_seconds: f32) {
    let (x0, x1) = (rect.min.x, rect.max.x - 14.0);
    let top = rect.min.y + 74.0 + 22.0;
    let bottom = rect.max.y - 32.0;
    let lane_x = x0 + HEADER_W;
    for (i, t) in tracks.iter().enumerate() {
        let y0 = top + i as f32 * (TRACK_H + GAP);
        let y1 = (y0 + TRACK_H).min(bottom);
        if y0 >= bottom {
            break;
        }
        // Header: name, then the M S R buttons.
        p.rect(r(x0, y0, lane_x, y1), SURFACE_1);
        p.rect(r(x0, y0, x0 + 4.0, y1), t.colour);
        p.text(x0 + 14.0, y0 + 10.0, t.name, FONT_SIZE, TEXT);
        for (k, label) in ["M", "S", "R"].iter().enumerate() {
            let bx = x0 + 14.0 + k as f32 * 23.0;
            let b = r(bx, y0 + 28.0, bx + 20.0, y0 + 46.0);
            p.rect(b, SURFACE_3);
            p.outline(b, BORDER_STRONG);
            p.text_center(bx + 10.0, y0 + 37.0, label, FONT_SIZE_SMALL, TEXT_DIM);
        }
        // Lane.
        p.rect(r(lane_x, y0, x1, y1), SURFACE_0);
        let mid = (y0 + y1) / 2.0;
        p.hline(mid, lane_x, x1, BORDER);
        for c in &t.clips {
            let cx0 = lane_x + c.start * PX_PER_SECOND;
            let cx1 = (cx0 + c.length * PX_PER_SECOND).min(x1);
            if cx0 >= x1 {
                continue;
            }
            p.rect(r(cx0, y0 + 2.0, cx1, y1 - 2.0), tint(t.colour, 0.38));
            p.outline(r(cx0, y0 + 2.0, cx1, y1 - 2.0), t.colour);
            p.text(cx0 + 5.0, y0 + 5.0, c.name, FONT_SIZE_SMALL, TEXT);
            let half = (y1 - y0) / 2.0 - 18.0;
            let mut x = cx0 + 1.0;
            while x < cx1 - 1.0 {
                let s = (x - cx0) / PX_PER_SECOND;
                let a = (((s * 5.3 + c.seed).sin() * 0.5 + 0.5).powf(1.5) * 0.7
                    + ((s * 41.0 + c.seed * 3.0).sin() * 0.5 + 0.5) * 0.3)
                    .clamp(0.04, 1.0);
                p.p.line_segment(
                    [pos2(x, mid - a * half), pos2(x, mid + a * half)],
                    Stroke::new(1.0, t.colour),
                );
                x += 1.0;
            }
        }
    }
    // The playhead over the lanes.
    let px = lane_x + playhead_seconds * PX_PER_SECOND;
    if px < x1 {
        p.vline(px, top, bottom, PLAYHEAD);
    }
}
