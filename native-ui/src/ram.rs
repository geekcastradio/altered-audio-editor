// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! How much decoded audio may stay in memory, and the temporary folder for what may not.
//!
//! An hour of stereo is about 1.4 GB decoded. A computer with memory to spare keeps it there: it is
//! faster, and nothing is written to the drive. The limit is an eighth of the memory installed and
//! never more than 2 GB, and a fifth (2 GB at least) always stays free for everything else. Past
//! that, the audio goes to a temporary file. Long WAV files need neither: see `audio::direct`.

use std::path::{Path, PathBuf};
#[cfg(not(test))]
use std::sync::Mutex;
use std::sync::{Arc, OnceLock, Weak};

const GB: u64 = 1 << 30;

/// The pieces of long audio in memory now, and the limit a test set in place of the computer's.
type Kept = (Vec<Weak<Vec<f32>>>, Option<u64>);

#[cfg(not(test))]
fn with<T>(f: impl FnOnce(&mut Kept) -> T) -> Option<T> {
    static KEPT: Mutex<Kept> = Mutex::new((Vec::new(), None));
    KEPT.lock().ok().map(|mut k| f(&mut k))
}

/// In the tests each thread has its own, with no room unless the test gives some.
#[cfg(test)]
fn with<T>(f: impl FnOnce(&mut Kept) -> T) -> Option<T> {
    thread_local!(static KEPT: std::cell::RefCell<Kept> = const { std::cell::RefCell::new((Vec::new(), Some(0))) });
    Some(KEPT.with(|k| f(&mut k.borrow_mut())))
}

/// Sets how many bytes of long audio may be in memory, in place of what the computer has. For tests.
pub fn set_room(bytes: Option<u64>) {
    with(|k| k.1 = bytes.or(cfg!(test).then_some(0)));
}

/// All of the computer's memory and what is free now, in bytes.
fn memory() -> Option<(u64, u64)> {
    #[cfg(feature = "video")]
    return altered_os_video::memory();
    #[cfg(not(feature = "video"))]
    return None;
}

/// Whether `more` bytes fit beside the `kept` ones on a computer with `all` memory and `free` of it.
fn fits(kept: u64, more: u64, all: u64, free: u64) -> bool {
    kept + more <= (all / 8).min(2 * GB) && free >= more + (all / 5).max(2 * GB)
}

/// Whether this piece of long audio may stay in memory. It counts until it is let go.
pub fn keep(piece: &Arc<Vec<f32>>) -> bool {
    let size = |v: &Vec<f32>| (v.len() * 4) as u64;
    with(|(all, room)| {
        all.retain(|w| w.strong_count() > 0);
        let kept: u64 = all.iter().filter_map(Weak::upgrade).map(|v| size(&v)).sum();
        let may = match (*room, memory()) {
            (Some(room), _) => kept + size(piece) <= room,
            (None, Some((whole, free))) => fits(kept, size(piece), whole, free),
            (None, None) => false,
        };
        if may {
            all.push(Arc::downgrade(piece));
        }
        may
    })
    .unwrap_or(false)
}

/// Has the system take large pieces back as soon as they are free. Windows and macOS do; Linux
/// keeps them for the program once a few have come and gone, so a closed file would seem to stay.
pub fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: only sets a number inside the C library's allocator, which it guards itself.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 4 << 20);
    }
}

const FOLDER: &str = "aae-native-";
const WORK: [&str; 2] = ["altered-separator-", "aae-analysis-"];
/// Held open and locked while the program that made the folder runs.
const IN_USE: &str = "in-use";

/// The folder this run keeps its temporary audio in.
pub fn temp_folder() -> std::io::Result<PathBuf> {
    static MINE: OnceLock<(PathBuf, Option<std::fs::File>)> = OnceLock::new();
    let (dir, _) = MINE.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("{FOLDER}{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let lock = std::fs::File::create(dir.join(IN_USE)).ok();
        (dir, lock.filter(|l| l.try_lock().is_ok()))
    });
    std::fs::create_dir_all(dir)?;
    Ok(dir.clone())
}

