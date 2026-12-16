// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The companion an assistant starts. It speaks the Model Context Protocol
//! (JSON-RPC 2.0, one message per line) on standard input and output, and
//! passes each tool call to the running editor over the local pipe the editor
//! opens when Settings > MCP and Tools is on. It holds no session data and
//! never touches the network.
//!
//! Standard output carries protocol messages only. Anything else goes to
//! standard error.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

use interprocess::local_socket::{prelude::*, GenericFilePath, Stream, ToFsName};
use serde_json::{json, Value};

/// The protocol versions this program understands, newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// The file the editor writes with the pipe's endpoint and its token.
const INFO_FILE: &str = "assistant-bridge.json";
/// The longest answer read back from the editor.
const MAX_LINE: u64 = 8 << 20;

/// Why a tool could not run, in words an assistant can pass on to a person.
const NOT_RUNNING: &str = "Altered Audio Editor is not running, or its assistant bridge is off. Open the editor and turn on Settings, MCP and Tools, then try again.";

/// Where tool calls are sent. The editor is one implementation; tests use another.
pub trait Link {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
}

/// The tools offered, as the `tools/list` answer wants them. Each name is
/// also the method sent to the editor, except `editor_status`, which is the
/// bridge's `ping`.
pub fn tools() -> Vec<Value> {
    let read_only = json!({ "readOnlyHint": true, "openWorldHint": false });
    let tool = |name: &str, title: &str, text: &str, props: Value| {
        json!({
            "name": name,
            "title": title,
            "description": text,
            "inputSchema": { "type": "object", "properties": props, "additionalProperties": false },
            "annotations": read_only,
        })
    };
    let change = |name: &str,
                  title: &str,
                  text: &str,
                  props: Value,
                  required: &[&str],
                  destructive: bool| {
        json!({
            "name": name,
            "title": title,
            "description": text,
            "inputSchema": { "type": "object", "properties": props, "required": required, "additionalProperties": false },
            "annotations": { "readOnlyHint": false, "destructiveHint": destructive, "idempotentHint": false, "openWorldHint": false },
        })
    };
    vec![
        tool(
            "editor_status",
            "Editor status",
            "Whether the editor is running and which assistant switches are on. Works even when reading is off, so it can say why other tools are refused.",
            json!({}),
        ),
        tool(
            "get_session",
            "Session summary",
            "The open session: name, sample rate, length, and the tracks in order.",
            json!({}),
        ),
        tool(
            "get_tracks",
            "Tracks",
            "Every track with its name, kind, volume, pan, mute, solo and clip count.",
            json!({}),
        ),
        tool(
            "get_clips",
            "Clips",
            "Clips with their start, length and source file name. Limit it to one track, or to a time range in seconds.",
            json!({
                "track": { "type": "string", "description": "A track id or name." },
                "from": { "type": "number", "description": "Start of the range, seconds." },
                "to": { "type": "number", "description": "End of the range, seconds." }
            }),
        ),
        tool(
            "get_markers",
            "Markers",
            "Markers and regions with their time, name, kind and notes.",
            json!({}),
        ),
        tool(
            "get_selection_and_playhead",
            "Selection and playhead",
            "The playhead position, the time selection, and the selected clips and tracks.",
            json!({}),
        ),
        tool(
            "get_loudness",
            "Loudness",
            "The loudness numbers (integrated, range, true peak) for the session, or for one clip.",
            json!({ "clip": { "type": "string", "description": "A clip id. Leave out for the whole session." } }),
        ),
        tool(
            "get_history",
            "Undo history",
            "The undo list, newest last, with the step that would be undone next.",
            json!({}),
        ),
        tool(
            "list_actions",
            "Menu actions",
            "The names of menu actions the editor can run.",
            json!({}),
        ),
        change(
            "add_marker",
            "Add a marker",
            "Adds a marker. Needs Let an assistant make changes. It is one step in the undo history, labelled Assistant: Add Marker. Without a time it goes at the playhead.",
            json!({
                "name": { "type": "string", "description": "The marker's name." },
                "timeSeconds": { "type": "number", "description": "Where it goes, in seconds. Leave out for the playhead." },
                "lengthSeconds": { "type": "number", "description": "A length in seconds makes it a region. Leave out for a point." },
                "kind": { "type": "string", "enum": ["cue", "chapter"], "description": "A cue (the default) or a chapter." },
                "notes": { "type": "string", "description": "A note kept with the marker." }
            }),
            &[],
            false,
        ),
        change(
            "update_marker",
            "Change a marker",
            "Renames or moves a marker, or changes its length or notes. Needs Let an assistant make changes. One undo step, labelled Assistant: Edit Marker. Get ids from get_markers.",
            json!({
                "id": { "type": "string", "description": "The marker id." },
                "name": { "type": "string" },
                "timeSeconds": { "type": "number" },
                "lengthSeconds": { "type": "number" },
                "notes": { "type": "string" }
            }),
            &["id"],
            false,
        ),
        change(
            "remove_markers",
            "Remove markers",
            "Removes markers by id. Needs Let an assistant make changes. One undo step, which brings them back.",
            json!({ "ids": { "type": "array", "items": { "type": "string" }, "description": "Marker ids from get_markers." } }),
            &["ids"],
            true,
        ),
        change(
            "update_track",
            "Change a track's mix",
            "Changes a track's name, mute, solo, level or pan. Needs Let an assistant make changes. One undo step, labelled Assistant: Edit Track. Get ids from get_tracks.",
            json!({
                "id": { "type": "string", "description": "The track id." },
                "name": { "type": "string" },
                "muted": { "type": "boolean" },
                "solo": { "type": "boolean" },
                "volumeDb": { "type": "number", "description": "Level in dB, from -60 to 12." },
                "pan": { "type": "number", "description": "From -1 (left) to 1 (right)." }
            }),
            &["id"],
            false,
        ),
    ]
}

