// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The session's reference video in the native window: attaching it, where it starts, and what
//! time of it plays at the playhead. The rules are the web interface's (`src/app/video.ts`).

use crate::form::{Face, Form};
use crate::multitrack::SessionVideo;
use crate::shell::{Scene, View};
use crate::theme::*;
use egui::Rect;
use std::path::PathBuf;

/// The menu row that writes the session's sound into a copy of the video.
pub const MIXDOWN: &str = "File > Export > Mixdown Into Video...";

/// The time in the video that plays at `at` seconds of the session, or `None` before the video
/// has started and after it has ended (show black, not a stale picture).
pub fn video_time(at: f64, offset: f64, duration: f64) -> Option<f64> {
    let t = at - offset;
    if !t.is_finite() || t < 0.0 || (duration > 0.0 && t > duration) {
        return None;
    }
    Some(t)
}

/// Why there is no picture at `at`, or `None` when the video is showing.
pub fn waiting(at: f64, offset: f64, duration: f64) -> Option<&'static str> {
    if video_time(at, offset, duration).is_some() {
        None
    } else if at < offset {
        Some("The video starts later than the playhead.")
    } else {
        Some("The playhead is past the end of the video.")
    }
}

/// Hours:minutes:seconds:frames, the way picture editors read time.
pub fn timecode(seconds: f64, fps: f64) -> String {
    let rate = if fps > 0.0 { fps } else { 25.0 };
    let whole = (seconds * rate).round().max(0.0) as u64;
    let base = (rate.round() as u64).max(1);
    let secs = whole / base;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        whole % base
    )
}

pub const ID: &str = "video";
/// The part of the tab under Details, among those opened by hand.
const DETAILS: &str = "video-details";
const NOT_SHOWN: &str = "Not shown: ";

/// Where the choice of a hardware decoder is kept.
#[cfg(all(feature = "video", not(test)))]
const HARDWARE: &str = "video.hardware";
/// Where the choice to color pictures on the graphics card is kept.
#[cfg(all(feature = "video", feature = "window", not(test)))]
const CARD: &str = "video.gpu";
/// A graphics card is being used for the first time. Still there at the next start: the program
/// ended while it was, so the plain way is used until the person ticks the box again.
#[cfg(all(feature = "video", feature = "window", not(test)))]
const TRYING: &str = "video.gpuTrying";
/// The card has shown a video here without trouble.
#[cfg(all(feature = "video", feature = "window", not(test)))]
const PROVEN: &str = "video.gpuWorks";

/// The choices a video is opened with: the built-in decoder first, a hardware one first, and
/// pictures colored on the graphics card.
#[cfg(all(feature = "video", not(test)))]
pub fn decoders() -> (bool, bool, bool) {
    (
        altered_os_video::prefer_built_in(),
        altered_os_video::prefer_hardware(),
        on_card(),
    )
}

/// Pictures are colored on the graphics card: chosen, and there is one.
#[cfg(all(feature = "video", not(test)))]
pub fn on_card() -> bool {
    #[cfg(feature = "window")]
    return crate::video_gpu::chosen() && crate::video_gpu::ready();
    #[cfg(not(feature = "window"))]
    return false;
}

fn is_video(path: &std::path::Path) -> bool {
    crate::open_rules::is_video_file(&path.to_string_lossy())
}

impl View {
    /// Makes `path` the session's video, as one undo step. The same video again changes nothing.
    pub fn set_video(&mut self, path: PathBuf) -> bool {
        if self.scene != Scene::Multitrack
            || self.master.video.as_ref().is_some_and(|v| v.path == path)
        {
            return false;
        }
        // Another file in its place starts where that one did.
        let offset = self.master.video.as_ref().map_or(0.0, |v| v.offset);
        self.change_video("Open Video", Some(SessionVideo { path, offset }));
        true
    }

