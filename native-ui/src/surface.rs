// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Hardware controllers in the native interface: fader boxes and control surfaces run the faders,
//! pans, buttons and transport, and Edit > Controllers says what each of their controls does. The
//! rules are the app's own (`controller_engine.rs`); here they get this window's session. The
//! devices themselves are listened to away from the window (`surface_wire.rs`).

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::auto_take::Phase;
use crate::auto_taking::Taking;
use crate::controller_engine::{Controller, ControllerDeps};
use crate::controller_map::{mackie_preset, source_name, target_choices, target_name};
use crate::dials::Dial;
use crate::form::{Face, Form};
use crate::modal::{foot, Foot, Kind, Modal};
use crate::shell::View;
use crate::theme::*;

pub const PATH: &str = "Edit > Controllers...";

/// What is asked of the devices.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// Listen to exactly these.
    Open(Vec<String>),
    /// Listen to these keyboards for the armed MIDI tracks as well; None is every one there is.
    Keys(Option<Vec<String>>),
    Send(String, Vec<Vec<u8>>),
    /// Find out what is connected.
    Look,
}

/// What the rules ask of the window, done once they return.
enum Ask {
    Edit(Value),
    Run(String),
    Learned(Value),
}

struct Deps {
    /// The strips as the rules read them. A track's id is "t" and its place, a bus's "b".
    doc: Value,
    take: Option<Taking>,
    at: f64,
    asks: Vec<Ask>,
    say: Vec<Say>,
    feedback: bool,
    ports: Vec<String>,
    exclusive: bool,
    timers: Vec<(u64, Instant)>,
    next: u64,
}

impl ControllerDeps for Deps {
    fn doc(&self) -> Option<Value> {
        Some(self.doc.clone())
    }
    fn edit(&mut self, _: &str, op: &Value) {
        self.asks.push(Ask::Edit(op.clone()));
    }
    fn auto_control(&mut self, owner: &str, target: &Value, phase: Phase, value: f64) -> bool {
        let Some(take) = &mut self.take else {
            return false;
        };
        let Some((bus, i)) = place(owner) else {
            return false;
        };
        let list = if bus { "buses" } else { "tracks" };
        let id = take.deps().doc[list][i]["id"].as_str().unwrap_or_default();
        let id = id.to_string();
        take.deps_mut().position = self.at;
        take.control(&id, target, phase, value)
    }
    fn run_action(&mut self, id: &str) {
        self.asks.push(Ask::Run(id.into()));
    }
    fn on_bank(&mut self, _: usize) {}
    fn can_send(&self) -> bool {
        true
    }
    fn send(&mut self, port: &str, messages: &[Vec<i64>]) {
        let bytes = |m: &Vec<i64>| m.iter().map(|b| *b as u8).collect();
        let all = messages.iter().map(bytes).collect();
        self.say.push(Say::Send(port.into(), all));
    }
    fn feedback(&self) -> bool {
        self.feedback
    }
    fn ports(&self) -> Vec<String> {
        self.ports.clone()
    }
    fn set_timer(&mut self, ms: u64) -> u64 {
        self.next += 1;
        let when = Instant::now() + Duration::from_millis(ms);
        self.timers.push((self.next, when));
        self.next
    }
    fn clear_timer(&mut self, handle: u64) {
        self.timers.retain(|t| t.0 != handle);
    }
    fn solo_exclusive(&self) -> bool {
        self.exclusive
    }
    fn on_learned(&mut self, source: &Value) {
        self.asks.push(Ask::Learned(source.clone()));
    }
}

/// Whether an id is a bus's, and its place.
fn place(id: &str) -> Option<(bool, usize)> {
    let n = id.get(1..)?.parse().ok()?;
    Some((id.starts_with('b'), n))
}

/// The settings both interfaces keep.
#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    ports: Vec<String>,
    bindings: Vec<Value>,
    feedback: bool,
}

/// The devices and what they do, while the window runs.
#[derive(Default)]
pub struct Surface {
    desk: Option<Controller<Deps>>,
    kept: Kept,
    /// The settings were read.
    ready: bool,
    /// What the devices are asked for, taken up by the window.
    pub say: Vec<Say>,
    /// What is connected, once it was looked for.
    pub found: Option<Vec<String>>,
    /// The strips as they were last shown on the surface.
    shown: Value,
}