fn reply(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// A tool's answer: the editor's JSON as text, which every client can show.
fn tool_result(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

/// Answers one message. None for notifications and anything else that wants no answer.
pub fn handle(msg: &Value, link: &mut dyn Link) -> Option<Value> {
    let Some(obj) = msg.as_object() else {
        return Some(error(
            &Value::Null,
            -32600,
            "Each message must be one JSON object.",
        ));
    };
    let method = obj.get("method").and_then(Value::as_str);
    let id = obj.get("id");
    let (Some(method), Some(id)) = (method, id) else {
        // A notification (no id), or a stray answer: nothing to say.
        return None;
    };
    let params = obj.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => {
            let asked = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("");
            let version = VERSIONS
                .iter()
                .find(|v| **v == asked)
                .copied()
                .unwrap_or(VERSIONS[0]);
            reply(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "altered-audio-mcp", "title": "Altered Audio Editor", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Reads the session open in Altered Audio Editor. The person turns this on in the editor under Settings, MCP and Tools. Read tools only for now. What you read may leave this computer through your own service."
                }),
            )
        }
        "ping" => reply(id, json!({})),
        "tools/list" => reply(id, json!({ "tools": tools() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            if !tools().iter().any(|t| t["name"] == name) {
                return Some(error(id, -32602, &format!("Unknown tool: {name}")));
            }
            let args = match params.get("arguments") {
                Some(a) if a.is_object() => a.clone(),
                None | Some(Value::Null) => json!({}),
                Some(_) => return Some(error(id, -32602, "The arguments must be an object.")),
            };
            let method = if name == "editor_status" {
                "ping"
            } else {
                name
            };
            match link.call(method, args) {
                Ok(v) => reply(
                    id,
                    tool_result(serde_json::to_string_pretty(&v).unwrap_or_default(), false),
                ),
                Err(e) => reply(id, tool_result(e, true)),
            }
        }
        other => error(id, -32601, &format!("Method not found: {other}")),
    })
}

/// Reads messages from `input` and writes answers to `out` until `input` ends.
pub fn run<R: BufRead, W: Write>(
    input: R,
    out: &mut W,
    link: &mut dyn Link,
) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&msg, link),
            Err(_) => Some(error(&Value::Null, -32700, "That was not valid JSON.")),
        };
        if let Some(a) = answer {
            writeln!(out, "{a}")?;
            out.flush()?;
        }
    }
    Ok(())
}

/// The editor's settings folder, where the usual rules put it: `Altered Audio`
/// in the per-user config area, or `data/config` beside a portable install.
pub fn default_config_dir() -> PathBuf {
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        if exe_dir.join("portable").exists() {
            return exe_dir.join("data").join("config");
        }
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let area = if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or(home)
    } else if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"))
    };
    area.join("Altered Audio")
}

/// The pipe to the running editor. It connects when first needed and again
/// after the editor restarts, because the token changes each time the bridge opens.
pub struct PipeLink {
    dir: PathBuf,
    conn: Option<(Stream, String)>,
    next: u64,
}

