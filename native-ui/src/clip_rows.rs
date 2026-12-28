// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Clip menu rows with their own rules: Clip Color, Split Channels to Tracks and Show in Files
//! Panel. The split uses the app's own `split_channels.rs`, so both interfaces do the same.

use serde_json::{json, Value};

use crate::clip_edit;
use crate::form::Form;
use crate::modal::{foot, Foot, Kind, Modal};
use crate::model::{parse_hex, CLIP_TOKENS};
use crate::shell::View;
use crate::theme::*;

/// The Clip Color dialog.
#[derive(Clone, Debug)]
pub struct ClipColor {
    at: Vec<(usize, usize)>,
    /// A track (false) or a bus (true) instead, by its place.
    row: Option<(bool, usize)>,
    /// A library ("show") or one of its bins ("bin:ID") instead.
    lib: Option<String>,
    /// A marker, by its id, instead.
    marker: Option<String>,
    /// What has been typed in "Other color".
    hex: String,
}

impl ClipColor {
    pub(crate) fn title(&self) -> &'static str {
        match self.row {
            _ if self.marker.is_some() => "Marker Color",
            None if self.lib.as_deref() == Some("show") => "Show Color",
            None if self.lib.is_some() => "Bin Color",
            None => "Clip Color",
            Some((false, _)) => "Track Color",
            Some((true, _)) => "Bus Color",
        }
    }

    pub(crate) fn body(&self, f: &mut Form) {
        let row = f.at(0.0, f.width(), 24.0);
        // A marker's color is one of its own, not one of the theme's.
        let theme = self.marker.is_none();
        for (i, (token, colour)) in CLIP_TOKENS.iter().enumerate().filter(|_| theme) {
            let x = row.min.x + i as f32 * 40.0;
            let b = egui::Rect::from_min_size(egui::pos2(x, row.min.y), egui::vec2(32.0, 24.0));
            f.fill(b, *colour);
            f.press(b, &format!("swatch:{token}"));
        }
        if theme {
            f.y += 34.0;
        }
        f.colours(0.0, "swatch:", parse_hex(&self.hex));
        f.y += 110.0;
        let b = f.row("Other color", 96.0);
        f.search(b, &self.hex, "#rrggbb", "words:hex");
        if !self.hex.is_empty() && parse_hex(&self.hex).is_none() {
            f.para(
                "Type a color as # and six digits, such as #7fa7d9.",
                TEXT_DIM,
            );
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        vec![
            foot(
                if self.row.is_some() || self.lib.is_some() || self.marker.is_some() {
                    "Use Default Color"
                } else {
                    "Use Track Color"
                },
                "swatch:",
            ),
            foot("Cancel", "close"),
            foot("Use Other", "apply")
                .main()
                .when(parse_hex(&self.hex).is_some()),
        ]
    }

    pub(crate) fn typed(&mut self, text: &str) {
        let text = text.trim().to_lowercase();
        self.hex = if text.is_empty() || text.starts_with('#') {
            text
        } else {
            format!("#{text}")
        };
    }
}

impl View {
    pub(crate) fn color_act(&mut self, what: &str, rest: &str) {
        let Some(Kind::Color(c)) = self.modal.as_ref().map(|m| &m.kind) else {
            return;
        };
        let (at, hex) = (c.at.clone(), c.hex.clone());
        let color = match what {
            "swatch" => rest.to_string(),
            "apply" if parse_hex(&hex).is_some() => hex,
            _ => return,
        };
        let (row, lib, marker) = (c.row, c.lib.clone(), c.marker.clone());
        self.close_modal();
        if let Some(id) = marker {
            return self.colour_marker(&id, parse_hex(&color));
        }
        if let Some(of) = lib {
            return self.color_library(&of, &color);
        }
        if let Some((bus, n)) = row {
            return self.color_row(bus, n, color);
        }
        let keep = at.clone();
        self.run_ops_said("Clip Color", "The color did not change.", |s, _| {
            let changes: Vec<Value> = at
                .iter()
                .filter_map(|c| View::clip_id(s, *c))
                .map(|id| json!({ "id": id, "color": color }))
                .collect();
            Ok(vec![json!({ "op": "set_clips", "changes": changes })])
        });
        self.choose_clips(&keep);
    }

