// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The editor's saved choices (snapping, automatic crossfades, the time format and what the lanes
//! show), kept where the web interface keeps them (`editor.settings`), so a choice made in one is
//! the choice in the other. The rules are those of `src/stores/editor.ts` and
//! `src/panels/editor/clip-edit.ts`.

use crate::multitrack::{DemoTrack, FadeShape};
use crate::shell::{Scene, View};
use serde_json::Value;
use std::cell::Cell;

/// The preference both interfaces read and write.
pub const KEY: &str = "editor.settings";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeFormat {
    Time,
    Seconds,
    Samples,
    Timecode,
    Bars,
}

impl TimeFormat {
    fn id(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Seconds => "seconds",
            Self::Samples => "samples",
            Self::Timecode => "timecode",
            Self::Bars => "bars",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choices {
    pub snap: bool,
    pub to_clips: bool,
    pub to_playhead: bool,
    pub to_markers: bool,
    pub to_ruler: bool,
    /// How close, in pixels, an edge must be to a target before it snaps.
    pub px: f32,
    pub crossfade: bool,
    pub follow: bool,
    /// Following scrolls with the playhead in the middle instead of page by page.
    pub smooth: bool,
    /// Clips show handles in their top corners that stretch them.
    pub handles: bool,
    pub volume: bool,
    pub pan: bool,
    /// The clips show the line of an effect setting. Not kept between runs, as in the web page.
    pub fx: bool,
    pub format: TimeFormat,
    /// Frames a second for timecode, a setting of the program.
    pub fps: f64,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            snap: true,
            to_clips: true,
            to_playhead: true,
            to_markers: true,
            to_ruler: true,
            px: 8.0,
            crossfade: true,
            follow: true,
            smooth: false,
            handles: false,
            volume: true,
            pan: false,
            fx: false,
            format: TimeFormat::Time,
            fps: 30.0,
        }
    }
}

/// The strengths the Snapping menu offers.
pub(crate) const STRENGTHS: [(&str, f32); 4] = [
    ("Strength: Light (4 px)", 4.0),
    ("Strength: Normal (8 px)", 8.0),
    ("Strength: Strong (16 px)", 16.0),
    ("Strength: Very Strong (28 px)", 28.0),
];

impl Choices {
    /// The saved choices; anything missing or of the wrong kind keeps its default.
    pub fn from_saved(v: &Value) -> Self {
        let d = Self::default();
        let yes = |v: &Value, k: &str, d: bool| v[k].as_bool().unwrap_or(d);
        let snap = &v["snap"];
        Self {
            snap: yes(snap, "on", d.snap),
            to_clips: yes(snap, "clips", d.to_clips),
            to_playhead: yes(snap, "playhead", d.to_playhead),
            to_markers: yes(snap, "markers", d.to_markers),
            to_ruler: yes(snap, "ruler", d.to_ruler),
            px: snap["px"]
                .as_f64()
                .filter(|p| (2.0..=40.0).contains(p))
                .map_or(d.px, |p| p.round() as f32),
            crossfade: yes(v, "autoCrossfade", d.crossfade),
            follow: yes(v, "followPlayhead", d.follow),
            smooth: yes(v, "followSmooth", d.smooth),
            handles: yes(v, "stretchHandles", d.handles),
            volume: yes(v, "showVolume", d.volume),
            pan: yes(v, "showPan", d.pan),
            fx: d.fx,
            format: match v["timeFormat"].as_str() {
                Some("seconds") => TimeFormat::Seconds,
                Some("samples") => TimeFormat::Samples,
                Some("timecode") => TimeFormat::Timecode,
                Some("bars") => TimeFormat::Bars,
                _ => TimeFormat::Time,
            },
            fps: d.fps,
        }
    }

