// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Every dialog the menus open is opened here and each of its buttons pressed. A dialog that looks
//! right but whose buttons do nothing is counted, and the count may only go down. `DIALOGS_OUT`
//! writes the list out. Also what the buttons that work do.
#![cfg(feature = "media")]

use aae_native_ui::dialogs::{dialog_for, Op, Snapshot};
use aae_native_ui::menus::{menus_for, Kind};
use aae_native_ui::shell::{Scene, View};
use std::fmt::Write as _;

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn commands(scene: Scene) -> Vec<String> {
    let mut out = Vec::new();
    for m in menus_for(scene) {
        let on = |k: &Kind, off: bool| *k == Kind::Item && !off;
        for row in &m.dropdown.rows {
            if on(&row.kind, row.disabled) {
                out.push(format!("{} > {}", m.label, row.label));
            }
        }
        for (k, sub) in &m.subs {
            let parent = k
                .parse::<usize>()
                .ok()
                .and_then(|i| m.dropdown.rows.get(i))
                .map_or("", |r| r.label.as_str());
            for row in &sub.rows {
                if on(&row.kind, row.disabled) {
                    out.push(format!("{} > {parent} > {}", m.label, row.label));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn view(scene: Scene) -> View {
    let mut v = View::demo(scene);
    if scene == Scene::Waveform {
        let tone: Vec<f32> = (0..96_000)
            .flat_map(|i| {
                let s = (i as f32 * 0.03).sin() * 0.2;
                [s, s]
            })
            .collect();
        v.add_file(aae_native_ui::waveedit::wave_data(
            "a.wav", &tone, 48_000, 2,
        ));
        let open = v.wave.clone();
        v.open_audio(&open, tone, 48_000);
        v.selection = Some((10_000.0, 40_000.0));
    } else {
        v.selected_track = Some(0);
        v.selected_clip = Some((0, 0));
        v.mt_selection = Some((1.0, 4.0));
        v.playhead = 3.0;
    }
    v
}

fn button(d: &Snapshot, name: &str) -> egui::Pos2 {
    d.ops
        .iter()
        .find_map(|o| match o {
            Op::Button {
                x, y, w, h, label, ..
            } if label == name => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {name} button"))
}

/// The dialogs of `scene` with a button that nothing answers, and those buttons.
fn dead(scene: Scene) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for path in commands(scene) {
        let mut v = view(scene);
        v.choose(&path, W, H);
        let Some(key) = v.dialog.clone() else {
            continue;
        };
        let Some(d) = dialog_for(v.scene, &key) else {
            continue;
        };
        let mut quiet: Vec<String> = Vec::new();
        for o in &d.ops {
            let Op::Button { label, off, .. } = o else {
                continue;
            };
            if *off || ["Cancel", "Close", "", "×", "i"].contains(&label.as_str()) {
                continue;
            }
            let mut v = view(scene);
            v.choose(&path, W, H);
            v.missing = None;
            v.click(W, H, button(d, label));
            // Nothing answered: all that happened is the button's name being shown.
            if v.chosen.as_deref() == Some(format!("{key} > {label}").as_str())
                && !quiet.contains(label)
            {
                quiet.push(label.clone());
            }
        }
        if !quiet.is_empty() {
            out.push((path, quiet));
        }
    }
    out
}

#[test]
fn dialogs_whose_buttons_do_nothing_only_go_down() {
    let mut table = String::new();
    for (name, scene, most) in [
        ("Multitrack editor", Scene::Multitrack, 30),
        ("Waveform editor", Scene::Waveform, 24),
    ] {
        let list = dead(scene);
        let _ = writeln!(table, "\n## {name}: {}\n", list.len());
        for (p, b) in &list {
            let _ = writeln!(table, "- {p}: {}", b.join(", "));
        }
        assert!(
            list.len() <= most,
            "{name}: {} > {most}\n{table}",
            list.len()
        );
    }
    if let Some(path) = std::env::var_os("DIALOGS_OUT") {
        std::fs::write(path, table).expect("the list of dialogs");
    }
}

/// Opens `path`, types `texts` in its boxes in order, and presses `name`.
fn answer(v: &mut View, path: &str, texts: &[&str], name: &str) {
    v.choose(path, W, H);
    let d = dialog_for(v.scene, v.dialog.as_deref().expect("a dialog")).expect("known");
    let boxes = d
        .ops
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o, Op::Text { input: true, .. }))
        .map(|(i, _)| i);
    for (i, t) in boxes.zip(texts) {
        v.dialog_texts.insert(i, t.to_string());
    }
    v.click(W, H, button(d, name));
}

/// Three clips on two tracks in a session of its own, with something behind each.
fn session() -> View {
    use aae_native_ui::audio::MediaSrc;
    let mut v = View::demo(Scene::Multitrack);
    v.clear_session();
    v.scene = Scene::Multitrack;
    v.name = "Episode".into();
    for (n, at) in [0.0f32, 10.0, 20.0].into_iter().enumerate() {
        let tone = vec![0.1f32; 96_000 * 2];
        let wave = aae_native_ui::waveedit::wave_data("a", &tone, 48_000, 2);
        let audio = aae_native_ui::audio::Audio::from(tone);
        v.pending_src = Some(MediaSrc::Audio(audio.clone(), "a".into()));
        v.playhead = at;
        let _ = n;
        v.insert_audio(false, wave, Some((audio, 48_000)));
    }
    v
}

fn starts(v: &View) -> Vec<Vec<f32>> {
    v.tracks
        .iter()
        .map(|t| {
            t.clips
                .iter()
                .map(|c| (c.start * 100.0).round() / 100.0)
                .collect()
        })
        .collect()
}

#[test]
fn room_is_made_and_closed_on_every_track() {
    let mut v = session();
    let was = starts(&v);
    assert_eq!(was.iter().map(Vec::len).sum::<usize>(), 3, "{was:?}");
    answer(&mut v, "Multitrack > Close Dead Space...", &["0.5"], "OK");
    let mut now: Vec<f32> = starts(&v).concat();
    now.sort_by(f32::total_cmp);
    assert_eq!(now, [0.0, 2.5, 5.0], "{:?}", v.chosen);
    v.undo();
    assert_eq!(starts(&v), was);
    v.playhead = 11.0;
    answer(
        &mut v,
        "Effects > Generate > Silence...",
        &["0:04"],
        "Insert",
    );
    let mut now: Vec<f32> = starts(&v).concat();
    now.sort_by(f32::total_cmp);
    assert_eq!(now, [0.0, 10.0, 15.0, 24.0], "{:?}", v.chosen);
}

#[test]
fn session_properties_and_ad_slots_are_edits() {
    let mut v = session();
    answer(
        &mut v,
        "Multitrack > Session Properties...",
        &["Episode 12"],
        "OK",
    );
    assert_eq!(v.name, "Episode 12", "{:?}", v.chosen);
    v.undo();
    assert_eq!(v.name, "Episode");
    v.playhead = 4.0;
    answer(&mut v, "Edit > Markers > Add Ad Slot...", &["45"], "OK");
    let m = v.master.markers.last().expect("a marker");
    assert_eq!(
        (m.name.as_str(), m.position, m.duration),
        ("Ad 1", 4.0, 45.0)
    );
}

#[test]
fn a_tone_goes_on_the_track_at_the_playhead() {
    let mut v = session();
    v.selected_track = Some(0);
    v.playhead = 30.0;
    answer(
        &mut v,
        "Effects > Generate > Tone...",
        &["3", "440", "-12"],
        "Generate",
    );
    let c = v.tracks[0]
        .clips
        .iter()
        .find(|c| c.start == 30.0)
        .expect("the tone's clip");
    assert!((c.length - 3.0).abs() < 1e-3);
    assert_eq!(c.name, "Tone 440 Hz");
}

#[test]
fn settings_are_shown_kept_over_pages_saved_and_read_back() {
    use aae_native_ui::session::preferences::{load_preferences, save_preferences};
    let dir = std::env::temp_dir().join(format!("aae-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Something saved by a newer version or another part of the program stays.
    let mut all = std::collections::BTreeMap::new();
    all.insert("someone.else".to_string(), serde_json::json!({ "x": 1 }));
    all.insert(
        "app.settings".to_string(),
        serde_json::json!({ "autosaveMinutes": 9, "soloExclusive": true }),
    );
    save_preferences(&dir, all).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.settings_dir = Some(dir.clone());
    v.load_settings();
    assert_eq!(v.autosave_minutes, Some(9.0));
    assert!(v.solo_exclusive);
    v.press_toggle(0, 1);
    v.press_toggle(1, 1);
    assert!(!v.tracks[0].solo && v.tracks[1].solo);

    v.choose("Edit > Settings > Autosave", W, H);
    let d = |v: &View| dialog_for(v.scene, v.dialog.as_deref().unwrap()).unwrap();
    let boxes: Vec<usize> = d(&v)
        .ops
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o, Op::Text { input: true, .. }))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(v.dialog_texts[&boxes[1]], "9");
    v.dialog_texts.insert(boxes[1], "4".into());
    // On to another page, and OK there: both pages' changes are saved.
    let at = button(d(&v), "Multitrack");
    v.click(W, H, at);
    assert_eq!(v.dialog.as_deref(), Some("Edit > Settings > Multitrack"));
    let radios: Vec<egui::Pos2> = d(&v)
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::Radio { x, y, w, h, .. } => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
            _ => None,
        })
        .collect();
    v.click(W, H, radios[0]);
    let at = button(d(&v), "OK");
    v.click(W, H, at);
    assert_eq!(v.dialog, None);
    let back = load_preferences(&dir);
    assert_eq!(back["app.settings"]["autosaveMinutes"], 4);
    assert_eq!(back["app.settings"]["soloExclusive"], false);
    assert_eq!(back["someone.else"]["x"], 1);
    assert_eq!(v.autosave_minutes, Some(4.0));
    assert!(!v.solo_exclusive);
    let _ = std::fs::remove_dir_all(&dir);
}
