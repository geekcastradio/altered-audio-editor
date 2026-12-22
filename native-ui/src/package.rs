// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Publish Package in the native window: one folder holding the mixed episode (chapters
//! inside, the file read back and checked) and the files to copy into a podcast host. Nothing is
//! sent anywhere. The file texts, the chapter list and the checks are the app's own code.

use crate::export::encode::{FormatKind, Mp3Mode, OutputFormat, Writer};
use crate::markers::{self, Mark};
use crate::multitrack::{DemoMarker, MarkKind};
use crate::publish::{self, EpisodeInfo};
use crate::session::model::MarkerKind;
use crate::sound::{end_frame, mix_into, Source};
use std::path::{Path, PathBuf};

/// A loudness to bring the mix to: integrated LUFS and the true peak ceiling in dBTP.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub lufs: f64,
    pub peak: f64,
}

/// Everything the package needs, taken from the dialog and the session.
pub struct PublishRequest {
    pub episode: EpisodeInfo,
    /// The folder the dialog names; the package goes in a folder of the episode's name inside it.
    pub folder: PathBuf,
    pub kind: FormatKind,
    pub mp3_kbps: u16,
    pub mp3_variable: bool,
    pub level: Option<Level>,
    /// Write at this sample rate (None keeps the mix's) and with this many channels (None keeps two).
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    /// An episode already in the folder is replaced (the person said so).
    pub replace: bool,
    pub sources: Vec<Source>,
    pub rate: u32,
    pub markers: Vec<DemoMarker>,
}

/// A name for the folder and files: letters, digits and single dashes. Accented letters become
/// their plain letter (the web page does this with Unicode decomposition; this covers the Latin
/// letters of Western languages).
pub fn slug_of(title: &str) -> String {
    let mut s = String::new();
    for ch in title.chars() {
        match fold(ch) {
            Some(f) => s.push_str(f),
            None if ch.is_ascii_alphanumeric() => s.push(ch),
            None => s.push('-'),
        }
    }
    // Runs of dashes become one; none at either end.
    let mut out = String::new();
    for ch in s.chars() {
        if ch == '-' && out.ends_with('-') {
            continue;
        }
        out.push(ch);
    }
    let out = out.trim_matches('-');
    let out: String = out.chars().take(80).collect();
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "episode".into()
    } else {
        out.into()
    }
}