    pub(crate) fn change_video(&mut self, label: &'static str, after: Option<SessionVideo>) {
        let before = self.master.video.clone();
        if before == after {
            return;
        }
        self.edit(crate::edits::Edit::Video {
            before,
            after,
            label,
        });
    }

    /// The Video tab (`src/panels/video/VideoPanel.svelte`): the picture, where the video starts,
    /// and what the file is. The picture itself is drawn over the box that takes its presses.
    pub(crate) fn video_form(&self, f: &mut Form) {
        let of_session = self.scene != Scene::Waveform;
        let video = self.master.video.as_ref().filter(|_| of_session);
        let alone = self.video_name().filter(|_| video.is_none());
        let w = f.width();
        if video.is_none() && alone.is_none() {
            f.para(
                "No video yet. Pick one to line your edit up against the picture.",
                TEXT_DIM,
            );
            let b = f.at(0.0, w, 22.0);
            f.button(b, "Open Video\u{2026}", self.has_session(), "video:open");
            return;
        }
        if !self.prefs.video_picture {
            f.empty("The video picture is off in Edit > Settings > Video. The video's sound plays as usual.");
        }
        let open = self.small.closed.iter().any(|c| c == DETAILS);
        let facts = self.video_facts();
        // Wide enough for everything on one row.
        let one_row = w >= 470.0;
        if self.prefs.video_picture {
            let under = match (video.is_some(), one_row) {
                (true, false) => 92.0,
                _ => 64.0,
            };
            // The details take room from the picture, down to a point; then the panel scrolls.
            let lines = 1 + usize::from(facts.is_some());
            let more =
                lines as f32 * 16.0 + 24.0 + if cfg!(feature = "window") { 21.0 } else { 0.0 };
            let under = under + if open { more } else { 0.0 };
            let high = (f.body.max.y - f.y - f.scroll - under).max(60.0);
            let b = f.at(0.0, w, high);
            f.fill(b, egui::Color32::BLACK);
            f.press(b, "video:picture");
            f.gap(high + 6.0);
        }
        let mut x = 0.0;
        if let Some(v) = video {
            let words = "Starts at (s)";
            let wide = crate::form::measure(words, FONT_SIZE_SMALL, false) + 6.0;
            let b = f.at(0.0, wide, 22.0);
            f.text(b, words, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            let room = (w - wide - 136.0).clamp(44.0, 90.0);
            let b = f.at(wide, room, 22.0);
            f.field(b, &format!("{}", v.offset), "number:starts");
            x = wide + room + 4.0;
            let b = f.at(x, 70.0, 22.0);
            f.button(b, "Change\u{2026}", true, "video:open");
            let b = f.at(x + 74.0, 58.0, 22.0);
            f.button(b, "Remove", true, "video:remove");
            x += 136.0;
            if !one_row {
                f.gap(28.0);
                x = 0.0;
            }
        }
        if self.prefs.video_picture {
            let (own, full) = (86.0, 80.0);
            if one_row {
                x = x.max(w - own - full - 4.0);
            }
            let b = f.at(x, own, 22.0);
            let words = if self.video_large {
                "Close Window"
            } else {
                "Own Window"
            };
            f.button(b, words, true, "video:large");
            let b = f.at(x + own + 4.0, full, 22.0);
            f.button(b, "Full Screen", true, "video:full");
        }
        f.gap(28.0);
        let (now, long) = (f64::from(self.playhead), self.video_long());
        let offset = video.map_or(0.0, |v| v.offset);
        let mark = if open {
            "\u{25BE} Details"
        } else {
            "\u{25B8} Details"
        };
        let b = f.at(0.0, 66.0, 18.0);
        f.press(b, "video:details");
        f.text(b, mark, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        // Trouble shows whether the details are open or not.
        let trouble = facts.clone().filter(|t| t.starts_with(NOT_SHOWN));
        let why = waiting(now, offset, long).filter(|_| long > 0.0);
        if let Some(said) = trouble.or(why.map(String::from)) {
            let b = f.at(70.0, w - 70.0, 18.0);
            f.text(b, &said, FONT_SIZE_SMALL, TEXT_FAINT, Face::Plain);
        }
        f.gap(20.0);
        if !open {
            return;
        }
        let path = video.map(|v| v.path.display().to_string());
        for line in path.or(alone).into_iter().chain(facts) {
            let b = f.at(0.0, w, 16.0);
            f.text(b, &line, 11.0, TEXT_FAINT, Face::Plain);
            f.gap(16.0);
        }
        #[cfg(all(feature = "video", not(test)))]
        {
            f.gap(3.0);
            let b = f.at(0.0, w, 18.0);
            let words = "Try hardware decoding for smoother playback";
            let on = altered_os_video::prefer_hardware();
            f.tick(b, on, words, "video:hardware");
            #[cfg(feature = "window")]
            {
                f.gap(21.0);
                let b = f.at(0.0, w, 18.0);
                let words = "Draw pictures with the graphics card";
                match crate::video_gpu::ready() {
                    true => f.tick(b, crate::video_gpu::chosen(), words, "video:card"),
                    false => f.text(
                        b,
                        "No graphics card was found to color pictures on.",
                        FONT_SIZE_SMALL,
                        TEXT_FAINT,
                        Face::Plain,
                    ),
                }
            }
            f.gap(21.0);
        }
    }

    /// At the start: when the last run ended while the graphics card was new to it, the card is
    /// left alone.
    #[cfg(all(feature = "video", feature = "window", not(test)))]
    fn card_ended_badly(&mut self) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static LOOKED: AtomicBool = AtomicBool::new(false);
        if LOOKED.swap(true, Ordering::Relaxed) || self.saved_value(TRYING) != true {
            return;
        }
        for key in [TRYING, CARD, HARDWARE] {
            self.save_value(key, serde_json::json!(false));
        }
        let why = "The program closed while the graphics card was showing a video, so video uses the processor now. The Video panel can turn the card on again.";
        self.went_wrong(why);
        self.say_center(why.into(), None);
    }

    /// A video is opened with the card (`Some(false)`), has played well with it (`Some(true)`), or
    /// the program closes as it should (None).
    #[cfg(all(feature = "video", feature = "window", not(test)))]
    pub(crate) fn card_in_use(&mut self, well: Option<bool>) {
        let (trying, works) = (
            self.saved_value(TRYING) == true,
            self.saved_value(PROVEN) == true,
        );
        match well {
            Some(false) if !works && !trying => self.save_value(TRYING, serde_json::json!(true)),
            Some(false) => {}
            _ => {
                if trying {
                    self.save_value(TRYING, serde_json::json!(false));
                }
                if well == Some(true) && !works {
                    self.save_value(PROVEN, serde_json::json!(true));
                }
            }
        }
    }

    /// Settings > Video: which decoder, how sharp the picture is while it plays, and the log.
    #[cfg(all(feature = "video", not(test)))]
    pub(crate) fn use_video_settings(&mut self, app: &serde_json::Value) {
        let on = |k: &str| app[k] == true;
        altered_os_video::set_prefer_built_in(on("videoBuiltIn"));
        #[cfg(feature = "window")]
        {
            self.card_ended_badly();
            // On unless it was turned off: opening a video falls back by itself where a card, or
            // its decoder, cannot do it.
            crate::video_gpu::choose(self.saved_value(CARD) != false);
        }
        let hardware = self.saved_value(HARDWARE);
        altered_os_video::set_prefer_hardware(hardware.as_bool().unwrap_or_else(on_card));
        let mode = app["videoResolution"].as_str().unwrap_or("auto");
        self.video_sharp.set(crate::video::Sharpness::of(mode));
        // The program starts the log by itself when it starts; a change here takes effect at once.
        let log = on("videoLog");
        if self.video_log.replace(log).is_some_and(|was| was != log) {
            let path = self.settings_dir.as_ref();
            let path = path.map(|d| d.join("video-playback.log")).filter(|_| log);
            if let Some(p) = &path {
                let _ = std::fs::remove_file(p);
            }
            if let Err(e) = altered_os_video::set_log(path.as_deref()) {
                self.went_wrong(&e);
            }
        }
    }

    /// The name of the video that is open, how long it is, and how its pictures are coming.
    fn video_name(&self) -> Option<String> {
        #[cfg(all(feature = "video", not(test)))]
        return self.video.as_ref().map(|v| v.name.clone());
        #[cfg(not(all(feature = "video", not(test))))]
        None
    }

    fn video_long(&self) -> f64 {
        #[cfg(all(feature = "video", not(test)))]
        if let Some(v) = &self.video {
            return v.info.duration;
        }
        0.0
    }

    fn video_facts(&self) -> Option<String> {
        #[cfg(all(feature = "video", not(test)))]
        {
            let v = self.video.as_ref()?;
            if let Some(e) = v.error() {
                return Some(format!("{NOT_SHOWN}{e}"));
            }
            let (i, s) = (&v.info, v.stats());
            let mut out = format!(
                "{}x{} | {} fps",
                i.width,
                i.height,
                (i.fps * 100.0).round() / 100.0
            );
            if !i.codec.is_empty() {
                out.push_str(&format!(" | {}", i.codec));
            }
            if let Some(does) = v.card_does() {
                out.push_str(&format!(" | {does}"));
            }
            if s.frames > 0 {
                out.push_str(&format!(" | {:.0} ms a picture", s.average_ms()));
            }
            if s.late > 0 {
                out.push_str(&format!(" | {} late", s.late));
            }
            Some(out)
        }
        #[cfg(not(all(feature = "video", not(test))))]
        None
    }

    /// Where the tab's picture goes.
    pub fn video_stage(&self, rect: Rect) -> Option<Rect> {
        self.small_form(ID, rect).hits_of("video:picture")
    }

    /// A double click on the picture in its tab fills the screen with it.
    pub(crate) fn video_double(&mut self, w: f32, h: f32, at: egui::Pos2) -> bool {
        let rect = self.dock.rect(w, h, ID);
        let front = self.dock.is_front(ID) && rect.contains(at);
        let on = front && self.video_stage(rect).is_some_and(|s| s.contains(at));
        if on {
            self.video_act("full");
        }
        on
    }

    pub(crate) fn video_act(&mut self, rest: &str) {
        match rest {
            "large" => {
                self.video_large = !self.video_large;
                (self.video_full, self.video_straight) = (false, false);
            }
            "full" => {
                // From the panel, and not with a window that was open already.
                self.video_straight = !self.video_large;
                (self.video_large, self.video_full) = (true, true);
            }
            "details" => match self.small.closed.iter().position(|c| c == DETAILS) {
                Some(i) => drop(self.small.closed.remove(i)),
                None => self.small.closed.push(DETAILS.into()),
            },
            // One press on the picture is the first half of a double click.
            "picture" => {}
            "clip" => {
                if let Some(at) = self.chosen_clips().first().copied() {
                    self.use_video_of_clip(at);
                }
            }
            "file" => {
                let file = self.selected_file.and_then(|i| self.files.get(i));
                if let Some(path) = file.and_then(|f| f.path.clone()) {
                    self.use_video(path);
                }
            }
            "open" => self.want_video_file = true,
            #[cfg(all(feature = "video", not(test)))]
            "hardware" => {
                let on = !altered_os_video::prefer_hardware();
                altered_os_video::set_prefer_hardware(on);
                self.save_value(HARDWARE, serde_json::json!(on));
            }
            #[cfg(all(feature = "video", feature = "window", not(test)))]
            "card" => {
                let on = !crate::video_gpu::chosen();
                crate::video_gpu::choose(on);
                self.save_value(CARD, serde_json::json!(on));
            }
            _ => match rest.strip_prefix("use:") {
                Some(path) => self.use_video(path.into()),
                None => self.remove_video(),
            },
        }
    }

    /// The videos in the Files panel, each once.
    pub(crate) fn listed_videos(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        for path in self.files.iter().filter_map(|f| f.path.as_ref()) {
            if is_video(path) && !out.contains(path) {
                out.push(path.clone());
            }
        }
        out
    }

    /// The video file a clip's sound is from.
    pub(crate) fn video_of_clip(&self, (i, j): (usize, usize)) -> Option<PathBuf> {
        let wave = self.media.get(self.tracks[i].clips[j].media?)?.as_ref()?;
        let its = |f: &&crate::shell::FileRow| std::sync::Arc::ptr_eq(&f.wave, wave);
        let path = self.files.iter().find(its)?.path.clone()?;
        is_video(&path).then_some(path)
    }

    /// The clips that play the sound of the video the session shows.
    fn clips_of_video(&self) -> Vec<(usize, usize)> {
        let Some(video) = &self.master.video else {
            return Vec::new();
        };
        let clips = self.tracks.iter().enumerate();
        let all = clips.flat_map(|(i, t)| (0..t.clips.len()).map(move |j| (i, j)));
        all.filter(|at| self.video_of_clip(*at).as_ref() == Some(&video.path))
            .collect()
    }

    /// Runs a command that deletes clips. The picture goes with the last of its sound.
    pub(crate) fn taking_video(&mut self, run: impl FnOnce(&mut Self)) {
        self.video_goes = true;
        run(self);
        self.video_goes = false;
    }

    /// The step, taking the video with it when it takes the last of the video's sound.
    pub(crate) fn with_its_video(&mut self, mut e: crate::edits::Edit) -> crate::edits::Edit {
        use crate::edits::Edit;
        if self.clips_of_video().is_empty() {
            return e;
        }
        let was = (self.tracks.clone(), self.master.clone());
        crate::edits::apply(&mut self.tracks, &mut self.master, &e);
        let left = !self.clips_of_video().is_empty();
        (self.tracks, self.master) = was;
        if left {
            return e;
        }
        self.chosen = Some(
            "The video went with its sound. Undo brings both back. To keep the picture, mute the clip instead."
                .into(),
        );
        if let Edit::Session { after, .. } = &mut e {
            std::sync::Arc::make_mut(after).drop_video();
            return e;
        }
        Edit::WithVideo {
            edit: Box::new(e),
            before: self.master.video.clone(),
            after: None,
        }
    }

    /// The step, with the video of the clip it puts down when the session has no video.
    pub(crate) fn with_new_video(&mut self, e: crate::edits::Edit) -> crate::edits::Edit {
        if self.master.video.is_some() || self.listed_videos().is_empty() {
            return e;
        }
        let clips = |v: &Self| {
            let all = v.tracks.iter().enumerate();
            let all = all.flat_map(|(i, t)| (0..t.clips.len()).map(move |j| (i, j)));
            let its = all.filter_map(|at| Some((v.video_of_clip(at)?, at)));
            let start = |(path, (i, j)): (PathBuf, (usize, usize))| {
                let c = &v.tracks[i].clips[j];
                (path, f64::from(c.start - c.offset))
            };
            its.map(start).collect::<Vec<_>>()
        };
        let had = clips(self);
        let was = (self.tracks.clone(), self.master.clone());
        crate::edits::apply(&mut self.tracks, &mut self.master, &e);
        let has = clips(self);
        (self.tracks, self.master) = was;
        // A video whose sound is there already was left without its picture on purpose.
        let new = has.into_iter().find(|n| had.iter().all(|h| h.0 != n.0));
        let Some((path, start)) = new else {
            return e;
        };
        let offset = (start * 1000.0).round() / 1000.0;
        crate::edits::Edit::WithVideo {
            edit: Box::new(e),
            before: None,
            after: Some(SessionVideo { path, offset }),
        }
    }

    /// Takes the video out of the session, and the clips of its sound with it, as one step.
    fn remove_video(&mut self) {
        let gone = self.clips_of_video();
        if gone.is_empty() {
            return self.change_video("Remove Video", None);
        }
        let mut after = self.tracks.clone();
        for (i, j) in gone.into_iter().rev() {
            after[i].clips.remove(j);
        }
        self.taking_video(|v| v.arrange("Remove Video", after));
        (self.selected_clip, self.also) = (None, None);
        self.chosen = Some("The video and its sound are removed. Undo brings both back.".into());
    }

    /// Makes `path` the video the session shows, lined up with the first clip of its sound. With
    /// no such clip it starts where the one before it did, and its sound goes on a track.
    fn use_video(&mut self, path: PathBuf) {
        let clips = self.tracks.iter().enumerate();
        let mut at = clips.flat_map(|(i, t)| (0..t.clips.len()).map(move |j| (i, j)));
        match at.find(|at| self.video_of_clip(*at).as_ref() == Some(&path)) {
            Some(at) => self.use_video_of_clip(at),
            None => {
                self.set_video(path.clone());
                #[cfg(all(feature = "media", not(test)))]
                if self.sounds(&path) {
                    self.insert_video_sound(&path);
                }
                self.show_panel(ID);
            }
        }
    }

    /// Whether the file has been read and has sound.
    #[cfg(all(feature = "media", not(test)))]
    fn sounds(&self, path: &std::path::Path) -> bool {
        let its = |f: &&crate::shell::FileRow| f.path.as_deref() == Some(path);
        let file = self.files.iter().find(its);
        file.is_some_and(|f| f.wave.length > 0)
    }

    /// The same, lined up with this clip.
    fn use_video_of_clip(&mut self, at: (usize, usize)) {
        let Some(path) = self.video_of_clip(at) else {
            return;
        };
        let clip = &self.tracks[at.0].clips[at.1];
        // To the millisecond, as the Starts At box shows it.
        let offset = (f64::from(clip.start - clip.offset) * 1000.0).round() / 1000.0;
        self.change_video("Change Video", Some(SessionVideo { path, offset }));
        self.show_panel(ID);
    }

    /// The menu of the video's bar: another video, or none.
    pub(crate) fn video_rows(&self) -> Vec<crate::context::Item> {
        use crate::context::Item;
        vec![
            Item::sub("Change Video", self.video_choices()),
            Item::new("Remove Video", "video:remove"),
        ]
    }

    /// With no video there is no bar to press, so the ruler and the lanes have the way to one.
    pub(crate) fn add_video_row(&self, rows: &mut Vec<crate::context::Item>) {
        use crate::context::Item;
        if self.master.video.is_none() {
            rows.push(Item::sep());
            rows.push(Item::sub("Add Video", self.video_choices()));
        }
    }

    fn video_choices(&self) -> Vec<crate::context::Item> {
        use crate::context::Item;
        let now = self.master.video.as_ref().map(|v| &v.path);
        let name = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned());
        let mut others: Vec<Item> = self
            .listed_videos()
            .iter()
            .filter_map(|p| {
                let act = format!("video:use:{}", p.display());
                Some(Item::new(&name(p)?, &act).check(now == Some(p)))
            })
            .collect();
        if !others.is_empty() {
            others.push(Item::sep());
        }
        others.push(Item::new("Choose File...", "video:open"));
        others
    }

    /// What was typed in the Starts At box. Words that are not a number change nothing.
    pub fn set_video_start(&mut self, text: &str) {
        let Some(mut v) = self.master.video.clone() else {
            return;
        };
        match text.trim().parse::<f64>() {
            Ok(offset) if offset.is_finite() => {
                v.offset = offset;
                self.change_video("Move Video", Some(v));
            }
            _ => self.chosen = Some("Type the start as a number of seconds".into()),
        }
    }
}
