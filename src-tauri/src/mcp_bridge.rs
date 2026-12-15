// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The assistant bridge: a local pipe (a named pipe on Windows, a Unix
//! socket elsewhere, never a network port) that the small companion program
//! `altered-audio-mcp` talks to. It is off until the user turns on one of two
//! separate switches in Settings: let an assistant read the session, and let
//! an assistant make changes.
//!
//! Each request is one line of JSON: `{"token", "id", "method", "params"}`.
//! Each answer is one line: `{"id", "ok", "result"}` or `{"id", "ok": false,
//! "error"}`. A request without the right token is dropped and the
//! connection closed. The token is new each time the bridge starts and is
//! written, with the endpoint, to `assistant-bridge.json` in the settings
//! folder, readable only by this user on Unix.
//!
//! The session, selection and undo stack live in the interface, so the core
//! forwards every tool call to it as an event (`assistant-request`) and the
//! interface answers with the `assistant_answer` command. See
//! `docs/plan-mcp.md`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use interprocess::local_socket::{
    prelude::*, GenericFilePath, ListenerNonblockingMode, ListenerOptions, Stream, ToFsName,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::events::EventSink;

/// Bumped when the line format changes.
pub const PROTOCOL: u32 = 1;
/// The longest request line accepted.
const MAX_LINE: u64 = 1 << 20;
/// How long a tool call waits for the interface.
const WAIT: Duration = Duration::from_secs(8);
/// The file the companion reads to find the endpoint and the token.
pub const INFO_FILE: &str = "assistant-bridge.json";

/// The two switches. Both start off.
#[derive(Default)]
pub struct Switches {
    read: AtomicBool,
    change: AtomicBool,
}

impl Switches {
    pub fn read(&self) -> bool {
        self.read.load(Ordering::Relaxed)
    }
    pub fn change(&self) -> bool {
        self.change.load(Ordering::Relaxed)
    }
}

/// Where tool calls go once they pass the checks.
pub trait Forward: Send + Sync {
    fn ask(&self, method: &str, params: Value) -> Result<Value, String>;
}

/// Which switch a method needs.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Need {
    Nothing,
    Read,
    Change,
}

/// Read tools start with `get_` (and `list_actions`); everything else changes
/// something, so an unknown name is held to the stricter switch.
pub fn need_of(method: &str) -> Need {
    if method == "ping" {
        Need::Nothing
    } else if method.starts_with("get_") || method == "list_actions" {
        Need::Read
    } else {
        Need::Change
    }
}

#[derive(Deserialize)]
struct Request {
    token: String,
    #[serde(default)]
    id: Value,
    method: String,
    #[serde(default)]
    params: Value,
}

/// Compares without stopping at the first difference.
fn same_token(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
    }
    diff == 0
}

fn ok(id: &Value, result: Value) -> String {
    json!({ "id": id, "ok": true, "result": result }).to_string()
}

fn fail(id: &Value, error: &str) -> String {
    json!({ "id": id, "ok": false, "error": error }).to_string()
}

/// Checks one request line and answers it.
pub struct Handler {
    token: String,
    switches: Arc<Switches>,
    forward: Arc<dyn Forward>,
    version: String,
}

impl Handler {
    pub fn new(
        token: String,
        switches: Arc<Switches>,
        forward: Arc<dyn Forward>,
        version: String,
    ) -> Self {
        Self {
            token,
            switches,
            forward,
            version,
        }
    }

    /// The answer line, or None when the request must be dropped (not JSON,
    /// or the wrong token).
    pub fn handle(&self, line: &str) -> Option<String> {
        let req: Request = serde_json::from_str(line).ok()?;
        if !same_token(&req.token, &self.token) {
            return None;
        }
        let id = &req.id;
        match need_of(&req.method) {
            Need::Nothing => Some(ok(
                id,
                json!({
                    "app": "Altered Audio Editor",
                    "version": self.version,
                    "protocol": PROTOCOL,
                    "read": self.switches.read(),
                    "change": self.switches.change(),
                }),
            )),
            Need::Read if !self.switches.read() => Some(fail(
                id,
                "Reading is off. Turn on Let an assistant read this session in Settings, MCP and Tools.",
            )),
            Need::Change if !self.switches.change() => Some(fail(
                id,
                "Changes are off. Turn on Let an assistant make changes in Settings, MCP and Tools.",
            )),
            _ => {
                let params = if req.params.is_null() {
                    json!({})
                } else {
                    req.params
                };
                Some(match self.forward.ask(&req.method, params) {
                    Ok(v) => ok(id, v),
                    Err(e) => fail(id, &e),
                })
            }
        }
    }
}

