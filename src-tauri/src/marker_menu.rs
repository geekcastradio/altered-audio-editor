// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The right-click menu of one marker, shared by the ruler flag and the Markers panel, as a
//! tree of rows. The Rust copy of `markerMenuItems` in `src/panels/markers/marker-menu.ts`,
//! tested against `shared-fixtures/marker-menu.json`. Each row says what choosing it does as
//! data (`MarkerAction`), so any toolkit can draw the tree and act on a pick. It reuses the
//! marker rules in `markers.rs`.

use crate::markers::{kind_change, kind_label, range_length_for, toggle_playlist, KindChange};
use crate::session::model::MarkerKind;

/// Every marker type, in the order the Change Marker Type submenu lists them.
pub const KINDS: [MarkerKind; 7] = [
    MarkerKind::Cue,
    MarkerKind::Subclip,
    MarkerKind::Chapter,
    MarkerKind::AdSlot,
    MarkerKind::SocialClip,
    MarkerKind::CdTrack,
    MarkerKind::CartTimer,
];

/// The marker the menu is for.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerView {
    pub id: String,
    pub kind: MarkerKind,
    pub duration: u64,
    pub position: u64,
    pub contracted_duration: Option<u64>,
}

/// The clip under the marker, where the menu offers attaching.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipInfo {
    /// The clip the marker can attach to (a selected clip first).
    pub id: Option<String>,
    /// Whether the marker already follows a clip.
    pub attached: bool,
}

/// What the menu is built from.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuDeps {
    pub rate: f64,
    /// The time selection, used to size a marker that becomes a range.
    pub selection: Option<(f64, f64)>,
    /// The Playlist panel's order, when there is one.
    pub playlist: Option<Vec<String>>,
    /// Whether the menu may bring the Markers panel forward (left out inside the panel itself).
    pub show_in_panel: bool,
    /// False where there is no playlist (the Waveform editor), which drops the playlist item.
    pub has_playlist: bool,
    /// Clip attachment, left out where markers do not sit on a timeline of clips.
    pub clip: Option<ClipInfo>,
}

/// What changes on the marker.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkerChange {
    Duration(u64),
    Kind(KindChange),
    /// The clip the marker follows; empty to detach.
    ClipId(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MarkerAction {
    GoTo,
    ShowInPanel,
    Rename,
    SetPlaylist(Vec<String>),
    Change { label: String, change: MarkerChange },
    Delete,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Item {
        label: String,
        disabled: bool,
        reason: Option<String>,
        checked: Option<bool>,
        /// `None` when choosing the row does nothing.
        action: Option<MarkerAction>,
    },
    Sub {
        label: String,
        items: Vec<Row>,
    },
    Sep,
}

fn item(label: &str, action: MarkerAction) -> Row {
    Row::Item {
        label: label.to_string(),
        disabled: false,
        reason: None,
        checked: None,
        action: Some(action),
    }
}

/// The menu for marker `m`.
pub fn marker_menu(m: &MarkerView, d: &MenuDeps) -> Vec<Row> {
    let is_range = m.duration > 0;
    let playlist: &[String] = d.playlist.as_deref().unwrap_or(&[]);
    let in_list = playlist.contains(&m.id);
    let mut rows = vec![item("Go to Marker", MarkerAction::GoTo)];
    if d.show_in_panel {
        rows.push(item("Show in Markers Panel", MarkerAction::ShowInPanel));
    }
    rows.push(Row::Sep);
    rows.push(item("Rename Marker...", MarkerAction::Rename));
    if d.has_playlist {
        rows.push(Row::Item {
            label: if in_list {
                "Remove from Playlist"
            } else {
                "Insert into Playlist"
            }
            .to_string(),
            disabled: !is_range && !in_list,
            reason: Some(
                "Only a range can go in the playlist. Convert it to a range first.".to_string(),
            ),
            checked: None,
            action: Some(MarkerAction::SetPlaylist(toggle_playlist(
                playlist, &m.id, m.duration,
            ))),
        });
    }
    rows.push(if is_range {
        item(
            "Convert to Point",
            MarkerAction::Change {
                label: "Convert to Point Marker".into(),
                change: MarkerChange::Duration(0),
            },
        )
    } else {
        item(
            "Convert to Range",
            MarkerAction::Change {
                label: "Convert to Range Marker".into(),
                change: MarkerChange::Duration(range_length_for(
                    m.position as f64,
                    d.selection,
                    d.rate,
                ) as u64),
            },
        )
    });
    rows.push(Row::Sub {
        label: "Change Marker Type".into(),
        items: KINDS
            .iter()
            .map(|&k| Row::Item {
                label: kind_label(k).to_string(),
                disabled: false,
                reason: None,
                checked: Some(m.kind == k),
                action: (m.kind != k).then(|| MarkerAction::Change {
                    label: "Marker Type".into(),
                    change: MarkerChange::Kind(kind_change(
                        m.duration as f64,
                        m.contracted_duration.map(|c| c as f64),
                        k,
                        d.rate,
                    )),
                }),
            })
            .collect(),
    });
    if let Some(clip) = &d.clip {
        rows.push(if clip.attached {
            item(
                "Detach from Clip",
                MarkerAction::Change {
                    label: "Detach Marker from Clip".into(),
                    change: MarkerChange::ClipId(String::new()),
                },
            )
        } else {
            Row::Item {
                label: "Attach to Clip".into(),
                disabled: clip.id.is_none(),
                reason: Some(
                    "Put the marker over a clip first. It then moves with that clip.".into(),
                ),
                checked: None,
                action: clip.id.as_ref().map(|id| MarkerAction::Change {
                    label: "Attach Marker to Clip".into(),
                    change: MarkerChange::ClipId(id.clone()),
                }),
            }
        });
    }
    rows.push(Row::Sep);
    rows.push(item("Delete Marker", MarkerAction::Delete));
    rows
}
