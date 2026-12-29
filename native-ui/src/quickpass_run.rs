// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! QuickPass at work: clips are heard as they play, gain and Voice Chain included, on a thread of
//! their own, and what is found is fixed with the app's own operations as one undo step.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::audio::MediaSrc;
use crate::dsp::effects::{find_spots, repair_spots, Spots};
use crate::export::mixdown::{render_mix, session_end, unique_path, MixdownRequest};
use crate::quickpass::{capitals, nouns, Step};
use crate::quickpass_edit::{clips_on, duck_op, markers_for, remove_op, shift_findings, split_op};
use crate::quickpass_scan::{
    find_all, sanitize_settings, scan_label, spot_findings, spots_request, suggest_levels,
    window_db, window_peak, ClipInfo, ClipLevels, ClipSpots, Finding,
};
use crate::session::model::Session;
use crate::shell::View;
use crate::sound::Source;

const WINDOW_MS: u64 = 10;

/// What a scan heard.
enum Heard {
    Levels(Vec<ClipLevels>),
    Spots(Vec<ClipSpots>),
}

/// Clips done, clips in all, and the spots found so far when they are counted as it goes.
type Progress = Option<(i64, i64, Option<i64>)>;

pub struct Running {
    done: Receiver<Result<Heard, String>>,
    stop: Arc<AtomicBool>,
    progress: Arc<Mutex<Progress>>,
    /// How much of all the sound was heard, in thousandths.
    share: Arc<AtomicU32>,
    info: ClipInfo,
    rate: f64,
    of_file: bool,
    /// It only suggests the two levels.
    for_levels: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Where the clips that are scanned play from.
enum From {
    Session(Box<Session>, Vec<(usize, usize)>),
    /// The open file: its sound, and each clip's start and end.
    File(Vec<Source>, Vec<(u64, u64)>),
}

impl From {
    /// How long each clip is, for the share that is done.
    fn lengths(&self) -> Vec<f64> {
        match self {
            Self::File(_, spans) => spans.iter().map(|(a, b)| (b - a) as f64).collect(),
            Self::Session(s, clips) => {
                let of = |(i, j): &(usize, usize)| {
                    let c = s.tracks.get(*i).and_then(|t| t.clips.get(*j));
                    c.map_or(0.0, |c| c.source_out.saturating_sub(c.source_in) as f64)
                };
                clips.iter().map(of).collect()
            }
        }
    }

