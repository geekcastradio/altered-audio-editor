// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Restore From Backup: lists the copies a session keeps in the
//! `Backups` folder beside it and puts one back. Names are written by
//! [`backup_previous`]:
//!
//! - `Show 2026-10-19 093000.altaudio` is an ordinary copy made at a save.
//! - `Show v1 2026-10-19 093000.altaudio` is the original of a file an
//!   upgrade replaced.
//! - `Show before restore 2026-10-19 093000.altaudio` is the file that a
//!   restore replaced. It is never pruned, like the upgrade copies, because
//!   the ordinary-copy filter only matches the plain stamp.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::session::file::EXTENSION;

/// Folder beside a session where its copies go.
pub const FOLDER: &str = "Backups";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub path: PathBuf,
    /// "save", "upgrade" or "restore".
    pub kind: String,
    /// The old file version, for an upgrade copy.
    pub version: Option<u32>,
    /// Local time the copy was made, as "2026-10-19 09:30:00".
    pub when: String,
    pub size: u64,
}

/// "2026-10-19 093000" as "2026-10-19 09:30:00", or None if it is not a stamp.
fn stamp_text(t: &str) -> Option<String> {
    let b = t.as_bytes();
    let ok = b.len() == 17
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b' '
        && b.iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7 | 10) || c.is_ascii_digit());
    ok.then(|| format!("{}:{}:{}", &t[..13], &t[13..15], &t[15..17]))
}

/// What a copy's name says, after the session's name and a space are removed.
fn classify(rest: &str) -> Option<(&'static str, Option<u32>, String)> {
    if let Some(when) = stamp_text(rest) {
        return Some(("save", None, when));
    }
    if let Some(t) = rest.strip_prefix("before restore ") {
        return stamp_text(t).map(|w| ("restore", None, w));
    }
    let (v, t) = rest.strip_prefix('v')?.split_once(' ')?;
    Some(("upgrade", Some(v.parse().ok()?), stamp_text(t)?))
}

/// The copies kept for the session file at `target`, newest first.
pub fn list(target: &Path) -> Vec<BackupEntry> {
    let Some(stem) = target.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
        return Vec::new();
    };
    let dir = target.parent().unwrap_or(Path::new(".")).join(FOLDER);
    let prefix = format!("{stem} ");
    let suffix = format!(".{EXTENSION}");
    let mut out: Vec<BackupEntry> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.to_owned();
            let rest = name.strip_prefix(&prefix)?.strip_suffix(&suffix)?;
            let (kind, version, when) = classify(rest)?;
            Some(BackupEntry {
                size: e.metadata().map(|m| m.len()).unwrap_or(0),
                kind: kind.into(),
                version,
                when,
                path,
            })
        })
        .collect();
    out.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| b.path.cmp(&a.path)));
    out
}

/// Puts `backup` in place of the session file at `target`. The file being
/// replaced is first copied to `<name> before restore <stamp>` in the same
/// Backups folder, so nothing is lost; if that copy fails nothing changes.
/// The backup must be one `list` returns for `target`.
pub fn restore(
    target: &Path,
    backup: &Path,
    now: chrono::DateTime<chrono::Local>,
) -> Result<(), String> {
    if !list(target).iter().any(|e| e.path == backup) {
        return Err("That is not one of this session's backups.".into());
    }
    let dir = backup.parent().ok_or("The backup has no folder.")?;
    if target.exists() {
        let stem = target
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let stamp = now.format("%Y-%m-%d %H%M%S");
        let keep = dir.join(format!("{stem} before restore {stamp}.{EXTENSION}"));
        std::fs::copy(target, &keep).map_err(|e| {
            format!("Could not keep a copy of the current file, so nothing was restored: {e}")
        })?;
    }
    // Copy beside the target and rename, so a failed copy never leaves half a file.
    let mut tmp = target.as_os_str().to_owned();
    tmp.push(".restoring");
    let tmp = PathBuf::from(tmp);
    std::fs::copy(backup, &tmp).map_err(|e| format!("Could not read the backup: {e}"))?;
    std::fs::rename(&tmp, target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not put the backup in place: {e}")
    })
}

