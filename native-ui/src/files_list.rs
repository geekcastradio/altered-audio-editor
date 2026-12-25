// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The list in the Files panel: picking several files, sorting and sizing its columns, hearing a
//! file before it is used, and dragging files to a track, the Waveform editor, Batch Convert or a
//! library. The same rules as the web page.

use std::path::PathBuf;

use egui::{pos2, vec2, Color32, Pos2, Rect, Shape, Stroke};

use crate::multitrack::{header_w, Hit};
use crate::panel_nav::{click_selection, step_selection};
use crate::shell::{layout, r, FileRow, Scene, View, P};
use crate::theme::*;

/// Name, status, duration, sample rate and channels: the least width of each, and the usual one.
const COLS: [(f32, f32); 5] = [
    (80.0, 200.0),
    (56.0, 72.0),
    (56.0, 84.0),
    (70.0, 100.0),
    (56.0, 78.0),
];
const HEADS: [&str; 5] = ["Name", "Status", "Duration", "Sample Rate", "Channels"];
const SORTS: [&str; 5] = ["name", "status", "duration", "rate", "channels"];
/// The height of a row, and where the first file is under the panel's top.
const ROW: f32 = 20.0;
/// How far a press goes before it drags.
const FAR: f32 = 5.0;

/// What is held in the list.
#[derive(Clone, Debug)]
enum Hold {
    /// The picked files, from a press here. A press on one of several picks only it when it stays.
    Files {
        from: Pos2,
        at: Pos2,
        moved: bool,
        only: Option<usize>,
    },
    /// The edge of a column, where it was pressed and how wide the column was.
    Edge(usize, f32, f32),
    /// The bar that says where the preview is.
    Seek,
    /// A box over the empty part of the list, from this height.
    Pick(f32, Vec<usize>),
}

pub struct FilesList {
    /// The files picked besides the one in `selected_file`, which they go with.
    also: Option<(usize, Vec<usize>)>,
    anchor: Option<usize>,
    pub sort: Option<(usize, bool)>,
    widths: [f32; 5],
    hold: Option<Hold>,
    /// The list has the keyboard.
    pub focus: bool,
    pub looped: bool,
    pub auto: bool,
    /// The file that is heard, and one asked for that has not begun.
    heard: Option<PathBuf>,
    waiting: bool,
}

impl Default for FilesList {
    fn default() -> Self {
        Self {
            also: None,
            anchor: None,
            sort: None,
            widths: COLS.map(|c| c.1),
            hold: None,
            focus: false,
            looped: false,
            auto: false,
            heard: None,
            waiting: false,
        }
    }
}

fn length(f: &FileRow) -> f32 {
    f.wave.length as f32 / f.wave.rate.max(1) as f32
}

pub(crate) fn clock(seconds: f32) -> String {
    let all = (seconds * 1000.0).round() as u64;
    let (h, m) = (all / 3_600_000, all / 60_000 % 60);
    let s = format!("{:02}.{:03}", all / 1000 % 60, all % 1000);
    if h > 0 {
        format!("{h}:{m:02}:{s}")
    } else {
        format!("{m}:{s}")
    }
}

fn channels(n: usize) -> String {
    match n {
        1 => "Mono".into(),
        2 => "Stereo".into(),
        n => format!("{n} channels"),
    }
}

/// The seek bar in the preview strip.
fn seek_bar(rect: Rect) -> Rect {
    let y = rect.max.y - 32.0;
    r(rect.min.x + 84.0, y - 7.0, rect.max.x - 10.0, y + 7.0)
}

impl View {
    /// Every picked file, the one the menus act on first.
    pub fn picked_files(&self) -> Vec<usize> {
        let Some(lead) = self.selected_file.filter(|i| *i < self.files.len()) else {
            return Vec::new();
        };
        let mut all = vec![lead];
        if let Some((_, more)) = self.list.also.as_ref().filter(|(of, _)| *of == lead) {
            let there = |i: &&usize| **i < self.files.len() && **i != lead;
            all.extend(more.iter().filter(there));
        }
        all
    }

    pub fn pick_files(&mut self, all: &[usize]) {
        self.selected_file = all.first().copied();
        self.list.also = all
            .split_first()
            .filter(|(_, more)| !more.is_empty())
            .map(|(lead, more)| (*lead, more.to_vec()));
    }

