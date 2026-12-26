// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The assistant bridge in the native interface: off until Settings, MCP and Tools turns it on.
//! The pipe, the token and what may be asked are the app's own (`mcp_bridge.rs`); here a call gets
//! this window's session, and a change is made as one undo step.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use crate::assistant_change::{plan_change, CHANGE_TOOLS};
use crate::assistant_read::{answer_read, History, ReadView};
use crate::events::EventSink;
use crate::form::{Face, Form};
use crate::mcp_bridge::Bridge;
use crate::shell::View;
use crate::theme::*;

/// The name the assistant programs list the editor under.
const NAME: &str = "altered-audio-editor";

/// Hands what the bridge is asked to the window, and wakes it.
struct Hand {
    to: Mutex<Sender<Value>>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl EventSink for Hand {
    fn emit_json(&self, _: &str, payload: Value) -> Result<(), String> {
        let to = self.to.lock().map_err(|e| e.to_string())?;
        to.send(payload).map_err(|e| e.to_string())?;
        (self.wake)();
        Ok(())
    }
}

#[derive(Default)]
pub struct Assistant {
    bridge: Option<Arc<Bridge>>,
    asked: Option<Receiver<Value>>,
    /// The two switches, and the ones the bridge has.
    want: (bool, bool),
    has: (bool, bool),
    /// Which program's lines are open on the page.
    open: Option<usize>,
}

/// The companion program, when this build has it beside the editor.
fn companion() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "altered-audio-mcp.exe"
    } else {
        "altered-audio-mcp"
    };
    let path = std::env::current_exe().ok()?.parent()?.join(name);
    path.is_file().then_some(path)
}

/// What a person pastes into an assistant program: its name, where it goes, and the lines.
pub fn setup_lines(path: &str) -> [(&'static str, &'static str, String); 4] {
    let file = json!({ "mcpServers": { NAME: { "command": path } } });
    let file = serde_json::to_string_pretty(&file).unwrap_or_default();
    [
        ("Claude Desktop", "Add to claude_desktop_config.json (Settings > Developer > Edit Config), then restart it.", file.clone()),
        ("Claude Code", "Run once in a terminal. Needs the claude command: the Claude Code desktop app does not add it. Install it with: irm https://claude.ai/install.ps1 | iex (PowerShell), then open a new terminal.", format!("claude mcp add {NAME} -- \"{path}\"")),
        ("Gemini CLI", "Add to settings.json in your .gemini folder.", file.clone()),
        ("LM Studio and other local programs", "Add to the program's MCP settings file (mcp.json in LM Studio).", file),
    ]
}

impl View {
    /// Makes the bridge, closed. `wake` is called when something was asked.
    pub fn start_assistant(&mut self, dir: &Path, wake: impl Fn() + Send + Sync + 'static) {
        let (to, asked) = std::sync::mpsc::channel();
        let hand = Hand {
            to: Mutex::new(to),
            wake: Box::new(wake),
        };
        let bridge = Bridge::new(Ok(dir.to_path_buf()), Arc::new(hand), self.version());
        bridge.forward().set_ready(true);
        self.assistant.bridge = Some(Arc::new(bridge));
        self.assistant.asked = Some(asked);
        self.assistant.has = (false, false);
    }

    /// The switches as they are kept. The bridge follows them at the next frame.
    pub fn assistant_switch(&mut self, read: bool, change: bool) {
        self.assistant.want = (read, change);
    }

    /// Once a frame: the bridge follows its switches, and what was asked is answered.
    pub fn assistant_tick(&mut self) {
        let Some(bridge) = self.assistant.bridge.clone() else {
            return;
        };
        if self.assistant.want != self.assistant.has {
            let (read, change) = self.assistant.want;
            if let Err(e) = bridge.configure(read, change) {
                // If the pipe cannot open, both go back off and the reason is shown.
                self.assistant.want = (false, false);
                let mut all = self.saved_value("app.settings");
                if all.is_object() {
                    all["assistantRead"] = json!(false);
                    all["assistantChange"] = json!(false);
                    self.save_value("app.settings", all);
                }
                self.chosen = Some(format!("The assistant bridge could not start: {e}"));
            }
            self.assistant.has = self.assistant.want;
        }
        while let Some(ask) = self
            .assistant
            .asked
            .as_ref()
            .and_then(|a| a.try_recv().ok())
        {
            let id = ask["id"].as_u64().unwrap_or(0);
            let method = ask["method"].as_str().unwrap_or_default();
            let params = &ask["params"];
            if method == "get_loudness" {
                self.assistant_loudness(id, params, bridge.clone());
                continue;
            }
            let answer = if CHANGE_TOOLS.contains(&method) {
                self.assistant_change(method, params)
            } else {
                self.assistant_read(method, params)
            };
            bridge.forward().answer(id, answer);
        }
    }

