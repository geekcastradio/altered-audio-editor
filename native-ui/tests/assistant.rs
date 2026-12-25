// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The assistant bridge in the native interface: closed until it is switched on, and what is asked
//! through its pipe is answered with this window's session.
#![cfg(all(feature = "media", unix))]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

use aae_native_ui::shell::{Scene, View};
use serde_json::{json, Value};

const W: f32 = 1600.0;
const H: f32 = 900.0;

fn info(dir: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(dir.join("assistant-bridge.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// Asks through the pipe while the window goes on, as an assistant's companion does.
fn ask(v: &mut View, dir: &Path, method: &str, params: Value) -> Result<Value, String> {
    let i = info(dir).expect("the pipe is open");
    let line = json!({"token": i["token"], "id": 1, "method": method, "params": params});
    let at = i["endpoint"].as_str().unwrap().to_string();
    let answer = std::thread::spawn(move || {
        let mut s = UnixStream::connect(at).unwrap();
        writeln!(s, "{line}").unwrap();
        let mut out = String::new();
        BufReader::new(s).read_line(&mut out).unwrap();
        serde_json::from_str::<Value>(&out).unwrap()
    });
    while !answer.is_finished() {
        v.assistant_tick();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    let a = answer.join().unwrap();
    match a["ok"] == true {
        true => Ok(a["result"].clone()),
        false => Err(a["error"].as_str().unwrap().to_string()),
    }
}

#[test]
fn an_assistant_reads_and_changes_only_what_is_switched_on() {
    let dir = std::env::temp_dir().join(format!("aae-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut v = View::demo(Scene::Multitrack);
    v.size = (W, H);
    v.settings_dir = Some(dir.clone());
    v.clear_session();
    while v.tracks.len() < 2 {
        v.add_track();
    }
    v.tracks[0].name = "Host".into();
    v.start_assistant(&dir, || {});
    v.assistant_tick();
    assert!(info(&dir).is_none(), "closed until it is switched on");

    // Read only, from the page in Settings.
    v.choose("Edit > Settings > MCP and Tools", W, H);
    if let Ok(to) = std::env::var("SHOT") {
        let c = aae_native_ui::render_view(1600, 900, 1.0, &v);
        let png = aae_native_ui::encode_png(1600, 900, &c.to_rgba());
        std::fs::write(Path::new(&to).join("mcp.png"), png).unwrap();
    }
    let (f, _) = v.live_page(W, H).expect("the page");
    let tick = f.hits_of("check:assistantRead").expect("the switch");
    v.click(W, H, tick.center());
    let ok = |v: &View| {
        let (d, _) = v.dialog_shown(W, H).unwrap();
        d.ops
            .iter()
            .find_map(|o| match o {
                aae_native_ui::dialogs::Op::Button {
                    x, y, w, h, label, ..
                } if label == "OK" => Some(egui::pos2(x + w / 2.0, y + h / 2.0)),
                _ => None,
            })
            .unwrap()
    };
    let at = ok(&v);
    v.click(W, H, at);
    assert!(v.dialog.is_none());
    v.assistant_tick();
    let s = ask(&mut v, &dir, "get_session", json!({})).unwrap();
    assert_eq!(s["trackCount"], 2);
    let no = ask(&mut v, &dir, "add_marker", json!({})).unwrap_err();
    assert!(no.contains("Changes are off"), "{no}");

    // With changes on, one call is one undo step.
    v.assistant_switch(true, true);
    v.assistant_tick();
    let t = ask(&mut v, &dir, "get_tracks", json!({})).unwrap();
    let id = t["tracks"][0]["id"].clone();
    let again = ask(&mut v, &dir, "get_tracks", json!({})).unwrap();
    assert_eq!(id, again["tracks"][0]["id"], "an id stays");
    let changed = ask(
        &mut v,
        &dir,
        "update_track",
        json!({"id": id, "volumeDb": -6, "pan": -0.5, "muted": true}),
    );
    changed.unwrap();
    let t = &v.tracks[0];
    assert_eq!((t.volume_db, t.pan, t.muted), (-6.0, -50.0, true));
    assert_eq!(t.name, "Host");
    let label = v.history.snapshot().undo_label;
    assert_eq!(label.as_deref(), Some("Assistant: Edit Track"));
    v.undo();
    assert_eq!(v.tracks[0].volume_db, 0.0);
    let m = json!({"timeSeconds": 2, "name": "Ad break"});
    ask(&mut v, &dir, "add_marker", m).unwrap();
    assert_eq!(v.master.markers.len(), 1);
    let m = ask(&mut v, &dir, "get_markers", json!({})).unwrap();
    assert_eq!(m["markers"][0]["timeSeconds"], 2.0);
    let h = ask(&mut v, &dir, "get_history", json!({})).unwrap();
    let all = h["entries"].as_array().unwrap();
    assert_eq!(all.last().unwrap()["label"], "Assistant: Add Marker");
    // The empty session has nothing to measure, and says so rather than hang.
    let l = ask(&mut v, &dir, "get_loudness", json!({}));
    assert!(l.is_err() || l.unwrap()["seconds"].is_number());
    let e = ask(&mut v, &dir, "get_loudness", json!({"clip": "zzz"})).unwrap_err();
    assert!(e.contains("No clip"));

    // Both off closes the pipe.
    v.assistant_switch(false, false);
    v.assistant_tick();
    assert!(info(&dir).is_none());
    let lines = aae_native_ui::assistant::setup_lines("C:\\Editor\\altered-audio-mcp.exe");
    let read: Value = serde_json::from_str(&lines[0].2).unwrap();
    assert_eq!(
        read["mcpServers"]["altered-audio-editor"]["command"],
        "C:\\Editor\\altered-audio-mcp.exe"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
