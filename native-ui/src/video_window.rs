// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The video in a window of its own: any size, on any screen, or filling one. Space plays and
//! stops, F, F11 or a double click fills the screen, and Escape goes back a step: to the window it
//! was, or to the program when it was opened full screen.
//!
//! Full Screen opens the window first and fills the screen with it a frame later, the way the keys
//! do. A window made full screen at once kept the size it was asked for on Windows, and its picture
//! stayed in the top left corner (issue 493).

use crate::shell::{large_video, r, video_draw, Transport, View, P};
use crate::theme::*;
use egui::{Color32, Key, Rect, ViewportBuilder, ViewportCommand, ViewportId};

/// How long the time and the keys stay over the picture after the pointer moved, in seconds.
const SHOWN: f64 = 2.5;
const KEYS: &str = "Space plays. F fills the screen. Escape goes back.";

/// What one look at the window's keys and pointer asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    pub close: bool,
    pub escape: bool,
    pub fill: bool,
    pub play: bool,
}

impl View {
    /// Does what was asked in the video's window.
    pub fn video_window_does(&mut self, a: Asked) {
        // Opened full screen it has no smaller window to go back to: leaving closes it.
        let leaves = self.video_full && self.video_straight && (a.escape || a.fill);
        if a.close || leaves {
            (self.video_large, self.video_full) = (false, false);
        } else if a.escape {
            // Out of the full screen first, then the window goes.
            self.video_large = self.video_full;
            self.video_full = false;
        } else if a.fill {
            self.video_full = !self.video_full;
        }
        if a.play {
            self.press(Transport::Play);
        }
    }

    /// Draws the video's window while it is open.
    pub fn video_window(&mut self, ctx: &egui::Context) {
        if !self.video_large {
            self.video_up = false;
            return;
        }
        if self.video.is_none() || !self.prefs.video_picture {
            (self.video_large, self.video_full) = (false, false);
            return;
        }
        let name = self.video.as_ref().map_or("", |v| v.name.as_str());
        let window = ViewportBuilder::default()
            .with_title(format!("{name} - Video"))
            .with_inner_size([960.0, 540.0])
            .with_min_inner_size([240.0, 135.0])
            .with_fullscreen(self.video_full && self.video_up);
        let id = ViewportId::from_hash_of("the video");
        let asked = ctx.show_viewport_immediate(id, window, |ui, _| {
            let ctx = ui.ctx().clone();
            let all = ctx.content_rect();
            self.video_room.set(all.size() * ctx.pixels_per_point());
            let video = video_draw(&ctx, self, Rect::NOTHING);
            let p = P {
                p: &ctx.layer_painter(egui::LayerId::background()),
            };
            large_video(&p, all, video.as_ref().and_then(|v| v.picture));
            let (since, asked) = ctx.input(|i| {
                let key = |k| i.key_pressed(k);
                let fill = i
                    .pointer
                    .button_double_clicked(egui::PointerButton::Primary);
                (
                    f64::from(i.pointer.time_since_last_movement()),
                    Asked {
                        close: i.viewport().close_requested(),
                        escape: key(Key::Escape),
                        fill: fill || key(Key::F) || key(Key::F11),
                        play: key(Key::Space),
                    },
                )
            });
            if since < SHOWN {
                let time = video.and_then(|v| v.timecode).unwrap_or_default();
                over(&p, all, &time);
                let left = std::time::Duration::from_secs_f64(SHOWN - since + 0.05);
                ctx.request_repaint_after(left);
            } else if self.video_full {
                ctx.set_cursor_icon(egui::CursorIcon::None);
            }
            asked
        });
        if !std::mem::replace(&mut self.video_up, true) {
            ctx.request_repaint();
        }
        if asked != Asked::default() {
            self.video_window_does(asked);
            if !self.video_large {
                ctx.send_viewport_cmd_to(id, ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }
}

/// The time and the keys, over the bottom of the picture.
fn over(p: &P, all: Rect, time: &str) {
    let mut x = all.min.x + 12.0;
    for t in [time, KEYS] {
        let wide = p.width(t, FONT_SIZE_SMALL) + 16.0;
        if t.is_empty() || x + wide > all.max.x - 6.0 {
            continue;
        }
        let b = r(x, all.max.y - 36.0, x + wide, all.max.y - 12.0);
        p.p.rect_filled(b, 3.0, Color32::from_black_alpha(170));
        p.text(
            b.min.x + 8.0,
            b.center().y,
            t,
            FONT_SIZE_SMALL,
            Color32::WHITE,
        );
        x += wide + 6.0;
    }
}
