// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What is done in an effect's window: turning, sliding and typing its settings, its graphs, its
//! presets, what it listens to, and learning a noise. A drag is heard as it goes and is one undo
//! step when it is let go; while a take records automation it goes into the lane instead.

use std::time::{Duration, Instant};

use egui::{Pos2, Rect};
use serde_json::{json, Value};

use crate::auto_take::Phase;
use crate::effect_presets as presets;
use crate::fx_window::{builtin, Act, Change, Ctx, FxWindow, Grip, Hold, Info, Spot};
use crate::fx_window::{BANK, FAVS, ID, LIVE, SAVE};
use crate::multitrack::{Levels, Slot, BUS, MASTER, WAVE};
use crate::shell::View;
use crate::voice_chain as rules;

/// How long the wheel rests before what it did is a step.
const REST: Duration = Duration::from_millis(350);

impl View {
    /// The window's effect: where it is, and what is known about it.
    pub(crate) fn fx_here(&self) -> Option<(Spot, Slot, std::sync::Arc<Info>)> {
        let at = self.fx_spot(self.fx.as_ref()?.slot)?;
        let slot = self.fx_chain(at).0.get(at.row)?.clone();
        let info = Info::of(&slot.effect)?;
        Some((at, slot, info))
    }

    /// Runs `f` with what the window's faces and graphs know.
    pub(crate) fn fx_ctx<T>(&self, f: impl FnOnce(&Ctx) -> T) -> Option<T> {
        let (_, slot, info) = self.fx_here()?;
        let win = self.fx.as_ref()?;
        let mut params = slot.params;
        params.extend(win.draft.iter().map(|(k, v)| (k.clone(), *v)));
        Some(f(&Ctx::plain(&info, &params, win)))
    }

