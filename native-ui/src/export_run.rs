// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Writes what the export dialogs ask for, with the app's own mixdown and encoders: to a name of
//! its own first, so a file that is replaced stays whole until the new one is done. Then the
//! chapters and markers go in, and the finished file is read back and checked.

use std::path::{Path, PathBuf};

use crate::export::chapters::{self, Chapter, Marker};
use crate::export::encode::{OutputFormat, Writer};
use crate::export::mixdown::{mixdown, MixdownRequest, MixdownResult};
use crate::export::verify;
use crate::markers::{embed_list, marker_list, Embedded, Mark};
use crate::modal::Told;
use crate::session::model::{MarkerKind, Session};
use crate::sound::Source;

/// A mix to write.
pub struct MixJob {
    pub session: Session,
    pub req: MixdownRequest,
    pub path: PathBuf,
    pub chapters: bool,
    /// Every marker, as cue points or a cue sheet.
    pub markers: bool,
    pub verify: bool,
}

/// The Waveform editor's file, or a part of it.
pub struct WaveJob {
    pub path: PathBuf,
    pub sources: Vec<Source>,
    pub range: (u64, u64),
    pub rate: u32,
    pub channels: u16,
    /// The file's own bit depth, for a format that keeps it.
    pub depth: u16,
    pub marks: Vec<Mark>,
    pub markers: bool,
    pub chapters: bool,
    pub verify: bool,
    /// The file it was opened from, whose tags, cover art and broadcast information go over.
    pub from: Option<PathBuf>,
}

/// The dialog's format as the encoders read it.
pub fn encoder_format(f: &crate::output_format::OutputFormat) -> Result<OutputFormat, String> {
    serde_json::from_value(crate::output_format::to_json(f)).map_err(|e| e.to_string())
}

pub fn has_plugins(s: &Session) -> bool {
    let of = |c: &crate::session::model::EffectChain| {
        c.slots
            .iter()
            .any(|x| x.enabled && crate::plugins::is_plugin(&x.effect))
    };
    s.tracks
        .iter()
        .any(|t| of(&t.effects) || t.clips.iter().any(|c| of(&c.effects)))
        || s.buses.iter().any(|b| of(&b.effects))
        || of(&s.master.effects)
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase();
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    low(a) == low(b) || real(a).is_some_and(|x| real(b) == Some(x))
}

/// The open file's markers as the chapter rules read them.
pub fn file_marks(doc: &crate::waveedit::WaveDoc) -> Vec<Mark> {
    let list = doc.doc["markers"].as_array().cloned().unwrap_or_default();
    let num = |m: &serde_json::Value, k: &str| m[k].as_f64().unwrap_or(0.0).max(0.0) as u64;
    let text = |m: &serde_json::Value, k: &str| m[k].as_str().unwrap_or("").to_string();
    list.iter()
        .map(|m| Mark {
            id: text(m, "id"),
            name: text(m, "name"),
            kind: serde_json::from_value(m["kind"].clone()).unwrap_or(MarkerKind::Cue),
            position: num(m, "position"),
            duration: num(m, "duration"),
            description: text(m, "description"),
            chapter: serde_json::from_value(m["chapter"].clone()).unwrap_or(None),
            contracted_duration: m["contracted_duration"].as_u64(),
            color: m["color"].as_str().map(str::to_string),
        })
        .collect()
}

/// A name beside `path` to write to first, with the same ending.
fn beside(path: &Path) -> PathBuf {
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{stem}.saving.{ext}"))
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn chapters_of(list: &[Embedded]) -> Vec<Chapter> {
    let ms = |v: f64| v.round().max(0.0) as u64;
    list.iter()
        .map(|e| Chapter {
            title: e.title.clone(),
            start_ms: ms(e.start_ms),
            end_ms: e.end_ms.map(ms),
            url: e.url.clone(),
            image: None,
        })
        .collect()
}

fn markers_of(list: &[Embedded]) -> Result<Vec<Marker>, String> {
    let all: Vec<serde_json::Value> = list
        .iter()
        .map(|e| {
            serde_json::json!({
                "title": e.title, "startMs": e.start_ms.round().max(0.0) as u64,
                "endMs": e.end_ms.map(|v| v.round().max(0.0) as u64), "url": e.url, "kind": e.kind,
            })
        })
        .collect();
    serde_json::from_value(all.into()).map_err(|e| e.to_string())
}

fn is(path: &Path, all: &[&str]) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    all.iter().any(|a| ext.eq_ignore_ascii_case(a))
}