/// Deletes the temporary audio of runs that ended without doing so (a crash, a power cut). Call it
/// off the interface's thread.
pub fn sweep() {
    sweep_in(&std::env::temp_dir());
}

fn older(e: &std::fs::DirEntry, age: std::time::Duration) -> bool {
    let made = e.metadata().and_then(|m| m.modified()).ok();
    made.and_then(|m| m.elapsed().ok()).is_some_and(|a| a > age)
}

fn sweep_in(temp: &Path) {
    let day = std::time::Duration::from_secs(24 * 3600);
    for e in std::fs::read_dir(temp).into_iter().flatten().flatten() {
        let name = e.file_name();
        // Work files of the music remover and the analysis windows, left by a run that was cut off.
        let work = |n: &str| WORK.iter().any(|w| n.starts_with(w));
        if name.to_str().is_some_and(work) {
            if older(&e, day) {
                let _ = std::fs::remove_dir_all(e.path());
                let _ = std::fs::remove_file(e.path());
            }
            continue;
        }
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(FOLDER)) else {
            continue;
        };
        // Only the names this program gives: a number, or the older "play-" with two of them.
        let rest = rest.strip_prefix("play-").unwrap_or(rest);
        let ours = !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == '-');
        if !ours || !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let dir = e.path();
        let over = match std::fs::File::open(dir.join(IN_USE)) {
            Ok(lock) => lock.try_lock().is_ok(),
            // Made by a version without the lock, and only one runs at a time: a day is plenty.
            Err(_) => older(&e, day),
        };
        if over {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_gigabytes_are_the_most_and_enough_stays_free() {
        // 16 GB with 10 free: up to 2 GB of audio, and no more on a computer with 128.
        assert!(fits(0, GB, 16 * GB, 10 * GB));
        assert!(fits(GB, GB, 16 * GB, 10 * GB));
        assert!(!fits(2 * GB, 1, 16 * GB, 10 * GB));
        assert!(!fits(2 * GB, 1, 128 * GB, 100 * GB));
        // Half as much on one with 8.
        assert!(!fits(GB, 1, 8 * GB, 6 * GB));
        // Little is free: it goes to the drive.
        assert!(!fits(0, GB, 16 * GB, 4 * GB));
        // A small computer keeps 2 GB free.
        assert!(!fits(0, GB, 4 * GB, 2 * GB));
    }

    #[test]
    fn a_piece_counts_only_while_it_is_held() {
        set_room(Some(1000));
        let a = Arc::new(vec![0.0f32; 200]);
        let b = Arc::new(vec![0.0f32; 200]);
        assert!(keep(&a));
        assert!(!keep(&b));
        drop(a);
        assert!(keep(&b));
        set_room(None);
    }

    #[test]
    fn only_folders_nobody_uses_are_swept() {
        let temp = std::env::temp_dir().join(format!("aae-sweep-{}", std::process::id()));
        let make = |name: &str, lock: bool| {
            let dir = temp.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("audio-0.f32"), b"x").unwrap();
            lock.then(|| std::fs::File::create(dir.join(IN_USE)).unwrap())
        };
        let used = make("aae-native-1", true).unwrap();
        used.try_lock().unwrap();
        drop(make("aae-native-2", true));
        make("aae-native-3", false);
        make("aae-native-notes", true);
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 24 * 3600);
        for (name, aged) in [("aae-analysis-1.wav", true), ("aae-analysis-2.wav", false)] {
            let f = std::fs::File::create(temp.join(name)).unwrap();
            if aged {
                f.set_modified(old).unwrap();
            }
        }
        make("other-4", true);
        sweep_in(&temp);
        let left = |n: &str| temp.join(n).exists();
        assert!(!left("aae-analysis-1.wav") && left("aae-analysis-2.wav"));
        assert!(left("aae-native-1"), "still running");
        assert!(!left("aae-native-2"), "its program ended");
        assert!(left("aae-native-3"), "no lock, but new");
        assert!(left("aae-native-notes") && left("other-4"), "not ours");
        drop(used);
        std::fs::remove_dir_all(&temp).unwrap();
    }
}