    /// Puts the choices into the saved value, leaving everything else in it as it was. A time
    /// format this interface cannot show is kept unless another was picked here.
    pub fn save_into(&self, v: &mut Value, format_picked: bool) {
        if !v.is_object() {
            *v = serde_json::json!({});
        }
        if !v["snap"].is_object() {
            v["snap"] = serde_json::json!({});
        }
        let s = &mut v["snap"];
        s["on"] = self.snap.into();
        s["clips"] = self.to_clips.into();
        s["playhead"] = self.to_playhead.into();
        s["markers"] = self.to_markers.into();
        s["ruler"] = self.to_ruler.into();
        s["px"] = (self.px as i64).into();
        v["autoCrossfade"] = self.crossfade.into();
        v["followPlayhead"] = self.follow.into();
        v["followSmooth"] = self.smooth.into();
        v["stretchHandles"] = self.handles.into();
        v["showVolume"] = self.volume.into();
        v["showPan"] = self.pan.into();
        if format_picked || !v["timeFormat"].is_string() {
            v["timeFormat"] = self.format.id().into();
        }
    }

    /// Whether the menu row `label` under the submenu `parent` shows a check, or None when it is
    /// not one of these rows.
    pub fn checked(&self, parent: &str, label: &str) -> Option<bool> {
        Some(match (parent, label) {
            ("Snapping", "Snap On") => self.snap,
            ("Snapping", "To Clips") => self.to_clips,
            ("Snapping", "To Playhead") => self.to_playhead,
            ("Snapping", "To Markers") => self.to_markers,
            ("Snapping", "To Ruler Ticks") => self.to_ruler,
            ("Snapping", l) => STRENGTHS.iter().find(|s| s.0 == l)?.1 == self.px,
            ("Fades", "Automatic Crossfades") => self.crossfade,
            ("Envelopes", "Clip Volume") => self.volume,
            ("Envelopes", "Clip Pan") => self.pan,
            ("Envelopes", "Clip Effect Settings") => self.fx,
            ("Time Format", l) => format_named(l)? == self.format,
            ("", "Follow Playhead") => self.follow,
            _ => return None,
        })
    }

    /// Flips or sets the choice a menu row stands for. False when it is not one of them.
    pub fn pick(&mut self, path: &str) -> bool {
        let flip = |b: &mut bool| *b = !*b;
        if let Some(l) = path.strip_prefix("Edit > Snapping > ") {
            match l {
                "Snap On" => flip(&mut self.snap),
                "To Clips" => flip(&mut self.to_clips),
                "To Playhead" => flip(&mut self.to_playhead),
                "To Markers" => flip(&mut self.to_markers),
                "To Ruler Ticks" => flip(&mut self.to_ruler),
                _ => match STRENGTHS.iter().find(|s| s.0 == l) {
                    Some(s) => self.px = s.1,
                    None => return false,
                },
            }
            return true;
        }
        if let Some(f) = path
            .strip_prefix("View > Time Format > ")
            .and_then(format_named)
        {
            self.format = f;
            return true;
        }
        match path {
            "Clip > Fades > Automatic Crossfades" => flip(&mut self.crossfade),
            "View > Envelopes > Clip Volume" => flip(&mut self.volume),
            "View > Envelopes > Clip Pan" => flip(&mut self.pan),
            "View > Envelopes > Clip Effect Settings" => flip(&mut self.fx),
            "View > Follow Playhead" => flip(&mut self.follow),
            _ => return false,
        }
        true
    }
}

fn format_named(label: &str) -> Option<TimeFormat> {
    Some(match label {
        "Minutes and Seconds" => TimeFormat::Time,
        "Seconds" => TimeFormat::Seconds,
        "Samples" => TimeFormat::Samples,
        "Timecode" => TimeFormat::Timecode,
        "Bars and Beats" => TimeFormat::Bars,
        _ => return None,
    })
}

thread_local! {
    /// What the readouts are shown in: set from the view before a picture is drawn, and read by
    /// every readout, as the web page's is.
    static SHOWN: Cell<(TimeFormat, f64, f64)> = const { Cell::new((TimeFormat::Time, 48_000.0, 30.0)) };
}

thread_local! {
    /// The tempo bars and beats are counted by.
    static COUNTED: std::cell::RefCell<Option<crate::tempo_map::Tempo>> = const { std::cell::RefCell::new(None) };
}

/// The tempo the readouts count bars by; None outside a session.
pub fn count_by(t: Option<crate::tempo_map::Tempo>) {
    COUNTED.with(|c| *c.borrow_mut() = t);
}