    /// The session with ids that stay: a track or clip made in this window has none of its own
    /// until it is asked for by one.
    fn assistant_doc(&mut self) -> Result<Value, String> {
        let s = self.session_now()?;
        let now = serde_json::to_value(&s).map_err(|e| e.to_string())?;
        let again = self.session_now()?;
        if serde_json::to_value(&again).map_err(|e| e.to_string())? != now {
            let ids = self.media_numbers(&s);
            self.keep_ids(s, ids)?;
        }
        Ok(now)
    }

    fn assistant_read(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        let doc = self.assistant_doc();
        let doc = doc.as_ref().ok();
        let clip = |(t, c): (usize, usize)| {
            let id = &doc?["tracks"][t]["clips"][c]["id"];
            id.as_str().map(str::to_string)
        };
        let track = |t: usize| {
            let id = &doc?["tracks"][t]["id"];
            id.as_str().map(str::to_string)
        };
        // The Waveform editor has a history of its own; the session's is kept aside meanwhile.
        let h = self.parked.as_ref().unwrap_or(&self.history).snapshot();
        let view = ReadView {
            session: doc,
            playhead: self.samples_now(),
            selected_clips: self.chosen_clips().into_iter().filter_map(clip).collect(),
            selected_track: self.selected_track.and_then(track),
            selected_markers: self.picked_markers.clone(),
            history: History {
                base_label: h.base_label,
                entries: h.entries.into_iter().map(|e| e.label).collect(),
                position: h.position,
            },
            actions: crate::shortcuts::commands()
                .iter()
                .map(|c| (c.id.clone(), c.path.clone()))
                .collect(),
        };
        answer_read(method, params, &view)
    }

    fn assistant_change(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        let doc = self.assistant_doc()?;
        let id = crate::session::model::new_id().to_string();
        let (at, recording) = (self.samples_now(), self.recording);
        let c = plan_change(method, params, Some(&doc), at, recording, &id)?;
        let label = crate::fx_line::kept(c.label);
        self.run_ops(label, |_, _| Ok(vec![c.op]))?;
        self.chosen = Some(label.to_string());
        Ok(c.answer)
    }

    /// Measures beside the window, and answers when it is done.
    fn assistant_loudness(&mut self, id: u64, params: &Value, bridge: Arc<Bridge>) {
        let say = |e: String| {
            bridge.forward().answer(id, Err(e));
        };
        let wanted = params["clip"].as_str().filter(|c| !c.is_empty());
        let doc = match self.assistant_doc() {
            Ok(d) => d,
            Err(e) => return say(e),
        };
        let place = wanted.map(|w| {
            let tracks = doc["tracks"].as_array().into_iter().flatten().enumerate();
            let mut all = tracks.flat_map(|(i, t)| {
                let clips = t["clips"].as_array().into_iter().flatten().enumerate();
                clips.map(move |(j, c)| (i, j, &c["id"]))
            });
            all.find(|c| c.2 == w).map(|c| (c.0, c.1))
        });
        if place == Some(None) {
            let w = wanted.unwrap_or_default();
            return say(format!("No clip has the id {w}."));
        }
        let s = match self.session_on_disk(self.rate_now()) {
            Ok(s) => s,
            Err(e) => return say(e),
        };
        let mut req = crate::export::mixdown::MixdownRequest::default();
        if let Some((i, j)) = place.flatten() {
            let Some(t) = s.tracks.get(i) else {
                return say("No clip has that id.".into());
            };
            req.track = Some(t.id);
            req.clips = t.clips.get(j).map(|c| vec![c.id]);
            (req.clip_only, req.dry) = (true, true);
        }
        std::thread::spawn(move || {
            let stop = AtomicBool::new(false);
            let rep = crate::export::loudness::measure(&s, &req, &stop, |_, _| {});
            let answer = rep.map_err(|e| e.to_string()).map(|r| {
                json!({
                    "integrated": r.integrated, "range": r.range, "truePeak": r.true_peak,
                    "samplePeak": r.sample_peak, "noiseFloor": r.noise_floor, "seconds": r.seconds,
                })
            });
            bridge.forward().answer(id, answer);
        });
    }