/// The Controllers dialog.
#[derive(Clone, Debug, Default)]
pub struct Panel {
    picked: usize,
    relative: bool,
    /// Waiting for a control to be moved.
    waiting: Option<u64>,
}

impl Surface {
    /// The keys and pads that are given something to do, as (channel, number).
    pub fn bound_notes(&self) -> Vec<(u8, u8)> {
        if self.kept.ports.is_empty() {
            return Vec::new();
        }
        let of = |b: &Value| {
            let s = &b["source"];
            let n = |k: &str| s[k].as_u64().and_then(|n| u8::try_from(n).ok());
            (s["kind"] == "note").then(|| Some((n("channel")?, n("number")?)))?
        };
        self.kept.bindings.iter().filter_map(of).collect()
    }
}

fn setting(all: &Value) -> Kept {
    let ports = all["controllerPorts"].as_array().into_iter().flatten();
    Kept {
        ports: ports
            .filter_map(Value::as_str)
            .filter(|p| !p.is_empty())
            .take(16)
            .map(str::to_string)
            .collect(),
        bindings: all["controllerBindings"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
        feedback: all["controllerFeedback"] == true,
    }
}

/// "Fader on channel 1, value 9000 (BCF2000)": the last message, for a person to see that their
/// device is heard.
fn heard(m: &Value) -> String {
    let n = |k: &str| m[k].as_i64().unwrap_or(0);
    let what = match m["kind"].as_str() {
        Some("bend") => "Fader".to_string(),
        Some("note") => format!("Button {}", n("number")),
        _ => format!("Knob {}", n("number")),
    };
    let port = m["port"].as_str().unwrap_or_default();
    format!(
        "{what} on channel {}, value {} ({port})",
        n("channel") + 1,
        n("value")
    )
}

/// Whether a target can be run by a knob that turns without end.
fn turns(t: &Value) -> bool {
    matches!(t["type"].as_str(), Some("volume" | "pan" | "master"))
}

impl View {
    fn surface_doc(&self) -> Value {
        let tracks = self.tracks.iter().enumerate().map(|(i, t)| {
            json!({
                "id": format!("t{i}"), "hidden": t.row.hidden, "volume_db": t.volume_db, "pan": t.pan,
                "muted": t.muted, "solo": t.solo, "record_armed": t.armed,
            })
        });
        let buses = self.master.buses.iter().enumerate().map(|(i, b)| {
            json!({
                "id": format!("b{i}"), "volume_db": b.volume_db, "pan": b.pan,
                "muted": b.muted, "solo": b.solo,
            })
        });
        json!({
            "tracks": tracks.collect::<Vec<_>>(),
            "buses": buses.collect::<Vec<_>>(),
            "master": { "volume_db": self.master.volume_db },
        })
    }

    /// Reads the settings and opens the devices, the first time and after a change.
    fn surface_settle(&mut self) {
        let kept = setting(&self.saved_value("app.settings"));
        let first = !self.surface.ready;
        self.surface.ready = true;
        if !first && kept == self.surface.kept {
            return;
        }
        if kept.ports != self.surface.kept.ports {
            self.surface.say.push(Say::Open(kept.ports.clone()));
        }
        self.surface.kept = kept.clone();
        let doc = self.surface_doc();
        let desk = self.surface.desk.get_or_insert_with(|| {
            Controller::new(Deps {
                doc: Value::Null,
                take: None,
                at: 0.0,
                asks: Vec::new(),
                say: Vec::new(),
                feedback: false,
                ports: Vec::new(),
                exclusive: false,
                timers: Vec::new(),
                next: 0,
            })
        });
        let d = desk.deps_mut();
        d.feedback = kept.feedback;
        d.ports = kept.ports;
        d.doc = doc;
        desk.set_bindings(kept.bindings);
        desk.sync(true);
        self.surface.say.append(&mut desk.deps_mut().say);
    }

    fn surface_keep(&mut self, change: impl FnOnce(&mut Kept)) {
        let mut kept = setting(&self.saved_value("app.settings"));
        change(&mut kept);
        let mut all = self.saved_value("app.settings");
        if !all.is_object() {
            all = json!({});
        }
        all["controllerPorts"] = json!(kept.ports);
        all["controllerBindings"] = json!(kept.bindings);
        all["controllerFeedback"] = json!(kept.feedback);
        self.save_value("app.settings", all);
        self.surface_settle();
    }

    /// Runs `f` on the rules with the session as it is now, and does what they ask.
    fn with_desk(&mut self, f: impl FnOnce(&mut Controller<Deps>)) {
        let Some(mut desk) = self.surface.desk.take() else {
            return;
        };
        let d = desk.deps_mut();
        d.doc = self.surface_doc();
        d.take = self.auto_take.take();
        d.at = self.samples_now();
        d.exclusive = self.solo_exclusive;
        f(&mut desk);
        let d = desk.deps_mut();
        self.auto_take = d.take.take();
        let asks = std::mem::take(&mut d.asks);
        self.surface.say.append(&mut d.say);
        self.surface.desk = Some(desk);
        if let Some(mut take) = self.auto_take.take() {
            self.auto_asked(&mut take);
            self.auto_take = Some(take);
        }
        for ask in asks {
            match ask {
                Ask::Edit(op) => self.surface_edit(&op),
                Ask::Run(id) => {
                    let path = crate::shortcuts::path_of(&id).to_string();
                    let (w, h) = self.size;
                    self.choose(&path, w, h);
                }
                Ask::Learned(source) => self.surface_learned(source),
            }
        }
    }

    fn surface_edit(&mut self, op: &Value) {
        if op["op"] == "set_master_volume" {
            if let Some(v) = op["volume_db"].as_f64() {
                self.set_dial(Dial::Master, v as f32);
            }
            return;
        }
        // One solo at a time comes as several changes; pressing the button does the same.
        let op = if op["op"] == "batch" {
            &op["ops"][0]
        } else {
            op
        };
        let Some((bus, i)) = op["id"].as_str().and_then(place) else {
            return;
        };
        let c = &op["changes"];
        let (volume, pan) = if bus {
            (Dial::BusVolume(i), Dial::BusPan(i))
        } else {
            (Dial::Volume(i), Dial::Pan(i))
        };
        if let Some(v) = c["volume_db"].as_f64() {
            self.set_dial(volume, v as f32);
        } else if let Some(v) = c["pan"].as_f64() {
            self.set_dial(pan, v as f32);
        } else {
            let which = ["muted", "solo", "record_armed"];
            let Some(which) = which.iter().position(|k| !c[k].is_null()) else {
                return;
            };
            if bus {
                self.press_bus(i, which);
            } else {
                self.press_toggle(i, which);
            }
        }
    }

    /// What the devices sent.
    pub fn surface_heard(&mut self, all: &[Value]) {
        for m in all {
            self.with_desk(|d| {
                d.handle(m);
            });
        }
    }

    /// Once a frame. How soon it wants another, when a moved fader is still to be let go.
    pub fn surface_tick(&mut self) -> Option<Duration> {
        if !self.surface.ready {
            self.surface_settle();
        }
        let desk = self.surface.desk.as_ref()?;
        let now = Instant::now();
        let late = desk.deps().timers.iter().filter(|t| t.1 <= now);
        for t in late.map(|t| t.0).collect::<Vec<_>>() {
            self.with_desk(|d| {
                d.deps_mut().timers.retain(|x| x.0 != t);
                d.fire_timer(t);
            });
        }
        // Mouse moves, automation, undo and track changes all reach the surface.
        if self.surface.kept.feedback && !self.surface.kept.ports.is_empty() {
            let doc = self.surface_doc();
            if doc != self.surface.shown {
                self.surface.shown = doc;
                self.with_desk(|d| d.sync(false));
            }
        }
        let next = self.surface.desk.as_ref()?.deps().timers.iter();
        next.map(|t| t.1.saturating_duration_since(now)).min()
    }

    // ---- the dialog ----

    pub(crate) fn surface_command(&mut self, path: &str) -> bool {
        if path != PATH {
            return false;
        }
        self.close_modal();
        self.dialog = None;
        self.surface_settle();
        self.surface.say.push(Say::Look);
        self.modal = Some(Modal::of(Kind::Controllers(Panel::default())));
        true
    }

    fn surface_panel(&mut self) -> Option<&mut Panel> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Controllers(p)) => Some(p),
            _ => None,
        }
    }

    fn surface_choices(&self) -> Vec<Value> {
        target_choices(self.tracks.len().max(8))
    }

    pub(crate) fn surface_list(&self) -> Vec<(String, String)> {
        let row = |(n, t): (usize, &Value)| (target_name(t), format!("target:{n}"));
        self.surface_choices().iter().enumerate().map(row).collect()
    }

    pub(crate) fn surface_act(&mut self, what: &str, rest: &str) {
        let n = rest.parse::<usize>().unwrap_or(0);
        match what {
            "look" => self.surface.say.push(Say::Look),
            "port" => {
                let name = self.surface.found.as_ref().and_then(|f| f.get(n).cloned());
                let Some(name) = name else { return };
                self.surface_keep(|k| {
                    if k.ports.contains(&name) {
                        k.ports.retain(|p| *p != name);
                    } else {
                        k.ports.push(name);
                    }
                });
            }
            "feedback" => self.surface_keep(|k| k.feedback = !k.feedback),
            "mackie" => self.surface_keep(|k| k.bindings = mackie_preset()),
            "clear" => self.surface_keep(|k| k.bindings.clear()),
            "remove" => self.surface_keep(|k| {
                if n < k.bindings.len() {
                    k.bindings.remove(n);
                }
            }),
            "target" => {
                if let Some(p) = self.surface_panel() {
                    p.picked = n;
                }
            }
            "relative" => {
                if let Some(p) = self.surface_panel() {
                    p.relative = !p.relative;
                }
            }
            "learn" => {
                let id = self.surface.desk.as_mut().map(Controller::learn);
                if let Some(p) = self.surface_panel() {
                    p.waiting = id;
                }
            }
            "stop-learning" => self.surface_stop(),
            _ => {}
        }
    }

    /// Stops waiting for a control. The dialog closing does it too.
    pub(crate) fn surface_stop(&mut self) {
        let id = self.surface_panel().and_then(|p| p.waiting.take());
        if let (Some(id), Some(d)) = (id, self.surface.desk.as_mut()) {
            d.cancel_learn(id);
        }
    }

    fn surface_learned(&mut self, source: Value) {
        let choices = self.surface_choices();
        let Some(p) = self.surface_panel() else {
            return;
        };
        p.waiting = None;
        let Some(target) = choices.into_iter().nth(p.picked) else {
            return;
        };
        let relative = p.relative && turns(&target);
        let mut b = json!({ "source": source, "target": target });
        if relative {
            b["relative"] = json!(true);
        }
        self.surface_keep(|k| {
            k.bindings.retain(|x| {
                let same = |f: &str| x["source"][f] == b["source"][f];
                !(same("kind") && same("channel") && same("number"))
            });
            k.bindings.push(b);
        });
    }
}

