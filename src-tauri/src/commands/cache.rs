// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Settings > Media and Cache: where the app keeps its working files
//! and how much room they take. Only the waveform drawings are cleared
//! from here: they are rebuilt on demand. Edit results, untitled files
//! and recordings stay, since an open file or session may still use them.

use std::path::{Path, PathBuf};

use crate::app_core::AppCore;
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager, State};

use super::session::{OpenSession, ParkedSessions};
use super::wave::{OpenWave, ParkedWaves};
use crate::session::model::Session;

#[derive(Debug, Clone, Serialize)]
pub struct CacheFolder {
    pub name: String,
    pub bytes: u64,
    /// Safe to clear from Settings.
    pub clearable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheInfo {
    pub path: PathBuf,
    pub folders: Vec<CacheFolder>,
}

fn size(p: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(p) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Folders the app writes, with what each one holds.
const FOLDERS: [(&str, bool); 6] = [
    ("peaks", true),
    ("spectral", false),
    ("wave-fx", false),
    ("streams", false),
    ("untitled", false),
    ("recordings", false),
];

/// File in the app config folder that holds a folder the user picked.
use crate::app_core::CACHE_FOLDER_SETTING as FOLDER_SETTING;

/// Where working files go (see [`crate::app_core::AppCore::cache_root`]).
pub fn cache_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.state::<crate::app_core::AppCore>().cache_root()
}

/// Uses `path` for working files from now on (None goes back to the
/// default). Files already made stay where they are; drawings are rebuilt.
#[tauri::command]
pub fn cache_set_folder(app: State<'_, AppCore>, path: Option<String>) -> Result<(), String> {
    let cfg = app.config_dir()?;
    std::fs::create_dir_all(&cfg).map_err(|e| e.to_string())?;
    let file = cfg.join(FOLDER_SETTING);
    match path.filter(|p| !p.trim().is_empty()) {
        Some(p) => {
            let dir = PathBuf::from(&p);
            std::fs::create_dir_all(&dir).map_err(|e| format!("Can't use that folder: {e}"))?;
            let probe = dir.join(".write-test");
            std::fs::write(&probe, b"x").map_err(|e| format!("That folder isn't writable: {e}"))?;
            let _ = std::fs::remove_file(probe);
            std::fs::write(file, p).map_err(|e| e.to_string())
        }
        None => match std::fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        },
    }
}

#[tauri::command]
pub async fn cache_info(app: State<'_, AppCore>) -> Result<CacheInfo, String> {
    let dir = app.cache_root()?;
    spawn_blocking(move || CacheInfo {
        folders: FOLDERS
            .iter()
            .map(|(n, c)| CacheFolder {
                name: (*n).to_string(),
                bytes: size(&dir.join(n)),
                clearable: *c,
            })
            .collect(),
        path: dir,
    })
    .await
    .map_err(|e| e.to_string())
}