    // ---- the page ----

    pub(crate) fn assistant_act(&mut self, act: &str) {
        let (what, n) = act.split_once(':').unwrap_or((act, ""));
        let n = n.parse::<usize>().unwrap_or(0);
        match what {
            "open" => {
                let open = &mut self.assistant.open;
                *open = (*open != Some(n)).then_some(n);
            }
            "copy" => {
                let path = companion().map(|p| p.to_string_lossy().into_owned());
                let lines = path.map(|p| setup_lines(&p));
                self.want_copy = lines.and_then(|l| l.get(n).map(|l| l.2.clone()));
            }
            _ => {}
        }
    }

    pub(crate) fn assistant_page(&self, f: &mut Form) {
        let on = |k: &str| self.page_setting(k) == true;
        f.advice("Beta. The companion program is built but has not been tried with a real assistant yet. The switches below open the local pipe it uses.");
        f.fine("An assistant such as Claude, Gemini or a local model can connect to this editor through a small companion program. The connection is a pipe on this computer, never a network port. The editor does not hold a key and never contacts an assistant itself.");
        crate::live_pages::tick(f, on("assistantRead"), "Let an assistant read this session", "check:assistantRead", "Names, tracks, clips, markers, the playhead and loudness numbers. An assistant may send what it reads to its own service. That is up to the assistant you connect, and this program cannot stop it.");
        crate::live_pages::tick(f, on("assistantChange"), "Let an assistant make changes", "check:assistantChange", "Each change is one step in History labelled Assistant, so Undo takes it back. Changes are refused while recording.");
        f.fine("Both are off until you turn them on. Turning both off closes the pipe.");
        let now = self.assistant.bridge.as_ref().map(|b| b.status());
        let said = match now.filter(|s| s.running).map(|s| s.connections) {
            None => "Nothing is connected: the pipe is closed.".to_string(),
            Some(0) => "The pipe is open. No program is connected.".into(),
            Some(1) => "1 program is connected.".into(),
            Some(n) => format!("{n} programs are connected."),
        };
        f.fine(&format!(
            "{said} Changes made here apply when you press OK."
        ));
        let Some(path) = companion() else {
            f.fine("The companion program is not part of this build, so there is nothing to connect yet.");
            return;
        };
        let path = path.to_string_lossy().into_owned();
        f.fine(&format!("The companion program is at {path}. Point your assistant at it with the lines below. These lines have not been tried with each program yet, so tell the project if one does not work."));
        for (n, (client, place, text)) in setup_lines(&path).iter().enumerate() {
            let open = self.assistant.open == Some(n);
            f.head(client, "", open, &format!("mcp:open:{n}"));
            if !open {
                continue;
            }
            f.fine(place);
            let lines: Vec<&str> = text.lines().collect();
            let high = 17.0 * lines.len() as f32 + 14.0;
            let b = f.at(0.0, f.width(), high);
            f.fill(b, SURFACE_0);
            f.edge(b, BORDER);
            f.y += 7.0;
            for l in lines {
                let left = l.len() - l.trim_start().len();
                let b = f.at(8.0 + 6.0 * left as f32, f.width() - 16.0, 17.0);
                f.text(b, l.trim_start(), FONT_SIZE_SMALL, TEXT, Face::Number);
                f.y += 17.0;
            }
            f.y += 15.0;
            let b = f.at(0.0, 60.0, 24.0);
            f.button(b, "Copy", true, &format!("mcp:copy:{n}"));
            f.y += 32.0;
        }
    }
}