    pub(crate) fn open_clip_color(&mut self) {
        let at = self.chosen_clips();
        if at.is_empty() {
            return;
        }
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Color(ClipColor {
                at,
                row: None,
                lib: None,
                marker: None,
                hex: String::new(),
            }),
            job: None,
        });
    }

    /// Track Color... and Bus Color...: "track:2" or "bus:0".
    pub(crate) fn open_row_color(&mut self, of: &str) {
        let Some((what, n)) = of.split_once(':') else {
            return;
        };
        let Ok(n) = n.parse() else { return };
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Color(ClipColor {
                at: Vec::new(),
                row: Some((what == "bus", n)),
                lib: None,
                marker: None,
                hex: String::new(),
            }),
            job: None,
        });
    }

    /// Marker Color, with the one it has now.
    pub(crate) fn open_marker_color(&mut self, id: String, now: String) {
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Color(ClipColor {
                at: Vec::new(),
                row: None,
                lib: None,
                marker: Some(id),
                hex: now,
            }),
            job: None,
        });
    }

    /// Show Color... ("show") and Bin Color... ("bin:ID").
    pub(crate) fn open_library_color(&mut self, of: String) {
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal {
            kind: Kind::Color(ClipColor {
                at: Vec::new(),
                row: None,
                lib: Some(of),
                marker: None,
                hex: String::new(),
            }),
            job: None,
        });
    }

    fn color_row(&mut self, bus: bool, n: usize, color: String) {
        let (label, op) = if bus {
            ("Bus Color", "set_bus")
        } else {
            ("Track Color", "set_track")
        };
        self.run_ops_said(label, "The color did not change.", |s, _| {
            let id = if bus {
                s.buses.get(n).map(|b| b.id)
            } else {
                s.tracks.get(n).map(|t| t.id)
            };
            let id = id.ok_or("It is gone.")?;
            Ok(vec![
                json!({ "op": op, "id": id, "changes": { "color": color } }),
            ])
        });
        if bus {
            self.selected_bus = Some(n);
        } else {
            self.selected_track = Some(n);
        }
    }

    /// Selected clips of files with two or more channels, locked ones left out.
    pub(crate) fn can_split_channels(&self) -> bool {
        self.chosen_clips().into_iter().any(|(i, j)| {
            let c = &self.tracks[i].clips[j];
            !c.locked
                && c.media
                    .and_then(|m| self.media.get(m)?.as_ref())
                    .is_some_and(|w| w.channels >= 2)
        })
    }

    /// The stereo clips of the selected track that can be changed.
    fn stereo_clips_of_track(&self) -> Vec<(usize, usize)> {
        let Some(t) = self.selected_track else {
            return Vec::new();
        };
        let Some(track) = self.tracks.get(t) else {
            return Vec::new();
        };
        track
            .clips
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                !c.locked
                    && c.media
                        .and_then(|m| self.media.get(m)?.as_ref())
                        .is_some_and(|w| w.channels >= 2)
            })
            .map(|(j, _)| (t, j))
            .collect()
    }

    pub(crate) fn can_track_stereo(&self) -> bool {
        !self.stereo_clips_of_track().is_empty()
    }

    /// Swaps the two channels of the selected track's stereo clips, or plays both as one mono in
    /// the middle. The same channel mix the web view sets.
    pub(crate) fn set_track_channels(&mut self, label: &'static str, swap: bool) {
        let at = self.stereo_clips_of_track();
        let sends = if swap {
            json!([{ "left": 0.0, "right": 1.0 }, { "left": 1.0, "right": 0.0 }])
        } else {
            json!([{ "left": 0.5, "right": 0.5 }, { "left": 0.5, "right": 0.5 }])
        };
        self.run_ops_said(label, "Pick a track with stereo clips first.", |s, _| {
            let changes: Vec<Value> = at
                .iter()
                .filter_map(|c| View::clip_id(s, *c))
                .map(|id| json!({ "id": id, "channel_mix": { "sends": sends.clone() } }))
                .collect();
            if changes.is_empty() {
                return Ok(Vec::new());
            }
            Ok(vec![json!({ "op": "set_clips", "changes": changes })])
        });
    }

    pub(crate) fn split_clip_channels(&mut self) {
        let at = self.chosen_clips();
        self.run_ops_said(
            "Split Channels to Tracks",
            "Select a clip from a file with two or more channels.",
            |s, doc| {
                let ids: Vec<String> = at.iter().filter_map(|c| View::clip_id(s, *c)).collect();
                let found: Vec<_> = clip_edit::find_clips(doc, &ids)
                    .into_iter()
                    .filter(|f| f.clip.get("locked").and_then(Value::as_bool) != Some(true))
                    .collect();
                let mut uuid = || crate::session::model::new_id().to_string();
                let op = crate::split_channels::split_channels_op(doc, &found, &mut uuid);
                Ok(op.into_iter().collect())
            },
        );
    }

    /// Brings up the Files panel with the focus clip's file picked.
    pub(crate) fn show_clip_file(&mut self) {
        let Some(wave) = self.chosen_clips().first().and_then(|(i, j)| {
            let m = self.tracks[*i].clips[*j].media?;
            self.media.get(m)?.clone()
        }) else {
            self.chosen = Some("The clip's file is missing.".into());
            return;
        };
        let row = self
            .files
            .iter()
            .position(|f| std::sync::Arc::ptr_eq(&f.wave, &wave) || f.wave.name == wave.name);
        self.show_panel("files");
        match row {
            Some(i) => self.selected_file = Some(i),
            None => self.chosen = Some("That file is not in the Files panel.".into()),
        }
    }
}
