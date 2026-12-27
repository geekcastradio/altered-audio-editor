// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Where time sits across the Multitrack lanes: how far they are scrolled and zoomed.

/// The zoom the window starts with.
pub const DEFAULT_PPS: f32 = 46.875;
/// The closest zoom (one second is this many pixels).
pub const MAX_PPS: f32 = 4000.0;
/// The widest zoom: a four hour session still fits a narrow window.
pub const MIN_PPS: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    /// The Metronome track's and the tempo strip's parts of `head`, 0 for one that does not show.
    pub met: f32,
    pub strip: f32,
    /// The time at the left edge of the lanes, in seconds.
    pub start: f32,
    /// Pixels for one second.
    pub pps: f32,
    /// How far the tracks are scrolled down, in pixels.
    pub down: f32,
    /// The height of the rows between the ruler and the first track (the video bar).
    pub head: f32,
    /// The clips show their volume line.
    pub volume: bool,
    /// And their pan line.
    pub pan: bool,
    /// And the line of an effect setting.
    pub fx: bool,
    /// The track headers show their Voice Chains.
    pub heads_fx: bool,
}

/// The app's own view and marks, for its rules that take them.
pub use crate::app_timeline::{default_track_color, Tick, Viewport};

/// The height of the video bar's row.
pub const VIDEO_ROW: f32 = 18.0;
/// The part at the bar's left end that moves when the picture starts.
pub const VIDEO_GRIP: f32 = 10.0;

impl Default for Timeline {
    fn default() -> Self {
        Self {
            start: 0.0,
            pps: DEFAULT_PPS,
            down: 0.0,
            head: 0.0,
            met: 0.0,
            strip: 0.0,
            volume: true,
            pan: false,
            fx: false,
            heads_fx: false,
        }
    }
}

impl Timeline {
    /// The pixel column of time `t` in lanes that begin at `lane_x`.
    pub fn x(&self, lane_x: f32, t: f32) -> f32 {
        lane_x + (t - self.start) * self.pps
    }

    /// The time at pixel column `x`.
    pub fn time(&self, lane_x: f32, x: f32) -> f32 {
        self.start + (x - lane_x) / self.pps
    }

    /// Zoomed by `factor` (above 1 is closer), keeping the time `at` pixels into the lanes still.
    pub fn zoomed(&self, factor: f32, at: f32) -> Self {
        let held = self.start + at / self.pps;
        let pps = (self.pps * factor).clamp(MIN_PPS, MAX_PPS);
        Self {
            start: (held - at / pps).max(0.0),
            pps,
            ..*self
        }
    }

    /// Moved by `seconds`, never before the start of the session.
    pub fn moved(&self, seconds: f32) -> Self {
        Self {
            start: (self.start + seconds).max(0.0),
            ..*self
        }
    }

    /// The whole of a session `end` seconds long in lanes `width` pixels wide.
    pub fn fit(end: f32, width: f32) -> Self {
        Self {
            start: 0.0,
            pps: (width / end.max(1.0)).clamp(MIN_PPS, MAX_PPS),
            down: 0.0,
            head: 0.0,
            met: 0.0,
            strip: 0.0,
            volume: true,
            pan: false,
            fx: false,
            heads_fx: false,
        }
    }

    /// During playback: still until the playhead reaches the middle, which then stays on it. A
    /// playhead out of view comes to the middle at once.
    pub fn gliding(&self, playhead: f32, width: f32) -> Self {
        let half = width / 2.0 / self.pps;
        if playhead >= self.start && playhead < self.start + half {
            return *self;
        }
        Self {
            start: (playhead - half).max(0.0),
            ..*self
        }
    }

    /// During playback: pages on when the playhead nears the right edge or is out of view.
    pub fn paging(&self, playhead: f32, width: f32) -> Self {
        let shown = width / self.pps;
        let x = (playhead - self.start) / shown.max(1e-6);
        if (0.0..=0.92).contains(&x) {
            return *self;
        }
        Self {
            start: (playhead - shown * 0.08).max(0.0),
            ..*self
        }
    }

    /// After a jump: when the playhead has left the lanes they show it `at` that share of their
    /// width, 0.5 being the middle.
    pub fn following(&self, playhead: f32, width: f32, at: f32) -> Self {
        let shown = width / self.pps;
        if playhead < self.start || playhead > self.start + shown {
            Self {
                start: (playhead - shown * at).max(0.0),
                ..*self
            }
        } else {
            *self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_the_time_under_the_pointer() {
        let a = Timeline::default().moved(10.0);
        let b = a.zoomed(2.0, 100.0);
        assert!((a.time(214.0, 314.0) - b.time(214.0, 314.0)).abs() < 1e-4);
        assert!((b.x(214.0, b.time(214.0, 500.0)) - 500.0).abs() < 1e-3);
        assert_eq!(a.zoomed(1e9, 0.0).pps, MAX_PPS);
    }

    #[test]
    fn playback_pages_and_fit_shows_everything() {
        let t = Timeline::default();
        assert_eq!(t.following(5.0, 938.0, 0.5), t);
        assert_eq!(t.gliding(1.0, 938.0), t);
        let g = t.gliding(30.0, 938.0);
        assert!((g.x(0.0, 30.0) - 469.0).abs() < 0.5);
        assert!(t.following(30.0, 938.0, 0.05).start > 28.0);
        assert_eq!(Timeline::fit(100.0, 1000.0).pps, 10.0);
        assert_eq!(t.moved(-5.0).start, 0.0);
    }
}
