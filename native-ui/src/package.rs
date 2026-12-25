// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Publish Package in the native window: one folder holding the mixed episode (chapters
//! inside, the file read back and checked) and the files to copy into a podcast host. Nothing is
//! sent anywhere. The file texts, the chapter list and the checks are the app's own code.

use crate::export_run::{write_mix, MixJob};
use crate::markers::Mark;
use crate::modal::Told;
use crate::multitrack::{DemoMarker, MarkKind};
use crate::publish::{self, EpisodeInfo};
use crate::session::model::MarkerKind;
use std::path::{Path, PathBuf};

/// Everything the package needs, taken from the dialog and the session.
pub struct PublishRequest {
    pub episode: EpisodeInfo,
    /// The package's own folder, made when it is not there.
    pub folder: PathBuf,
    /// The episode's audio, to a file in that folder.
    pub job: MixJob,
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

/// Makes the package: the folder, the audio (mixed, brought to the loudness, chapters inside, read
/// back and checked) and the text files. Gives what to tell the person, or None when it was stopped.
pub fn make(req: &PublishRequest, told: &Told) -> Result<Option<String>, String> {
    let new = !req.folder.exists();
    std::fs::create_dir_all(&req.folder).map_err(|e| e.to_string())?;
    let wrote = match write_mix(&req.job, told) {
        Ok(Some(w)) => w,
        other => {
            // A folder made for nothing goes again; one that was there is left as it was.
            if new {
                let _ = std::fs::remove_dir(&req.folder);
            }
            return other.map(|_| None);
        }
    };
    let name = req.job.path.file_name().unwrap_or_default();
    let name = name.to_string_lossy();
    let marks: Vec<Mark> = req.job.session.markers.iter().map(Mark::from).collect();
    // The files to copy into a podcast host.
    for f in publish::package_files(
        &req.episode,
        &name,
        wrote.ms as f64,
        &marks,
        f64::from(req.job.session.sample_rate),
        wrote.checked.trim(),
    ) {
        let name = Path::new(&f.name)
            .file_name()
            .ok_or("a package file has no name")?;
        std::fs::write(req.folder.join(name), f.content).map_err(|e| e.to_string())?;
    }
    Ok(Some(format!(
        "Exported {name}.{}{}{} Package ready in {}.{}",
        wrote.marks,
        wrote.level,
        wrote.checked,
        req.folder.display(),
        wrote.more
    )))
}
