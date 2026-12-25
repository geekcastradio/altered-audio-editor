// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the headers' rows do: folding and sizing a track, its monitor and Sync Lock buttons, its
//! output and automation lists, and the buses' buttons.

use crate::edits::Edit;
use crate::multitrack::{auto_name, output_name, Hit};
use crate::rows::{RowLook, SHORTEST, TALLEST};
use crate::shell::{layout, r, View};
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

impl View {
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
        match hit {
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
                self.selected_track = Some(i);
                if self.devices.inputs.is_empty() {
                    if let Some(list) = self.list_devices {
                        self.devices = list();
                    }
                }
                let mut rows = vec![
                    ("Default Stereo Input".to_string(), format!("in:{i}:")),
                    ("None".to_string(), format!("in:{i}:none")),
                ];
                let now = &self.tracks[i].row.input;
                let mut found = self.devices.input_choices();
                if !now.is_empty() && now != "none" && !found.contains(now) {
                    rows.push((format!("{now} (not connected)"), format!("in:{i}:{now}")));
                }
                rows.extend(found.drain(..).map(|c| (c.clone(), format!("in:{i}:{c}"))));
                rows.push(("Audio Devices...".to_string(), format!("devices:{i}:")));
                self.open_row_list(w, h, i, 49.0, 300.0, rows);
            }
            Hit::Pick(i, 1) => {
                self.selected_track = Some(i);
                let mut rows = vec![
                    ("Master".to_string(), format!("out:{i}:")),
                    ("None".to_string(), format!("out:{i}:none")),
                ];
                for b in &self.master.buses {
                    rows.push((b.name.clone(), format!("out:{i}:{}", b.id)));
                }
                self.open_row_list(w, h, i, 70.0, 172.0, rows);
            }
            Hit::Pick(i, _) => {
                self.selected_track = Some(i);
                let row = |m: &&str| (auto_name(m).to_string(), format!("auto:{i}:{m}"));
                let rows = MODES.iter().map(row).collect();
                self.open_row_list(w, h, i, 90.0, 149.0, rows);
            }
            Hit::Bus(b) => {
                self.selected_track = None;
                self.selected_clip = None;
                self.selected_bus = Some(b);
                return true;
            }
            Hit::BusButton(b, k) => {
                self.selected_bus = Some(b);
                self.press_bus(b, k);
                return true;
            }
            Hit::BusPick(b) => {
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
}
