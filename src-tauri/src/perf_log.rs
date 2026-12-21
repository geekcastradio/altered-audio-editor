// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the window did while audio played: how long it stalled, how long video pictures and
//! drawing took, and which menus were slow to appear. It only measures while playing or
//! recording (menus always), keeps the numbers in memory for Help > Show Log, and stores or sends
//! nothing. The Rust copy of `src/app/perf-log.ts`, tested against `shared-fixtures/perf-log.json`.
//! Every call takes the time `now` (milliseconds since 1970) instead of reading a clock, so the
//! caller owns the clock; frames and long tasks come from the window and are fed in by the caller.

use crate::js_compat::{js_round, js_to_fixed};
use std::collections::HashMap;

const KEEP: usize = 200;
/// A frame that took longer than this counts as a stall.
const STALL_MS: f64 = 100.0;
/// The same kind of note is made at most once in this long.
const NOTE_EVERY_MS: f64 = 1500.0;
/// A menu that takes longer than this to appear is noted.
const MENU_SLOW_MS: f64 = 150.0;
const RECENT_DRAWS: usize = 80;

/// One line of the log.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfEvent {
    /// ISO 8601 time, like JavaScript's `toISOString`.
    pub at: String,
    pub text: String,
}

/// One drawing, with when it ended and how long it took.
#[derive(Debug, Clone, PartialEq)]
pub struct RecentDraw {
    pub name: String,
    pub end: f64,
    pub ms: f64,
}

#[derive(Debug, Clone, Default)]
struct DrawStat {
    count: f64,
    total: f64,
    worst: f64,
    slow: f64,
}

/// The measurements.
#[derive(Debug, Default)]
pub struct PerfLog {
    events: Vec<PerfEvent>,
    draws: Vec<(String, DrawStat)>,
    frames: f64,
    stalls: f64,
    worst_stall: f64,
    long_tasks: f64,
    worst_long_task: f64,
    pictures: f64,
    picture_total: f64,
    picture_worst: f64,
    picture_slow: f64,
    picture_size: String,
    picture_largest: f64,
    seconds: f64,
    active_since: Option<f64>,
    last_frame: Option<f64>,
    last_note: HashMap<String, f64>,
    recent: Vec<RecentDraw>,
}

/// JavaScript's `new Date(ms).toISOString()` for times from 1970 on.
pub fn iso_time(ms: f64) -> String {
    let total = ms.trunc() as i64;
    let (days, rem) = (total.div_euclid(86_400_000), total.rem_euclid(86_400_000));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3_600_000,
        (rem / 60_000) % 60,
        (rem / 1000) % 60,
        rem % 1000
    )
}

/// Which timed drawings ran inside a task that started at `start` and lasted `duration`, as text.
pub fn draws_inside(start: f64, duration: f64, list: &[RecentDraw]) -> String {
    let end = start + duration;
    let mut inside: Vec<(String, f64, f64)> = Vec::new();
    for d in list {
        if d.end - d.ms < start - 1.0 || d.end > end + 1.0 {
            continue;
        }
        match inside.iter_mut().find(|(n, _, _)| *n == d.name) {
            Some(s) => {
                s.1 += 1.0;
                s.2 += d.ms;
            }
            None => inside.push((d.name.clone(), 1.0, d.ms)),
        }
    }
    if inside.is_empty() {
        return "No drawing we time ran inside it, so it was something else (audio meters, a panel, the system, or memory cleanup).".to_string();
    }
    let parts: Vec<String> = inside
        .iter()
        .map(|(n, c, ms)| format!("{n} x{} ({} ms)", *c as i64, js_round(*ms) as i64))
        .collect();
    format!("Drawing inside it: {}.", parts.join(", "))
}

impl PerfLog {
    pub fn new() -> PerfLog {
        PerfLog::default()
    }

    fn note(&mut self, key: &str, text: String, now: f64) {
        if let Some(last) = self.last_note.get(key) {
            if now - last < NOTE_EVERY_MS {
                return;
            }
        }
        self.last_note.insert(key.to_string(), now);
        self.events.push(PerfEvent {
            at: iso_time(now),
            text,
        });
        if self.events.len() > KEEP {
            self.events.remove(0);
        }
    }

    /// Starts or stops measuring. Called when playing or recording starts and stops.
    pub fn set_active(&mut self, on: bool, now: f64) {
        if on == self.active_since.is_some() {
            return;
        }
        if on {
            self.active_since = Some(now);
            self.last_frame = None;
        } else {
            self.seconds += (now - self.active_since.unwrap_or(now)) / 1000.0;
            self.active_since = None;
        }
    }

    /// One frame of the window, at time `t` (milliseconds on the window's own clock).
    pub fn frame(&mut self, t: f64, now: f64) {
        if self.active_since.is_none() {
            return;
        }
        if let Some(last) = self.last_frame {
            let d = t - last;
            self.frames += 1.0;
            if d > STALL_MS {
                self.stalls += 1.0;
                self.worst_stall = self.worst_stall.max(d);
                self.note(
                    "stall",
                    format!(
                        "The window stalled for {} ms while playing.",
                        js_round(d) as i64
                    ),
                    now,
                );
            }
        }
        self.last_frame = Some(t);
    }

    /// One task on the window's thread that ran long, from `start` for `duration`.
    pub fn long_task(&mut self, start: f64, duration: f64, now: f64) {
        self.long_tasks += 1.0;
        self.worst_long_task = self.worst_long_task.max(duration);
        if duration > STALL_MS {
            let inside = draws_inside(start, duration, &self.recent);
            self.note(
                "long",
                format!(
                    "Work on the window's thread took {} ms. {inside}",
                    js_round(duration) as i64
                ),
                now,
            );
        }
    }