/// The ruler's marks in bars and beats, when that is the chosen format.
pub(crate) fn bar_marks(
    v: crate::timeline::Viewport,
    width: f64,
    rate: f64,
) -> Option<Vec<crate::timeline::Tick>> {
    if SHOWN.with(Cell::get).0 != TimeFormat::Bars {
        return None;
    }
    COUNTED.with(|t| {
        let t = t.borrow();
        Some(crate::bar_ruler::bar_ticks(
            v,
            width,
            rate,
            t.as_ref()?,
            70.0,
        ))
    })
}

pub fn show_times_in(format: TimeFormat, rate: f64, fps: f64) {
    SHOWN.with(|s| s.set((format, rate.max(1.0), fps.max(1.0))));
}

/// A time for a readout, in the chosen format.
pub fn readout(seconds: f64) -> String {
    let (format, rate, fps) = SHOWN.with(Cell::get);
    let samples = (seconds * rate).round();
    match format {
        TimeFormat::Time => crate::app_timeline::format_time(seconds, 0.001),
        TimeFormat::Seconds => format!("{seconds:.3}"),
        TimeFormat::Samples => format!("{samples:.0}"),
        TimeFormat::Timecode => crate::app_timeline::format_timecode(samples, rate, fps),
        TimeFormat::Bars => COUNTED.with(|t| match &*t.borrow() {
            Some(t) => crate::bar_ruler::format_bars(samples, rate, t),
            None => crate::app_timeline::format_time(seconds, 0.001),
        }),
    }
}

/// The target nearest `value` within `reach`, or None.
pub fn nearest(value: f32, targets: &[f32], reach: f32) -> Option<f32> {
    targets
        .iter()
        .copied()
        .filter(|t| (t - value).abs() <= reach)
        .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
}

thread_local! {
    /// The shape new fades start as (Settings > General).
    static NEW_FADE: Cell<FadeShape> = const { Cell::new(FadeShape::Cosine) };
}

pub fn new_fade() -> FadeShape {
    NEW_FADE.with(Cell::get)
}

pub fn set_new_fade(shape: FadeShape) {
    NEW_FADE.with(|c| c.set(shape));
}

/// Automatic crossfades on one track after the clip `touched` changed: where it overlaps another
/// clip the earlier fades out and the later fades in across the overlap; a clip wholly inside
/// another is layered with none; and a crossfade an old overlap made is taken away once that
/// overlap is gone. `before` is the track as it was, with the clips in the same order.
pub fn crossfade(before: Option<&DemoTrack>, after: &mut DemoTrack, touched: usize) {
    const CLOSE: f32 = 0.002;
    /// The overlap of two clips, the earlier first, unless one lies inside the other.
    fn overlap(t: &DemoTrack, a: usize, b: usize) -> Option<(usize, usize, f32)> {
        let (a, b) = if t.clips[a].start <= t.clips[b].start {
            (a, b)
        } else {
            (b, a)
        };
        let a_end = t.clips[a].start + t.clips[a].length;
        let b_end = t.clips[b].start + t.clips[b].length;
        (t.clips[b].start < a_end && b_end > a_end).then(|| (a, b, a_end - t.clips[b].start))
    }
    let (mut old_in, mut old_out) = (Vec::new(), Vec::new());
    if let Some(old) = before.filter(|o| o.clips.len() == after.clips.len()) {
        for i in (0..old.clips.len()).filter(|i| *i != touched) {
            if let Some((a, b, len)) = overlap(old, i, touched) {
                if (old.clips[a].look.fade_out.length - len).abs() < CLOSE
                    && (old.clips[b].look.fade_in.length - len).abs() < CLOSE
                {
                    old_out.push(a);
                    old_in.push(b);
                }
            }
        }
    }
    let (mut new_in, mut new_out) = (Vec::new(), Vec::new());
    for i in (0..after.clips.len()).filter(|i| *i != touched) {
        let Some((a, b, len)) = overlap(after, i, touched) else {
            continue;
        };
        // A new fade takes the shape new fades start as; one that was there keeps its own.
        for (n, out) in [(a, true), (b, false)] {
            let look = &mut after.clips[n].look;
            let f = if out {
                &mut look.fade_out
            } else {
                &mut look.fade_in
            };
            if f.length <= 0.0 {
                f.shape = new_fade();
            }
            f.length = len;
        }
        new_out.push(a);
        new_in.push(b);
    }
    for i in old_in {
        if !new_in.contains(&i) {
            after.clips[i].look.fade_in.length = 0.0;
        }
    }
    for i in old_out {
        if !new_out.contains(&i) {
            after.clips[i].look.fade_out.length = 0.0;
        }
    }
}

