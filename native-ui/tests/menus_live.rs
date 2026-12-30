// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Every row of every menu against the web view, in eight states: its name, shortcut, tick and
//! whether it is greyed. `data/menus-live.json` is read out of the web view by
//! `reference/menus-live.cjs`, with the same clicks as here.
#![cfg(feature = "media")]

use aae_native_ui::menus::Kind;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::pos2;
use serde_json::{json, Map, Value};
use std::sync::Arc;

const W: f32 = 1600.0;
const H: f32 = 900.0;

/// The program as it starts, with nothing open.
fn blank() -> View {
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.session_source = None;
    v.begin_blank();
    v
}

fn view(state: &str) -> View {
    let mut v = match state {
        "empty" => blank(),
        s if s.starts_with("wave") => View::demo(Scene::Waveform),
        _ => View::demo(Scene::Multitrack),
    };
    v.size = (W, H);
    v.selected_track = None;
    v.files.clear();
    if state.starts_with("wave") {
        let pcm = Arc::new(vec![0.1f32; 48_000 * 12 * 2]);
        v.wave = Arc::new(wave_data("synthetic", &pcm, 48_000, 2));
        let wave = v.wave.clone();
        v.open_audio(&wave, pcm, 48_000);
        v.tracks.clear();
    } else if state != "empty" {
        // The clips play a stereo file.
        v.media = vec![Some(v.wave.clone())];
        for c in v.tracks.iter_mut().flat_map(|t| &mut t.clips) {
            c.media = Some(0);
        }
    }
    let drag = |v: &mut View, y: f32| {
        v.click(W, H, pos2(600.0, y));
        v.pointer_dragged(W, H, pos2(700.0, y));
        v.pointer_dragged(W, H, pos2(760.0, y));
        v.released();
    };
    match state {
        "mt_track" => v.click(W, H, pos2(300.0, 255.0)),
        "mt_clip" | "mt_clips" => v.click(W, H, pos2(620.0, 225.0)),
        "mt_time" => {
            v.choose("Edit > Tool > Time Selection", W, H);
            drag(&mut v, 225.0);
        }
        "wave_sel" => drag(&mut v, 300.0),
        _ => {}
    }
    v.released();
    if state == "mt_clips" {
        v.ctrl = true;
        v.click(W, H, pos2(860.0, 325.0));
        v.released();
        v.ctrl = false;
    }
    v
}

fn rows(all: &[aae_native_ui::menus::Row]) -> Value {
    let one = |r: &aae_native_ui::menus::Row| match r.kind {
        Kind::Sep => json!(["sep"]),
        Kind::Search => json!(["search"]),
        _ => json!([
            if r.kind == Kind::Submenu {
                "sub"
            } else {
                "item"
            },
            r.label,
            r.shortcut,
            r.check,
            r.disabled
        ]),
    };
    all.iter().map(one).collect()
}

fn menus(v: &View) -> Map<String, Value> {
    let mut out = Map::new();
    for m in v.live_menus().iter() {
        out.insert(m.label.clone(), rows(&m.dropdown.rows));
        for (k, sub) in &m.subs {
            out.insert(format!("{} > {}", m.label, m.sub_path(k)), rows(&sub.rows));
        }
    }
    out
}

/// Where this window differs on purpose, and why.
fn on_purpose(state: &str, menu: &str, label: &str) -> bool {
    match (menu, label) {
        // Loops the session's time selection too; the web view only a file's.
        ("Multitrack > Playback and Recording", "Loop Playback") => state != "empty",
        // Only in this interface: the web view goes away.
        ("Multitrack", "Find Music...") => state.starts_with("mt"),
        // These look at the open file when there is no session; the web view needs a session.
        ("Analysis", _) | ("File", "Check Loudness...") => state.starts_with("wave"),
        ("Edit > Select", "Select All Time" | "Clear Time Selection") => state.starts_with("wave"),
        // The file's own markers are jumped to.
        ("Multitrack > Playback and Recording > Go To", l) => {
            state.starts_with("wave") && (l.starts_with("Previous") || l.starts_with("Next"))
        }
        // The web view waits for a press in the editor before it knows what these are for.
        ("Edit", "Delete") | ("Edit > Select", "Select All") if state == "mt" => true,
        // In the test browser a Ctrl+click leaves no panel in use, so these stay grey there with
        // two clips picked.
        ("Edit", "Cut" | "Copy" | "Delete") => state == "mt_clips",
        ("Edit > Select", "Select All" | "Deselect All") => state == "mt_clips",
        _ => false,
    }
}

