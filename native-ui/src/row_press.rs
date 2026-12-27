// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the headers' rows do: folding and sizing a track, its monitor and Sync Lock buttons, its
//! output and automation lists, and the buses' buttons.

use crate::edits::Edit;
use crate::multitrack::{auto_name, header_w, output_name, set_header_w, Hit, MASTER};
use crate::rows::{RowLook, What, SHORTEST, TALLEST};
use crate::shell::{layout, r, View, P};
use crate::theme::ACCENT;
use egui::{Pos2, Rect};

/// The id these lists have among the open ones.
pub const ID: &str = "rows";
const MODES: [&str; 5] = ["off", "read", "write", "latch", "touch"];

/// A track's edge being dragged: the track, where the pointer began, and every row before.
#[derive(Clone, Debug)]
pub struct EdgeDrag {
    track: usize,
    from: f32,
    before: Vec<RowLook>,
}

/// A row picked up by its header, and where it would go.
#[derive(Clone, Debug)]
pub struct RowDrag {
    what: What,
    from: f32,
    moved: bool,
    /// The row it would go above (none for the bottom), and the height of the line that shows it.
    pub before: Option<What>,
    pub line: f32,
}

/// Where the headers' width is kept, as in the web page.
#[cfg(all(feature = "media", not(test)))]
const WIDTH: &str = "multitrack.headerWidth";

/// The headers' edge while it is held or under the pointer, and where a dragged row would go.
pub(crate) fn draw_held(p: &P, rect: Rect, view: &View) {
    let x = rect.min.x + header_w();
    let top = rect.min.y + 96.0;
    if view.head_edge.is_some() {
        let edge = r(
            x - 6.0,
            top,
            x + 1.0,
            rect.max.y - crate::transport_bar::high(rect.width()),
        );
        p.rect(edge, ACCENT.gamma_multiply(0.35));
    }
    if let Some(d) = view.row_drag.as_ref().filter(|d| d.moved) {
        let y = d.line.clamp(
            top,
            rect.max.y - 1.0 - crate::transport_bar::high(rect.width()),
        );
        p.rect(r(rect.min.x, y - 1.0, rect.max.x - 14.0, y + 1.0), ACCENT);
    }
}

impl View {
    /// A header or the headers' edge was picked up.
    fn head_pressed(&mut self, w: f32, h: f32, at: Pos2, hit: Hit) -> bool {
        let head = at.x < layout(w, h).editor.min.x + header_w();
        let what = match hit {
            Hit::Grip => {
                self.head_edge = Some((at.x, header_w()));
                return true;
            }
            Hit::Header(i) => What::Track(i),
            Hit::Bus(b) if head => What::Bus(b),
            _ => return false,
        };
        self.row_drag = Some(RowDrag {
            what,
            from: at.y,
            moved: false,
            before: None,
            line: 0.0,
        });
        false
    }

    /// The pointer moved while a header or the headers' edge is held.
    pub(crate) fn head_dragged(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        if let Some((from, was)) = self.head_edge {
            set_header_w(was + at.x - from);
            return true;
        }
        let rect = layout(w, h).editor;
        let tl = self.timeline();
        let (tracks, buses) = (&self.tracks, &self.master.buses);
        let Some(d) = &mut self.row_drag else {
            return false;
        };
        d.moved |= (at.y - d.from).abs() >= 5.0;
        if d.moved {
            let end = crate::rows::length(tracks, buses);
            let top = rect.min.y + 96.0 + tl.head - crate::multitrack::scrolled(rect, end, tl);
            let mut rows = crate::rows::places(tracks, buses);
            rows.retain(|p| !matches!(p.what, What::Auto(..)));
            let over = rows.iter().find(|p| at.y < top + p.top + p.high / 2.0);
            d.before = over.map(|p| p.what);
            d.line = top + over.map_or(end, |p| p.top) - crate::rows::GAP / 2.0;
        }
        true
    }

