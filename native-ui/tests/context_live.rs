// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Every right-click menu against the web view, with its submenus: names, shortcuts, ticks and
//! whether a row is greyed. `data/context-live.json` is read out of the web view by
//! `reference/context-live.cjs`, which presses the same places.
#![cfg(feature = "media")]

use aae_native_ui::context::Item;
use aae_native_ui::shell::{Scene, View};
use aae_native_ui::waveedit::wave_data;
use egui::{pos2, Pos2};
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

fn pull(v: &mut View, a: f32, b: f32, y: f32) {
    v.click(W, H, pos2(a, y));
    v.pointer_dragged(W, H, pos2(a + 10.0, y));
    v.pointer_dragged(W, H, pos2(b, y));
    v.released();
}

/// The window as the web page is for this case, and where the right press goes.
fn open(case: &str) -> View {
    let wave = case.contains("wave") || case == "file row";
    let mut v = match (wave, case) {
        (_, "nothing open") => blank(),
        (true, _) => View::demo(Scene::Waveform),
        _ => View::demo(Scene::Multitrack),
    };
    v.size = (W, H);
    v.selected_track = None;
    v.files.clear();
    if wave {
        let pcm = Arc::new(vec![0.1f32; 48_000 * 12 * 2]);
        v.wave = Arc::new(wave_data("synthetic", &pcm, 48_000, 2));
        let wave = v.wave.clone();
        v.open_audio(&wave, pcm, 48_000);
        v.tracks.clear();
    } else if case != "nothing open" {
        v.media = vec![Some(v.wave.clone())];
        for c in v.tracks.iter_mut().flat_map(|t| &mut t.clips) {
            c.media = Some(0);
        }
    }
    if case.ends_with("in time") {
        if wave {
            pull(&mut v, 600.0, 760.0, 300.0);
        } else {
            v.choose("Edit > Tool > Time Selection", W, H);
            pull(&mut v, 600.0, 760.0, 225.0);
            v.choose("Edit > Tool > Move", W, H);
        }
    }
    if case.starts_with("clip") && case != "clip" {
        v.click(W, H, pos2(620.0, 225.0));
        v.released();
    }
    if case == "clips" {
        v.ctrl = true;
        v.click(W, H, pos2(860.0, 325.0));
        v.released();
        v.ctrl = false;
    }
    let (x, y) = match case {
        "clip" | "clips" | "clip in time" => (620.0, 225.0),
        "header" => (300.0, 225.0),
        "last header" => (300.0, 417.0),
        "lane" => (500.0, 325.0),
        "lane in time" => (650.0, 325.0),
        "under the tracks" => (700.0, 600.0),
        "ruler" => (900.0, 140.0),
        "ruler in time" => (650.0, 140.0),
        "master" => (330.0, 455.0),
        "master lane" => (800.0, 455.0),
        "snap" => (447.0, 144.0),
        "session row" | "file row" => (60.0, 140.0),
        "files blank" => (100.0, 300.0),
        "levels" => (800.0, 800.0),
        "clock" => (320.0, 736.0),
        "nothing open" => (600.0, 300.0),
        "wave" => (700.0, 400.0),
        "wave in time" => (680.0, 400.0),
        "wave ruler" => (700.0, 125.0),
        other => panic!("no place for {other}"),
    };
    let at: Pos2 = pos2(x, y);
    v.right_click(W, H, at);
    v
}

fn walk(rows: &[Item], name: &str, out: &mut Map<String, Value>) {
    let one = |i: &Item| {
        if i.is_search() {
            return json!(["search"]);
        }
        if i.label.is_empty() {
            return json!(["sep"]);
        }
        let kind = if i.sub.is_empty() && !i.act.is_empty() {
            "item"
        } else {
            "sub"
        };
        let tick = if i.checked { "\u{2713}" } else { "" };
        json!([kind, i.label, i.shortcut, tick, i.off])
    };
    out.insert(name.into(), rows.iter().map(one).collect());
    for i in rows.iter().filter(|i| !i.sub.is_empty()) {
        let under = match name {
            "" => i.label.clone(),
            n => format!("{n} > {}", i.label),
        };
        walk(&i.sub, &under, out);
    }
}

/// Rows this window has or leaves out on purpose, and why.
fn on_purpose(case: &str, menu: &str, label: &str) -> bool {
    match (menu, label) {
        // The web view waits for a press in the editor before Select All works.
        ("Select", "Select All") => case != "nothing open",
        // The pretend core of the web page says nothing about a track's output.
        ("Output To", "Master") => true,
        _ => false,
    }
}

#[test]
fn every_right_click_menu_is_as_in_the_web_view() {
    let want: Map<String, Value> =
        serde_json::from_str(include_str!("data/context-live.json")).unwrap();
    let mut off = Vec::new();
    for (case, want) in &want {
        let v = open(case);
        let mut have = Map::new();
        if let Some(c) = &v.context {
            walk(&c.rows, "", &mut have);
        }
        for (menu, want) in want.as_object().unwrap() {
            let none = Vec::new();
            let mut have = have
                .get(menu)
                .and_then(Value::as_array)
                .unwrap_or(&none)
                .clone();
            // The way back to a removed video is only in this interface (issue 493).
            if have.last().is_some_and(|r| r[1] == "Add Video") {
                have.truncate(have.len() - 2);
            }
            let mut want = want.as_array().unwrap().clone();
            // Music features show with Music Mode on; the web view forgets that in these menus.
            want.retain(|r| {
                let l = r[1].as_str().unwrap_or_default();
                !["Add MIDI", "Add Tempo", "Bars and beats"]
                    .iter()
                    .any(|m| l.starts_with(m))
            });
            for i in 0..want.len().max(have.len()) {
                let (w, h) = (want.get(i), have.get(i));
                let label = w.and_then(|w| w[1].as_str()).unwrap_or_default();
                if w != h && !on_purpose(case, menu, label) {
                    let say = |r: Option<&Value>| r.map_or("nothing".into(), Value::to_string);
                    off.push(format!("{case}: {menu}: web {} / here {}", say(w), say(h)));
                }
            }
        }
    }
    assert!(off.is_empty(), "{}\n{}", off.len(), off.join("\n"));
}