#[test]
fn every_menu_row_is_as_in_the_web_view() {
    let want: Map<String, Value> =
        serde_json::from_str(include_str!("data/menus-live.json")).unwrap();
    let mut off = Vec::new();
    for (state, want) in &want {
        let v = view(state);
        let have = menus(&v);
        for (menu, want) in want.as_object().unwrap() {
            let none = Vec::new();
            let have = have.get(menu).and_then(Value::as_array).unwrap_or(&none);
            // The Analysis panel and the Clean Up workspace are only in this interface.
            let ours = |r: &&Value| {
                menu.starts_with("Window") && (r[1] == "Analysis" || r[1] == "Clean Up")
            };
            let have: Vec<&Value> = have.iter().filter(|r| !ours(r)).collect();
            let want = want.as_array().unwrap();
            for i in 0..want.len().max(have.len()) {
                let (w, h) = (want.get(i), have.get(i).copied());
                let label = w.and_then(|w| w[1].as_str()).unwrap_or_default();
                if w != h && !on_purpose(state, menu, label) {
                    let say = |r: Option<&Value>| r.map_or("nothing".into(), Value::to_string);
                    off.push(format!("{state}: {menu}: web {} / here {}", say(w), say(h)));
                }
            }
        }
    }
    assert!(off.is_empty(), "{}\n{}", off.len(), off.join("\n"));
}

#[test]
fn a_file_has_every_kind_of_marker_a_file_can_have() {
    let mut v = view("wave_sel");
    for name in [
        "Add Retake Marker",
        "Add Cut This Marker",
        "Add Great Bit Marker",
        "Add Subclip Marker",
        "Add CD Track Marker",
        "Add CD Track Marker",
        "Add Cart Timer Marker",
    ] {
        v.choose(&format!("Edit > Markers > {name}"), W, H);
    }
    let doc = v.wave_doc.as_ref().unwrap();
    let names: Vec<String> = doc.cues().into_iter().map(|c| c.2).collect();
    for (name, kind) in [("Track 1", "cd_track"), ("Track 2", "cd_track")] {
        assert!(names.iter().any(|n| n == name), "{names:?}");
        assert_eq!(doc.cue_kind(name).as_deref(), Some(kind));
    }
    let sub = names.iter().find(|n| n.starts_with("Subclip")).unwrap();
    assert_eq!(doc.cue_kind(sub).as_deref(), Some("subclip"));
    assert_eq!(names.len(), 7);
    v.choose("Edit > Undo", W, H);
    assert_eq!(v.wave_doc.as_ref().unwrap().cues().len(), 6);
    // Without its Out point the selection runs to the end.
    let from = v.selection.unwrap().0;
    v.choose("Edit > Select > Clear Out Point", W, H);
    assert_eq!(v.selection, Some((from, v.wave.length as f64)));
}

#[test]
fn delete_and_select_all_work_on_the_panel_pressed_last() {
    let mut v = view("mt_clip");
    v.batch.add(vec!["/a/one.wav".into(), "/a/two.wav".into()]);
    v.batch.focus = true;
    // Opening the menu does not change which panel it is.
    v.click(W, H, pos2(60.0, 12.0));
    let menus = v.live_menus();
    let edit = menus.iter().find(|m| m.label == "Edit").unwrap();
    let says = |l: &str| edit.dropdown.rows.iter().any(|r| r.label == l);
    assert!(says("Remove from List"));
    v.choose("Edit > Select > Select All", W, H);
    v.choose("Edit > Remove from List", W, H);
    assert!(v.batch.files.is_empty());
    assert!(v.selected_clip.is_some(), "the clip was left alone");
}