    pub(crate) fn head_released(&mut self) {
        if self.head_edge.take().is_some() {
            #[cfg(all(feature = "media", not(test)))]
            if let Some(dir) = self.settings_dir.clone() {
                let mut all = crate::session::preferences::load_preferences(&dir);
                all.insert(WIDTH.into(), header_w().into());
                if let Err(e) = crate::session::preferences::save_preferences(&dir, all) {
                    self.chosen = Some(format!("The headers' width was not saved: {e}"));
                }
            }
        }
        if let Some(d) = self.row_drag.take().filter(|d| d.moved) {
            self.move_row(d.what, d.before);
        }
    }

    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn load_header_width(
        &mut self,
        all: &std::collections::BTreeMap<String, serde_json::Value>,
    ) {
        if let Some(w) = all.get(WIDTH).and_then(serde_json::Value::as_f64) {
            set_header_w(w as f32);
        }
    }

    /// Whether a row is being dragged, for the view to slide when it is near an end.
    pub(crate) fn row_moves(&self) -> bool {
        self.row_drag.as_ref().is_some_and(|d| d.moved)
    }

    pub(crate) fn rows_now(&self) -> Vec<RowLook> {
        self.tracks.iter().map(|t| t.row.clone()).collect()
    }

    /// Changes the rows as one undo step. False when nothing is different.
    pub(crate) fn edit_rows(
        &mut self,
        label: &'static str,
        change: impl Fn(usize, &mut RowLook),
    ) -> bool {
        let before = self.rows_now();
        let mut after = before.clone();
        for (i, r) in after.iter_mut().enumerate() {
            change(i, r);
        }
        if after == before {
            return false;
        }
        self.edit(Edit::Rows {
            before,
            after,
            label,
        });
        true
    }

    /// Every open track taller or shorter (vertical zoom).
    pub(crate) fn resize_rows(&mut self, size: impl Fn(f32) -> f32) -> bool {
        self.edit_rows("Track Height", |_, r| {
            if !r.hidden {
                r.height = size(r.height).round().clamp(SHORTEST, TALLEST);
            }
        })
    }

    /// A press on a header's own parts. False when it is not one of these.
    pub(crate) fn row_pressed(&mut self, w: f32, h: f32, at: Pos2, hit: Hit) -> bool {
        if self.head_pressed(w, h, at, hit) {
            return true;
        }
        match hit {
            Hit::Master => {
                self.selected_track = Some(MASTER);
                self.selected_clip = None;
            }
            Hit::Button(i, 6) => {
                self.selected_track = Some(i);
                self.edit_rows("Invert Polarity", |k, r| {
                    if k == i {
                        r.inverted = !r.inverted;
                    }
                });
            }
            // How the row shows only, so it is no step to undo.
            Hit::Button(i, 7) => {
                self.selected_track = Some(i);
                let row = &mut self.tracks[i].row;
                row.unfolded = !row.unfolded;
            }
            Hit::Fold(i) => {
                self.selected_track = Some(i);
                let folded = self.tracks[i].row.folded;
                let label = if folded {
                    "Expand Track"
                } else {
                    "Collapse Track"
                };
                self.edit_rows(label, |k, r| {
                    if k == i {
                        r.folded = !folded;
                    }
                });
            }
            #[cfg(all(feature = "media", not(test)))]
            Hit::Lanes(i) => {
                self.toggle_lanes(i);
                return true;
            }
            Hit::Button(i, 4) => {
                self.selected_track = Some(i);
                self.edit_rows("Monitor Input", |k, r| {
                    if k == i {
                        r.monitor = !r.monitor;
                    }
                });
            }
            Hit::Button(i, 5) => {
                self.selected_track = Some(i);
                self.edit_rows("Sync Lock", |k, r| {
                    if k == i {
                        r.sync_lock = !r.sync_lock;
                    }
                });
            }
            Hit::Edge(i) => {
                self.selected_track = Some(i);
                self.edge_drag = Some(EdgeDrag {
                    track: i,
                    from: at.y,
                    before: self.rows_now(),
                });
            }
            Hit::Pick(i, 0) => {
                if self.devices.inputs.is_empty() {
                    if let Some(list) = self.list_devices {
                        self.devices = list();
                    }
                }
                let rows = self.input_rows(i);
                self.context = Some(crate::context::OpenContext::new("input", at, rows));
            }
            Hit::Pick(i, 1) => {
                let mut rows = vec![
                    ("Master".to_string(), format!("out:{i}:")),
                    ("None".to_string(), format!("out:{i}:none")),
                ];
                for b in &self.master.buses {
                    rows.push((b.name.clone(), format!("out:{i}:{}", b.id)));
                }
                self.open_row_list(w, h, i, 69.0, 173.0 + header_w() - 214.0, rows);
            }
            Hit::Pick(i, _) => {
                self.selected_track = Some(i);
                let row = |m: &&str| (auto_name(m).to_string(), format!("auto:{i}:{m}"));
                let rows = MODES.iter().map(row).collect();
                self.open_row_list(w, h, i, 90.0, 150.0 + header_w() - 214.0, rows);
            }
            Hit::Bus(b) => {
                self.selected_track = None;
                self.selected_clip = None;
                self.selected_bus = Some(b);
                if self.in_lanes(w, h, at) {
                    self.empty_pressed(w, h, at);
                }
                return true;
            }
            Hit::BusButton(b, k) => {
                self.selected_bus = Some(b);
                self.press_bus(b, k);
                return true;
            }
            Hit::BusPick(b, 1) => {
                self.selected_bus = Some(b);
                let row = |m: &&str| (auto_name(m).to_string(), format!("busauto:{b}:{m}"));
                let from = Rect::from_min_size(at, egui::vec2(100.0, 8.0));
                self.small.list = Some((ID, from, MODES.iter().map(row).collect()));
                return true;
            }
            Hit::BusPick(b, _) => {
                self.selected_bus = Some(b);
                let own = self.master.buses[b].id.clone();
                let mut rows = vec![
                    ("Master".to_string(), format!("busout:{b}:")),
                    ("None".to_string(), format!("busout:{b}:none")),
                ];
                for o in self.master.buses.iter().filter(|o| o.id != own) {
                    rows.push((o.name.clone(), format!("busout:{b}:{}", o.id)));
                }
                let from = Rect::from_min_size(at, egui::vec2(172.0, 8.0));
                self.small.list = Some((ID, from, rows));
                return true;
            }
            _ => return false,
        }
        self.selected_bus = None;
        true
    }