    /// The clip `n` as it plays, in stereo, and where it starts. None when it plays nothing.
    /// `part` hears how much of it is done, from 0 to 1.
    fn hear(
        &self,
        n: usize,
        stop: &AtomicBool,
        part: impl Fn(f64),
    ) -> Result<Option<(u64, Vec<f32>)>, String> {
        match self {
            Self::File(sources, spans) => {
                let (a, b) = spans[n];
                let mut out = vec![0.0f32; b.saturating_sub(a) as usize * 2];
                let mut scratch = Vec::new();
                let blocks = out.len().div_ceil(65_536).max(1);
                for (i, block) in out.chunks_mut(65_536).enumerate() {
                    if stop.load(Ordering::Relaxed) {
                        return Err("stopped".into());
                    }
                    part(i as f64 / blocks as f64);
                    let at = a + (i * 32_768) as u64;
                    crate::sound::mix_into(sources, at, block, &mut scratch, false);
                }
                Ok((!out.is_empty()).then_some((a, out)))
            }
            Self::Session(s, clips) => {
                let (i, j) = clips[n];
                let mut alone = (**s).clone();
                let Some(clip) = alone.tracks.get(i).and_then(|t| t.clips.get(j)).cloned() else {
                    return Ok(None);
                };
                let start = clip.start;
                for (k, t) in alone.tracks.iter_mut().enumerate() {
                    match k == i {
                        true => t.clips = vec![clip.clone()],
                        false => t.clips.clear(),
                    }
                }
                let end = session_end(&alone);
                if end <= start {
                    return Ok(None);
                }
                let req = MixdownRequest {
                    range: Some((start, end)),
                    clip_only: true,
                    ..Default::default()
                };
                let mut out = Vec::with_capacity((end - start) as usize * 2);
                let each = |b: &[f32]| {
                    out.extend_from_slice(b);
                    Ok(())
                };
                render_mix(
                    &alone,
                    &req,
                    stop,
                    |a, b| part(a as f64 / b.max(1) as f64),
                    each,
                )
                .map_err(|e| e.to_string())?;
                Ok(Some((start, out)))
            }
        }
    }
}

/// Listens to each clip. A clip that cannot be read is passed over; when none could be, that is
/// said.
fn listen(
    from: &From,
    ids: &[String],
    rate: u32,
    spots: Option<Spots>,
    stop: &AtomicBool,
    (told, share): (&Mutex<Progress>, &AtomicU32),
) -> Result<Heard, String> {
    let lengths = from.lengths();
    let whole = lengths.iter().sum::<f64>().max(1.0);
    let mut before = 0.0;
    let window = (u64::from(rate) * WINDOW_MS / 1000).max(1) as usize;
    let (mut levels, mut spans) = (Vec::new(), Vec::new());
    let mut failed: Option<String> = None;
    let mut so_far = 0;
    for (n, id) in ids.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err("Scan stopped.".into());
        }
        let long = lengths.get(n).copied().unwrap_or(0.0);
        let part = |done: f64| {
            let all = (before + long * done.clamp(0.0, 1.0)) / whole;
            share.store((all * 1000.0) as u32, Ordering::Relaxed);
        };
        let heard = from.hear(n, stop, part);
        before += long;
        match (heard, spots) {
            (Ok(Some((start, audio))), Some(spots)) => {
                let one = |(a, b): (u64, u64)| ((start + a) as f64, (start + b) as f64);
                let found: Vec<_> = find_spots(&audio, 2, rate, spots)
                    .into_iter()
                    .map(one)
                    .collect();
                so_far += found.len() as i64;
                spans.push(ClipSpots {
                    clip_id: id.clone(),
                    spans: found,
                });
            }
            (Ok(Some((start, audio))), None) => {
                let wide = |v: Vec<f32>| v.into_iter().map(f64::from).collect();
                levels.push(ClipLevels {
                    clip_id: id.clone(),
                    start: start as f64,
                    window: window as f64,
                    db: wide(window_db(&audio, window)),
                    peak: wide(window_peak(&audio, window)),
                });
            }
            (Ok(None), _) => {}
            (Err(e), _) => {
                failed.get_or_insert(e);
            }
        }
        if let Ok(mut p) = told.lock() {
            let found = spots.map(|_| so_far);
            *p = Some((n as i64 + 1, ids.len() as i64, found));
        }
    }
    match failed {
        Some(e) if levels.is_empty() && spans.is_empty() => {
            Err(format!("The scan could not read the clips: {e}"))
        }
        _ if spots.is_some() => Ok(Heard::Spots(spans)),
        _ => Ok(Heard::Levels(levels)),
    }
}

fn new_id() -> String {
    crate::session::model::new_id().to_string()
}

impl View {
    pub(crate) fn quickpass_progress(&self) -> String {
        let told = self.quickpass.running.as_ref().map(|r| r.progress.lock());
        scan_label(told.and_then(|p| p.ok()).and_then(|p| *p))
    }

    /// How much of the scan is done, from 0 to 1.
    pub(crate) fn quickpass_share(&self) -> f32 {
        let run = self.quickpass.running.as_ref();
        run.map_or(0.0, |r| r.share.load(Ordering::Relaxed) as f32 / 1000.0)
    }

