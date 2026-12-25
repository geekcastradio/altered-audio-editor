// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Recording as Recording Options asks: the latency trim, punching into the time selection with
//! a run-up, and replacing what was there. The rules are the app's own (`recording.rs`).

use crate::multitrack::DemoClip;
use crate::recording::{record_plan, sanitize_record_options, RecordOptions, RecordPlan};
use crate::shell::{Scene, View};

/// The clips of a track with `from` to `to` seconds taken out. None when a locked clip is in the
/// way, so the new take goes on top and nothing is cut.
pub fn cut_out(clips: &[DemoClip], from: f32, to: f32) -> Option<Vec<DemoClip>> {
    let mut out = Vec::with_capacity(clips.len() + 1);
    for c in clips {
        let end = c.start + c.length;
        if end <= from + 1e-4 || c.start >= to - 1e-4 {
            out.push(c.clone());
            continue;
        }
        if c.locked {
            return None;
        }
        if c.start < from - 1e-4 {
            let mut left = c.clone();
            left.length = from - c.start;
            left.look.fade_out.length = 0.0;
            for line in [&mut left.more.volume, &mut left.more.pan] {
                *line = crate::multitrack::cut_line(line, 0.0, left.length);
            }
            out.push(left);
        }
        if end > to + 1e-4 {
            let mut right = c.clone();
            let by = to - c.start;
            right.start = to;
            right.move_in(by);
            right.length = end - to;
            right.look.fade_in.length = 0.0;
            out.push(right);
        }
    }
    Some(out)
}

impl View {
    /// How recording behaves, as it was last set.
    pub fn record_options(&self) -> RecordOptions {
        sanitize_record_options(&self.saved_value("record.options"))
    }

    /// Recording begins: works out where from, and moves back for the run-up of a punch-in.
    pub(crate) fn plan_take(&mut self, rate: u32) {
        let rate = f64::from(rate.max(1));
        let multi = self.scene == Scene::Multitrack;
        let chosen = self.mt_selection.filter(|_| multi).map(|(a, b)| {
            let (a, b) = (a.min(b), a.max(b));
            (f64::from(a) * rate, f64::from(b) * rate)
        });
        let at = f64::from(self.playhead) * rate;
        let plan = record_plan(at, chosen, self.record_options(), rate);
        self.playhead = (plan.at / rate) as f32;
        self.record_plan = Some((plan, rate));
    }

    /// True once a punch-in has passed the end of its range.
    pub(crate) fn punch_done(&self) -> bool {
        match self.record_plan {
            Some((
                RecordPlan {
                    punch: Some((_, end)),
                    ..
                },
                rate,
            )) => f64::from(self.playhead) >= end / rate,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_cut_out_of_a_clip_leaves_both_sides() {
        let v = View::demo(Scene::Multitrack);
        let mut c = v.tracks[0].clips[0].clone();
        c.start = 0.0;
        c.length = 10.0;
        c.offset = 0.0;
        c.locked = false;
        let out = cut_out(std::slice::from_ref(&c), 3.0, 5.0).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].start, out[0].length), (0.0, 3.0));
        assert_eq!((out[1].start, out[1].length), (5.0, 5.0));
        assert!((out[1].offset - 5.0).abs() < 1e-4);
        c.locked = true;
        assert!(cut_out(&[c], 3.0, 5.0).is_none());
    }
}