/// Copies the session file at `target` (if there is one) into a Backups
/// folder beside it, named with the time, and keeps only the newest `keep`.
///
/// With `from_version`, the copy is of a file about to be upgraded: its
/// name carries the old version ("Show v1 2026-10-19 093000.altaudio") and
/// it is never pruned, so the original version of a session always survives.
pub fn backup_previous(
    target: &std::path::Path,
    keep: usize,
    now: chrono::DateTime<chrono::Local>,
    from_version: Option<u32>,
) -> std::io::Result<()> {
    if !target.exists() {
        return Ok(());
    }
    let dir = target
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .join("Backups");
    std::fs::create_dir_all(&dir)?;
    let stem = target
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stamp = now.format("%Y-%m-%d %H%M%S");
    let name = match from_version {
        Some(v) => format!("{stem} v{v} {stamp}.{EXTENSION}"),
        None => format!("{stem} {stamp}.{EXTENSION}"),
    };
    std::fs::copy(target, dir.join(name))?;
    if from_version.is_some() {
        // The names above never match the plain-timestamp filter below,
        // so upgrade copies are also left alone by ordinary pruning.
        return Ok(());
    }
    let prefix = format!("{stem} ");
    let suffix = format!(".{EXTENSION}");
    let mut ours: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.strip_prefix(&prefix)
                    .and_then(|r| r.strip_suffix(&suffix))
                    // Only our own timestamped names: "2026-10-19 093000".
                    .is_some_and(|t| {
                        t.len() == 17
                            && t.chars()
                                .all(|c| c.is_ascii_digit() || c == '-' || c == ' ')
                    })
            })
        })
        .collect();
    // Timestamps sort by name; drop the oldest beyond `keep`.
    ours.sort();
    let extra = ours.len().saturating_sub(keep);
    for old in &ours[..extra] {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn touch(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn lists_the_three_kinds_newest_first_and_skips_others() {
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("Show.altaudio");
        let b = d.path().join("Backups");
        touch(&b.join("Show 2026-10-19 093000.altaudio"), "a");
        touch(&b.join("Show 2026-10-20 101500.altaudio"), "bb");
        touch(&b.join("Show v1 2026-10-18 080000.altaudio"), "c");
        touch(
            &b.join("Show before restore 2026-10-21 120000.altaudio"),
            "d",
        );
        // Another session, a stray file and a bad stamp are left out.
        touch(&b.join("Other 2026-10-20 101500.altaudio"), "x");
        touch(&b.join("Show notes.txt"), "x");
        touch(&b.join("Show 2026-13-xx 1015.altaudio"), "x");
        let got = list(&target);
        let kinds: Vec<_> = got
            .iter()
            .map(|e| (e.kind.as_str(), e.when.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                ("restore", "2026-10-21 12:00:00"),
                ("save", "2026-10-20 10:15:00"),
                ("save", "2026-10-19 09:30:00"),
                ("upgrade", "2026-10-18 08:00:00"),
            ]
        );
        assert_eq!(got[3].version, Some(1));
        assert_eq!(got[1].size, 2);
    }

    #[test]
    fn no_backups_folder_is_an_empty_list() {
        let d = tempfile::tempdir().unwrap();
        assert!(list(&d.path().join("Show.altaudio")).is_empty());
    }

    #[test]
    fn restore_keeps_the_current_file_and_puts_the_backup_in_place() {
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("Show.altaudio");
        touch(&target, "current");
        let old = d.path().join("Backups/Show 2026-10-19 093000.altaudio");
        touch(&old, "old");
        let now = chrono::Local
            .with_ymd_and_hms(2026, 12, 2, 15, 4, 5)
            .unwrap();
        restore(&target, &old, now).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "old");
        let kept = d
            .path()
            .join("Backups/Show before restore 2026-12-02 150405.altaudio");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "current");
        // The backup itself stays, and no scratch file is left.
        assert!(old.exists());
        assert!(!d.path().join("Show.altaudio.restoring").exists());
    }

    #[test]
    fn restore_refuses_a_file_that_is_not_this_sessions_backup() {
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("Show.altaudio");
        touch(&target, "current");
        let other = d.path().join("Backups/Other 2026-10-19 093000.altaudio");
        touch(&other, "other");
        let now = chrono::Local
            .with_ymd_and_hms(2026, 12, 2, 15, 4, 5)
            .unwrap();
        assert!(restore(&target, &other, now).is_err());
        assert!(restore(&target, &d.path().join("../etc/passwd"), now).is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "current");
    }

    #[test]
    fn restore_works_when_the_current_file_is_gone() {
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("Show.altaudio");
        let old = d.path().join("Backups/Show 2026-10-19 093000.altaudio");
        touch(&old, "old");
        let now = chrono::Local
            .with_ymd_and_hms(2026, 12, 2, 15, 4, 5)
            .unwrap();
        restore(&target, &old, now).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "old");
    }
}