/// What of the markers goes into the file at `tmp`. Gives what to say, and the chapters written.
fn put_marks(
    tmp: &Path,
    marks: &[Mark],
    rate: f64,
    range: Option<(f64, f64)>,
    total_ms: u64,
    (want_chapters, want_all): (bool, bool),
) -> (String, Vec<Chapter>) {
    let mut note = String::new();
    let mut written = Vec::new();
    let every = || marker_list(marks, rate, range);
    let write_all = |list: &[Embedded]| -> Result<usize, String> {
        let list = markers_of(list)?;
        let out = match is(tmp, &["wav"]) {
            true => chapters::embed_wav_markers(tmp, &list).map(|()| list.len()),
            false => chapters::embed_flac_cuesheet(tmp, &list),
        };
        out.map_err(|e| e.to_string())
    };
    // Every marker as cue points takes the place of the chapter cue points: they are among them.
    let cues = want_all && is(tmp, &["wav"]);
    if cues {
        let all = every();
        if !all.is_empty() {
            match write_all(&all) {
                Ok(n) => {
                    written = chapters_of(&all);
                    written.iter_mut().for_each(|c| c.end_ms = None);
                    note = format!(" {} added.", plural(n, "marker"));
                }
                Err(e) => note = format!(" The markers could not be added: {e}"),
            }
        }
    }
    if want_chapters && !cues && is(tmp, &["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus"]) {
        let list = chapters_of(&embed_list(marks, rate, range));
        if !list.is_empty() {
            let done = match is(tmp, &["mp3", "aac"]) {
                true => chapters::embed_mp3(tmp, &list, total_ms).map(|()| true),
                false => chapters::embed_chapters(tmp, &list),
            };
            match done {
                Ok(_) => {
                    note = format!(" {} added.", plural(list.len(), "chapter"));
                    written = list;
                }
                Err(e) => note = format!(" The chapters could not be added: {e}"),
            }
        }
    }
    if want_all && is(tmp, &["flac"]) {
        let all = every();
        if !all.is_empty() {
            note.push_str(&match write_all(&all) {
                Ok(n) => format!(" Cue sheet with {} added.", plural(n, "track")),
                Err(e) => format!(" The cue sheet could not be added: {e}"),
            });
        }
    }
    (note, written)
}

fn check(tmp: &Path, frames: u64, rate: u32, chapters: Vec<Chapter>) -> String {
    let report = verify::verify(
        tmp,
        &verify::Expect {
            frames,
            sample_rate: rate,
            chapters,
        },
    );
    if report.ok {
        return " Checked: it opens, decodes end to end and is the right length.".into();
    }
    let bad = report.checks.iter().filter(|c| !c.ok);
    let bad: Vec<String> = bad.map(|c| format!("{}: {}", c.name, c.detail)).collect();
    format!(
        " The check found a problem. {} Export it again; if it repeats, report it.",
        bad.join(" ")
    )
}

/// The finished file takes its name.
fn into_place(tmp: &Path, path: &Path) -> Result<(), String> {
    let mut moved = std::fs::rename(tmp, path);
    // Some drives do not let a file go while it plays from there.
    if moved.is_err() && crate::audio::let_go(path).unwrap_or(false) {
        moved = std::fs::rename(tmp, path);
    }
    moved.map_err(|e| {
        let _ = std::fs::remove_file(tmp);
        format!("Could not write {}: {e}", path.display())
    })
}

/// Renders the mix to `path`. None when it was stopped.
pub fn render(job: &MixJob, path: &Path, told: &Told) -> Result<Option<MixdownResult>, String> {
    let step = |d: u64, all: u64| told.share(d as f32 / all.max(1) as f32);
    let made = mixdown(&job.session, &job.req, path, &told.stop, step);
    match made {
        Ok(r) if r.cancelled => {
            let _ = std::fs::remove_file(path);
            Ok(None)
        }
        Ok(r) => Ok(Some(r)),
        Err(e) => {
            let _ = std::fs::remove_file(path);
            Err(e.to_string())
        }
    }
}

/// What was written, as what to say about each part of it.
pub struct Wrote {
    /// The chapters and markers that went in.
    pub marks: String,
    pub level: String,
    pub checked: String,
    /// Clipping, and ads that miss their length.
    pub more: String,
    pub clipped: bool,
    pub ms: u64,
}

impl Wrote {
    pub fn said(&self) -> String {
        let Self {
            marks,
            level,
            checked,
            more,
            ..
        } = self;
        format!("{marks}{level}{checked}{more}")
    }
}