    /// Opens a list under a header's box `down` pixels from the top of track `i`.
    fn open_row_list(
        &mut self,
        w: f32,
        h: f32,
        i: usize,
        down: f32,
        wide: f32,
        rows: Vec<(String, String)>,
    ) {
        let rect = layout(w, h).editor;
        let tl = self.timeline();
        let places = crate::rows::places(&self.tracks, &self.master.buses);
        let Some(p) = places
            .iter()
            .find(|p| p.what == crate::rows::What::Track(i))
        else {
            return;
        };
        let end = crate::rows::length(&self.tracks, &self.master.buses);
        let top = rect.min.y + 96.0 + tl.head + p.top - crate::multitrack::scrolled(rect, end, tl);
        let x = rect.min.x + 14.0;
        let from = r(x, top + down, x + wide, top + down + 18.0);
        self.small.list = Some((ID, from, rows));
    }

    /// The input menu of a track: the default, nothing, then mono and stereo channels by device.
    fn input_rows(&self, i: usize) -> Vec<crate::context::Item> {
        use crate::context::Item;
        let t = &self.tracks[i];
        let now = t.row.input.as_str();
        let pick =
            |label: &str, to: &str| Item::new(label, &format!("row:in:{i}:{to}")).check(now == to);
        let mut rows = vec![
            pick(crate::multitrack::default_input(t), ""),
            pick("None", "none"),
            Item::sep(),
        ];
        let (mut mono, mut stereo) = (Vec::new(), Vec::new());
        for (name, channels) in &self.devices.inputs {
            let ones = (1..=*channels)
                .map(|c| pick(&format!("Channel {c}"), &format!("Mono: {name} {c}")))
                .collect::<Vec<_>>();
            let twos = (1..*channels)
                .step_by(2)
                .map(|c| {
                    let to = c + 1;
                    pick(
                        &format!("Channels {c}-{to}"),
                        &format!("Stereo: {name} {c}-{to}"),
                    )
                })
                .collect::<Vec<_>>();
            if !ones.is_empty() {
                mono.push(Item::sub(name, ones));
            }
            if !twos.is_empty() {
                stereo.push(Item::sub(name, twos));
            }
        }
        if self.devices.inputs.is_empty() {
            rows.push(Item::new("No audio inputs found", "").on(false));
        }
        for (name, all) in [("Mono", mono), ("Stereo", stereo)] {
            if !all.is_empty() {
                rows.push(Item::sub(name, all));
            }
        }
        rows.push(Item::sep());
        rows.push(Item::new("Audio Hardware...", &format!("row:devices:{i}:")));
        rows
    }