impl View {
    /// Where an edge at `t` lands: on the nearest place worth snapping to, or where it is. Shift
    /// lets go of it. `skip` is the clip being dragged and `skip_marker` the marker.
    pub fn snapped(
        &self,
        w: f32,
        h: f32,
        t: f32,
        skip: &[(usize, usize)],
        skip_marker: Option<&str>,
    ) -> Option<f32> {
        if self.shift {
            return None;
        }
        self.snapped_any(w, h, t, skip, skip_marker)
    }

    /// The same with Shift or without it.
    pub(crate) fn snapped_any(
        &self,
        w: f32,
        h: f32,
        t: f32,
        skip: &[(usize, usize)],
        skip_marker: Option<&str>,
    ) -> Option<f32> {
        let c = &self.choices;
        if !c.snap || self.scene != Scene::Multitrack {
            return None;
        }
        let mut targets = vec![0.0];
        if c.to_playhead {
            targets.push(self.playhead);
        }
        if c.to_markers {
            for m in &self.master.markers {
                if Some(m.id.as_str()) != skip_marker {
                    targets.extend([m.position, m.position + m.duration]);
                }
            }
        }
        if c.to_clips {
            for (i, track) in self.tracks.iter().enumerate() {
                for (j, k) in track.clips.iter().enumerate() {
                    if !skip.contains(&(i, j)) {
                        targets.extend([k.start, k.start + k.length]);
                    }
                }
            }
        }
        if c.to_ruler {
            let width = crate::multitrack::lane_width(crate::shell::layout(w, h).editor);
            targets.extend(crate::multitrack::ruler_marks(self.mt_view, width));
        }
        nearest(t, &targets, c.px / self.mt_view.pps)
    }

    /// How much further clips dragged to reach from `ends.0` to `ends.1` go to land on a target:
    /// whichever of the two ends is nearer one.
    pub(crate) fn snapped_span(
        &self,
        w: f32,
        h: f32,
        ends: (f32, f32),
        skip: &[(usize, usize)],
    ) -> f32 {
        let by = |t: f32| self.snapped(w, h, t, skip, None).map(|to| to - t);
        match (by(ends.0), by(ends.1)) {
            (Some(a), Some(b)) if b.abs() < a.abs() => b,
            (Some(a), _) => a,
            (None, Some(b)) => b,
            (None, None) => 0.0,
        }
    }

    /// A menu row that is one of the saved choices.
    pub(crate) fn choice_command(&mut self, path: &str) -> bool {
        let before = self.choices.format;
        if !self.choices.pick(path) {
            return false;
        }
        self.keep_choices(path.starts_with("View > Time Format") || self.choices.format != before);
        true
    }