/// The plain letter for an accented Latin one (what NFKD followed by dropping the marks gives for
/// these).
fn fold(c: char) -> Option<&'static str> {
    Some(match c {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => "A",
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => "C",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'Ď' => "D",
        'ď' => "d",
        'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => "E",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => "G",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'Ì' | 'Í' | 'Î' | 'Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => "I",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => "i",
        'Ñ' | 'Ń' | 'Ņ' | 'Ň' => "N",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ō' | 'Ŏ' | 'Ő' => "O",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ŏ' | 'ő' => "o",
        'Ŕ' | 'Ř' => "R",
        'ŕ' | 'ř' => "r",
        'Ś' | 'Ŝ' | 'Ş' | 'Š' => "S",
        'ś' | 'ŝ' | 'ş' | 'š' => "s",
        'Ţ' | 'Ť' => "T",
        'ţ' | 'ť' => "t",
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => "U",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'Ý' | 'Ÿ' => "Y",
        'ý' | 'ÿ' => "y",
        'Ź' | 'Ż' | 'Ž' => "Z",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

/// The markers as the app's chapter and package code sees them (positions in samples at `rate`).
pub fn marks_of(list: &[DemoMarker], rate: f64) -> Vec<Mark> {
    list.iter()
        .map(|m| Mark {
            id: m.id.clone(),
            name: m.name.clone(),
            kind: match m.kind {
                MarkKind::Cue => MarkerKind::Cue,
                MarkKind::Subclip => MarkerKind::Subclip,
                MarkKind::Chapter => MarkerKind::Chapter,
                MarkKind::AdSlot => MarkerKind::AdSlot,
                MarkKind::SocialClip => MarkerKind::SocialClip,
                MarkKind::CdTrack => MarkerKind::CdTrack,
                MarkKind::CartTimer => MarkerKind::CartTimer,
            },
            position: (f64::from(m.position) * rate).round().max(0.0) as u64,
            duration: (f64::from(m.duration) * rate).round().max(0.0) as u64,
            description: String::new(),
            chapter: None,
            contracted_duration: None,
            color: None,
        })
        .collect()
}

/// How loud the mix is (integrated LUFS) and its highest true peak (dBTP), read a second at a time.
pub fn measure(sources: &[Source], rate: u32) -> Result<(f64, f64), String> {
    use ebur128::{EbuR128, Mode};
    let mut meter = EbuR128::new(2, rate, Mode::I | Mode::TRUE_PEAK).map_err(|e| e.to_string())?;
    let end = end_frame(sources);
    let chunk = u64::from(rate.max(1));
    let mut buf = vec![0.0f32; chunk as usize * 2];
    let mut read = Vec::new();
    let mut at = 0;
    while at < end {
        let frames = chunk.min(end - at) as usize;
        let b = &mut buf[..frames * 2];
        b.fill(0.0);
        mix_into(sources, at, b, &mut read, false);
        meter.add_frames_f32(b).map_err(|e| e.to_string())?;
        at += frames as u64;
    }
    let lufs = meter.loudness_global().map_err(|e| e.to_string())?;
    let peak = (0..2)
        .filter_map(|c| meter.true_peak(c).ok())
        .fold(0.0f64, f64::max);
    let peak_db = if peak > 0.0 {
        20.0 * peak.log10()
    } else {
        f64::NEG_INFINITY
    };
    Ok((lufs, peak_db))
}

/// The gain that brings a mix to the target, held back so its true peak stays under the limit
/// (the app's own rule). Silence is left alone.
pub fn gain_for(lufs: f64, peak: f64, level: Level) -> f32 {
    if !lufs.is_finite() || !peak.is_finite() {
        return 1.0;
    }
    let want = level.lufs - lufs;
    let room = level.peak - peak;
    10f64.powf(want.min(room).clamp(-60.0, 60.0) / 20.0) as f32
}

/// Makes the package: the folder, the audio (mixed, brought to the loudness, chapters inside, read
/// back and checked) and the text files. Returns what to tell the person.
pub fn make(req: &PublishRequest) -> Result<String, String> {
    let slug = slug_of(&req.episode.title);
    let ext = req.kind.extension();
    let folder = req.folder.join(&slug);
    let audio_name = format!("{slug}.{ext}");
    let audio = folder.join(&audio_name);
    if audio.exists() && !req.replace {
        return Err(format!(
            "{} already has {audio_name}. Make the package again and choose Replace to write over it.",
            folder.display()
        ));
    }
    if audio.exists() {
        std::fs::remove_file(&audio).map_err(|e| format!("could not replace {audio_name}: {e}"))?;
    }
    if req.sources.is_empty() {
        return Err("Nothing to publish: no clip has audio that plays".into());
    }
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // Loudness first: the mix is measured, then written with one fixed gain.
    let mut level_note = String::new();
    let gain = match req.level {
        Some(l) => {
            let (lufs, peak) = measure(&req.sources, req.rate)?;
            let g = gain_for(lufs, peak, l);
            level_note = format!(
                " Brought to {} LUFS with peaks under {} dBTP.",
                l.lufs, l.peak
            );
            g
        }
        None => 1.0,
    };
    let fmt = OutputFormat {
        kind: req.kind,
        bit_depth: match req.kind {
            FormatKind::Wav => Some(32),
            FormatKind::Flac | FormatKind::Aiff | FormatKind::Caf => Some(24),
            _ => None,
        },
        sample_rate: req.sample_rate,
        channels: req.channels,
        mp3_bitrate: req.mp3_kbps,
        mp3_mode: if req.mp3_variable {
            Mp3Mode::Vbr
        } else {
            Mp3Mode::Cbr
        },
        ..OutputFormat::default()
    };
    let resolved = fmt.resolve(req.rate, 2, 32).map_err(|e| e.to_string())?;
    let mut w = Writer::create(&audio, &resolved, req.rate, 2).map_err(|e| e.to_string())?;
    let end = end_frame(&req.sources);
    let chunk = u64::from(req.rate.max(1));
    let mut buf = vec![0.0f32; chunk as usize * 2];
    let mut read = Vec::new();
    let mut at = 0;
    while at < end {
        let frames = chunk.min(end - at) as usize;
        let b = &mut buf[..frames * 2];
        b.fill(0.0);
        mix_into(&req.sources, at, b, &mut read, false);
        for s in b.iter_mut() {
            *s = (*s * gain).clamp(-1.0, 1.0);
        }
        w.write(b).map_err(|e| e.to_string())?;
        at += frames as u64;
    }
    w.finish().map_err(|e| e.to_string())?;
    let duration_ms = end as f64 / f64::from(req.rate.max(1)) * 1000.0;
    // Chapters go inside the file.
    let session_rate = f64::from(req.rate.max(1));
    let marks = marks_of(&req.markers, session_rate);
    let list = markers::embed_list(&marks, session_rate, None);
    let mut written = Vec::new();
    let mut chapter_note = String::new();
    if !list.is_empty() {
        let chapters: Vec<crate::export::chapters::Chapter> = list
            .iter()
            .map(|e| crate::export::chapters::Chapter {
                title: e.title.clone(),
                start_ms: e.start_ms.round().max(0.0) as u64,
                end_ms: e.end_ms.map(|v| v.round().max(0.0) as u64),
                url: e.url.clone(),
                image: None,
            })
            .collect();
        match crate::export::chapters::embed_chapters(&audio, &chapters) {
            Ok(true) => {
                chapter_note = format!(
                    " {} {} added.",
                    chapters.len(),
                    if chapters.len() == 1 {
                        "chapter"
                    } else {
                        "chapters"
                    }
                );
                written = chapters;
            }
            Ok(false) => {}
            Err(e) => chapter_note = format!(" The chapters could not be added: {e}"),
        }
    }
    // The finished file is read back and checked.
    let report = crate::export::verify::verify(
        &audio,
        &crate::export::verify::Expect {
            frames: (end as f64 * f64::from(resolved.rate) / f64::from(req.rate.max(1))).round()
                as u64,
            sample_rate: resolved.rate,
            chapters: written,
        },
    );
    let checked = if report.ok {
        "Checked: it opens, decodes end to end and is the right length.".to_string()
    } else {
        let bad: Vec<String> = report
            .checks
            .iter()
            .filter(|c| !c.ok)
            .map(|c| format!("{}: {}", c.name, c.detail))
            .collect();
        format!("The check found a problem. {}", bad.join(" "))
    };
    // The files to copy into a podcast host.
    for f in publish::package_files(
        &req.episode,
        &audio_name,
        duration_ms.round(),
        &marks,
        session_rate,
        &checked,
    ) {
        let name = Path::new(&f.name)
            .file_name()
            .ok_or("a package file has no name")?;
        std::fs::write(folder.join(name), f.content).map_err(|e| e.to_string())?;
    }
    Ok(format!(
        "Exported {audio_name}.{chapter_note}{level_note} {checked} Package ready in {}.",
        folder.display()
    ))
}

#[cfg(test)]
mod tests {}