impl Panel {
    pub(crate) fn feet() -> Vec<Foot> {
        vec![foot("Done", "close").main()]
    }

    pub(crate) fn body(&self, view: &View, f: &mut Form) {
        let s = &view.surface;
        let kept = &s.kept;
        let w = f.width();
        let head = |f: &mut Form, text: &str| {
            f.y += 8.0;
            let b = f.at(0.0, f.width(), 18.0);
            f.text(b, text, FONT_SIZE, TEXT, Face::Strong);
            f.y += 24.0;
        };
        f.small("Use a MIDI fader box or control surface (a Behringer BCF2000, a Mackie Control and the like) to run the faders, pans, mute, solo, arm and transport. With feedback on, motorized faders follow the screen and the buttons and pan rings light up.");
        head(f, "Devices");
        // One that is ticked stays in the list while it is not connected, so it can be unticked.
        let mut x = 0.0;
        match &s.found {
            Some(found) if !found.is_empty() => {
                for (n, p) in found.iter().enumerate() {
                    let b = f.at(0.0, w - 90.0, 20.0);
                    f.tick(b, kept.ports.contains(p), p, &format!("port:{n}"));
                    f.y += 24.0;
                }
            }
            none => {
                let said = match none {
                    Some(_) => "No MIDI inputs found. Connect the device, then press Refresh.",
                    None => "Looking...",
                };
                let b = f.at(0.0, w, 24.0);
                f.text(b, said, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
                x = crate::form::measure(said, FONT_SIZE_SMALL, false) + 10.0;
            }
        }
        let b = f.at(x, 76.0, 24.0);
        f.button(b, "Refresh", true, "look");
        f.y += 32.0;
        let b = f.at(0.0, w, 20.0);
        f.tick(
            b,
            kept.feedback,
            "Send feedback to the devices (motorized faders and lights). Use with a control surface in its Mackie mode.",
            "feedback",
        );
        f.y += 26.0;
        f.small("Feedback is experimental: it follows the Mackie Control layout but has not been tried on real hardware yet. If you try it on a motorized surface, please tell us how it went (Help > Report a Problem).");
        let last = s.desk.as_ref().and_then(|d| d.last_message.as_ref());
        let last = last.map_or_else(|| "Nothing yet".to_string(), heard);
        f.small(&format!("Last message: {last}"));
        head(f, "What the controls do");
        let b = f.at(0.0, 196.0, 24.0);
        f.button(b, "Use Mackie Control Layout", true, "mackie");
        let many = kept.bindings.len();
        let b = f.at(204.0, 76.0, 24.0);
        f.button(b, "Clear All", many > 0, "clear");
        let b = f.at(292.0, 160.0, 24.0);
        let set = format!("{many} control{} set", if many == 1 { "" } else { "s" });
        f.text(b, &set, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
        f.y += 32.0;
        if many == 0 {
            let b = f.at(0.0, w, 24.0);
            f.edge(b, BORDER);
            let b = f.at(8.0, w - 16.0, 24.0);
            let said = "Nothing set. Use the Mackie layout, or add controls one at a time below.";
            f.text(b, said, FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
            f.y += 30.0;
        } else {
            let high = (many as f32 * 26.0).min(220.0);
            let b = f.at(0.0, w, high);
            f.edge(b, BORDER);
            let scroll = view
                .small
                .scroll
                .get("modal:controls")
                .copied()
                .unwrap_or(0.0);
            f.pane("modal:controls", b, 0.0, scroll, |f| {
                for (n, b) in kept.bindings.iter().enumerate() {
                    let half = (w - 150.0) / 2.0;
                    let at = f.at(8.0, half, 26.0);
                    let source = source_name(&b["source"]);
                    f.text(at, &source, FONT_SIZE_SMALL, TEXT, Face::Plain);
                    let at = f.at(half + 8.0, 40.0, 26.0);
                    f.text(at, "runs", FONT_SIZE_SMALL, TEXT_DIM, Face::Plain);
                    let mut name = target_name(&b["target"]);
                    if b["relative"] == true {
                        name.push_str(" (turns)");
                    }
                    let at = f.at(half + 48.0, half, 26.0);
                    f.text(at, &name, FONT_SIZE_SMALL, TEXT, Face::Plain);
                    let mut at = f.at(w - 82.0, 70.0, 26.0);
                    (at.min.y, at.max.y) = (at.min.y + 3.0, at.max.y - 3.0);
                    f.button(at, "Remove", true, &format!("remove:{n}"));
                    f.y += 26.0;
                }
            });
            f.y += high + 6.0;
        }
        head(f, "Add one");
        let choices = view.surface_choices();
        let target = choices.get(self.picked).unwrap_or(&choices[0]);
        let free = self.waiting.is_none();
        let b = f.at(0.0, 190.0, 24.0);
        f.pick(
            b,
            &target_name(target),
            free,
            if free { "list:target" } else { "none" },
        );
        let mut x = 200.0;
        if turns(target) {
            let b = f.at(x, 116.0, 24.0);
            let act = if free { "relative" } else { "none" };
            f.tick(b, self.relative, "Endless knob", act);
            x += 126.0;
        }
        if free {
            let b = f.at(x, 70.0, 24.0);
            f.button(b, "Learn", true, "learn");
        } else {
            let b = f.at(x, w - x - 80.0, 24.0);
            let say = "Move or press a control on your device...";
            f.text(b, say, FONT_SIZE_SMALL, ACCENT, Face::Plain);
            let b = f.at(w - 72.0, 72.0, 24.0);
            f.button(b, "Cancel", true, "stop-learning");
        }
        f.y += 32.0;
    }
}
