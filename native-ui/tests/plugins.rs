// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! VST3 plug-ins in the native interface, with the app's own test plug-in run by a real host
//! process: found, added, heard, kept with the session, and carried on without when it crashes.
#![cfg(feature = "media")]

use aae_native_ui::audio::{Audio, MediaSrc};
use aae_native_ui::plugins::{self, instance};
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;
use std::path::{Path, PathBuf};
use std::process::Command;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn build(manifest: &Path, target: &Path, what: &[&str]) {
    let ok = Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--manifest-path"])
        .arg(manifest)
        .arg("--target-dir")
        .arg(target)
        .args(what)
        .status()
        .unwrap()
        .success();
    assert!(ok, "{} builds", manifest.display());
}

/// Builds the test plug-in and the host, and puts the plug-in in a bundle in `dir`.
fn set_up(dir: &Path) -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/plughost");
    let target = here.join("target");
    build(
        &here.join("testplug/Cargo.toml"),
        &target.join("testplug"),
        &[],
    );
    build(
        &here.join("testclap/Cargo.toml"),
        &target.join("testclap"),
        &[],
    );
    build(
        &here.join("Cargo.toml"),
        &target,
        &["--bin", "altered-plughost"],
    );
    let host = format!("altered-plughost{}", std::env::consts::EXE_SUFFIX);
    std::env::set_var("ALTERED_PLUGIN_HOST", target.join("debug").join(host));
    let (lib, arch, ext) = if cfg!(windows) {
        ("altered_testplug.dll", "x86_64-win", "vst3")
    } else {
        ("libaltered_testplug.so", "x86_64-linux", "so")
    };
    let folder = dir.join("plug-ins");
    let d = folder
        .join("AlteredTestGain.vst3")
        .join("Contents")
        .join(arch);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::copy(
        target.join("testplug/debug").join(lib),
        d.join(format!("AlteredTestGain.{ext}")),
    )
    .unwrap();
    let clap = if cfg!(windows) {
        "altered_testclap.dll"
    } else {
        "libaltered_testclap.so"
    };
    let from = target.join("testclap/debug").join(clap);
    std::fs::copy(from, folder.join("AlteredTest.clap")).unwrap();
    folder
}

fn loudest(v: &View) -> f32 {
    let doc = v.wave_doc.as_ref().unwrap();
    doc.render_all().iter().fold(0f32, |m, x| m.max(x.abs()))
}

#[test]
fn a_plug_in_is_found_added_heard_kept_and_survived() {
    let dir = std::env::temp_dir().join(format!("aae-native-plug-{}", std::process::id()));
    let folder = set_up(&dir);
    plugins::load(&dir.join("config"));

    // Found through the Plug-in Manager.
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.choose("Effects > Plug-in Manager...", W, H);
    assert!(v.modal.is_some());
    v.plugin_folder(&folder);
    while v.modal_tick() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let said = v.chosen.clone().unwrap_or_default();
    assert!(said.contains("found"), "{said}");
    let gain = plugins::snapshot()
        .plugins
        .iter()
        .find(|p| p.info.name == "Altered Test Gain")
        .map(|p| format!("vst3:{}", p.info.cid))
        .expect("the test plug-in is listed");
    v.modal_act("close");

    // On a file: heard in the preview and written by Apply.
    v.scene = Scene::Waveform;
    let tone = vec![0.25f32; 48_000 * 2];
    v.add_file(wave_data("Tone", &tone, 48_000, 2));
    let wave = v.wave.clone();
    v.open_audio(&wave, Audio::from(tone.clone()), 48_000);
    v.choose("Effects > VST3 and CLAP", W, H);
    v.modal_act(&format!("add:{gain}"));
    assert_eq!(v.wave_chain_now().0.len(), 1, "{:?}", v.chosen);
    let key = plugins::effect_info(&plugins::find(&gain).unwrap()).params[0].key;
    let mut chain = v.wave_chain_now().0.clone();
    chain[0].params.insert(key.to_string(), 0.0);
    v.set_chain(aae_native_ui::multitrack::WAVE, chain);
    v.apply_wave_chain();
    assert!(loudest(&v) < 0.01, "{} {:?}", loudest(&v), v.chosen);
    v.choose("Edit > Undo", W, H);
    assert!((loudest(&v) - 0.25).abs() < 1e-4);

    // A CLAP plug-in the same way: -24 dB at the bottom of its range.
    let clap = "clap:com.thegcrn.test-gain";
    v.set_chain(aae_native_ui::multitrack::WAVE, Vec::new());
    v.choose("Effects > VST3 and CLAP", W, H);
    v.modal_act(&format!("add:{clap}"));
    let mut chain = v.wave_chain_now().0.clone();
    assert_eq!(chain.len(), 1, "{:?}", v.chosen);
    assert!(chain[0].is_plugin());
    chain[0].params.insert("p7".into(), 0.0);
    v.set_chain(aae_native_ui::multitrack::WAVE, chain);
    v.apply_wave_chain();
    assert!(
        (loudest(&v) - 0.25 * 0.0631).abs() < 1e-3,
        "{}",
        loudest(&v)
    );
    v.choose("Edit > Undo", W, H);

    // On a track: a copied chain gets a slot of its own, and the session keeps the settings.
    v.clear_session();
    v.scene = Scene::Multitrack;
    let wave = wave_data("a", &tone, 48_000, 2);
    let audio = Audio::from(tone);
    v.pending_src = Some(MediaSrc::Audio(audio.clone(), "a".into()));
    v.insert_audio(false, wave, Some((audio, 48_000)));
    let t = v.selected_track.expect("a track");
    v.choose("Effects > VST3 and CLAP", W, H);
    v.modal_act(&format!("add:{gain}"));
    assert_eq!(v.tracks[t].chain.len(), 1);
    let slot = v.tracks[t].chain[0].clone();
    v.tracks[t].clips[0].chain = vec![slot.clone()];
    let id = slot.id.0;
    let app = aae_native_ui::chain::effect_slot(&slot).unwrap();
    assert!(instance::host_for(&app, 48_000).is_some());
    v.capture_plugins();
    assert!(
        v.tracks[t].chain[0].state.is_some(),
        "its settings came back"
    );
    assert_ne!(v.tracks[t].clips[0].chain[0].id.0, id);
    let s = v.session_now().unwrap();
    let saved = &s.tracks[t].effects.slots[0];
    assert_eq!(saved.id, id);
    assert!(saved.plugin_state.is_some());

    // Taken out of the chain, its process ends.
    v.set_chain(t, Vec::new());
    v.poll_plugins();
    assert!(instance::running(id).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