    /// What is to be scanned: its sound, each clip's id and track, and the rate.
    fn quickpass_from(&mut self) -> Result<(From, Vec<String>, ClipInfo, u32), String> {
        let mut info = ClipInfo::new();
        let mut ids = Vec::new();
        if self.quickpass_of_file() {
            let doc = self.wave_doc.as_ref().ok_or("No file is open.")?;
            let mut spans = Vec::new();
            for t in doc.doc["tracks"].as_array().into_iter().flatten() {
                for c in t["clips"].as_array().into_iter().flatten() {
                    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
                    let start = c["start"].as_f64().unwrap_or(0.0);
                    let end = crate::clip_edit::end_of(&doc.doc, c);
                    if end > start {
                        info.insert(text(&c["id"]), (text(&t["id"]), doc.name.clone()));
                        ids.push(text(&c["id"]));
                        spans.push((start as u64, end as u64));
                    }
                }
            }
            return Ok((From::File(doc.clip_sources(), spans), ids, info, doc.rate));
        }
        let clips = self.quickpass_clips();
        // The ids stay the same from here on, so a fix finds the clips again.
        let s = self.session_now()?;
        let numbers = self.media_numbers(&s);
        self.keep_ids(s, numbers)?;
        let s = self.session_now()?;
        let mut there = Vec::new();
        for (i, j) in clips {
            let track = &s.tracks[i];
            if let Some(c) = track.clips.get(j) {
                info.insert(c.id.to_string(), (track.id.to_string(), c.name.clone()));
                ids.push(c.id.to_string());
                there.push((i, j));
            }
        }
        let disk = self.session_on_disk(s.sample_rate)?;
        Ok((
            From::Session(Box::new(disk), there),
            ids,
            info,
            s.sample_rate,
        ))
    }

    /// Starts a scan, or one that only measures to suggest levels.
    pub fn quickpass_scan(&mut self, for_levels: bool) {
        let (from, ids, info, rate) = match self.quickpass_from() {
            Ok(v) => v,
            Err(e) => return self.went_wrong(&e),
        };
        if ids.is_empty() {
            let what = if for_levels { "measure" } else { "scan" };
            self.chosen = Some(format!("There are no clips to {what}."));
            return;
        }
        let s = self.quickpass.s();
        let counted = matches!(s.scan.as_str(), "clicks" | "clipping") && !for_levels;
        let spots = counted
            .then(|| serde_json::from_value::<Spots>(spots_request(s)).ok())
            .flatten();
        let (stop, progress) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
        let (tx, done) = channel();
        let share = Arc::new(AtomicU32::new(0));
        let (halt, told, sum) = (stop.clone(), progress.clone(), share.clone());
        std::thread::spawn(move || {
            let _ = tx.send(listen(&from, &ids, rate, spots, &halt, (&told, &sum)));
        });
        self.quickpass.running = Some(Running {
            done,
            stop,
            progress,
            share,
            info,
            rate: f64::from(rate),
            of_file: self.quickpass_of_file(),
            for_levels,
        });
    }

    pub(crate) fn quickpass_stop(&mut self) {
        self.quickpass.running = None;
        self.chosen = Some("Scan stopped.".into());
    }

    /// Takes a finished scan, if one is there. True while one is still running.
    pub fn quickpass_poll(&mut self) -> bool {
        let Some(run) = self.quickpass.running.as_ref() else {
            return false;
        };
        match run.done.try_recv() {
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {
                self.quickpass.running = None;
                self.went_wrong("The scan failed.");
            }
            Ok(heard) => self.quickpass_heard(heard),
        }
        false
    }

    /// Waits for the running scan (tests and picture rendering).
    pub fn quickpass_wait(&mut self) {
        let heard = self.quickpass.running.as_ref().map(|r| r.done.recv());
        if let Some(Ok(heard)) = heard {
            self.quickpass_heard(heard);
        }
    }

