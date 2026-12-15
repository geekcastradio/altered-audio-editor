// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The whole assistant path on one machine: a scripted assistant speaks the
//! Model Context Protocol to the companion, the companion talks to the real
//! bridge over a real socket, and a stand-in for the interface answers.

#![cfg(unix)]

use std::sync::{Arc, OnceLock};

use altered_audio_editor_lib::events::EventSink;
use altered_audio_editor_lib::mcp_bridge::{Bridge, InterfaceForward};
use altered_audio_mcp::{run, PipeLink};
use serde_json::{json, Value};

/// Answers every tool call the way the interface would.
struct FakeInterface(OnceLock<Arc<InterfaceForward>>);

impl EventSink for FakeInterface {
    fn emit_json(&self, name: &str, payload: Value) -> Result<(), String> {
        assert_eq!(name, "assistant-request");
        let id = payload["id"].as_u64().unwrap();
        let method = payload["method"].as_str().unwrap().to_string();
        let forward = self.0.get().unwrap().clone();
        std::thread::spawn(move || {
            let answer = match method.as_str() {
                "get_session" => {
                    Ok(json!({ "name": "Episode 12", "sampleRate": 48000, "tracks": 3 }))
                }
                "get_tracks" => Err("A dialog is open.".to_string()),
                _ => Ok(json!({ "method": method })),
            };
            forward.answer(id, answer);
        });
        Ok(())
    }
}

fn session(bridge: &Bridge, dir: &std::path::Path, lines: &[Value]) -> Vec<Value> {
    let _ = bridge;
    let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let mut out = Vec::new();
    let mut link = PipeLink::new(dir.to_path_buf());
    run(input.as_bytes(), &mut out, &mut link).unwrap();
    String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn call(id: u64, name: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name } })
}

fn text(r: &Value) -> String {
    r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn an_assistant_reads_through_the_companion_and_the_bridge() {
    let dir = tempfile::tempdir().unwrap();
    let sink = Arc::new(FakeInterface(OnceLock::new()));
    let forward = Arc::new(InterfaceForward::new(sink.clone()));
    sink.0.set(forward.clone()).ok();
    forward.set_ready(true);
    let bridge = Bridge::with_forward(Ok(dir.path().to_path_buf()), forward, "0.0.0");

    // Switched off: the pipe is closed and the tools say so.
    let r = session(&bridge, dir.path(), &[call(1, "get_session")]);
    assert_eq!(r[0]["result"]["isError"], true);
    assert!(text(&r[0]).contains("not running"), "{}", text(&r[0]));

    // Reading on.
    bridge.configure(true, false).unwrap();
    let r = session(
        &bridge,
        dir.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            call(2, "editor_status"),
            call(3, "get_session"),
            call(4, "get_tracks"),
        ],
    );
    assert_eq!(r.len(), 4);
    assert_eq!(r[0]["result"]["serverInfo"]["name"], "altered-audio-mcp");
    let status: Value = serde_json::from_str(&text(&r[1])).unwrap();
    assert_eq!(status["read"], true);
    assert_eq!(status["change"], false);
    let session_text: Value = serde_json::from_str(&text(&r[2])).unwrap();
    assert_eq!(session_text["name"], "Episode 12");
    // The interface refused one: the words reach the assistant as a tool error.
    assert_eq!(r[3]["result"]["isError"], true);
    assert_eq!(text(&r[3]), "A dialog is open.");

    // Reading off, changes on: reading is refused with the reason, status still answers.
    bridge.configure(false, true).unwrap();
    let r = session(
        &bridge,
        dir.path(),
        &[call(1, "get_session"), call(2, "editor_status")],
    );
    assert_eq!(r[0]["result"]["isError"], true);
    assert!(text(&r[0]).contains("Reading is off"), "{}", text(&r[0]));
    let status: Value = serde_json::from_str(&text(&r[1])).unwrap();
    assert_eq!(status["read"], false);

    // Both off: closed again.
    bridge.configure(false, false).unwrap();
    let r = session(&bridge, dir.path(), &[call(1, "get_session")]);
    assert!(text(&r[0]).contains("not running"));
}