    /// A row of one of these lists was picked: "what:track:value".
    pub(crate) fn row_act(&mut self, act: &str) {
        let mut parts = act.splitn(3, ':');
        let what = parts.next().unwrap_or_default();
        let n = parts.next().and_then(|n| n.parse::<usize>().ok());
        let (Some(n), Some(to)) = (n, parts.next()) else {
            return;
        };
        match what {
            "out" => {
                if self.edit_rows("Track Output", |k, r| {
                    if k == n {
                        r.output = to.to_string();
                    }
                }) {
                    let name = output_name(&self.master.buses, to);
                    self.chosen = Some(format!("{} goes to {name}", self.tracks[n].name));
                }
            }
            "in" => {
                if self.edit_rows("Track Input", |k, r| {
                    if k == n {
                        r.input = to.to_string();
                    }
                }) {
                    let name = match to {
                        "" => "the default input",
                        "none" => "nothing",
                        name => name,
                    };
                    self.chosen = Some(format!("{} records from {name}", self.tracks[n].name));
                }
            }
            "devices" => {
                self.dialog = None;
                let (w, h) = self.size;
                self.choose("Edit > Settings > Audio Devices", w, h);
            }
            "auto" => {
                self.edit_rows("Automation Mode", |k, r| {
                    if k == n {
                        r.auto = to.to_string();
                    }
                });
            }
            "busout" => self.set_bus_output(n, to),
            "busauto" => self.set_bus_mode(n, to),
            "send" => self.add_send(crate::mixer::Who::Track(n), to),
            "bussend" => self.add_send(crate::mixer::Who::Bus(n), to),
            "format" => {
                let (w, h) = self.size;
                self.choose(&format!("View > Time Format > {to}"), w, h);
            }
            "busname" => self.ask_bus_name(n),
            "busdelete" => self.delete_bus(n),
            _ => {}
        }
    }

    /// The pointer moved while a track's edge is held. False when none is.
    pub(crate) fn edge_dragged(&mut self, at: Pos2) -> bool {
        let Some(d) = &self.edge_drag else {
            return false;
        };
        let high = d.before.get(d.track).map_or(96.0, |r| r.height);
        if let Some(t) = self.tracks.get_mut(d.track) {
            t.row.height = (high + at.y - d.from).round().clamp(SHORTEST, TALLEST);
        }
        true
    }

