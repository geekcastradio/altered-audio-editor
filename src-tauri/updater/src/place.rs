// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Putting a new version in place of this one, and starting it.

use std::path::PathBuf;

use crate::beside;

/// Whether this copy came from the Microsoft Store, which updates it. Its package carries a marker
/// file beside the program.
pub fn from_store() -> bool {
    std::env::current_exe().is_ok_and(|exe| beside(&exe, "store-copy.txt"))
}

/// Whether this copy can replace itself.
/// - Windows: put in place by the installer, which leaves `uninstall.exe` beside the program. The
///   portable zip has none, so an update would install a second copy instead.
/// - macOS: running from an app bundle.
/// - Linux: running as an AppImage (the `.deb` is updated by the system).
pub fn can_install() -> bool {
    if from_store() {
        return false;
    }
    #[cfg(windows)]
    {
        std::env::current_exe().is_ok_and(|exe| beside(&exe, "uninstall.exe"))
    }
    #[cfg(target_os = "macos")]
    {
        bundle().is_some()
    }
    #[cfg(target_os = "linux")]
    {
        app_image().is_some()
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        false
    }
}

#[cfg(target_os = "linux")]
fn app_image() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}

/// The `.app` this program runs from. The whole bundle is replaced, so a bare program (a
/// development build) has nothing to replace.
#[cfg(target_os = "macos")]
fn bundle() -> Option<PathBuf> {
    bundle_of(&std::env::current_exe().ok()?)
}

#[cfg(any(target_os = "macos", all(test, unix)))]
fn bundle_of(exe: &std::path::Path) -> Option<PathBuf> {
    exe.ancestors()
        .skip(1)
        .find(|a| a.extension().is_some_and(|e| e == "app"))
        .map(PathBuf::from)
}