/// Sends tool calls to the interface as events and waits for its answer.
pub struct InterfaceForward {
    sink: Arc<dyn EventSink>,
    pending: Mutex<HashMap<u64, mpsc::Sender<Result<Value, String>>>>,
    next: AtomicU64,
    ready: AtomicBool,
    wait: Duration,
}

impl InterfaceForward {
    pub fn new(sink: Arc<dyn EventSink>) -> Self {
        Self::with_wait(sink, WAIT)
    }

    pub fn with_wait(sink: Arc<dyn EventSink>, wait: Duration) -> Self {
        Self {
            sink,
            pending: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
            ready: AtomicBool::new(false),
            wait,
        }
    }

    /// The interface says whether it has a handler for tool calls.
    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::Relaxed);
    }

    /// The interface's answer to a call. False when nobody was waiting for it any more.
    pub fn answer(&self, id: u64, result: Result<Value, String>) -> bool {
        let tx = self.pending.lock().ok().and_then(|mut p| p.remove(&id));
        tx.is_some_and(|tx| tx.send(result).is_ok())
    }
}

impl Forward for InterfaceForward {
    fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
        if !self.ready.load(Ordering::Relaxed) {
            return Err("The editor cannot answer that yet.".into());
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.pending
            .lock()
            .map_err(|e| e.to_string())?
            .insert(id, tx);
        let sent = self.sink.emit_json(
            "assistant-request",
            json!({ "id": id, "method": method, "params": params }),
        );
        if sent.is_err() {
            self.pending.lock().ok().map(|mut p| p.remove(&id));
            return Err("The editor window is not there.".into());
        }
        match rx.recv_timeout(self.wait) {
            Ok(r) => r,
            Err(_) => {
                self.pending.lock().ok().map(|mut p| p.remove(&id));
                Err("The editor is busy. A dialog may be open. Try again in a moment.".into())
            }
        }
    }
}

/// What Settings shows.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Status {
    pub read: bool,
    pub change: bool,
    /// The pipe is open.
    pub running: bool,
    /// Programs connected to it right now.
    pub connections: usize,
}

struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    files: Vec<PathBuf>,
}

/// The bridge: starts the pipe when either switch is on and closes it when both are off.
pub struct Bridge {
    dir: Result<PathBuf, String>,
    switches: Arc<Switches>,
    forward: Arc<InterfaceForward>,
    version: String,
    connections: Arc<AtomicUsize>,
    running: Mutex<Option<Running>>,
}

impl Bridge {
    pub fn new(dir: Result<PathBuf, String>, sink: Arc<dyn EventSink>, version: &str) -> Self {
        Self::with_forward(dir, Arc::new(InterfaceForward::new(sink)), version)
    }

    pub fn with_forward(
        dir: Result<PathBuf, String>,
        forward: Arc<InterfaceForward>,
        version: &str,
    ) -> Self {
        Self {
            dir,
            switches: Arc::new(Switches::default()),
            forward,
            version: version.to_string(),
            connections: Arc::new(AtomicUsize::new(0)),
            running: Mutex::new(None),
        }
    }

    pub fn forward(&self) -> &InterfaceForward {
        &self.forward
    }

    pub fn status(&self) -> Status {
        Status {
            read: self.switches.read(),
            change: self.switches.change(),
            running: self.running.lock().map(|r| r.is_some()).unwrap_or(false),
            connections: self.connections.load(Ordering::Relaxed),
        }
    }

    /// Applies the two switches: opens the pipe if either is on, closes it if
    /// both are off. If the pipe cannot be opened, both stay off and the
    /// reason comes back.
    pub fn configure(&self, read: bool, change: bool) -> Result<Status, String> {
        let mut running = self.running.lock().map_err(|e| e.to_string())?;
        if read || change {
            if running.is_none() {
                match self.start() {
                    Ok(r) => *running = Some(r),
                    Err(e) => {
                        self.switches.read.store(false, Ordering::Relaxed);
                        self.switches.change.store(false, Ordering::Relaxed);
                        return Err(e);
                    }
                }
            }
        } else if let Some(r) = running.take() {
            stop(r);
        }
        self.switches.read.store(read, Ordering::Relaxed);
        self.switches.change.store(change, Ordering::Relaxed);
        drop(running);
        Ok(self.status())
    }

    /// Closes the pipe, for when the program exits.
    pub fn shutdown(&self) {
        let _ = self.configure(false, false);
    }