    fn quickpass_heard(&mut self, heard: Result<Heard, String>) {
        let Some(run) = self.quickpass.running.take() else {
            return;
        };
        let heard = match heard {
            Ok(h) => h,
            Err(e) => return self.went_wrong(&e),
        };
        let q = &mut self.quickpass;
        if run.for_levels {
            let Heard::Levels(levels) = heard else { return };
            let all: Vec<f64> = levels.iter().flat_map(|l| l.db.iter().copied()).collect();
            match suggest_levels(&all) {
                Some((quiet, content)) => {
                    let mut v = q.s().to_json();
                    (v["quietDb"], v["contentDb"]) = (json!(quiet), json!(content));
                    q.settings.0 = sanitize_settings(&v);
                }
                None => {
                    self.chosen = Some(
                        "There is not enough sound to suggest levels. Set them by hand.".into(),
                    );
                }
            }
            return;
        }
        let found = match heard {
            Heard::Levels(l) => find_all(&l, &run.info, q.s(), run.rate),
            Heard::Spots(l) => spot_findings(&l, &run.info, &q.s().scan),
        };
        q.clear();
        q.found = found;
        q.scanned = true;
        q.settings_view = false;
        (q.rate, q.of_file) = (run.rate, run.of_file);
        self.small.scroll.remove("quickpass:rows");
    }

    /// Fixes `list` by `action`, as one undo step.
    pub(crate) fn quickpass_fix(&mut self, list: Vec<Finding>, action: &str) {
        if list.is_empty() {
            return;
        }
        let file = self.quickpass_of_file();
        if file != self.quickpass.of_file {
            self.chosen = Some("The list is of the other editor. Press Scan again.".into());
            return;
        }
        let s = self.quickpass.s().clone();
        let [one, many] = nouns(&s.scan);
        let noun = capitals(if list.len() == 1 { one } else { many });
        let locked = "A clip there is locked. Unlock it first.".to_string();
        if action == "repair" {
            if file {
                self.chosen = Some("Repair in QuickPass works in the Multitrack view. In the Waveform editor, use Effects > Noise and Repair > Click Repair or Clip Repair.".into());
            } else {
                self.quickpass_repair(list);
            }
            return;
        }
        let (label, nothing) = match action {
            "remove" => (
                format!("Strip {noun}"),
                format!("Nothing to remove there. The {many} are shorter than the pause you keep."),
            ),
            "duck" => (
                format!("Turn Down {noun}"),
                "Nothing to turn down there. Locked clips are left alone.".into(),
            ),
            "split" => (
                format!("Split at {}", capitals(many)),
                "Nothing to split there. Locked clips are left alone.".into(),
            ),
            _ => (format!("Mark {noun}"), "Nothing to mark there.".into()),
        };
        let label = crate::fx_line::kept(label);
        let base = capitals(one);
        let make = |doc: &Value, id: &mut dyn FnMut() -> String| match action {
            "remove" => remove_op(doc, &list, &s.ripple, s.keep_ms, id).map_err(|_| locked),
            "duck" => Ok(duck_op(doc, &list, s.duck_db)),
            "split" => Ok(split_op(doc, &list, id)),
            _ => Ok(Some(
                json!({ "op": "add_markers", "markers": markers_for(doc, &list, id, &base) }),
            )),
        };
        let done = if file {
            let mut wrong = None;
            let done = self.edit_doc(label, |d| {
                d.edit(|doc, id| match make(doc, id) {
                    Ok(op) => op,
                    Err(e) => {
                        wrong = Some(e);
                        None
                    }
                })
            });
            if !done {
                self.chosen = Some(wrong.unwrap_or(nothing));
            }
            done
        } else {
            self.run_ops_said(label, &nothing, |_, doc| {
                Ok(make(doc, &mut new_id)?.into_iter().collect())
            })
        };
        if !done {
            return;
        }
        if action == "split" && !file {
            self.pick_split(&list);
        }
        let word = match action {
            "remove" => "Removed",
            "duck" => "Lowered",
            "split" => "Split",
            _ => "Marked",
        };
        let after = (action == "remove").then(|| {
            let q = &self.quickpass;
            let ids: Vec<&str> = list.iter().map(|f| f.id.as_str()).collect();
            let keep = |f: &&Finding| !ids.contains(&f.id.as_str());
            let mut rest: Vec<Finding> = q.found.iter().filter(keep).cloned().collect();
            // Last first, so each shift uses places that have not moved yet.
            let mut order = list.clone();
            order.sort_by(|a, b| b.start.total_cmp(&a.start));
            for gone in &order {
                rest = shift_findings(&rest, gone, &s.ripple, s.keep_ms, q.rate);
            }
            rest.extend(list.iter().cloned());
            rest.sort_by(|a, b| a.start.total_cmp(&b.start));
            rest
        });
        self.quickpass_fixed(&list, word, after);
    }