/// Deletes the waveform drawings. Returns the bytes freed.
#[tauri::command]
pub async fn cache_clear_peaks(app: State<'_, AppCore>) -> Result<u64, String> {
    let dir = app.cache_root()?.join("peaks");
    spawn_blocking(move || {
        let freed = size(&dir);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        }
        Ok(freed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Result folders whose files a session can point at. Untitled files and recordings are
/// never touched here: they can be work that was not saved anywhere else.
const RESULT_FOLDERS: [&str; 3] = ["spectral", "wave-fx", "streams"];

/// Files younger than this stay, so a result made a moment ago is never taken.
const KEEP_NEWER_THAN_SECS: u64 = 24 * 60 * 60;

fn key(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn add_session_files(
    keep: &mut std::collections::HashSet<PathBuf>,
    s: &Session,
    base: Option<&Path>,
) {
    for m in &s.media {
        keep.insert(key(&m.path));
        if let (Some(rel), Some(b)) = (&m.relative_path, base) {
            keep.insert(key(&b.join(rel)));
        }
    }
}

/// The files a saved session file lists, read from its JSON without loading it as a session.
fn saved_session_files(path: &Path, keep: &mut std::collections::HashSet<PathBuf>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    let base = path.parent();
    for m in v
        .get("media")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
    {
        if let Some(p) = m.get("path").and_then(|p| p.as_str()) {
            keep.insert(key(Path::new(p)));
        }
        if let (Some(r), Some(b)) = (m.get("relative_path").and_then(|p| p.as_str()), base) {
            keep.insert(key(&b.join(r)));
        }
    }
}

/// Deletes files in `dir` that are not in `keep` and are older than `min_age`. Returns the
/// bytes freed.
fn clear_unused_in(
    dir: &Path,
    keep: &std::collections::HashSet<PathBuf>,
    min_age: std::time::Duration,
) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut freed = 0;
    for e in entries.flatten() {
        let p = e.path();
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            freed += clear_unused_in(&p, keep, min_age);
            let _ = std::fs::remove_dir(&p);
            continue;
        }
        let old = meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|a| a >= min_age);
        if old && !keep.contains(&key(&p)) && std::fs::remove_file(&p).is_ok() {
            freed += meta.len();
        }
    }
    freed
}

/// Characters a file name cannot hold, plus anything unprintable, become `_`.
fn clean_name(name: &str) -> String {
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
fn reuse_or_write(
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

/// The sound of one audio stream of a file, copied out as a WAV in the cache's Streams folder
/// and named `name`. Asking again for the same stream gives the same file, as long as the
/// source has not changed, so opening a stream twice never makes a second copy.
#[tauri::command]
pub async fn cache_stream_copy(
    app: State<'_, AppCore>,
    source: PathBuf,
    stream: u32,
    to: u64,
    name: String,
) -> Result<PathBuf, String> {
    let folder = app.cache_root()?.join("streams");
    spawn_blocking(move || {
        std::fs::create_dir_all(&folder)
            .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
        let dest = folder.join(format!("{}.wav", clean_name(&name)));
        let src_time = std::fs::metadata(&source).and_then(|m| m.modified()).ok();
        reuse_or_write(&dest, src_time, |part| {
            crate::export::region::copy_whole_stream(&source, Some(stream), to, part)
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The sound of an AVI, WMV or similar file, decoded by the system and written as a WAV in the
/// cache's Streams folder. The name carries a short code of the source path, so two files with
/// the same name in different folders never share a copy. Asking again gives the same file as
/// long as the source has not changed.
#[tauri::command]
pub async fn cache_convert_video(
    app: State<'_, AppCore>,
    source: PathBuf,
) -> Result<PathBuf, String> {
    use std::hash::{Hash, Hasher};
    let folder = app.cache_root()?.join("streams");
    spawn_blocking(move || {
        std::fs::create_dir_all(&folder)
            .map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        key(&source).hash(&mut h);
        let stem = source
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "video".into());
        let dest = folder.join(format!(
            "{} {:08x}.wav",
            clean_name(&stem),
            h.finish() as u32
        ));
        let src_time = std::fs::metadata(&source).and_then(|m| m.modified()).ok();
        reuse_or_write(&dest, src_time, |part| decode_to_wav(&source, part))
    })
    .await
    .map_err(|e| e.to_string())?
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

/// What each file is, judged by its first bytes: "audio" (the app reads it), "convert" (Windows decodes
/// its sound, as with AVI and WMV) or null. Used for files whose extension says nothing.
#[tauri::command]
pub async fn sniff_files(paths: Vec<PathBuf>) -> Vec<Option<String>> {
    spawn_blocking(move || {
        paths
            .iter()
            .map(|p| crate::codecs::sniff(p).map(|k| k.name().to_string()))
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// One working file that was shrunk: the session should use `to` from now on.
#[derive(Debug, Clone, Serialize)]
pub struct Compressed {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// Files this young may still be written to, so they are left for the next save.
const COMPRESS_MIN_AGE_SECS: u64 = 10;

/// Writes each of `paths` that is a WAV in the Recordings or Untitled folder as a
/// checked FLAC beside it, and returns the pairs that worked. The WAVs stay where they
/// are (Undo can still point at them); Clear Unused removes them a day later. Files an
/// open or set-aside Waveform file or set-aside session uses are left alone.
#[tauri::command]
pub async fn cache_compress(
    app: State<'_, AppCore>,
    parked_sessions: State<'_, ParkedSessions>,
    wave: State<'_, OpenWave>,
    parked_waves: State<'_, ParkedWaves>,
    paths: Vec<PathBuf>,
) -> Result<Vec<Compressed>, String> {
    let root = app.cache_root()?;
    let mut busy = std::collections::HashSet::new();
    for o in parked_sessions.0.lock().map_err(|e| e.to_string())?.iter() {
        add_session_files(&mut busy, &o.session, None);
    }
    if let Some(w) = wave.0.lock().map_err(|e| e.to_string())?.as_ref() {
        busy.insert(key(&w.path));
        add_session_files(&mut busy, &w.session, None);
    }
    for w in parked_waves.0.lock().map_err(|e| e.to_string())?.iter() {
        busy.insert(key(&w.path));
        add_session_files(&mut busy, &w.session, None);
    }
    spawn_blocking(move || compress_files(&root, &paths, &busy))
        .await
        .map_err(|e| e.to_string())
}

fn compress_files(
    root: &Path,
    paths: &[PathBuf],
    busy: &std::collections::HashSet<PathBuf>,
) -> Vec<Compressed> {
    let homes: Vec<PathBuf> = ["untitled", "recordings"]
        .iter()
        .map(|f| key(&root.join(f)))
        .collect();
    let min_age = std::time::Duration::from_secs(COMPRESS_MIN_AGE_SECS);
    let mut done = Vec::new();
    for p in paths {
        let k = key(p);
        let ours = homes.iter().any(|h| k.starts_with(h));
        let settled = std::fs::metadata(&k)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|a| a >= min_age);
        if !ours || !settled || busy.contains(&k) {
            continue;
        }
        match crate::export::cache_flac::compress(&k) {
            // Named like the path the session already uses (not the canonical form, which
            // on Windows has a \\?\ prefix).
            Ok(_) => done.push(Compressed {
                from: p.clone(),
                to: p.with_extension("flac"),
            }),
            Err(crate::export::cache_flac::Skip::Failed(e)) => {
                eprintln!("cache compress skipped {}: {e}", p.display());
            }
            Err(_) => {}
        }
    }
    done
}

/// Deletes the WAVs in `dir` that have a FLAC of the same name beside them, that no
/// session in `keep` uses, and that are older than `min_age`. Returns the bytes freed.
fn clear_replaced_in(
    dir: &Path,
    keep: &std::collections::HashSet<PathBuf>,
    min_age: std::time::Duration,
) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut freed = 0;
    for e in entries.flatten() {
        let p = e.path();
        let Ok(meta) = e.metadata() else { continue };
        let is_wav = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav"));
        if meta.is_dir() {
            freed += clear_replaced_in(&p, keep, min_age);
            continue;
        }
        let old = meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|a| a >= min_age);
        let flac = p.with_extension("flac");
        let has_flac = std::fs::metadata(&flac).is_ok_and(|m| m.len() > 0);
        if is_wav && old && has_flac && !keep.contains(&key(&p)) && std::fs::remove_file(&p).is_ok()
        {
            freed += meta.len();
        }
    }
    freed
}

/// Deletes Spectrum and Voice Chain results that no open session, open or set-aside Waveform
/// file, or recent saved session uses, and that are over a day old. Also removes working WAVs
/// that Save has already written as FLAC, on the same terms. Returns the bytes freed.
#[tauri::command]
pub async fn cache_clear_unused(
    app: State<'_, AppCore>,
    open: State<'_, OpenSession>,
    parked_sessions: State<'_, ParkedSessions>,
    wave: State<'_, OpenWave>,
    parked_waves: State<'_, ParkedWaves>,
    recent: Vec<String>,
    mode: Option<String>,
) -> Result<u64, String> {
    // None clears what is a day old and unused; "fresh" drops the day (for when the app
    // closes); "everything" clears all that nothing open uses.
    let everything = mode.as_deref() == Some("everything");
    let fresh = mode.as_deref() == Some("fresh");
    let root = app.cache_root()?;
    let mut keep = std::collections::HashSet::new();
    {
        let o = open.0.lock().map_err(|e| e.to_string())?;
        add_session_files(
            &mut keep,
            &o.session,
            o.path.as_deref().and_then(|p| p.parent()),
        );
    }
    for o in parked_sessions.0.lock().map_err(|e| e.to_string())?.iter() {
        add_session_files(
            &mut keep,
            &o.session,
            o.path.as_deref().and_then(|p| p.parent()),
        );
    }
    if let Some(w) = wave.0.lock().map_err(|e| e.to_string())?.as_ref() {
        keep.insert(key(&w.path));
        add_session_files(&mut keep, &w.session, None);
    }
    for w in parked_waves.0.lock().map_err(|e| e.to_string())?.iter() {
        keep.insert(key(&w.path));
        add_session_files(&mut keep, &w.session, None);
    }
    spawn_blocking(move || {
        if everything {
            // Everything nothing open uses, recordings and untitled files included. Files
            // written in the last minute may still be filling, so they stay.
            let age = std::time::Duration::from_secs(60);
            return RESULT_FOLDERS
                .iter()
                .chain(["untitled", "recordings"].iter())
                .map(|f| clear_unused_in(&root.join(f), &keep, age))
                .sum();
        }
        for r in recent.iter().map(PathBuf::from).filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("altaudio"))
        }) {
            saved_session_files(&r, &mut keep);
        }
        // On close, nothing is about to be used again, so the day's grace is dropped (a few
        // seconds stay, for a file still being written). Recent sessions still keep their files.
        let age = std::time::Duration::from_secs(if fresh { 5 } else { KEEP_NEWER_THAN_SECS });
        let results: u64 = RESULT_FOLDERS
            .iter()
            .map(|f| clear_unused_in(&root.join(f), &keep, age))
            .sum();
        // Working WAVs that were saved again as FLAC.
        let replaced: u64 = ["untitled", "recordings"]
            .iter()
            .map(|f| clear_replaced_in(&root.join(f), &keep, age))
            .sum();
        results + replaced
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_add_up_through_folders() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("a/b")).unwrap();
        std::fs::write(d.path().join("a/x"), [0u8; 10]).unwrap();
        std::fs::write(d.path().join("a/b/y"), [0u8; 5]).unwrap();
        assert_eq!(size(&d.path().join("a")), 15);
        assert_eq!(size(&d.path().join("missing")), 0);
    }

    #[test]
    fn unused_files_go_and_used_or_new_ones_stay() {
        let d = tempfile::tempdir().unwrap();
        let used = d.path().join("used.wav");
        let spare = d.path().join("spare.wav");
        std::fs::write(&used, [0u8; 8]).unwrap();
        std::fs::write(&spare, [0u8; 8]).unwrap();
        let mut keep = std::collections::HashSet::new();
        keep.insert(key(&used));
        // Nothing is old enough yet: everything stays.
        assert_eq!(
            clear_unused_in(d.path(), &keep, std::time::Duration::from_secs(3600)),
            0
        );
        assert!(spare.exists());
        // With no age limit, only the file nobody uses is taken.
        assert_eq!(
            clear_unused_in(d.path(), &keep, std::time::Duration::ZERO),
            8
        );
        assert!(used.exists() && !spare.exists());
    }

    #[test]
    fn a_saved_session_keeps_the_files_it_lists() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("edit.wav");
        std::fs::write(&f, [0u8; 4]).unwrap();
        let s = d.path().join("a.altaudio");
        std::fs::write(
            &s,
            format!(
                r#"{{"media":[{{"path":{:?},"relative_path":null}}]}}"#,
                f.to_string_lossy()
            ),
        )
        .unwrap();
        let mut keep = std::collections::HashSet::new();
        saved_session_files(&s, &mut keep);
        assert!(keep.contains(&key(&f)));
    }

    #[test]
    fn a_wav_goes_only_when_its_flac_is_there_and_nothing_uses_it() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            d.path().join("a.wav"),
            d.path().join("b.wav"),
            d.path().join("c.wav"),
        );
        for f in [&a, &b, &c] {
            std::fs::write(f, [0u8; 8]).unwrap();
        }
        std::fs::write(d.path().join("a.flac"), [1u8; 2]).unwrap();
        std::fs::write(d.path().join("c.flac"), [1u8; 2]).unwrap();
        let mut keep = std::collections::HashSet::new();
        keep.insert(key(&c));
        let freed = clear_replaced_in(d.path(), &keep, std::time::Duration::ZERO);
        assert_eq!(freed, 8);
        assert!(!a.exists(), "has a FLAC and nobody uses it");
        assert!(b.exists(), "no FLAC, so it is the only copy");
        assert!(c.exists(), "a session still uses it");
        assert!(d.path().join("a.flac").exists());
    }

    #[test]
    fn only_settled_files_in_the_working_folders_are_shrunk() {
        let d = tempfile::tempdir().unwrap();
        let rec = d.path().join("recordings");
        std::fs::create_dir_all(&rec).unwrap();
        let outside = d.path().join("elsewhere.wav");
        let wav = rec.join("t.wav");
        for f in [&outside, &wav] {
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 48_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::create(f, spec).unwrap();
            for i in 0..4800 {
                w.write_sample((i % 100) as i16).unwrap();
            }
            w.finalize().unwrap();
        }
        let none = std::collections::HashSet::new();
        let paths = [outside.clone(), wav.clone()];
        // Just written: too new.
        assert!(compress_files(d.path(), &paths, &none).is_empty());
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        for f in [&outside, &wav] {
            std::fs::File::options()
                .write(true)
                .open(f)
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        // Something else using it: left.
        let mut busy = std::collections::HashSet::new();
        busy.insert(key(&wav));
        assert!(compress_files(d.path(), &paths, &busy).is_empty());
        let done = compress_files(d.path(), &paths, &none);
        assert_eq!(done.len(), 1, "the file outside the cache is never touched");
        assert_eq!(done[0].from, wav);
        assert!(done[0].to.extension().unwrap() == "flac" && done[0].to.exists());
        assert!(wav.exists() && !outside.with_extension("flac").exists());
    }

    #[test]
    fn a_stream_copy_is_made_once_and_remade_when_the_source_changes() {
        let d = tempfile::tempdir().unwrap();
        let dest = d.path().join("Video - English.wav");
        let calls = std::cell::Cell::new(0);
        let make = |p: &Path| {
            calls.set(calls.get() + 1);
            std::fs::write(p, b"audio").map_err(|e| e.to_string())
        };
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        assert_eq!(reuse_or_write(&dest, Some(old), make).unwrap(), dest);
        assert_eq!(calls.get(), 1);
        assert!(!dest.with_extension("part").exists());
        reuse_or_write(&dest, Some(old), make).unwrap();
        assert_eq!(calls.get(), 1, "asking again reuses the file");
        let newer = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
        reuse_or_write(&dest, Some(newer), make).unwrap();
        assert_eq!(calls.get(), 2, "a changed source is copied again");
    }

    #[test]
    fn a_failed_stream_copy_leaves_nothing_behind() {
        let d = tempfile::tempdir().unwrap();
        let dest = d.path().join("x.wav");
        let r = reuse_or_write(&dest, None, |p| {
            std::fs::write(p, b"half").unwrap();
            Err("stopped".into())
        });
        assert!(r.is_err());
        assert!(!dest.exists() && !dest.with_extension("part").exists());
    }

    #[test]
    fn file_names_lose_forbidden_characters() {
        assert_eq!(clean_name("Show: Part 1/2?"), "Show_ Part 1_2_");
        assert_eq!(clean_name("  ..  "), "Audio");
    }
}