    fn start(&self) -> Result<Running, String> {
        let dir = self.dir.clone()?;
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Could not open the settings folder: {e}"))?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let (endpoint, files) = endpoint_in(&dir);
        for f in &files {
            let _ = std::fs::remove_file(f);
        }
        let name = endpoint
            .as_str()
            .to_fs_name::<GenericFilePath>()
            .map_err(|e| format!("Could not name the pipe: {e}"))?;
        let listener = ListenerOptions::new()
            .name(name)
            .nonblocking(ListenerNonblockingMode::Accept)
            .create_sync()
            .map_err(|e| format!("Could not open the pipe: {e}"))?;
        restrict(Path::new(&endpoint));

        let info_path = dir.join(INFO_FILE);
        write_private(
            &info_path,
            &json!({ "protocol": PROTOCOL, "endpoint": endpoint, "token": token }).to_string(),
        )
        .map_err(|e| format!("Could not write {INFO_FILE}: {e}"))?;
        let mut files = files;
        files.push(info_path);

        let handler = Arc::new(Handler::new(
            token,
            self.switches.clone(),
            self.forward.clone(),
            self.version.clone(),
        ));
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let count = self.connections.clone();
        let thread = std::thread::Builder::new()
            .name("assistant-bridge".into())
            .spawn(move || accept_loop(listener, handler, flag, count))
            .map_err(|e| e.to_string())?;
        Ok(Running {
            stop,
            thread: Some(thread),
            files,
        })
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn stop(mut r: Running) {
    r.stop.store(true, Ordering::Relaxed);
    if let Some(t) = r.thread.take() {
        let _ = t.join();
    }
    for f in &r.files {
        let _ = std::fs::remove_file(f);
    }
}

/// Where the pipe lives, and the files to clean up. Unix: a socket in the
/// settings folder (or the temp folder when that path is too long for a
/// socket). Windows: a pipe with a random name.
fn endpoint_in(dir: &Path) -> (String, Vec<PathBuf>) {
    #[cfg(windows)]
    {
        let _ = dir;
        (
            format!(
                r"\\.\pipe\altered-audio-editor-{}",
                uuid::Uuid::new_v4().simple()
            ),
            Vec::new(),
        )
    }
    #[cfg(not(windows))]
    {
        let mut p = dir.join("assistant.sock");
        // A Unix socket path is limited to about 100 bytes.
        if p.as_os_str().len() > 96 {
            p = std::env::temp_dir().join(format!("aae-{}.sock", uuid::Uuid::new_v4().simple()));
        }
        (p.to_string_lossy().into_owned(), vec![p])
    }
}

/// Only this user may open the socket file (Unix).
fn restrict(_path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(_path, std::fs::Permissions::from_mode(0o600));
    }
}

/// Writes a small file only this user can read (on Unix; the Windows settings
/// folder is already private to the user).
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.flush()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

fn accept_loop(
    listener: interprocess::local_socket::Listener,
    handler: Arc<Handler>,
    stop: Arc<AtomicBool>,
    count: Arc<AtomicUsize>,
) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok(stream) => {
                let handler = handler.clone();
                let count = count.clone();
                count.fetch_add(1, Ordering::Relaxed);
                let spawned = std::thread::Builder::new()
                    .name("assistant-connection".into())
                    .spawn({
                        let count = count.clone();
                        move || {
                            serve(&stream, &handler);
                            count.fetch_sub(1, Ordering::Relaxed);
                        }
                    });
                if spawned.is_err() {
                    count.fetch_sub(1, Ordering::Relaxed);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Reads request lines from one connection and answers each, until it closes
/// or sends something that must be dropped.
fn serve(stream: &Stream, handler: &Handler) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.by_ref().take(MAX_LINE + 1).read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if line.len() as u64 > MAX_LINE {
            return;
        }
        let Some(reply) = handler.handle(line.trim_end()) else {
            return;
        };
        let mut w = stream;
        if writeln!(w, "{reply}").and_then(|()| w.flush()).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::MemorySink;

    struct Echo;
    impl Forward for Echo {
        fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
            Ok(json!({ "method": method, "params": params }))
        }
    }

    fn handler(read: bool, change: bool) -> Handler {
        let s = Arc::new(Switches::default());
        s.read.store(read, Ordering::Relaxed);
        s.change.store(change, Ordering::Relaxed);
        Handler::new("secret".into(), s, Arc::new(Echo), "1.2.3".into())
    }

    fn reply(h: &Handler, line: &str) -> Value {
        serde_json::from_str(&h.handle(line).expect("an answer")).unwrap()
    }

    #[test]
    fn a_wrong_or_missing_token_or_bad_json_is_dropped() {
        let h = handler(true, true);
        assert!(h
            .handle(r#"{"token":"nope","id":1,"method":"ping"}"#)
            .is_none());
        assert!(h.handle(r#"{"id":1,"method":"ping"}"#).is_none());
        assert!(h.handle("not json").is_none());
        assert!(h.handle("").is_none());
        // Same length, one character off.
        assert!(h
            .handle(r#"{"token":"secreT","id":1,"method":"ping"}"#)
            .is_none());
    }

    #[test]
    fn ping_works_with_both_switches_off_and_reports_them() {
        let h = handler(false, false);
        let r = reply(&h, r#"{"token":"secret","id":7,"method":"ping"}"#);
        assert_eq!(r["id"], 7);
        assert_eq!(r["ok"], true);
        assert_eq!(r["result"]["read"], false);
        assert_eq!(r["result"]["change"], false);
        assert_eq!(r["result"]["version"], "1.2.3");
        assert_eq!(r["result"]["protocol"], PROTOCOL);
    }

    #[test]
    fn read_tools_need_the_read_switch_and_change_tools_the_change_switch() {
        let off = handler(false, false);
        let r = reply(
            &off,
            r#"{"token":"secret","id":"a","method":"get_session"}"#,
        );
        assert_eq!(r["ok"], false);
        assert!(r["error"].as_str().unwrap().contains("Reading is off"));
        let r = reply(&off, r#"{"token":"secret","id":"b","method":"add_marker"}"#);
        assert!(r["error"].as_str().unwrap().contains("Changes are off"));

        // Reading on does not allow changing.
        let read = handler(true, false);
        assert_eq!(
            reply(&read, r#"{"token":"secret","id":1,"method":"get_tracks"}"#)["ok"],
            true
        );
        assert_eq!(
            reply(
                &read,
                r#"{"token":"secret","id":2,"method":"list_actions"}"#
            )["ok"],
            true
        );
        assert_eq!(
            reply(
                &read,
                r#"{"token":"secret","id":3,"method":"delete_clips"}"#
            )["ok"],
            false
        );
        // Changing on does not allow reading.
        let change = handler(false, true);
        assert_eq!(
            reply(&change, r#"{"token":"secret","id":4,"method":"get_clips"}"#)["ok"],
            false
        );
        assert_eq!(
            reply(
                &change,
                r#"{"token":"secret","id":5,"method":"split_at_playhead"}"#
            )["ok"],
            true
        );
    }

    #[test]
    fn an_unknown_tool_is_held_to_the_change_switch() {
        assert_eq!(need_of("run_anything"), Need::Change);
        assert_eq!(need_of("get_loudness"), Need::Read);
        assert_eq!(need_of("ping"), Need::Nothing);
        let read = handler(true, false);
        assert_eq!(
            reply(
                &read,
                r#"{"token":"secret","id":1,"method":"run_anything"}"#
            )["ok"],
            false
        );
    }

    #[test]
    fn params_reach_the_forwarder_and_a_missing_one_is_an_empty_object() {
        let h = handler(true, false);
        let r = reply(
            &h,
            r#"{"token":"secret","id":1,"method":"get_clips","params":{"track":"t1"}}"#,
        );
        assert_eq!(r["result"]["params"]["track"], "t1");
        let r = reply(&h, r#"{"token":"secret","id":2,"method":"get_clips"}"#);
        assert_eq!(r["result"]["params"], json!({}));
    }

    #[test]
    fn the_interface_answers_through_the_pending_map() {
        let sink = Arc::new(MemorySink::default());
        let f = Arc::new(InterfaceForward::with_wait(
            sink.clone(),
            Duration::from_secs(5),
        ));
        // Not ready: refused at once.
        assert!(f.ask("get_session", json!({})).is_err());
        f.set_ready(true);
        let f2 = f.clone();
        let t = std::thread::spawn(move || f2.ask("get_session", json!({ "x": 1 })));
        // The event arrives, then the interface answers it.
        let id = loop {
            if let Some((name, payload)) = sink.0.lock().unwrap().first().cloned() {
                assert_eq!(name, "assistant-request");
                assert_eq!(payload["method"], "get_session");
                assert_eq!(payload["params"]["x"], 1);
                break payload["id"].as_u64().unwrap();
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(f.answer(id, Ok(json!({ "name": "Ep 12" }))));
        assert_eq!(t.join().unwrap().unwrap()["name"], "Ep 12");
        // A late answer finds nobody waiting.
        assert!(!f.answer(id, Ok(json!(null))));
    }

    #[test]
    fn a_silent_interface_times_out_with_a_plain_message() {
        let sink = Arc::new(MemorySink::default());
        let f = InterfaceForward::with_wait(sink, Duration::from_millis(60));
        f.set_ready(true);
        let e = f.ask("get_session", json!({})).unwrap_err();
        assert!(e.contains("busy"), "{e}");
        assert!(f.pending.lock().unwrap().is_empty());
    }

    #[test]
    fn tokens_compare_whole() {
        assert!(same_token("abc", "abc"));
        assert!(!same_token("abc", "abd"));
        assert!(!same_token("abc", "abcd"));
        assert!(!same_token("", "a"));
    }

    #[cfg(unix)]
    mod socket {
        use super::*;
        use std::os::unix::fs::PermissionsExt;

        fn connect(endpoint: &str) -> Stream {
            Stream::connect(endpoint.to_fs_name::<GenericFilePath>().unwrap()).unwrap()
        }

        fn ask(s: &Stream, line: &str) -> Value {
            let mut w = s;
            writeln!(w, "{line}").unwrap();
            let mut r = BufReader::new(s);
            let mut out = String::new();
            r.read_line(&mut out).unwrap();
            serde_json::from_str(&out).unwrap()
        }

        #[test]
        fn the_bridge_opens_answers_and_closes() {
            let dir = tempfile::tempdir().unwrap();
            let sink = Arc::new(MemorySink::default());
            let b = Bridge::new(Ok(dir.path().to_path_buf()), sink, "9.9");
            assert!(!b.status().running);

            let st = b.configure(true, false).unwrap();
            assert!(st.running && st.read && !st.change);

            // The info file holds the endpoint and the token, for this user only.
            let info_path = dir.path().join(INFO_FILE);
            let info: Value =
                serde_json::from_str(&std::fs::read_to_string(&info_path).unwrap()).unwrap();
            let endpoint = info["endpoint"].as_str().unwrap().to_string();
            let token = info["token"].as_str().unwrap().to_string();
            assert!(token.len() >= 64);
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&info_path), 0o600);
            assert_eq!(mode(Path::new(&endpoint)), 0o600);

            let s = connect(&endpoint);
            let r = ask(
                &s,
                &format!(r#"{{"token":"{token}","id":1,"method":"ping"}}"#),
            );
            assert_eq!(r["result"]["version"], "9.9");
            assert_eq!(r["result"]["read"], true);
            assert_eq!(r["result"]["change"], false);
            // Reading is on, but no interface is ready to answer: a plain refusal.
            let r = ask(
                &s,
                &format!(r#"{{"token":"{token}","id":2,"method":"get_session"}}"#),
            );
            assert_eq!(r["ok"], false);
            assert!(r["error"].as_str().unwrap().contains("cannot answer"));
            assert_eq!(b.status().connections, 1);

            // A wrong token closes the connection with no answer.
            let bad = connect(&endpoint);
            let mut w = &bad;
            writeln!(w, r#"{{"token":"wrong","id":1,"method":"ping"}}"#).unwrap();
            let mut out = String::new();
            BufReader::new(&bad).read_line(&mut out).unwrap();
            assert!(out.is_empty());

            // Turning both switches off closes the pipe and removes the files.
            drop(s);
            let st = b.configure(false, false).unwrap();
            assert!(!st.running);
            assert!(!info_path.exists());
            assert!(!Path::new(&endpoint).exists());
        }

        #[test]
        fn each_start_gets_a_new_token() {
            let dir = tempfile::tempdir().unwrap();
            let b = Bridge::new(
                Ok(dir.path().to_path_buf()),
                Arc::new(MemorySink::default()),
                "1",
            );
            let read = || {
                let t = std::fs::read_to_string(dir.path().join(INFO_FILE)).unwrap();
                serde_json::from_str::<Value>(&t).unwrap()["token"]
                    .as_str()
                    .unwrap()
                    .to_string()
            };
            b.configure(true, true).unwrap();
            let first = read();
            b.configure(false, false).unwrap();
            b.configure(false, true).unwrap();
            assert_ne!(first, read());
        }

        #[test]
        fn a_missing_settings_folder_keeps_both_switches_off() {
            let b = Bridge::new(
                Err("no folder".into()),
                Arc::new(MemorySink::default()),
                "1",
            );
            assert!(b.configure(true, true).is_err());
            let st = b.status();
            assert!(!st.read && !st.change && !st.running);
        }
    }
}