/// Writes the mix. None when it was stopped.
pub fn write_mix(job: &MixJob, told: &Told) -> Result<Option<Wrote>, String> {
    let tmp = beside(&job.path);
    let Some(r) = render(job, &tmp, told)? else {
        return Ok(None);
    };
    let rate = f64::from(job.session.sample_rate);
    let range = job.req.range.map(|(a, b)| (a as f64, b as f64));
    let marks: Vec<Mark> = job.session.markers.iter().map(Mark::from).collect();
    let total_ms = (r.frames as f64 * 1000.0 / f64::from(r.sample_rate.max(1))).round() as u64;
    let want = (job.chapters, job.markers);
    let (note, written) = put_marks(&tmp, &marks, rate, range, total_ms, want);
    let level = job.req.normalize.map_or(String::new(), |n| {
        format!(
            " Brought to {} LUFS with peaks under {} dBTP.",
            n.lufs, n.peak
        )
    });
    let checked = match job.verify {
        true => check(&tmp, r.frames, r.sample_rate, written),
        false => String::new(),
    };
    into_place(&tmp, &job.path)?;
    let clipped = match r.peak > 1.0 {
        true => format!(
            " The mix clipped (peak +{:.1} dB); turn the Master down and export again.",
            20.0 * r.peak.log10()
        ),
        false => String::new(),
    };
    let ads: Vec<crate::ad_read::AdMarker> = job
        .session
        .markers
        .iter()
        .map(|m| crate::ad_read::AdMarker {
            name: m.name.clone(),
            kind: serde_json::to_value(m.kind)
                .ok()
                .and_then(|k| k.as_str().map(str::to_string))
                .unwrap_or_default(),
            duration: m.duration as f64,
            contracted_duration: m.contracted_duration.map(|v| v as f64),
        })
        .collect();
    let ads = crate::ad_read::ad_read_note(&ads, rate);
    Ok(Some(Wrote {
        marks: note,
        level,
        checked,
        more: format!("{clipped}{ads}"),
        clipped: r.peak > 1.0,
        ms: total_ms,
    }))
}

/// Writes the open file or a part of it. Gives what to say about it, or None when it was stopped.
pub fn write_wave(
    job: &WaveJob,
    format: &OutputFormat,
    told: &Told,
) -> Result<Option<String>, String> {
    let mut fmt = format.clone();
    fmt.channels = Some(fmt.channels.unwrap_or(job.channels));
    let kept = job.from.as_deref().map(crate::export::kept::Kept::of);
    let tmp = beside(&job.path);
    let fail = |e: String| {
        let _ = std::fs::remove_file(&tmp);
        e
    };
    let text = |e: crate::export::encode::EncodeError| e.to_string();
    let resolved = fmt.resolve(job.rate, 2, job.depth).map_err(text)?;
    let mut w = Writer::create(&tmp, &resolved, job.rate, 2)
        .map_err(text)
        .map_err(fail)?;
    let (a, b) = job.range;
    let chunk = u64::from(job.rate.max(1));
    let mut buf = vec![0.0f32; chunk as usize * 2];
    let mut read = Vec::new();
    let mut at = a;
    while at < b {
        if told.stopped() {
            drop(w);
            let _ = std::fs::remove_file(&tmp);
            return Ok(None);
        }
        let n = chunk.min(b - at);
        let block = &mut buf[..n as usize * 2];
        block.fill(0.0);
        crate::sound::mix_into(&job.sources, at, block, &mut read, false);
        w.write(block).map_err(text).map_err(fail)?;
        at += n;
        told.share((at - a) as f32 / (b - a).max(1) as f32);
    }
    w.finish().map_err(text).map_err(fail)?;
    let rate = f64::from(job.rate.max(1));
    let frames = ((b - a) as f64 * f64::from(resolved.rate) / rate).round() as u64;
    let total_ms = ((b - a) as f64 * 1000.0 / rate).round() as u64;
    let range = Some((a as f64, b as f64));
    // The file's own markers are kept as they were, not as a cue sheet nobody asked for.
    let wav = is(&job.path, &["wav"]);
    let want = (job.chapters && !wav, job.markers && !wav && !job.chapters);
    // The sound is what matters: a file whose tags cannot go over is saved without them. New
    // chapters go in after them, and a WAV's markers before.
    let mut lost = false;
    let mut keep = || lost |= kept.as_ref().is_some_and(|k| k.put(&tmp).is_err());
    if !wav {
        keep();
    }
    let (mut note, written) = put_marks(&tmp, &job.marks, rate, range, total_ms, want);
    if wav && job.markers {
        // To the sample, as the file had them.
        let scale = f64::from(resolved.rate) / rate;
        let to = |v: u64| (v as f64 * scale).round() as u64;
        let inside = job
            .marks
            .iter()
            .filter(|m| m.position >= a && m.position < b);
        let cues: Vec<crate::codecs::cue::Cue> = inside
            .map(|m| crate::codecs::cue::Cue {
                position: to(m.position - a),
                length: to(m.duration.min(b - m.position)),
                label: m.name.clone(),
            })
            .collect();
        if !cues.is_empty() {
            crate::codecs::cue::write_cues(&tmp, &cues)
                .map_err(|e| fail(format!("Could not save the markers: {e}")))?;
        }
    }
    if wav {
        keep();
    }
    if lost {
        note.push_str(" Its tags could not be kept.");
    }
    let left = job.marks.len().saturating_sub(written.len());
    if job.chapters && !wav && left > 0 {
        let stay = if left == 1 {
            "marker stays"
        } else {
            "markers stay"
        };
        note.push_str(&format!(
            " {left} other {stay} only while it is open: only WAV files store them."
        ));
    }
    if job.verify {
        note.push_str(&check(&tmp, frames, resolved.rate, written));
    }
    into_place(&tmp, &job.path)?;
    Ok(Some(note))
}