impl PipeLink {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            conn: None,
            next: 1,
        }
    }

    fn connect(&mut self) -> Result<(), String> {
        let text = std::fs::read_to_string(self.dir.join(INFO_FILE))
            .map_err(|_| NOT_RUNNING.to_string())?;
        let info: Value = serde_json::from_str(&text).map_err(|_| NOT_RUNNING.to_string())?;
        let endpoint = info["endpoint"].as_str().ok_or(NOT_RUNNING)?;
        let token = info["token"].as_str().ok_or(NOT_RUNNING)?.to_string();
        let name = endpoint
            .to_fs_name::<GenericFilePath>()
            .map_err(|_| NOT_RUNNING.to_string())?;
        let stream = Stream::connect(name).map_err(|_| NOT_RUNNING.to_string())?;
        self.conn = Some((stream, token));
        Ok(())
    }

    fn round_trip(&mut self, method: &str, params: &Value) -> std::io::Result<Value> {
        let id = self.next;
        self.next += 1;
        let (stream, token) = self.conn.as_ref().ok_or(std::io::ErrorKind::NotConnected)?;
        let line =
            json!({ "token": token, "id": id, "method": method, "params": params }).to_string();
        let mut w = stream;
        writeln!(w, "{line}")?;
        w.flush()?;
        let mut reader = BufReader::new(stream).take(MAX_LINE);
        let mut out = String::new();
        if reader.read_line(&mut out)? == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        serde_json::from_str(&out)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

impl Link for PipeLink {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        // A second try covers an editor that restarted since the last call.
        for attempt in 0..2 {
            if self.conn.is_none() {
                self.connect()?;
            }
            match self.round_trip(method, &params) {
                Ok(answer) => {
                    return if answer["ok"] == true {
                        Ok(answer["result"].clone())
                    } else {
                        Err(answer["error"]
                            .as_str()
                            .unwrap_or("The editor could not do that.")
                            .to_string())
                    };
                }
                Err(_) => {
                    self.conn = None;
                    if attempt == 1 {
                        return Err(NOT_RUNNING.to_string());
                    }
                }
            }
        }
        Err(NOT_RUNNING.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        calls: Vec<(String, Value)>,
        answer: Option<Result<Value, String>>,
    }

    impl Link for Fake {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            self.calls.push((method.to_string(), params));
            self.answer.clone().unwrap_or(Ok(json!({ "ok": true })))
        }
    }

    fn talk(lines: &[&str], link: &mut Fake) -> Vec<Value> {
        let input = lines.join("\n");
        let mut out = Vec::new();
        run(input.as_bytes(), &mut out, link).unwrap();
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn initialize_picks_a_version_both_sides_know() {
        let mut f = Fake::default();
        let r = talk(
            &[
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
                r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
                r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            ],
            &mut f,
        );
        // The notification gets no answer.
        assert_eq!(r.len(), 2);
        assert_eq!(r[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r[1]["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(r[0]["result"]["serverInfo"]["name"], "altered-audio-mcp");
        assert!(r[0]["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn the_tool_list_has_read_and_marker_tools_and_each_has_a_schema() {
        let mut f = Fake::default();
        let r = talk(
            &[r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#],
            &mut f,
        );
        let list = r[0]["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = list.iter().map(|t| t["name"].as_str().unwrap()).collect();
        for want in [
            "editor_status",
            "get_session",
            "get_tracks",
            "get_clips",
            "get_markers",
            "get_selection_and_playhead",
            "get_loudness",
            "get_history",
            "list_actions",
        ] {
            assert!(names.contains(&want), "{want}");
        }
        for want in [
            "add_marker",
            "update_marker",
            "remove_markers",
            "update_track",
        ] {
            assert!(names.contains(&want), "{want}");
        }
        for t in list {
            assert_eq!(t["inputSchema"]["type"], "object");
            let changes = [
                "add_marker",
                "update_marker",
                "remove_markers",
                "update_track",
            ]
            .contains(&t["name"].as_str().unwrap());
            assert_eq!(t["annotations"]["readOnlyHint"], !changes);
            assert!(!t["description"].as_str().unwrap().is_empty());
        }
        // Only the marker and track mix groups change anything so far; nothing deletes clips or tracks.
        assert!(!names
            .iter()
            .any(|n| n.contains("delete") || n.contains("set_")));
    }

    #[test]
    fn a_tool_call_goes_to_the_editor_and_comes_back_as_text() {
        let mut f = Fake {
            answer: Some(Ok(json!({ "name": "Ep 12", "tracks": 3 }))),
            ..Fake::default()
        };
        let r = talk(
            &[
                r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"get_clips","arguments":{"track":"Host"}}}"#,
            ],
            &mut f,
        );
        assert_eq!(
            f.calls,
            vec![("get_clips".to_string(), json!({ "track": "Host" }))]
        );
        assert_eq!(r[0]["id"], 5);
        assert_eq!(r[0]["result"]["isError"], false);
        let text = r[0]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Ep 12"));
    }

    #[test]
    fn editor_status_is_the_bridge_ping() {
        let mut f = Fake::default();
        talk(
            &[
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"editor_status"}}"#,
            ],
            &mut f,
        );
        assert_eq!(f.calls, vec![("ping".to_string(), json!({}))]);
    }

    #[test]
    fn a_refusal_from_the_editor_is_a_tool_error_with_its_words() {
        let mut f = Fake {
            answer: Some(Err("Reading is off.".into())),
            ..Fake::default()
        };
        let r = talk(
            &[r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_session"}}"#],
            &mut f,
        );
        assert_eq!(r[0]["result"]["isError"], true);
        assert_eq!(r[0]["result"]["content"][0]["text"], "Reading is off.");
    }

    #[test]
    fn bad_input_gets_plain_protocol_errors() {
        let mut f = Fake::default();
        let r = talk(
            &[
                "not json",
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"delete_clips"}}"#,
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_clips","arguments":[1]}}"#,
                r#"{"jsonrpc":"2.0","id":3,"method":"nope"}"#,
                r#"[1,2]"#,
                r#"{"jsonrpc":"2.0","id":4,"method":"ping"}"#,
            ],
            &mut f,
        );
        assert_eq!(r[0]["error"]["code"], -32700);
        assert_eq!(r[1]["error"]["code"], -32602);
        assert_eq!(r[2]["error"]["code"], -32602);
        assert_eq!(r[3]["error"]["code"], -32601);
        assert_eq!(r[4]["error"]["code"], -32600);
        assert_eq!(r[5]["result"], json!({}));
        // Nothing reached the editor for any of them.
        assert!(f.calls.is_empty());
    }

    #[test]
    fn a_missing_info_file_says_the_editor_is_not_running() {
        let dir = std::env::temp_dir().join(format!("aam-none-{}", std::process::id()));
        let mut link = PipeLink::new(dir);
        let e = link.call("ping", json!({})).unwrap_err();
        assert!(e.contains("not running"), "{e}");
    }

    #[cfg(unix)]
    #[test]
    fn the_pipe_link_talks_to_a_listener_and_reconnects_after_a_restart() {
        use interprocess::local_socket::ListenerOptions;
        let dir = std::env::temp_dir().join(format!("aam-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("t.sock");

        let serve_once = |token: &'static str| {
            let _ = std::fs::remove_file(&sock);
            let listener = ListenerOptions::new()
                .name(
                    sock.to_string_lossy()
                        .into_owned()
                        .to_fs_name::<GenericFilePath>()
                        .unwrap(),
                )
                .create_sync()
                .unwrap();
            std::fs::write(
                dir.join(INFO_FILE),
                json!({ "protocol": 1, "endpoint": sock.to_string_lossy(), "token": token })
                    .to_string(),
            )
            .unwrap();
            std::thread::spawn(move || {
                let conn = listener.accept().unwrap();
                let mut reader = BufReader::new(&conn);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let req: Value = serde_json::from_str(&line).unwrap();
                let ok = req["token"] == token;
                let answer = if ok {
                    json!({ "id": req["id"], "ok": true, "result": { "method": req["method"], "params": req["params"] } })
                } else {
                    json!({ "id": req["id"], "ok": false, "error": "bad token" })
                };
                let mut w = &conn;
                writeln!(w, "{answer}").unwrap();
                // Keep the connection until the client is done with it.
                let mut rest = String::new();
                let _ = reader.read_line(&mut rest);
            })
        };

        let t = serve_once("first");
        let mut link = PipeLink::new(dir.clone());
        let r = link.call("get_tracks", json!({ "a": 1 })).unwrap();
        assert_eq!(r["method"], "get_tracks");
        assert_eq!(r["params"]["a"], 1);
        drop(link);
        t.join().unwrap();

        // The editor restarts with a new token; a new link finds it.
        let t = serve_once("second");
        let mut link = PipeLink::new(dir.clone());
        assert_eq!(link.call("ping", json!({})).unwrap()["method"], "ping");
        drop(link);
        t.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_config_folder_has_the_editors_name() {
        assert_eq!(default_config_dir().file_name().unwrap(), "Altered Audio");
    }
}