    #[allow(unused_variables)]
    pub(crate) fn keep_choices(&mut self, format_picked: bool) {
        #[cfg(all(feature = "media", not(test)))]
        if let Some(dir) = self.settings_dir.clone() {
            let mut all = crate::session::preferences::load_preferences(&dir);
            let v = all.entry(KEY.to_string()).or_insert(Value::Null);
            self.choices.save_into(v, format_picked);
            if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                self.chosen = Some(format!("That choice was not saved: {e}"));
            }
        }
    }

    /// Reads the saved choices.
    #[cfg(all(feature = "media", not(test)))]
    pub fn load_choices(&mut self, dir: &std::path::Path) {
        let all = crate::session::preferences::load_preferences(dir);
        self.load_libraries(&all);
        self.load_header_width(&all);
        if let Some(v) = all.get(KEY) {
            self.choices = Choices::from_saved(v);
        }
        if let Some(app) = all.get("app.settings") {
            if let Some(fps) = app["timecodeFps"].as_f64().filter(|f| *f > 0.0) {
                self.choices.fps = fps;
            }
            self.speed_allowed = app["playbackSpeed"] == true;
            self.attach_markers = app["attachMarkersToClips"] == true;
        }
        self.load_theme(all.get("app.settings"));
        self.load_space(all.get("app.settings"));
        self.load_beat(all.get("app.settings"));
        self.load_columns(all.get("files.columns"));
        self.load_favs(all.get("app.settings"));
        self.load_phase_wheel(all.get("app.settings"));
        self.load_quick(all.get(KEY));
        self.read_preview_choices(&all);
        self.load_spectrum(all.get(KEY), all.get("app.settings"));
    }

    /// A time typed as bar, beat and tick, in samples, when that is how times are shown.
    pub(crate) fn bars_typed(&self, text: &str, rate: f64) -> Option<f64> {
        let bars = self.choices.format == TimeFormat::Bars;
        bars.then(|| crate::bar_ruler::parse_bars(text, rate, &self.tempo_now()))
            .flatten()
    }

    /// How a typed time is read: in the format the readouts show.
    pub(crate) fn time_reading(&self) -> (crate::time_input::TimeFormat, f64) {
        use crate::time_input::TimeFormat as T;
        let format = match self.choices.format {
            TimeFormat::Time => T::Time,
            TimeFormat::Seconds => T::Seconds,
            TimeFormat::Samples => T::Samples,
            TimeFormat::Timecode => T::Timecode,
            // Typed bars are read before this is asked.
            TimeFormat::Bars => T::Time,
        };
        (format, self.choices.fps)
    }

    /// The rate and format the readouts are shown in from now on.
    pub fn set_readouts(&self) {
        let rate = if self.scene == Scene::Waveform {
            f64::from(self.wave.rate)
        } else {
            f64::from(self.session_rate)
        };
        show_times_in(self.choices.format, rate, self.choices.fps);
        if self.choices.format == TimeFormat::Bars {
            count_by(Some(self.tempo_now()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_go_out_and_back_and_leave_the_rest_alone() {
        let mut v =
            serde_json::json!({ "brushSize": 12, "timeFormat": "later", "snap": { "px": 16 } });
        let mut c = Choices::from_saved(&v);
        assert_eq!((c.px, c.snap, c.format), (16.0, true, TimeFormat::Time));
        assert!(c.pick("Edit > Snapping > To Clips"));
        assert!(c.pick("Edit > Snapping > Strength: Light (4 px)"));
        c.save_into(&mut v, false);
        assert_eq!(v["brushSize"], 12);
        assert_eq!(v["timeFormat"], "later", "not picked here, so kept");
        assert_eq!(Choices::from_saved(&v), c);
        assert!(c.pick("View > Time Format > Samples"));
        c.save_into(&mut v, true);
        assert_eq!(v["timeFormat"], "samples");
        assert_eq!(c.checked("Time Format", "Samples"), Some(true));
        assert_eq!(c.checked("Snapping", "To Clips"), Some(false));
        assert_eq!(c.checked("Snapping", "Strength: Light (4 px)"), Some(true));
    }

    #[test]
    fn readouts_match_the_web_page() {
        show_times_in(TimeFormat::Time, 48_000.0, 30.0);
        assert_eq!(readout(4505.399), "1:15:05.399");
        assert_eq!(readout(42.12), "0:42.120");
        show_times_in(TimeFormat::Samples, 48_000.0, 30.0);
        assert_eq!(readout(1.5), "72000");
        show_times_in(TimeFormat::Timecode, 48_000.0, 30.0);
        assert_eq!(readout(65.5), "00:01:05:15");
        show_times_in(TimeFormat::Seconds, 48_000.0, 30.0);
        assert_eq!(readout(1.25), "1.250");
    }

    #[test]
    fn an_overlap_crossfades_and_moving_away_takes_it_back() {
        let old = crate::multitrack::demo().swap_remove(0);
        let mut t = old.clone();
        let (a, b) = (t.clips[0].clone(), t.clips[1].clone());
        t.clips[1].start = a.start + a.length - 1.0;
        crossfade(Some(&old), &mut t, 1);
        assert!((t.clips[0].look.fade_out.length - 1.0).abs() < 1e-3);
        assert!((t.clips[1].look.fade_in.length - 1.0).abs() < 1e-3);
        let overlapped = t.clone();
        t.clips[1].start = b.start;
        crossfade(Some(&overlapped), &mut t, 1);
        assert_eq!(t.clips[0].look.fade_out.length, 0.0);
        assert_eq!(t.clips[1].look.fade_in.length, 0.0);
    }
}