/// Every menu and all that opens from it, in a small window, a usual one and a big one, in English
/// and in Spanish: inside the window, wide enough for its words, no row over another.
#[test]
fn every_menu_fits_its_words_and_the_window() {
    let es = aae_native_ui::lang::read(None, "es").unwrap();
    for words in [None, Some(es)] {
        aae_native_ui::lang::set(words);
        for (w, h) in [(1100.0, 640.0), (1366.0, 700.0), (1920.0, 1008.0)] {
            for state in ["empty", "mt_clip", "wave_sel"] {
                let mut v = view(state);
                v.size = (w, h);
                let long = "D:\\Shared\\Company Name\\Photos and Videos\\Video Library\\Training Videos\\RAW\\Look up People, Revised.mp4";
                v.recent = vec![long.into(), "C:\\a.altaudio".into(), "C:\\b.wav".into()];
                for i in 0..v.live_menus().len() {
                    v.open = Some(aae_native_ui::menus::Open {
                        menu: i,
                        ..Default::default()
                    });
                    let m = v.live_menus()[i].clone();
                    for (key, d) in std::iter::once(("", &m.dropdown))
                        .chain(m.subs.iter().map(|(k, d)| (k.as_str(), d)))
                    {
                        let at = format!("{state} {w}x{h} {} {key}", m.label);
                        assert!(
                            d.x >= 0.0 && d.x + d.w <= w,
                            "{at}: {} to {}",
                            d.x,
                            d.x + d.w
                        );
                        assert!(
                            d.y >= 0.0 && d.y + d.h <= h,
                            "{at}: {} to {}",
                            d.y,
                            d.y + d.h
                        );
                        let mut under = 0.0;
                        for r in &d.rows {
                            assert!(r.y >= under - 0.01, "{at}: {} lies over another", r.label);
                            assert!(r.kind == Kind::Sep || r.h >= 12.0, "{at}: {}", r.label);
                            under = r.y + r.h;
                            assert!((r.w - (d.w - 2.0)).abs() < 1.5, "{at}: {}", r.label);
                        }
                        assert!(under <= d.h, "{at}");
                    }
                }
            }
        }
    }
    aae_native_ui::lang::set(None);
}

#[test]
fn open_recent_has_find_and_clear_then_sessions_then_files() {
    let mut v = view("mt");
    v.recent = ["C:\\a.wav", "C:\\b.altaudio", "C:\\c.mp4", "C:\\d.sesx"]
        .map(String::from)
        .to_vec();
    let menus = v.live_menus();
    let file = &menus[0];
    let sub = file
        .subs
        .iter()
        .find(|(k, _)| file.sub_path(k) == "Open Recent");
    let rows: Vec<&str> = sub
        .unwrap()
        .1
        .rows
        .iter()
        .map(|r| r.label.as_str())
        .collect();
    assert_eq!(
        rows,
        [
            "Find Recent File...",
            "Clear Recent Files...",
            "",
            "1 C:\\b.altaudio",
            "2 C:\\d.sesx",
            "",
            "3 C:\\a.wav",
            "4 C:\\c.mp4",
        ]
    );
    drop(menus);
    v.last_at = Some(pos2(500.0, 200.0));
    v.choose("File > Open Recent > Find Recent File...", W, H);
    v.menu_text("mp4");
    let found = v.context.as_ref().unwrap().rows.clone();
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].label, "C:\\c.mp4");
    v.choose("File > Open Recent > Clear Recent Files...", W, H);
    assert_eq!(v.recent.len(), 4, "asks first");
}

/// A right press on an entry of Open Recent offers to take it off the list, and only that one goes.
#[test]
fn an_entry_of_open_recent_is_taken_off_with_a_right_press() {
    let dir = std::env::temp_dir().join(format!("aae-forget-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let all = ["C:\\a b.wav", "C:\\b.altaudio", "C:\\c.mp4"];
    let saved = [("sessions.recent".to_string(), json!(all))];
    aae_native_ui::session::preferences::save_preferences(&dir, saved.into_iter().collect())
        .unwrap();
    let mut v = view("mt");
    v.settings_dir = Some(dir.clone());
    v.read_recent();
    let menus = v.live_menus().to_vec();
    let file = &menus[0];
    let (key, sub) = file
        .subs
        .iter()
        .find(|(k, _)| file.sub_path(k) == "Open Recent")
        .unwrap();
    let press = |v: &mut View, label: &str| {
        v.context = None;
        v.open = Some(aae_native_ui::menus::Open {
            menu: 0,
            sub: Some(key.parse().unwrap()),
            ..Default::default()
        });
        let row = sub.rows.iter().find(|r| r.label == label).unwrap();
        let at = pos2(sub.x + 40.0, sub.y + row.y + row.h / 2.0);
        v.right_click(W, H, at);
        at
    };
    // The two commands at the top are no entries.
    press(&mut v, "Clear Recent Files...");
    let offered = |v: &View| Some(v.context.as_ref()?.rows.first()?.label.clone());
    assert_ne!(offered(&v).as_deref(), Some("Remove from Recent Files"));
    let at = press(&mut v, "2 C:\\a b.wav");
    assert_eq!(offered(&v).as_deref(), Some("Remove from Recent Files"));
    v.click(W, H, at + egui::vec2(10.0, 10.0));
    assert_eq!(v.recent, ["C:\\b.altaudio", "C:\\c.mp4"]);
    let mut again = view("mt");
    again.settings_dir = Some(dir.clone());
    again.read_recent();
    assert_eq!(again.recent, v.recent, "kept for the next start");
    let _ = std::fs::remove_dir_all(&dir);
}