    pub(crate) fn edge_released(&mut self) {
        let Some(d) = self.edge_drag.take() else {
            return;
        };
        let after = self.rows_now();
        if after != d.before {
            self.record(Edit::Rows {
                before: d.before,
                after,
                label: "Track Height",
            });
        }
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    /// Changes a bus with the app's own operation.
    pub(crate) fn set_bus(&mut self, label: &'static str, b: usize, changes: &serde_json::Value) {
        let Some(id) = self.master.buses.get(b).map(|b| b.id.clone()) else {
            return;
        };
        self.run_ops_said(label, "That bus is gone.", |_, _| {
            Ok(vec![
                serde_json::json!({"op": "set_bus", "id": id, "changes": changes}),
            ])
        });
    }

    pub(crate) fn press_bus(&mut self, b: usize, k: usize) {
        use serde_json::json;
        let Some(bus) = self.master.buses.get(b) else {
            return;
        };
        let (label, change) = match k {
            0 if bus.muted => ("Unmute Bus", json!({"muted": false})),
            0 => ("Mute Bus", json!({"muted": true})),
            1 if bus.solo => ("Unsolo Bus", json!({"solo": false})),
            1 => ("Solo Bus", json!({"solo": true})),
            _ => ("Bus Mono", json!({"mono": !bus.mono})),
        };
        self.set_bus(label, b, &change);
    }

    /// A bus's automation mode: Off turns its lanes off, and the ways of recording go with Read.
    fn set_bus_mode(&mut self, b: usize, mode: &str) {
        use serde_json::json;
        let Some(id) = self.master.buses.get(b).map(|b| b.id.clone()) else {
            return;
        };
        let record = matches!(mode, "write" | "latch" | "touch").then_some(mode);
        self.run_ops_said("Automation Mode", "That bus is gone.", |_, doc| {
            let buses = doc["buses"].as_array().cloned().unwrap_or_default();
            let bus = buses.into_iter().find(|b| b["id"] == *id);
            let mut lanes = bus.map_or(json!([]), |b| b["envelopes"].clone());
            let mut ops = Vec::new();
            if let Some(all) = lanes.as_array_mut().filter(|a| !a.is_empty()) {
                for l in all.iter_mut() {
                    l["enabled"] = (mode != "off").into();
                }
                ops.push(json!({"op": "set_envelopes", "owner": id, "envelopes": lanes}));
            }
            ops.push(json!({"op": "set_bus", "id": id, "changes": {"record_mode": record}}));
            Ok(ops)
        });
    }

    /// Moves a track or bus above another row, or to the bottom, as the web page does.
    fn move_row(&mut self, what: What, before: Option<What>) {
        let label = match what {
            What::Bus(_) => "Move Bus",
            _ => "Move Track",
        };
        let picked = self.selected_bus;
        let shown: Vec<bool> = self.tracks.iter().map(|t| !t.row.hidden).collect();
        let bus = |b: usize| self.master.buses.get(b).map(|b| b.id.clone());
        let bus = |w: Option<What>| match w {
            Some(What::Bus(b)) => bus(b),
            _ => None,
        };
        let (own_bus, before_bus) = (bus(Some(what)), bus(before));
        let mut to = None;
        self.run_ops_said(label, "", |_, doc| {
            let tracks = doc["tracks"].as_array().cloned().unwrap_or_default();
            let id = |i: usize| {
                tracks
                    .get(i)
                    .and_then(|t| t["id"].as_str())
                    .map(String::from)
            };
            let of = |w: What, bus: &Option<String>| match w {
                What::Track(i) => id(i),
                _ => bus.clone(),
            };
            let listed = (0..tracks.len()).filter(|i| shown.get(*i) == Some(&true));
            let listed = listed.filter_map(id).collect();
            let Some(own) = of(what, &own_bus) else {
                return Ok(Vec::new());
            };
            let before = before.and_then(|b| of(b, &before_bus));
            let ops = crate::row_order::move_row_ops(doc, &listed, &own, before.as_deref());
            let place = ops.iter().find(|o| o["op"] == "move_track");
            to = place.and_then(|o| o["to"].as_u64());
            Ok(ops)
        });
        if let Some(to) = to {
            self.selected_track = Some(to as usize);
        } else if matches!(what, What::Bus(_)) {
            let now = own_bus.and_then(|id| self.master.buses.iter().position(|b| b.id == id));
            self.selected_bus = now.or(picked);
        }
    }

    fn set_bus_output(&mut self, b: usize, to: &str) {
        use serde_json::json;
        let out = match to {
            "" => json!({"type": "master"}),
            "none" => json!({"type": "none"}),
            id => json!({"type": "bus", "bus_id": id}),
        };
        let Some(id) = self.master.buses.get(b).map(|b| b.id.clone()) else {
            return;
        };
        self.run_ops_said("Bus Output", "That bus is gone.", |_, _| {
            Ok(vec![
                json!({"op": "set_bus", "id": id, "changes": {"output": out}}),
            ])
        });
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    pub(crate) fn press_bus(&mut self, _: usize, _: usize) {}
    fn set_bus_output(&mut self, _: usize, _: &str) {}
    fn set_bus_mode(&mut self, _: usize, _: &str) {}
    fn move_row(&mut self, _: What, _: Option<What>) {}
}