/// Runs the new installer over this copy. It shows its progress, asks nothing, and starts the new
/// version when it is done.
#[cfg(windows)]
pub fn install(data: &[u8], version: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOW};

    if !data.starts_with(b"MZ") {
        return Err("The download is not an installer.".into());
    }
    let dir = tempfile::Builder::new()
        .prefix("altered-audio-update-")
        .tempdir()
        .map_err(|e| e.to_string())?
        // The installer reads it after this program is gone.
        .keep();
    let file: PathBuf = dir.join(format!("Altered-Audio-Editor-{version}-setup.exe"));
    std::fs::write(&file, data).map_err(|e| e.to_string())?;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (open, file) = (wide("open".as_ref()), wide(file.as_os_str()));
    // What versions before this one were updated with: progress only, over the old copy, start again.
    let how = wide("/P /UPDATE /R".as_ref());
    // SAFETY: every pointer is to a text ended by zero that outlives the call, or null where the
    // call allows it. This way, and not a plain start, so Windows can ask for permission when the
    // copy was installed for everybody.
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            open.as_ptr(),
            file.as_ptr(),
            how.as_ptr(),
            std::ptr::null(),
            SW_SHOW,
        )
    };
    if r as isize <= 32 {
        return Err("The installer did not start.".into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn install(data: &[u8], _version: &str) -> Result<(), String> {
    let at = app_image().ok_or("This copy cannot update itself.")?;
    replace_file(data, &at)?;
    start(std::process::Command::new(&at))
}

/// Writes the new AppImage beside the old one and moves it over it in one step, so there is a
/// whole program at that place at every moment.
#[cfg(target_os = "linux")]
pub(crate) fn replace_file(data: &[u8], at: &std::path::Path) -> Result<(), String> {
    use std::io::Write;
    if !data.starts_with(b"\x7fELF") {
        return Err("The download is not an AppImage.".into());
    }
    let said = |e: std::io::Error| format!("The new version could not be put in place ({e}).");
    // A link stays a link: the file it points at is replaced.
    let at = std::fs::canonicalize(at).map_err(said)?;
    let rights = std::fs::metadata(&at).map_err(said)?.permissions();
    let dir = at.parent().ok_or("The program's folder was not found.")?;
    let mut new = tempfile::Builder::new()
        .prefix(".altered-audio-update-")
        .tempfile_in(dir)
        .map_err(said)?;
    new.write_all(data).map_err(said)?;
    new.as_file().sync_all().map_err(said)?;
    std::fs::set_permissions(new.path(), rights).map_err(said)?;
    new.persist(&at).map_err(|e| said(e.error))?;
    Ok(())
}

/// Swaps the app bundle for the one in the download and opens it.
#[cfg(target_os = "macos")]
pub fn install(data: &[u8], _version: &str) -> Result<(), String> {
    let at = bundle().ok_or("This copy cannot update itself.")?;
    replace_bundle(data, &at)?;
    let mut open = std::process::Command::new("/usr/bin/open");
    open.arg("-n").arg(&at);
    start(open)
}

#[cfg(any(target_os = "macos", all(test, unix)))]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn swap(new: &std::path::Path, at: &std::path::Path, old: &std::path::Path) -> std::io::Result<()> {
    std::fs::rename(at, old)?;
    if let Err(e) = std::fs::rename(new, at) {
        // Back as it was.
        std::fs::rename(old, at)?;
        return Err(e);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn replace_bundle(data: &[u8], at: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let said = |e: std::io::Error| {
        match e.kind() {
        std::io::ErrorKind::PermissionDenied => {
            "This account may not change the program's folder. Download the new version from the releases page.".to_string()
        }
        _ => format!("The new version could not be put in place ({e})."),
    }
    };
    // Beside the app, so that moving it is one step on one drive.
    let dir = at.parent().ok_or("The program's folder was not found.")?;
    let work = tempfile::Builder::new()
        .prefix(".altered-audio-update-")
        .tempdir_in(dir)
        .map_err(said)?;
    let mut all = tar::Archive::new(flate2::read::GzDecoder::new(data));
    all.set_preserve_permissions(true);
    all.unpack(work.path()).map_err(said)?;
    let new = std::fs::read_dir(work.path())
        .map_err(said)?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .ok_or("The download holds no program.")?;
    std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(said)?;
    swap(&new, at, &work.path().join("previous")).map_err(said)?;
    // Finder reads the new version's details.
    let _ = std::process::Command::new("/usr/bin/touch")
        .arg(at)
        .status();
    Ok(())
}

#[cfg(unix)]
fn start(mut what: std::process::Command) -> Result<(), String> {
    use std::process::Stdio;
    what.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("The new version is in place but did not start ({e})."))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_program_in_an_app_bundle_is_told_from_a_loose_one() {
        let app = "/Applications/Altered Audio Editor.app";
        let exe = format!("{app}/Contents/MacOS/altered-audio-editor");
        assert_eq!(bundle_of(exe.as_ref()), Some(PathBuf::from(app)));
        assert_eq!(bundle_of("/src/target/debug/a".as_ref()), None);
        // The file itself being called x.app does not count.
        assert_eq!(bundle_of("/tmp/thing.app".as_ref()), None);
    }

    #[test]
    fn a_failed_swap_leaves_the_old_one() {
        let d = tempfile::tempdir().unwrap();
        let (at, new, old) = (
            d.path().join("A.app"),
            d.path().join("new"),
            d.path().join("old"),
        );
        std::fs::create_dir(&at).unwrap();
        assert!(swap(&new, &at, &old).is_err());
        assert!(at.is_dir() && !old.exists());
        std::fs::create_dir(&new).unwrap();
        swap(&new, &at, &old).unwrap();
        assert!(at.is_dir() && old.is_dir() && !new.exists());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_app_image_is_replaced_whole_and_stays_runnable() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let at = d.path().join("A.AppImage");
        std::fs::write(&at, b"\x7fELF old").unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(replace_file(b"<html>", &at).is_err());
        assert_eq!(std::fs::read(&at).unwrap(), b"\x7fELF old");
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&at, &link).unwrap();
        replace_file(b"\x7fELF new", &link).unwrap();
        assert_eq!(std::fs::read(&at).unwrap(), b"\x7fELF new");
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        let mode = std::fs::metadata(&at).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2);
    }
}
