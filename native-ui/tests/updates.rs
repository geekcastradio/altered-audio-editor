// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Help > Check for Updates, against a stand-in for the program's own updater.
#![cfg(all(feature = "media", unix))]

use aae_native_ui::shell::{Scene, View};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn script(dir: &Path, text: &str) -> PathBuf {
    let p = dir.join("updater.sh");
    std::fs::write(&p, format!("#!/bin/sh\necho starting\n{text}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn wait(v: &mut View) {
    while v.poll_updates() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn a_check_answers_and_an_install_waits_for_the_window() {
    let dir = std::env::temp_dir().join(format!("aae-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Empty);
    v.size = (1600.0, 900.0);
    let check = |v: &mut View, text: &str| {
        v.updates.program = Some(script(&dir, text));
        v.choose("Help > Check for Updates...", 1600.0, 900.0);
        wait(v);
    };
    check(&mut v, "echo '{\"found\":null}'");
    assert!(v
        .chosen
        .as_deref()
        .unwrap()
        .starts_with("You have the latest"));
    check(&mut v, "exit 1");
    assert!(v.chosen.as_deref().unwrap().contains("without an answer"));
    let gone = dir.join("gone");
    v.updates.program = Some(gone);
    v.choose("Help > Check for Updates...", 1600.0, 900.0);
    assert!(v.chosen.as_deref().unwrap().starts_with("Could not check"));
    check(
        &mut v,
        r###"printf '%s\n' '{"found":{"version":"9.0.0","current":"0.1.0","canInstall":true,"notes":"## Fixed\n- One thing\n## New\n- Another"}}'"###,
    );
    assert!(v.modal.is_some(), "{:?}", v.chosen);
    // Install: the download first, and the word to start only when the window is closing.
    let told = dir.join("told");
    v.updates.program = Some(script(
        &dir,
        &format!(
            "echo \"{{\\\"ready\\\":true}}\"\nread word\necho $AAE_UPDATE $word > {}",
            told.display()
        ),
    ));
    v.modal_act("update-install");
    assert!(v.want_exit && v.updates.leaving);
    assert!(std::mem::take(&mut v.want_exit) && v.update_instead());
    assert!(!told.exists());
    wait(&mut v);
    assert!(v.want_exit && !v.update_instead(), "it closes this time");
    for _ in 0..200 {
        if told.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(std::fs::read_to_string(&told).unwrap().trim(), "install go");
    let _ = std::fs::remove_dir_all(&dir);
}