    /// Notes what was done to the list, and how it looked before.
    fn quickpass_fixed(
        &mut self,
        list: &[Finding],
        word: &'static str,
        after: Option<Vec<Finding>>,
    ) {
        let at = self.history.snapshot().position;
        let q = &mut self.quickpass;
        let done = q.done.clone();
        q.done.extend(list.iter().map(|f| (f.id.clone(), word)));
        let found = match after {
            Some(found) => std::mem::replace(&mut q.found, found),
            None => q.found.clone(),
        };
        q.steps.push(Step { at, found, done });
        q.picked.clear();
    }

    /// The clips that now sit on the findings stay picked after a split.
    fn pick_split(&mut self, list: &[Finding]) {
        let Ok(s) = self.session_now() else { return };
        let Ok(doc) = serde_json::to_value(&s) else {
            return;
        };
        let on = clips_on(&doc, list);
        let mut at = Vec::new();
        for (i, t) in s.tracks.iter().enumerate() {
            for (j, c) in t.clips.iter().enumerate() {
                if on.contains(&c.id.to_string()) {
                    at.push((i, j));
                }
            }
        }
        self.choose_clips(&at);
    }

    /// Each clip with chosen clicks or clipped spots gets a copy of its audio with just those
    /// repaired, and plays that. The files are never changed.
    fn quickpass_repair(&mut self, list: Vec<Finding>) {
        let Some(folder) = self.session_folder().map(|d| d.join("Repaired")) else {
            self.chosen = Some(
                "Save the session first. Repaired audio is kept in a folder next to it.".into(),
            );
            return;
        };
        let clicks = self.quickpass.s().scan == "clicks";
        let Ok(spots) = serde_json::from_value::<Spots>(spots_request(self.quickpass.s())) else {
            return;
        };
        let work = match self.repair_work(&list) {
            Ok(w) => w,
            Err(e) => return self.went_wrong(&e),
        };
        if work.is_empty() {
            self.chosen =
                Some("Repair needs a clip that is not locked, looped or stretched.".into());
            return;
        }
        let rate = self.rate_now();
        self.work("Repairing clip audio\u{2026}", move || {
            std::fs::create_dir_all(&folder)
                .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
            let mut made = Vec::new();
            for w in &work {
                let path = unique_path(&folder, &format!("{} Repaired", w.name), "wav");
                repaired_copy(w, spots, &path)?;
                made.push((crate::clip_parts::load(&path, rate)?, path));
            }
            Ok(Box::new(move |v: &mut View| {
                v.play_repaired(&work, made, &list, clicks)
            }))
        });
    }

    /// The clips of the findings that can be repaired, with the spots in each file's own samples.
    fn repair_work(&self, list: &[Finding]) -> Result<Vec<Repair>, String> {
        let now = self.session_now()?;
        let disk = self.session_on_disk(now.sample_rate)?;
        let mut out = Vec::new();
        for (i, t) in now.tracks.iter().enumerate() {
            for (j, c) in t.clips.iter().enumerate() {
                let id = c.id.to_string();
                let mine: Vec<&Finding> = list.iter().filter(|f| f.clip_id == id).collect();
                if mine.is_empty() || c.locked || c.looped.is_some() || c.stretch.is_some() {
                    continue;
                }
                let there = disk.tracks.get(i).and_then(|t| t.clips.get(j));
                let there = there.ok_or("The clip is not there.")?;
                let m = disk
                    .media_by_id(there.media_id)
                    .filter(|m| m.path.is_file())
                    .ok_or_else(|| {
                        format!("The file for \"{}\" is missing from this session.", c.name)
                    })?;
                let ratio = f64::from(m.sample_rate.max(1)) / f64::from(now.sample_rate.max(1));
                let at = |v: f64| ((v - c.start as f64) * ratio).round().max(0.0) as u64;
                out.push(Repair {
                    at: (i, j),
                    id,
                    name: c.name.clone(),
                    file: m.path.clone(),
                    stream: m.stream,
                    part: (there.source_in, there.source_out),
                    spans: mine.iter().map(|f| (at(f.start), at(f.end))).collect(),
                });
            }
        }
        Ok(out)
    }