    /// One video picture: how long it took from asking to showing, and how long a picture may take.
    pub fn record_picture(&mut self, ms: f64, budget_ms: f64, now: f64) {
        if self.active_since.is_none() {
            return;
        }
        self.pictures += 1.0;
        self.picture_total += ms;
        self.picture_worst = self.picture_worst.max(ms);
        if ms > budget_ms {
            self.picture_slow += 1.0;
        }
        if ms > budget_ms * 2.0 {
            self.note(
                "video",
                format!(
                    "A video picture took {} ms (one frame is {} ms).",
                    js_round(ms) as i64,
                    js_round(budget_ms) as i64
                ),
                now,
            );
        }
    }

    /// The size of the pictures the panel is getting, so a report says how big they were.
    pub fn record_picture_size(&mut self, width: f64, height: f64) {
        if self.active_since.is_none() {
            return;
        }
        let mb = width * height * 4.0 / 1e6;
        self.picture_largest = self.picture_largest.max(mb);
        self.picture_size = format!(
            "{} x {} ({} MB each, largest {} MB)",
            js_to_fixed(width, 0),
            js_to_fixed(height, 0),
            js_to_fixed(mb, 1),
            js_to_fixed(self.picture_largest, 1)
        );
    }

    /// One redraw of a picture (a waveform, a spectrogram) that ended at `end` on the window's clock.
    pub fn record_draw(&mut self, name: &str, ms: f64, end: f64, now: f64) {
        if self.active_since.is_none() {
            return;
        }
        self.recent.push(RecentDraw {
            name: name.to_string(),
            end,
            ms,
        });
        if self.recent.len() > RECENT_DRAWS {
            self.recent.remove(0);
        }
        let at = match self.draws.iter().position(|(n, _)| n == name) {
            Some(i) => i,
            None => {
                self.draws.push((name.to_string(), DrawStat::default()));
                self.draws.len() - 1
            }
        };
        let s = &mut self.draws[at].1;
        s.count += 1.0;
        s.total += ms;
        s.worst = s.worst.max(ms);
        if ms > 16.0 {
            s.slow += 1.0;
        }
        if ms > 40.0 {
            self.note(
                &format!("draw {name}"),
                format!("Drawing the {name} took {} ms.", js_round(ms) as i64),
                now,
            );
        }
    }

    /// A menu or submenu that took long to appear. Always on, since a slow menu happens while
    /// nothing is playing. Only slow ones are kept.
    pub fn record_menu_open(&mut self, name: &str, ms: f64, now: f64) {
        if ms < MENU_SLOW_MS {
            return;
        }
        self.note(
            &format!("menu {name}"),
            format!("The {name} menu took {} ms to appear.", js_round(ms) as i64),
            now,
        );
    }

    pub fn events(&self) -> &[PerfEvent] {
        &self.events
    }

    /// The numbers so far, one line each.
    pub fn lines(&self, now: f64) -> Vec<String> {
        let secs = self.seconds
            + self
                .active_since
                .map_or(0.0, |since| (now - since) / 1000.0);
        let mut out = vec![format!(
            "Measured while playing or recording: {} s.",
            js_to_fixed(secs, 0)
        )];
        if secs < 1.0 {
            out.push("Nothing to show yet. Play something, then open this again.".to_string());
            return out;
        }
        let worst = |n: f64, w: f64| {
            if n != 0.0 {
                format!(" (worst {} ms)", js_round(w) as i64)
            } else {
                String::new()
            }
        };
        out.push(format!(
            "Window frames: {}, stalls over {} ms: {}{}.",
            self.frames as i64,
            STALL_MS as i64,
            self.stalls as i64,
            worst(self.stalls, self.worst_stall)
        ));
        out.push(format!(
            "Long tasks: {}{}.",
            self.long_tasks as i64,
            worst(self.long_tasks, self.worst_long_task)
        ));
        if self.pictures != 0.0 {
            out.push(format!(
                "Video pictures: {}, average {} ms, worst {} ms, over one frame: {}.",
                self.pictures as i64,
                js_to_fixed(self.picture_total / self.pictures, 0),
                js_round(self.picture_worst) as i64,
                self.picture_slow as i64
            ));
        }
        if !self.picture_size.is_empty() {
            out.push(format!("Video picture size, last: {}.", self.picture_size));
        }
        for (name, s) in &self.draws {
            out.push(format!(
                "Drawing the {name}: {} times, average {} ms, worst {} ms, over 16 ms: {}.",
                s.count as i64,
                js_to_fixed(s.total / s.count, 1),
                js_round(s.worst) as i64,
                s.slow as i64
            ));
        }
        out
    }

    /// Forgets everything measured so far.
    pub fn reset(&mut self, now: f64) {
        self.events.clear();
        self.draws.clear();
        self.frames = 0.0;
        self.stalls = 0.0;
        self.long_tasks = 0.0;
        self.pictures = 0.0;
        self.picture_slow = 0.0;
        self.worst_stall = 0.0;
        self.worst_long_task = 0.0;
        self.picture_total = 0.0;
        self.picture_worst = 0.0;
        self.seconds = 0.0;
        self.picture_largest = 0.0;
        self.picture_size.clear();
        self.last_note.clear();
        if self.active_since.is_some() {
            self.active_since = Some(now);
        }
    }
}
