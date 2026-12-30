// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Sound the app's own readers do not know, as in AVI and WMV files: the system decodes it, and a
//! WAV of it in the cache's Streams folder is what opens.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Whether the sound of this file comes from the system.
pub fn needs_system(path: &Path) -> bool {
    let named = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["avi", "wmv", "asf"]
            .iter()
            .any(|k| e.eq_ignore_ascii_case(k))
    });
    named || crate::codecs::sniff(path) == Some(crate::codecs::Sniffed::Convert)
}

/// The sound of `source`, decoded by the system and written as a WAV in `folder`. The name carries
/// a short code of the source path, so two files with the same name in different folders never
/// share a copy. Asking again gives the same file as long as the source has not changed.
pub fn convert(source: &Path, folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder)
        .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::cache_clean::key(source).hash(&mut h);
    let stem = source
        .file_stem()
        .map_or_else(|| "video".into(), |s| s.to_string_lossy().into_owned());
    let dest = folder.join(format!(
        "{} {:08x}.wav",
        clean_name(&stem),
        h.finish() as u32
    ));
    let src_time = std::fs::metadata(source).and_then(|m| m.modified()).ok();
    reuse_or_write(&dest, src_time, |part| decode_to_wav(source, part))
}

/// Characters a file name cannot hold, plus anything unprintable, become `_`.
pub fn clean_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim().trim_end_matches('.');
    if s.is_empty() {
        "Audio".into()
    } else {
        s.into()
    }
}

/// Returns `dest` if it is a finished copy newer than `source_time`; otherwise runs `write`
/// into a `.part` file and moves it into place, so a stopped copy never looks finished.
pub fn reuse_or_write(
    dest: &Path,
    source_time: Option<std::time::SystemTime>,
    write: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let fresh = std::fs::metadata(dest).ok().is_some_and(|m| {
        m.len() > 0
            && match (m.modified().ok(), source_time) {
                (Some(copy), Some(src)) => copy >= src,
                _ => true,
            }
    });
    if fresh {
        return Ok(dest.to_path_buf());
    }
    let part = dest.with_extension("part");
    if let Err(e) = write(&part) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&part, dest)
        .map_err(|e| format!("Could not finish {}: {e}", dest.display()))?;
    Ok(dest.to_path_buf())
}

/// Writes the system-decoded sound of `source` to `part` as a 16-bit WAV.
fn decode_to_wav(source: &Path, part: &Path) -> Result<(), String> {
    use std::cell::RefCell;
    let writer: RefCell<Option<hound::WavWriter<std::io::BufWriter<std::fs::File>>>> =
        RefCell::new(None);
    let frames = altered_os_mf_read::read_audio(
        source,
        |f| {
            let spec = hound::WavSpec {
                channels: f.channels,
                sample_rate: f.rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            *writer.borrow_mut() =
                Some(hound::WavWriter::create(part, spec).map_err(|e| e.to_string())?);
            Ok(())
        },
        |samples| match writer.borrow_mut().as_mut() {
            Some(w) => samples
                .iter()
                .try_for_each(|s| w.write_sample(*s))
                .map_err(|e| e.to_string()),
            None => Err("The decoder gave sound before its format.".into()),
        },
    )?;
    if frames == 0 {
        return Err("This file has no sound the system could decode.".into());
    }
    writer
        .into_inner()
        .ok_or_else(|| "No sound was written.".to_string())?
        .finalize()
        .map_err(|e| e.to_string())
}