    fn play_repaired(
        &mut self,
        work: &[Repair],
        made: Vec<((crate::waveform::WaveData, crate::audio::Audio), PathBuf)>,
        list: &[Finding],
        clicks: bool,
    ) {
        let mut tracks = self.tracks.clone();
        let here = |t: &[crate::multitrack::DemoTrack], w: &Repair| {
            let c = t.get(w.at.0).and_then(|t| t.clips.get(w.at.1));
            c.is_some_and(|c| c.more.id == w.id)
        };
        if !work.iter().all(|w| here(&tracks, w)) {
            return self
                .went_wrong("The clips changed while they were repaired. Nothing was changed.");
        }
        for (w, ((wave, audio), path)) in work.iter().zip(made) {
            let wave = Arc::new(wave);
            self.media.push(Some(wave.clone()));
            let number = self.media.len() - 1;
            self.set_pcm(&wave, audio);
            self.media_src.push((number, MediaSrc::File(path)));
            let clip = &mut tracks[w.at.0].clips[w.at.1];
            (clip.media, clip.offset) = (Some(number), 0.0);
        }
        let ids: Vec<&str> = work.iter().map(|w| w.id.as_str()).collect();
        let fixed: Vec<Finding> = list
            .iter()
            .filter(|f| ids.contains(&f.clip_id.as_str()))
            .cloned()
            .collect();
        let n = fixed.len();
        let (one, many) = match clicks {
            true => ("click", "clicks"),
            false => ("clipped spot", "clipped spots"),
        };
        let label = match n {
            1 => format!("Repair {}", capitals(one)),
            n => format!("Repair {n} {}", capitals(many)),
        };
        self.replace_tracks(crate::fx_line::kept(label), tracks);
        self.chosen = Some(format!(
            "Repaired {n} {} in {}.",
            if n == 1 { one } else { many },
            match work {
                [w] => format!("\"{}\"", w.name),
                all => format!("{} clips", all.len()),
            }
        ));
        self.quickpass_fixed(&fixed, "Repaired", None);
    }
}

/// A clip to repair.
struct Repair {
    at: (usize, usize),
    id: String,
    name: String,
    file: PathBuf,
    stream: Option<u32>,
    /// The part of the file it plays, and the spots from its start.
    part: (u64, u64),
    spans: Vec<(u64, u64)>,
}

/// Copies the part of the file a clip plays to `path`, with its spots repaired and everything else
/// untouched.
fn repaired_copy(w: &Repair, spots: Spots, path: &std::path::Path) -> Result<(), String> {
    let (from, to) = w.part;
    crate::export::region::copy_region_stream(&w.file, w.stream, from, to, path)
        .map_err(|e| e.to_string())?;
    let again = || -> Result<(), hound::Error> {
        let mut r = hound::WavReader::open(path)?;
        let spec = r.spec();
        let mut audio: Vec<f32> = r.samples::<f32>().collect::<Result<_, _>>()?;
        drop(r);
        let channels = usize::from(spec.channels);
        repair_spots(&mut audio, channels, spec.sample_rate, spots, &w.spans);
        let mut out = hound::WavWriter::create(path, spec)?;
        for v in audio {
            out.write_sample(v)?;
        }
        out.finalize()
    };
    again().map_err(|e| {
        let _ = std::fs::remove_file(path);
        e.to_string()
    })
}