    /// Puts the files in the order the list shows them.
    pub(crate) fn sort_files(&self, all: &mut [usize]) {
        let Some((by, down)) = self.list.sort else {
            return;
        };
        let f = |i: usize| &self.files[i];
        let numbers = |a: f32, b: f32| a.total_cmp(&b);
        all.sort_by(|a, b| {
            let (x, y) = (f(*a), f(*b));
            let o = match SORTS[by] {
                "duration" => numbers(length(x), length(y)),
                "rate" => x.wave.rate.cmp(&y.wave.rate),
                "channels" => x.wave.channels.cmp(&y.wave.channels),
                "status" => y.error.is_some().cmp(&x.error.is_some()),
                _ => {
                    crate::library_view::natural_cmp(&x.name.to_lowercase(), &y.name.to_lowercase())
                }
            };
            if down {
                o.reverse()
            } else {
                o
            }
        });
    }

    /// The left edge of every column, and the end of the last.
    pub(crate) fn file_columns(&self, rect: Rect) -> [f32; 6] {
        let mut x = [rect.min.x; 6];
        for i in 0..5 {
            x[i + 1] = x[i] + self.list.widths[i];
        }
        x
    }

    /// A press in the list, its headings or its preview strip. True when it was.
    pub(crate) fn files_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = layout(w, h).files;
        self.list.focus = false;
        if !rect.contains(at) || self.scene == Scene::Empty && self.files.is_empty() {
            return false;
        }
        let y = at.y - rect.min.y;
        if (50.0..72.0).contains(&y) {
            let x = self.file_columns(rect);
            if let Some(i) = (0..5).find(|i| (at.x - x[i + 1]).abs() <= 4.0) {
                self.list.hold = Some(Hold::Edge(i, at.x, self.list.widths[i]));
            } else if let Some(i) = (0..5).find(|i| (x[*i]..x[i + 1]).contains(&at.x)) {
                // Up, then down, then as they were added.
                self.list.sort = match self.list.sort {
                    Some((n, false)) if n == i => Some((i, true)),
                    Some((n, true)) if n == i => None,
                    _ => Some((i, false)),
                };
            }
            return true;
        }
        if at.y > rect.max.y - 45.0 && at.y < rect.max.y - 20.0 {
            return self.strip_pressed(rect, at);
        }
        if at.y < rect.max.y - 46.0 && self.session_pressed(rect, at) {
            return true;
        }
        if y < self.first_file() || at.y > rect.max.y - 46.0 {
            return false;
        }
        self.list.focus = true;
        let Some(i) = self.file_row_at(w, h, at) else {
            let keep = if self.ctrl || self.shift {
                self.picked_files()
            } else {
                self.pick_files(&[]);
                Vec::new()
            };
            self.list.hold = Some(Hold::Pick(y, keep));
            return true;
        };
        let picked = self.picked_files();
        let mut only = None;
        if picked.contains(&i) && !self.ctrl && !self.shift {
            // The whole group can be dragged; let go in place, only this one stays picked.
            only = Some(i);
        } else {
            self.click_file(i);
        }
        self.list.hold = Some(Hold::Files {
            from: at,
            at,
            moved: false,
            only,
        });
        true
    }

    /// Picks a row by the list rules: alone, with Ctrl one more, with Shift all from the anchor.
    fn click_file(&mut self, i: usize) {
        let text = |all: Vec<usize>| all.iter().map(usize::to_string).collect::<Vec<_>>();
        let shown = text(self.shown_files());
        let picked = text(self.picked_files());
        let anchor = self.list.anchor.map(|a| a.to_string());
        let (now, anchor) = click_selection(
            &picked,
            anchor.as_deref(),
            &i.to_string(),
            &shown,
            self.ctrl,
            self.shift,
        );
        let mut now: Vec<usize> = now.iter().filter_map(|n| n.parse().ok()).collect();
        if let Some(n) = now.iter().position(|n| *n == i) {
            now.swap(0, n);
        }
        self.list.anchor = anchor.parse().ok();
        self.pick_files(&now);
        self.auto_preview();
    }

    fn strip_pressed(&mut self, rect: Rect, at: Pos2) -> bool {
        if seek_bar(rect).expand(3.0).contains(at) {
            self.list.hold = Some(Hold::Seek);
            return true;
        }
        let k = ((at.x - rect.min.x - 4.0) / 24.0).floor();
        match k as i32 {
            0 if self.list.heard.is_some() => self.stop_preview(),
            0 => self.start_preview(0.0),
            1 => self.list.looped = !self.list.looped,
            2 => {
                self.list.auto = !self.list.auto;
                if self.list.auto {
                    self.auto_preview();
                } else {
                    self.stop_preview();
                }
            }
            _ => {}
        }
        #[cfg(all(feature = "media", not(test)))]
        if k == 1.0 || k == 2.0 {
            self.keep_preview_choices();
        }
        true
    }

    /// What a button of the preview's strip is for.
    pub(crate) fn preview_hint(&self, rect: Rect, at: Pos2) -> Option<&'static str> {
        if at.y > rect.max.y - 22.0 {
            return None;
        }
        if seek_bar(rect).expand(3.0).contains(at) {
            return Some("Seek in the preview: drag to hear the file from that spot");
        }
        match ((at.x - rect.min.x - 4.0) / 24.0).floor() as i32 {
            0 if self.list.heard.is_some() => Some("Stop Preview"),
            0 => Some("Play Preview of the selected file"),
            1 => Some("Loop Preview"),
            2 => Some("Auto-Play: preview a file when you select it"),
            _ => None,
        }
    }

    /// The file the preview plays: the one picked, when it is alone and on disk.
    fn preview_file(&self) -> Option<(PathBuf, f32)> {
        let picked = self.picked_files();
        let [i] = picked[..] else {
            return None;
        };
        let f = Some(&self.files[i]).filter(|f| f.error.is_none())?;
        Some((f.path.clone()?, length(f)))
    }

    fn start_preview(&mut self, from: f32) {
        let Some((path, _)) = self.preview_file() else {
            if self.picked_files().len() == 1 {
                self.chosen = Some("Save the file first to hear it here.".into());
            }
            return;
        };
        self.drive.want_preview = Some(Some((path.clone(), f64::from(from))));
        self.list.heard = Some(path);
        self.list.waiting = true;
    }

    fn stop_preview(&mut self) {
        if self.list.heard.take().is_some() {
            self.drive.want_preview = Some(None);
        }
    }

    fn auto_preview(&mut self) {
        if !self.list.auto {
            return;
        }
        match self.preview_file() {
            Some((path, _)) if self.list.heard.as_ref() != Some(&path) => self.start_preview(0.0),
            Some(_) => {}
            None => self.stop_preview(),
        }
    }

    /// Follows the preview: once it has ended it starts again, or is over.
    pub(crate) fn preview_tick(&mut self) {
        let Some(path) = self.list.heard.clone() else {
            return;
        };
        if self.drive.playing.as_ref() == Some(&path) {
            self.list.waiting = false;
        } else if self.drive.playing.is_some() {
            // The Drive Manager took it over.
            self.list.heard = None;
        } else if !self.list.waiting && self.drive.want_preview.is_none() {
            self.list.heard = None;
            if self.list.looped && !self.playing {
                self.drive.want_preview = Some(Some((path.clone(), 0.0)));
                self.list.heard = Some(path);
                self.list.waiting = true;
            }
        }
    }

    /// The pointer moved with something of the list held.
    pub(crate) fn files_dragged(&mut self, w: f32, h: f32, to: Pos2) -> bool {
        let rect = layout(w, h).files;
        match &mut self.list.hold {
            None => return false,
            Some(Hold::Edge(i, from, was)) => {
                let wide = (*was + to.x - *from).round();
                self.list.widths[*i] = wide.clamp(COLS[*i].0, 800.0);
            }
            Some(Hold::Files {
                from, at, moved, ..
            }) => {
                *moved |= (to - *from).length() >= FAR;
                *at = to;
            }
            Some(Hold::Seek) => {}
            Some(Hold::Pick(from, keep)) => {
                let (a, b) = (from.min(to.y - rect.min.y), from.max(to.y - rect.min.y));
                let mut now = keep.clone();
                let first = self.first_file();
                for (row, i) in self.shown_files().into_iter().enumerate() {
                    let top = first + row as f32 * ROW;
                    if top + ROW >= a && top <= b && b - a >= 4.0 && !now.contains(&i) {
                        now.push(i);
                    }
                }
                self.pick_files(&now);
            }
        }
        true
    }

    pub(crate) fn files_released(&mut self) {
        let (w, h) = self.size;
        let Some(hold) = self.list.hold.take() else {
            return;
        };
        match hold {
            Hold::Seek => {
                let bar = seek_bar(layout(w, h).files);
                let at = self.last_at.map_or(bar.min.x, |p| p.x);
                let share = ((at - bar.min.x) / bar.width()).clamp(0.0, 1.0);
                if let Some((_, long)) = self.preview_file() {
                    self.start_preview(share * long);
                }
            }
            Hold::Files {
                moved: false,
                only: Some(i),
                ..
            } => {
                self.list.anchor = Some(i);
                self.pick_files(&[i]);
                self.auto_preview();
            }
            Hold::Files {
                at, moved: true, ..
            } => self.drop_picked(w, h, at),
            _ => {}
        }
    }

    /// The picked files were let go at `at`.
    fn drop_picked(&mut self, w: f32, h: f32, at: Pos2) {
        let l = layout(w, h);
        let picked = self.in_shown_order();
        let paths: Vec<PathBuf> = picked
            .iter()
            .filter_map(|i| self.files[*i].path.clone())
            .collect();
        if l.files.contains(at) {
        } else if l.batch.contains(at) {
            self.batch.add(paths);
        } else if l.libs.contains(at) {
            let bin = self.library_bin_at(at);
            self.add_to_library(&paths, bin.as_deref());
        } else if l.editor.contains(at) {
            match self.scene {
                Scene::Multitrack => {
                    self.place_files(w, h, at, &picked);
                }
                Scene::Waveform => {
                    if let Some(i) = picked.first() {
                        self.open_file(*i);
                    }
                }
                _ => {}
            }
        }
    }

    fn in_shown_order(&self) -> Vec<usize> {
        let picked = self.picked_files();
        let shown = self.shown_files();
        let mut all: Vec<usize> = shown.into_iter().filter(|i| picked.contains(i)).collect();
        all.extend(
            picked
                .iter()
                .filter(|i| !all.contains(i))
                .copied()
                .collect::<Vec<_>>(),
        );
        all
    }

    /// Where files let go at `at` land: the track (None for a new one under the last), and when.
    fn landing(&self, w: f32, h: f32, at: Pos2) -> (Option<usize>, f32) {
        let e = layout(w, h).editor;
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let hit = crate::multitrack::hit(e, tracks, buses, self.timeline(), at);
        let track = match hit {
            Hit::Header(i)
            | Hit::Clip(i, _)
            | Hit::Lane(i)
            | Hit::Button(i, _)
            | Hit::Auto(i, _)
            | Hit::Pick(i, _)
            | Hit::Edge(i) => Some(i),
            _ => None,
        };
        let start = if at.x < e.min.x + header_w() {
            0.0
        } else {
            let t = crate::multitrack::time_at(e, self.mt_view, at.x).max(0.0);
            self.snapped(w, h, t, &[], None).unwrap_or(t)
        };
        (track.filter(|i| tracks[*i].midi.is_none()), start)
    }

    /// Puts files on the timeline as one step: one after another from `at`, or each on a track of
    /// its own when that is what the setting says.
    pub fn place_files(&mut self, w: f32, h: f32, at: Pos2, files: &[usize]) -> bool {
        let (track, start) = self.landing(w, h, at);
        self.put_files(track, start, files, self.drop_side_by_side)
    }

    pub(crate) fn put_files(
        &mut self,
        track: Option<usize>,
        start: f32,
        files: &[usize],
        side: bool,
    ) -> bool {
        // What could not be read has nothing to put down.
        let ready = |i: &&usize| self.files.get(**i).is_some_and(|f| f.error.is_none());
        let files: Vec<usize> = files.iter().filter(ready).copied().collect();
        if files.is_empty() {
            return false;
        }
        let mut after = self.tracks.clone();
        let mut track = track.unwrap_or(after.len());
        let (first, mut at) = (track, start);
        let mut made = Vec::new();
        for i in files {
            let f = &self.files[i];
            let (wave, name, path) = (f.wave.clone(), f.name.clone(), f.path.clone());
            let there = |m: &Option<std::sync::Arc<crate::waveform::WaveData>>| {
                m.as_ref().is_some_and(|m| std::sync::Arc::ptr_eq(m, &wave))
            };
            let edited = f.doc.as_ref().is_some_and(|d| d.edited);
            let number = self.media.iter().position(there).unwrap_or_else(|| {
                self.media.push(Some(wave.clone()));
                let n = self.media.len() - 1;
                // A file that was not changed here is used where it is; anything else is saved with
                // the session.
                let src = match (path.filter(|_| !edited), self.pcm_of(&wave)) {
                    (Some(p), _) => Some(crate::audio::MediaSrc::File(p)),
                    (None, Some(pcm)) => Some(crate::audio::MediaSrc::Audio(pcm, name.clone())),
                    _ => None,
                };
                self.media_src.extend(src.map(|s| (n, s)));
                n
            });
            while after.len() <= track {
                let n = after.len();
                after.push(crate::model::new_track(n, &format!("Track {}", n + 1)));
            }
            let long = length(&self.files[i]);
            let clip = crate::shell::plain_clip(name, at, long, number);
            after[track].clips.push(clip);
            made.push((track, after[track].clips.len() - 1));
            self.end = self.end.max(at + long);
            if side {
                track += 1;
            } else {
                at += long;
            }
        }
        let label = match made.len() {
            1 => "Add Clip",
            n => crate::fx_line::kept(format!("Add {n} Clips")),
        };
        self.arrange(label, after);
        self.selected_track = Some(first);
        self.choose_clips(&made);
        true
    }

    /// An arrow, Home, End or Delete while the list has the keyboard. False for other keys.
    pub(crate) fn files_key(&mut self, w: f32, h: f32, press: &crate::keys::Press) -> bool {
        if !self.list.focus || press.ctrl || press.alt {
            return false;
        }
        let shown = self.shown_files();
        let step = match press.key.as_str() {
            "ArrowDown" => 1,
            "ArrowUp" => -1,
            "Home" => i64::MIN / 2,
            "End" => i64::MAX / 2,
            "Delete" | "Backspace" if !press.shift && self.selected_file.is_none() => {
                let Some(i) = self.picked_session else {
                    return false;
                };
                self.close_session_row(i);
                return true;
            }
            "Delete" | "Backspace" if !press.shift && self.selected_file.is_some() => {
                self.close_picked_files();
                return true;
            }
            _ => return false,
        };
        let names: Vec<String> = shown.iter().map(usize::to_string).collect();
        let from = self.selected_file.map(|i| i.to_string());
        let next = step_selection(&names, from.as_deref(), step);
        let Some(i) = next.and_then(|n| n.parse::<usize>().ok()) else {
            return true;
        };
        let kept = std::mem::replace(&mut self.shift, press.shift);
        self.click_file(i);
        self.shift = kept;
        // The row is scrolled into view.
        let all = shown.len();
        let fit = ((layout(w, h).files.height() - 138.0) / ROW).max(1.0) as usize;
        if let Some(row) = shown.iter().position(|n| *n == i).filter(|r| *r >= fit) {
            self.quick.first = (self.quick.first + row + 1 - fit).min(all);
        }
        true
    }

    /// Takes every picked file off the list. The one the Waveform editor shows stays.
    pub(crate) fn close_picked_files(&mut self) {
        let mut all = self.picked_files();
        all.sort_unstable();
        if all.is_empty() {
            self.chosen = Some("Pick a file in the list first".into());
            return;
        }
        let mut why = None;
        for i in all.into_iter().rev() {
            let f = &self.files[i];
            if std::sync::Arc::ptr_eq(&f.wave, &self.wave) {
                why = Some("That file is open in the editor. Open another one first");
            } else if f.of_session.is_none() && f.doc.as_ref().is_some_and(|d| d.edited) {
                why = Some("That file has changes that are not saved. Open it and save it first");
            } else {
                self.files.remove(i);
            }
        }
        self.pick_files(&[]);
        self.list.anchor = None;
        self.chosen = why.map(str::to_string).or(self.chosen.take());
    }

    /// The headings, what the wider columns say, the preview strip and the count.
    pub(crate) fn draw_files(&self, p: &P, rect: Rect) {
        let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(rect));
        let p = &P { p: &inside };
        let x = self.file_columns(rect);
        let hy = rect.min.y + 50.0;
        p.rect(r(rect.min.x, hy + 1.0, rect.max.x, hy + 21.0), SURFACE_2);
        for i in 0..5 {
            let on = self.list.sort.is_some_and(|s| s.0 == i);
            let ink = if on || (i == 0 && self.list.sort.is_none()) {
                TEXT
            } else {
                TEXT_DIM
            };
            let pad = if i == 0 { 6.0 } else { 8.0 };
            let used = p.text(x[i] + pad, hy + 11.0, HEADS[i], FONT_SIZE_SMALL, ink);
            if let Some((_, down)) = self.list.sort.filter(|s| s.0 == i) {
                let tip = if down { "\u{25be}" } else { "\u{25b4}" };
                p.text(x[i] + pad + used + 4.0, hy + 11.0, tip, 9.0, ink);
            }
            p.vline(x[i + 1], hy + 1.0, hy + 21.0, BORDER);
        }
        let bottom = rect.max.y - 46.0;
        self.draw_sessions(p, rect);
        let first = self.first_file();
        for (row, i) in self.shown_files().into_iter().enumerate() {
            let y = rect.min.y + first + row as f32 * ROW;
            if y + ROW > bottom {
                break;
            }
            let f = &self.files[i];
            let cy = y + ROW / 2.0;
            if f.error.is_some() {
                continue;
            }
            let of = [
                clock(length(f)),
                format!("{} Hz", f.wave.rate),
                channels(f.wave.channels),
            ];
            for (k, text) in of.iter().enumerate() {
                if k == 2 {
                    p.text(x[4] + 8.0, cy, text, FONT_SIZE_SMALL, TEXT_DIM);
                } else {
                    p.text_right(x[k + 3] - 6.0, cy, text, FONT_SIZE_SMALL, TEXT_DIM);
                }
            }
        }
        if let (Some(Hold::Pick(from, _)), Some(to)) = (&self.list.hold, self.last_at) {
            let of = r(rect.min.x + 2.0, rect.min.y + from, rect.max.x - 2.0, to.y);
            p.p.rect_filled(of, 0.0, Color32::from_white_alpha(13));
        }
        self.draw_strip(p, rect);
    }

    fn draw_strip(&self, p: &P, rect: Rect) {
        let y = rect.max.y - 32.0;
        p.rect(r(rect.min.x, y - 12.0, rect.max.x, y + 11.0), SURFACE_1);
        let playing = self.list.heard.is_some();
        let one = self.preview_file();
        let ink = |on: bool| if on { ACCENT } else { TEXT_DIM };
        let cx = |k: usize| rect.min.x + 16.0 + k as f32 * 24.0;
        if playing {
            let b = Rect::from_center_size(pos2(cx(0), y), vec2(8.0, 8.0));
            p.rect(b, ACCENT);
        } else {
            let c = if one.is_some() { TEXT } else { TEXT_FAINT };
            crate::icons::draw(p, "files6", cx(0), y, 13.0, c);
        }
        crate::icons::draw(p, "files7", cx(1), y, 13.0, ink(self.list.looped));
        crate::icons::draw(p, "files8", cx(2), y, 13.0, ink(self.list.auto));
        let bar = seek_bar(rect);
        let long = one.as_ref().map_or(0.0, |o| o.1);
        let mut share = if playing && long > 0.0 {
            (self.drive.position as f32 / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let (Some(Hold::Seek), Some(at)) = (&self.list.hold, self.last_at) {
            share = ((at.x - bar.min.x) / bar.width()).clamp(0.0, 1.0);
        }
        let at = bar.min.x + share * bar.width();
        let line = |a: f32, b: f32, c: Color32| {
            p.rect(r(a, bar.center().y - 1.5, b, bar.center().y + 1.5), c);
        };
        line(bar.min.x, bar.max.x, SURFACE_3);
        if long > 0.0 {
            line(bar.min.x, at, ACCENT);
            p.p.circle_filled(pos2(at, bar.center().y), 5.0, ACCENT);
        }
        let picked = self.picked_files().len();
        let bad = self.files.iter().filter(|f| f.error.is_some()).count();
        let mut right = rect.max.x - 8.0;
        for (n, text, ink) in [
            (bad, format!("{bad} with errors"), DANGER),
            (self.reading, format!("Reading {}", self.reading), PLAYHEAD),
            (picked, format!("{picked} selected"), TEXT_DIM),
        ] {
            if n > 0 {
                let y = rect.max.y - 10.0;
                p.text_right(right, y, &text, FONT_SIZE_SMALL, ink);
                right -= crate::form::measure(&text, FONT_SIZE_SMALL, false) + 10.0;
            }
        }
    }

    /// While files are dragged: their names by the pointer, and where each would land.
    pub(crate) fn draw_files_drag(&self, p: &P, w: f32, h: f32) {
        let Some(Hold::Files {
            at, moved: true, ..
        }) = &self.list.hold
        else {
            return;
        };
        let files = self.in_shown_order();
        let words = match files[..] {
            [i] => self.files[i].name.clone(),
            _ => format!("{} files", files.len()),
        };
        let e = layout(w, h).editor;
        if self.scene == Scene::Multitrack && e.contains(*at) {
            let (track, start) = self.landing(w, h, *at);
            let tl = self.timeline();
            let long = crate::rows::length(&self.tracks, &self.master.buses);
            let top = e.min.y + 96.0 + tl.head - crate::multitrack::scrolled(e, long, tl);
            let places = crate::rows::places(&self.tracks, &self.master.buses);
            let on = |i: usize| {
                let what = crate::rows::What::Track(i);
                places.iter().find(|q| q.what == what)
            };
            let (y, high) = match track.and_then(on) {
                Some(q) => (top + q.top, q.high - crate::rows::GAP),
                None => (top + long, 60.0),
            };
            let left = e.min.x + header_w();
            let lanes = r(left, e.min.y + 96.0, e.max.x - 14.0, e.max.y - 32.0);
            let q = p.p.with_clip_rect(lanes);
            let mut t = start;
            for i in &files {
                let long = length(&self.files[*i]);
                let b = r(
                    tl.x(left, t),
                    y,
                    tl.x(left, t + long).max(tl.x(left, t) + 4.0),
                    y + high,
                );
                q.rect_filled(b, 0.0, ACCENT.gamma_multiply(0.2));
                let ring = [
                    b.min,
                    pos2(b.max.x, b.min.y),
                    b.max,
                    pos2(b.min.x, b.max.y),
                    b.min,
                ];
                q.extend(Shape::dashed_line(
                    &ring,
                    Stroke::new(1.0, ACCENT),
                    4.0,
                    3.0,
                ));
                if self.drop_side_by_side {
                    break;
                }
                t += long;
            }
        }
        crate::lane_tools::tip(p.p, *at, &words);
    }

    /// Whether files are being dragged, so the window shows the closed hand.
    pub(crate) fn dragging_files(&self) -> bool {
        matches!(self.list.hold, Some(Hold::Files { moved: true, .. }))
    }

    /// The edge of a column under `at`.
    pub(crate) fn over_file_edge(&self, w: f32, h: f32, at: Pos2) -> bool {
        let rect = layout(w, h).files;
        let x = self.file_columns(rect);
        rect.contains(at)
            && (50.0..72.0).contains(&(at.y - rect.min.y))
            && x[1..].iter().any(|x| (at.x - x).abs() <= 4.0)
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    fn keep_preview_choices(&mut self) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        let mut all = crate::session::preferences::load_preferences(&dir);
        all.insert("files.preview.loop".into(), self.list.looped.into());
        all.insert("files.preview.autoplay".into(), self.list.auto.into());
        if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
            self.chosen = Some(format!("That was not saved: {e}"));
        }
    }

    /// Loop and Auto-Play as they were left.
    pub(crate) fn read_preview_choices(
        &mut self,
        all: &std::collections::BTreeMap<String, serde_json::Value>,
    ) {
        let on = |k: &str| all.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        self.list.looped = on("files.preview.loop");
        self.list.auto = on("files.preview.autoplay");
    }
}