    /// A press. True when it was in the window.
    pub(crate) fn fx_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if self.fx.is_none() {
            return false;
        }
        if self.small.list.as_ref().is_some_and(|l| l.0 == ID) {
            self.small_pressed(w, h, at);
            return true;
        }
        let typed = self.small.typing.as_ref().is_some_and(|t| t.0 == ID);
        if typed {
            self.small_commit();
        }
        let Some(page) = self.fx_page(w, h, None) else {
            self.close_fx();
            return false;
        };
        if !page.win.contains(at) {
            return false;
        }
        let act = page.find(at).cloned().unwrap_or(Act::Still);
        let corner = page.win.min;
        self.fx_settle();
        match act {
            Act::Still => {}
            Act::Bar => self.fx_hold(Hold::Window(at - corner)),
            Act::Dial(key) => {
                self.fx_record(&key, Phase::Grab);
                self.fx_turn(key, at, false);
            }
            Act::Field(key) => self.fx_turn(key, at, true),
            Act::Flip(key) => {
                let Some(on) = self.fx_ctx(|c| c.value(&key) >= 0.5) else {
                    return true;
                };
                let label = self.fx_label(&key);
                self.fx_set(vec![(key, f64::from(!on))], label, true);
            }
            Act::List(key) => {
                let from = page.hits.iter().rev().find(|x| x.0.contains(at));
                let from = from.map_or(Rect::NOTHING, |x| x.0);
                if let Some((_, _, info)) = self.fx_here() {
                    let p = info.param(&key).map(|p| p.rule.clone());
                    let rows = p.map_or_else(Vec::new, |p| {
                        let row = |(n, c): (usize, &String)| {
                            (c.clone(), format!("set:{key}:{}", p.min + n as f64))
                        };
                        p.choices.iter().enumerate().map(row).collect()
                    });
                    self.small.list = Some((ID, from, rows));
                }
            }
            Act::Slide(key, b, up) => {
                self.fx_record(&key, Phase::Grab);
                self.fx_hold(Hold::Slide(key, b, up));
                self.fx_dragged(w, h, at);
            }
            Act::Graph(Grip::Ground, plot) => {
                if let Some(Some((c, l))) = self.fx_ctx(|c| crate::fx_graphs::add(c, plot, at)) {
                    self.fx_set(c, l, true);
                }
            }
            Act::Graph(grip, plot) => {
                let from = self.fx_ctx(|c| crate::fx_noise::start(c, grip, plot, at));
                if let Some(f) = &mut self.fx {
                    f.from = from.flatten();
                    if let (Some(_), Grip::Node(n)) = (f.from, grip) {
                        f.band = n;
                    }
                }
                self.fx_hold(Hold::Graph(grip, plot, false));
            }
            Act::Do(what) => {
                let from = page.hits.iter().rev().find(|x| x.0.contains(at));
                self.fx_does(&what, from.map_or(Rect::NOTHING, |x| x.0));
            }
        }
        true
    }

    fn fx_hold(&mut self, hold: Hold) {
        if let Some(f) = &mut self.fx {
            f.hold = Some(hold);
        }
    }

    fn fx_turn(&mut self, key: String, at: Pos2, typed: bool) {
        let from = self.fx_ctx(|c| c.turn(&key)).unwrap_or(0.0);
        self.fx_hold(Hold::Turn {
            key,
            from,
            y: at.y,
            typed,
            moved: false,
        });
    }

    /// "Limiter Ceiling": what a change to one setting is called.
    fn fx_label(&self, key: &str) -> String {
        self.fx_here().map_or_else(String::new, |(_, _, i)| {
            let p = i.param(key).map_or(key, |p| p.name.as_str());
            format!("{} {p}", i.name)
        })
    }

    /// The pointer moved with something held. True when the window has it.
    pub(crate) fn fx_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let (ctrl, shift) = (self.ctrl, self.shift);
        let Some(f) = &mut self.fx else {
            return false;
        };
        let Some(hold) = &mut f.hold else {
            return false;
        };
        match hold {
            Hold::Window(by) => {
                let to = at - *by;
                f.at = Some(Pos2::new(to.x.round().min(w), to.y.round().min(h)));
            }
            Hold::Turn {
                key,
                from,
                y,
                typed,
                moved,
            } => {
                if !*moved && (at.y - *y).abs() < 3.0 {
                    return true;
                }
                if *typed && !*moved {
                    let key = key.clone();
                    *moved = true;
                    self.fx_record(&key, Phase::Grab);
                    return self.fx_dragged(w, h, at);
                }
                *moved = true;
                let dy = f64::from(*y - at.y);
                let t = crate::knob::drag_value(*from, dy, ctrl, shift);
                let key = key.clone();
                self.fx_share(&key, t);
            }
            Hold::Slide(key, b, up) => {
                let t = if *up {
                    (b.max.y - 7.0 - at.y) / (b.height() - 14.0)
                } else {
                    (at.x - b.min.x - 7.0) / (b.width() - 14.0)
                };
                let key = key.clone();
                self.fx_share(&key, f64::from(t));
            }
            Hold::Graph(grip, plot, moved) => {
                *moved = true;
                let (grip, plot) = (*grip, *plot);
                let to = self.fx_ctx(|c| crate::fx_graphs::moved(c, grip, plot, at));
                if let Some(Some((c, l))) = to {
                    self.fx_set(c, l, false);
                }
            }
        }
        true
    }

    /// A dial or slider is `t` of the way round.
    fn fx_share(&mut self, key: &str, t: f64) {
        let Some((_, _, info)) = self.fx_here() else {
            return;
        };
        let Some(p) = info.param(key) else { return };
        let v = rules::from_slider(&p.rule, t);
        if self.fx_ctx(|c| c.value(key)) == Some(v) {
            return;
        }
        let label = self.fx_label(key);
        if self.fx_take(key, Phase::Move, v) {
            if let Some(f) = &mut self.fx {
                f.draft.insert(key.into(), v);
            }
            return;
        }
        self.fx_set(vec![(key.into(), v)], label, false);
    }

    pub(crate) fn fx_released(&mut self) {
        let Some(f) = &mut self.fx else { return };
        let Some(hold) = f.hold.take() else { return };
        match hold {
            Hold::Turn {
                key,
                typed: true,
                moved: false,
                ..
            } => {
                let now = self.fx_ctx(|c| c.info.param(&key).map(|p| p.shown(c.value(&key))));
                let now = now.flatten().unwrap_or_default();
                self.small.typing = Some((ID, format!("fx:{key}"), now, true));
            }
            Hold::Turn { key, .. } | Hold::Slide(key, ..) => {
                self.fx_record(&key, Phase::Release);
                self.fx_flush();
            }
            _ => self.fx_flush(),
        }
    }

    /// Offers a setting to a take that records automation, at the value it has now.
    fn fx_record(&mut self, key: &str, phase: Phase) -> bool {
        let v = self.fx_ctx(|c| c.value(key)).unwrap_or(0.0);
        self.fx_take(key, phase, v)
    }

    fn fx_take(&mut self, key: &str, phase: Phase, v: f64) -> bool {
        let Some((at, slot, info)) = self.fx_here() else {
            return false;
        };
        let fits = info.param(key).is_some_and(|p| {
            !p.hidden && !p.retimes && !p.rule.toggle && p.rule.choices.is_empty()
        });
        if !fits || at.clip.is_some() || at.track == WAVE || at.track == MASTER {
            return false;
        }
        let has = self.auto_effect(at.track, slot.id, key, phase, v);
        if has && phase == Phase::Release {
            if let Some(f) = &mut self.fx {
                f.draft.clear();
            }
        }
        has
    }

    /// Changes settings: heard now and shown, and an undo step once `done`.
    pub(crate) fn fx_set(&mut self, changes: Vec<(String, f64)>, label: String, done: bool) {
        let Some((at, _, info)) = self.fx_here() else {
            return;
        };
        let held = |(k, v): (String, f64)| {
            let p = info.param(&k)?;
            let v = rules::clamp_param(&p.rule, v);
            Some((k, v))
        };
        let changes: Vec<_> = changes.into_iter().filter_map(held).collect();
        if changes.is_empty() {
            return;
        }
        let quiet = changes
            .iter()
            .any(|(k, _)| info.param(k).is_some_and(|p| p.retimes));
        let Some(f) = &mut self.fx else { return };
        f.draft.extend(changes.iter().cloned());
        f.last = Some((changes, label));
        if done {
            return self.fx_flush();
        }
        if quiet {
            return;
        }
        let draft = f.draft.clone();
        let soon = f.pushed.is_some_and(|t| t.elapsed() < LIVE);
        f.due = soon;
        let (mut chain, _) = self.fx_chain(at);
        chain[at.row].params.extend(draft);
        self.chain_preview = Some((at.track, at.clip, chain));
        if !soon {
            self.fx_push(at);
        }
    }

    /// What is being tried is heard.
    fn fx_push(&mut self, at: Spot) {
        if let Some(f) = &mut self.fx {
            f.pushed = Some(Instant::now());
            f.due = false;
        }
        self.push_chain_at(at.track, at.clip);
    }

    /// Makes what is being changed an undo step.
    pub(crate) fn fx_flush(&mut self) {
        let Some(f) = &mut self.fx else { return };
        f.rest = None;
        f.due = false;
        let (draft, last) = (std::mem::take(&mut f.draft), f.last.take());
        let tried = self.chain_preview.take().is_some();
        let Some((_, label)) = last else {
            return;
        };
        let Some((at, slot, _)) = self.fx_here() else {
            return;
        };
        let mut params = slot.params.clone();
        params.extend(draft);
        let same = |(k, v): (&String, &f64)| slot.params.get(k) == Some(v);
        if params.iter().all(same) {
            if tried {
                self.push_chain_at(at.track, at.clip);
            }
            return;
        }
        self.fx_slot(at, &label, |s| {
            s.params = params;
            s.preset = None;
        });
    }

    /// Any wheel or drag that is not a step yet becomes one.
    fn fx_settle(&mut self) {
        if self.fx.as_ref().is_some_and(|f| f.rest.is_some()) {
            self.fx_flush();
        }
    }

    /// Changes the window's slot as one step.
    pub(crate) fn fx_slot(&mut self, at: Spot, label: &str, change: impl FnOnce(&mut Slot)) {
        let (mut chain, levels) = self.fx_chain(at);
        change(&mut chain[at.row]);
        self.fx_commit(at, label, chain, levels);
    }

    pub(crate) fn fx_commit(&mut self, at: Spot, label: &str, after: Vec<Slot>, levels: Levels) {
        let (before, levels_before) = self.fx_chain(at);
        if at.track == WAVE {
            // The open file's chain is a preview: Apply writes it, and that can be undone.
            *self.wave_chain_mut() = (after, levels);
        } else if before != after || levels != levels_before {
            self.edit(crate::edits::Edit::Chain {
                track: at.track,
                clip: at.clip,
                before,
                after,
                levels_before,
                levels_after: levels,
                label: crate::fx_line::kept(label.to_string()),
            });
        }
        self.push_chain_at(at.track, at.clip);
    }

    /// Once a frame: sends what waits, and ends a turn of the wheel that has come to rest.
    pub(crate) fn fx_tick(&mut self) -> bool {
        let Some(f) = &self.fx else { return false };
        let Some(at) = self.fx_spot(f.slot) else {
            self.close_fx();
            return false;
        };
        if f.due && f.pushed.is_none_or(|t| t.elapsed() >= LIVE) {
            self.fx_push(at);
        }
        let rested = |f: &FxWindow| f.rest.as_ref().is_some_and(|r| r.0.elapsed() >= REST);
        if self.fx.as_ref().is_some_and(rested) {
            self.fx_flush();
        }
        let waits = self.fx.as_ref().is_some_and(|f| f.due || f.rest.is_some());
        let more = self.fx_extra_tick();
        self.fx_graph_tick() || waits || more
    }

    /// The wheel over a number, a dial or a node of a graph.
    pub(crate) fn fx_wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) -> bool {
        let Some(page) = self.fx.as_ref().and_then(|_| self.fx_page(w, h, None)) else {
            return false;
        };
        if !page.win.contains(at) {
            return false;
        }
        let change: Option<Change> = match page.find(at) {
            Some(Act::Field(key) | Act::Dial(key) | Act::Slide(key, _, true)) => {
                let step = match (self.ctrl, self.shift) {
                    (true, _) => 0.002,
                    (_, true) => 0.05,
                    _ => 0.01,
                };
                let label = self.fx_label(key);
                self.fx_ctx(|c| {
                    let p = c.info.param(key)?;
                    let t = c.turn(key) + step * f64::from(lines.signum());
                    Some((vec![(key.clone(), rules::from_slider(&p.rule, t))], label))
                })
                .flatten()
            }
            Some(Act::Graph(grip, _)) => {
                let grip = *grip;
                self.fx_ctx(|c| crate::fx_graphs::wheeled(c, grip, lines))
                    .flatten()
            }
            _ => None,
        };
        if let Some((changes, label)) = change.filter(|_| lines != 0.0) {
            self.fx_set(changes.clone(), label.clone(), false);
            if let Some(f) = &mut self.fx {
                f.rest = Some((Instant::now(), (changes, label)));
            }
        }
        true
    }

    /// A double press: a dial or slider goes back to its default, a node goes on or off, a point
    /// goes away.
    pub(crate) fn fx_double(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(page) = self.fx.as_ref().and_then(|_| self.fx_page(w, h, None)) else {
            return false;
        };
        if !page.win.contains(at) {
            return false;
        }
        match page.find(at) {
            Some(Act::Dial(key) | Act::Slide(key, ..)) => {
                let home = self.fx_ctx(|c| c.info.param(key).map(|p| p.rule.default));
                if let Some(Some(v)) = home {
                    let label = self.fx_label(key);
                    self.fx_set(vec![(key.clone(), v)], label, true);
                }
            }
            Some(Act::Graph(grip, _)) => self.fx_toggle(*grip),
            _ => {}
        }
        true
    }

    /// The right button takes a point off a curve.
    pub(crate) fn fx_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let Some(page) = self.fx.as_ref().and_then(|_| self.fx_page(w, h, None)) else {
            return false;
        };
        if !page.win.contains(at) {
            return false;
        }
        let curve = self
            .fx_ctx(|c| crate::fx_graphs::curved(&c.info.id))
            .unwrap_or(false);
        if let (Some(Act::Graph(grip, _)), true) = (page.find(at), curve) {
            self.fx_toggle(*grip);
        }
        true
    }

    fn fx_toggle(&mut self, grip: Grip) {
        if let Some(Some((c, l))) = self.fx_ctx(|c| crate::fx_graphs::toggled(c, grip)) {
            self.fx_set(c, l, true);
        }
    }

    /// A number was typed.
    pub(crate) fn fx_typed(&mut self, what: &str, text: &str) {
        let Some(key) = what.strip_prefix("fx:") else {
            return;
        };
        let Some((_, _, info)) = self.fx_here() else {
            return;
        };
        let v = info
            .plain()
            .iter()
            .find(|p| p.key == key)
            .and_then(|p| crate::effect_ui::parse_param(p, text));
        let Some(v) = v else { return };
        self.fx_record(key, Phase::Grab);
        if self.fx_take(key, Phase::Move, v) {
            self.fx_record(key, Phase::Release);
            return;
        }
        let label = self.fx_label(key);
        self.fx_set(vec![(key.into(), v)], label, true);
    }

    /// What a button or a row of a list asks for.
    pub(crate) fn fx_does(&mut self, act: &str, from: Rect) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        let Some((at, slot, info)) = self.fx_here() else {
            if what == "close" {
                self.close_fx();
            }
            return;
        };
        match what {
            "close" => self.close_fx(),
            "power" => {
                let label = match slot.enabled {
                    true => "Bypass Effect",
                    false => "Turn On Effect",
                };
                self.fx_slot(at, label, |s| s.enabled = !s.enabled);
            }
            "star" => {
                let Some(f) = &mut self.fx else { return };
                f.favs = crate::effect_ui::toggle_favorite(&f.favs, &slot.effect);
                let v = json!(f.favs);
                self.fx_keep(FAVS, v);
            }
            "set" => {
                let Some((key, v)) = rest.rsplit_once(':') else {
                    return;
                };
                let label = self.fx_label(key);
                let v = v.parse().unwrap_or(0.0);
                self.fx_set(vec![(key.into(), v)], label, true);
            }
            "presets" => {
                let mut rows: Vec<(String, String)> = Vec::new();
                for p in builtin(&slot.effect) {
                    rows.push((p.name.clone(), format!("preset:{}", p.name)));
                }
                let mine = self.fx.as_ref().and_then(|f| f.bank.get(&slot.effect));
                for p in mine.into_iter().flatten() {
                    rows.push((p.name.clone(), format!("preset:{}", p.name)));
                }
                self.small.list = Some((ID, from, rows));
            }
            "preset" => {
                let mine = self.fx.as_ref().and_then(|f| f.bank.get(&slot.effect));
                let mine = mine.and_then(|l| l.iter().find(|p| p.name == rest).cloned());
                let p = mine.or_else(|| {
                    let all = builtin(&slot.effect);
                    all.into_iter().find(|p| p.name == rest)
                });
                let Some(p) = p else { return };
                let label = format!("{} Preset {}", info.name, p.name);
                let (params, name, data) = presets::apply_effect_preset(
                    &slot.params,
                    slot.data.as_deref(),
                    &p,
                    &info.plain(),
                );
                self.fx_slot(at, &label, |s| {
                    s.params = params;
                    s.preset = Some(name);
                    s.data = data.map(Into::into);
                });
            }
            "save" => {
                let title = format!("Save {} Preset", info.name);
                let now = slot.preset.clone().unwrap_or_default();
                self.ask_text(SAVE, &title, "Preset name", "Save", now);
            }
            "delete-list" => {
                let mine = self.fx.as_ref().and_then(|f| f.bank.get(&slot.effect));
                let rows = mine.into_iter().flatten().map(|p| {
                    (
                        format!("Delete \"{}\"", p.name),
                        format!("delete:{}", p.name),
                    )
                });
                self.small.list = Some((ID, from, rows.collect()));
            }
            "delete" => {
                let Some(f) = &mut self.fx else { return };
                f.bank = presets::bank_without(&f.bank, &slot.effect, rest);
                let v = presets::bank_json(&f.bank);
                self.fx_keep(BANK, v);
                self.chosen = Some(format!("Deleted preset {rest}."));
            }
            "key-list" => {
                self.fx_keys();
                let mut rows = vec![("Its own input".to_string(), "key:".to_string())];
                if let Some(f) = &self.fx {
                    let row = |(id, name): &(String, String)| (name.clone(), format!("key:{id}"));
                    rows.extend(f.key_rows.iter().map(row));
                }
                self.small.list = Some((ID, from, rows));
            }
            "key" => self.fx_listen(at, rest),
            "learn" => self.fx_learn(at, &slot),
            "load" => self.fx_ask(rest),
            "clear" => self.fx_clear(rest),
            "fold" => {
                if let Some(f) = &mut self.fx {
                    f.folded = !f.folded;
                }
            }
            "band" => {
                if let Some(f) = &mut self.fx {
                    f.band = rest.parse().unwrap_or(0);
                }
            }
            "reset" => {
                if let Some(Some((c, l))) = self.fx_ctx(crate::fx_graphs::reset) {
                    self.fx_set(c, l, true);
                }
            }
            _ => {}
        }
    }

    /// The name for a preset was typed.
    pub(crate) fn fx_save(&mut self, name: &str) {
        let name = name.trim();
        let Some((at, slot, info)) = self.fx_here().filter(|_| !name.is_empty()) else {
            return;
        };
        let (p, left_out) =
            presets::effect_preset_from(name, &slot.params, slot.data.as_deref(), &info.plain());
        let Some(f) = &mut self.fx else { return };
        let name = p.name.clone();
        f.bank = presets::bank_with(&f.bank, &slot.effect, p);
        let v = presets::bank_json(&f.bank);
        self.fx_keep(BANK, v);
        self.fx_slot(at, &format!("Name Preset {name}"), |s| {
            s.preset = Some(name.clone());
        });
        self.chosen = Some(if left_out {
            format!("Saved preset {name}. The file this effect has loaded is too large to keep in a preset, so applying it leaves that file as it is.")
        } else {
            format!("Saved preset {name}.")
        });
    }

    /// Reads what the effect listens to now, and what it could.
    pub(crate) fn fx_keys(&mut self) {
        let Some((at, slot, info)) = self.fx_here() else {
            return;
        };
        if !info.sidechain || at.track == WAVE || at.track == MASTER || at.clip.is_some() {
            return;
        }
        let Ok(doc) = self
            .session_now()
            .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
        else {
            return;
        };
        let owner = match crate::multitrack::bus_number(at.track) {
            Some(b) => &doc["buses"][b],
            None => &doc["tracks"][at.track],
        };
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        let rows: Vec<(String, String)> = crate::mix_routing::key_choices(&doc, &text(owner, "id"))
            .iter()
            .map(|k| {
                let bus = if k["bus"] == true { "Bus: " } else { "" };
                (text(k, "id"), format!("{bus}{}", text(k, "name")))
            })
            .collect();
        let id = slot.id.0.to_string();
        let slots = owner["effects"]["slots"].as_array();
        let now = slots
            .into_iter()
            .flatten()
            .find(|s| s["id"] == id.as_str())
            .and_then(|s| s["sidechain"].as_str());
        let Some(f) = &mut self.fx else { return };
        f.key_name = now.and_then(|n| rows.iter().find(|r| r.0 == n).map(|r| r.1.clone()));
        f.key_rows = rows;
    }

    fn fx_listen(&mut self, at: Spot, to: &str) {
        let to = if to.is_empty() {
            Value::Null
        } else {
            json!(to)
        };
        let picked = (self.selected_track, self.selected_bus, self.selected_clip);
        let id = self.fx.as_ref().map(|f| f.slot.0.to_string());
        self.run_ops_said("Set Sidechain", "Nothing was changed.", |_, doc| {
            let (kind, owner) = match at.track.checked_sub(BUS) {
                Some(b) => ("bus", &doc["buses"][b]),
                None => ("track", &doc["tracks"][at.track]),
            };
            let mut chain = owner["effects"].clone();
            for s in chain["slots"].as_array_mut().into_iter().flatten() {
                if s["id"].as_str() == id.as_deref() {
                    s["sidechain"] = to.clone();
                }
            }
            Ok(vec![json!({
                "op": "set_effects",
                "target": { "kind": kind, "id": owner["id"] },
                "chain": chain,
            })])
        });
        (self.selected_track, self.selected_bus, self.selected_clip) = picked;
        self.fx_keys();
    }

    /// Learns the noise (or the sound to take out) from the selection.
    fn fx_learn(&mut self, at: Spot, slot: &Slot) {
        let what = if slot.effect == "altaudio.sound_eraser" {
            "the sound"
        } else {
            "the noise"
        };
        let sound = match at.clip {
            _ if at.track == WAVE => self.noise_sound_of(None),
            clip => self.noise_sound_of(Some((at.track, clip))),
        };
        let print = sound.and_then(|(s, rate)| crate::noise_and_sesx::print_of(&s, rate));
        match print {
            Err(e) => self.went_wrong(&e),
            Ok((params, seconds)) => {
                self.fx_slot(at, "Learn Noise Print", |s| {
                    s.params.extend(params);
                    s.preset = None;
                });
                self.chosen = Some(format!("Learned {what} from {seconds:.2} s."));
            }
        }
    }
}
