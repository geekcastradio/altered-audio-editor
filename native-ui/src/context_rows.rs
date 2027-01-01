// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What is in each right-click menu, and what its rows do. Rows that are also in the menu bar take
//! their state and shortcut from there, so the two always agree.

use std::collections::HashMap;

use egui::Pos2;

use crate::context::{Item, OpenContext};
use crate::menus::Kind;
use crate::multitrack::{DemoMarker, MarkKind, Slot};
use crate::shell::{layout, Scene, View};

/// The menu bar's rows by path: whether each is off, checked, and its shortcut.
struct Bar(HashMap<String, (bool, bool, String)>);

impl Bar {
    fn of(v: &View) -> Self {
        let mut all = HashMap::new();
        for m in v.live_menus().iter() {
            let mut keep = |under: &str, d: &crate::menus::Dropdown| {
                for row in d.rows.iter().filter(|r| r.kind == Kind::Item) {
                    let path = format!("{under} > {}", row.label);
                    let is = (row.disabled, !row.check.is_empty(), row.shortcut.clone());
                    all.insert(path, is);
                }
            };
            keep(&m.label, &m.dropdown);
            for (k, d) in &m.subs {
                keep(&format!("{} > {}", m.label, m.sub_path(k)), d);
            }
        }
        Self(all)
    }

    /// The same row without its keys, as some of the menus have it.
    fn plain(&self, label: &str, path: &str) -> Item {
        Item {
            shortcut: String::new(),
            ..self.item(label, path)
        }
    }

    /// The row of the menu bar at `path`, called `label` here. Off when the bar has no such row.
    fn item(&self, label: &str, path: &str) -> Item {
        let (off, checked, shortcut) =
            self.0
                .get(path)
                .cloned()
                .unwrap_or((true, false, "".into()));
        Item {
            checked,
            off,
            shortcut,
            ..Item::new(label, &format!("menu:{path}"))
        }
    }

    /// Rows whose names here are the ones in the bar under `under`.
    fn same(&self, under: &str, labels: &[&str]) -> Vec<Item> {
        let row = |l: &&str| match *l {
            "" => Item::sep(),
            l => self.item(l, &format!("{under} > {l}")),
        };
        labels.iter().map(row).collect()
    }

    fn checked(&self, path: &str) -> bool {
        self.0.get(path).is_some_and(|r| r.1)
    }
}

const TYPES: [&str; 6] = ["Dialogue", "Music", "Sound Effects", "Ambience", "", "None"];
const ROLES: [(&str, &str); 4] = [
    ("normal", "None"),
    ("foreground", "Foreground"),
    ("background", "Background"),
    ("ducked", "Ducked"),
];

/// A marker as its menu needs it.
struct Mark {
    range: bool,
    kind: Option<MarkKind>,
    listed: Option<bool>,
    /// Whether a clip is under it, and whether it goes with one.
    clip: Option<(bool, bool)>,
}

fn marker_rows(m: &Mark, in_panel: bool) -> Vec<Item> {
    let mut rows = vec![Item::new("Go to Marker", "mark:go")];
    if !in_panel {
        rows.push(Item::new("Show in Markers Panel", "mark:show"));
    }
    rows.push(Item::sep());
    rows.push(Item::new("Rename Marker...", "mark:rename"));
    if let Some(listed) = m.listed {
        let label = if listed {
            "Remove from Playlist"
        } else {
            "Insert into Playlist"
        };
        rows.push(Item::new(label, "mark:list").on(m.range || listed));
    }
    rows.push(if m.range {
        Item::new("Convert to Point", "mark:point")
    } else {
        Item::new("Convert to Range", "mark:range")
    });
    if let Some(kind) = m.kind {
        let one = |(i, k): (usize, &MarkKind)| {
            Item::new(k.label(), &format!("mark:kind:{i}")).check(*k == kind)
        };
        let kinds = MarkKind::ALL.iter().enumerate().map(one).collect();
        rows.push(Item::sub("Change Marker Type", kinds));
    }
    if let Some((can, on)) = m.clip {
        rows.push(if on {
            Item::new("Detach from Clip", "mark:detach")
        } else {
            Item::new("Attach to Clip", "mark:attach").on(can)
        });
    }
    rows.push(Item::sep());
    rows.push(Item::new("Delete Marker", "mark:delete"));
    rows
}

impl View {
    /// Opens the menu of `target` at `at`.
    pub fn open_context(&mut self, target: &str, at: Pos2) {
        let bar = Bar::of(self);
        let rows = match target {
            "clip" => self.clip_rows(&bar),
            "track-header" => self.track_rows(&bar, false),
            "bus" => self.bus_rows(),
            "lane" | "ruler" => {
                let mut rows = match target {
                    "lane" => self.lane_rows(&bar),
                    _ => self.ruler_rows(&bar),
                };
                self.add_video_row(&mut rows);
                rows
            }
            "video-bar" => {
                let mut rows = self.video_rows();
                rows.push(Item::sep());
                rows.extend(self.ruler_rows(&bar));
                rows
            }
            "marker" | "marker-row" => self.mark_rows(&bar, target == "marker-row"),
            "cue-row" => self.cue_rows(),
            "wave" => {
                #[cfg_attr(not(all(feature = "media", not(test))), allow(unused_mut))]
                let mut rows = wave_rows(&bar);
                #[cfg(all(feature = "media", not(test)))]
                if self.spectrum.show {
                    rows.push(Item::sep());
                    rows.push(Item::new("Spectrogram Colors...", "colours:"));
                }
                rows
            }
            "wave-ruler" => self.wave_ruler_rows(&bar),
            "files" => self.session_rows(&bar),
            "file" | "files-blank" => self.files_rows(&bar, target == "file"),
            "voice-slot" => self.slot_rows(),
            "head-slot" => self.head_slot_rows(),
            "levels" => self.level_rows(),
            "quickpass" => self.quickpass_rows(),
            "drive" => self.drive_rows(),
            #[cfg(all(feature = "media", not(test)))]
            "vc-presets" => self.chain_preset_rows(),
            "vc-delete" => self.chain_delete_rows(),
            t if t.starts_with("library") => self.library_rows(t),
            _ => Vec::new(),
        };
        self.context = (!rows.is_empty()).then(|| OpenContext::new(target, at, rows));
    }

    fn clip_rows(&self, bar: &Bar) -> Vec<Item> {
        let chosen = self.chosen_clips();
        let clips = || chosen.iter().map(|(i, j)| &self.tracks[*i].clips[*j]);
        let any = !chosen.is_empty();
        let all = |f: fn(&crate::multitrack::DemoClip) -> bool| any && clips().all(f);
        let one = |yes: bool, a: &'static str, b: &'static str| if yes { a } else { b };
        let several = |a: &str, b: &str| match chosen.len() {
            0 | 1 => b.to_string(),
            n => format!("{a} {n} Clips"),
        };
        let clip = |label: &str, name: &str| Item::new(label, &format!("clip:{name}")).on(any);
        let muted = bar.checked("Clip > Mute Clip") || all(|c| c.muted);
        let locked = bar.checked("Clip > Lock Position") || all(|c| c.locked);
        let faded = |out: bool| {
            let has = clips().next().is_some_and(|c| {
                let f = if out {
                    &c.look.fade_out
                } else {
                    &c.look.fade_in
                };
                f.length > 0.0
            });
            match (has, out) {
                (true, false) => "Remove Fade In",
                (true, true) => "Remove Fade Out",
                (false, false) => "Fade In",
                (false, true) => "Fade Out",
            }
        };
        let mut rows = vec![
            bar.item("Split at Playhead", "Clip > Split at Playhead"),
            bar.item("Trim Start to Playhead", "Clip > Trim > Start to Playhead"),
            bar.item("Trim End to Playhead", "Clip > Trim > End to Playhead"),
            Item::sep(),
            clip(one(muted, "Unmute Clip", "Mute Clip"), "Mute Clip"),
            clip(
                one(locked, "Unlock Position", "Lock Position"),
                "Lock Position",
            ),
            bar.item("Clip Gain...", "Clip > Clip Gain..."),
            bar.item("Loudness Match...", "Effects > Loudness Match..."),
            bar.item("Remove Music...", "Clip > Remove Music..."),
            bar.item("Clip Color...", "Clip > Clip Color..."),
            Item::sep(),
            Item::new(
                one(all(|c| c.more.reversed), "Play Clip Forwards", "Reverse"),
                "do:reverse",
            )
            .on(any),
            clip(
                one(all(|c| c.inverted), "Restore Polarity", "Invert Polarity"),
                "Invert Polarity",
            ),
            Item::sep(),
            bar.item("Group Clips", "Clip > Group > Group Clips"),
            bar.item("Ungroup Clips", "Clip > Group > Ungroup Selected Clips"),
            bar.item("Merge Clips", "Clip > Merge Clips"),
            Item::sub("Audio Type", bar.same("Clip > Audio Type", &TYPES)),
            bar.item("Time Stretch...", "Clip > Stretch > Time Stretch..."),
            bar.item(
                "Stretch and Pitch...",
                "Clip > Stretch > Stretch and Pitch...",
            ),
            bar.item(faded(false), "Clip > Fades > Fade In"),
            bar.item(faded(true), "Clip > Fades > Fade Out"),
            Item::sep(),
            Item {
                shortcut: "Delete".into(),
                ..Item::new(&several("Delete", "Delete Clip"), "menu:Edit > Delete")
            },
            bar.item(
                &several("Ripple Delete", "Ripple Delete"),
                "Edit > Ripple Delete > Selected Clips",
            ),
            bar.item("Show in Files Panel", "Clip > Show in Files Panel"),
        ];
        if let [at] = chosen[..] {
            if self.video_of_clip(at).is_some() {
                rows.push(Item::new("Show This Clip's Video", "video:clip"));
            }
        }
        rows.push(Item::sep());
        rows.extend(self.track_rows(bar, true));
        rows
    }

    /// A track's own rows; on a clip without the ones that add tracks.
    fn track_rows(&self, bar: &Bar, on_clip: bool) -> Vec<Item> {
        let Some(i) = self.selected_track.filter(|i| *i < self.tracks.len()) else {
            return Vec::new();
        };
        let t = &self.tracks[i];
        let header = |label: &str| Item::new(label, &format!("header:{label}"));
        let role = self.mix_role(i);
        let roles = ROLES
            .iter()
            .map(|(id, label)| Item::new(label, &format!("role:{i}:{id}")).check(*id == role));
        let lanes = if t.auto.shown {
            "Hide Automation Lanes"
        } else {
            "Show Automation Lanes"
        };
        let mut rows = vec![
            Item::new(
                "Select All Clips on Track",
                "menu:Edit > Select > All Clips in Track",
            )
            .on(!t.clips.is_empty()),
            Item::sep(),
            header("Rename Track"),
            Item::new(lanes, &format!("lanes:{i}")),
            Item::new("MIDI Input...", &format!("keyboard:{i}")),
            Item::new("Track Color...", &format!("color:track:{i}")),
            Item::new("Sync Lock", &format!("sync:{i}")).check(t.row.sync_lock),
            Item::new("Pre-render Track", &format!("bake:{i}")).check(t.row.pre_render),
            Item::sub("Mix Role", roles.collect()),
            header("Duplicate Track"),
            header("Delete Track"),
            Item::sep(),
        ];
        if t.midi.is_none() {
            rows.retain(|r| r.label != "MIDI Input...");
        }
        if !on_clip {
            let add = "Multitrack > Tracks > Add Track";
            rows.push(bar.plain("Add Mono Track", &format!("{add} > Mono Track")));
            rows.push(bar.plain("Add Stereo Track", &format!("{add} > Stereo Track")));
            let midi = format!("{add} > MIDI Track");
            if bar.0.contains_key(&midi) {
                rows.push(bar.plain("Add MIDI Track", &midi));
            }
            rows.push(bar.plain("Add Bus Track", &format!("{add} > Bus Track")));
            rows.push(Item::sep());
        }
        let buses = &self.master.buses;
        let out = |label: &str, id: &str| {
            Item::new(label, &format!("row:out:{i}:{id}")).check(t.row.output == id)
        };
        let mut outs = vec![out("Master", ""), out("None", "none")];
        outs.extend(buses.iter().map(|b| out(&b.name, &b.id)));
        let send =
            |b: &crate::multitrack::DemoBus| Item::new(&b.name, &format!("row:send:{i}:{}", b.id));
        rows.push(Item::sub("Output To", outs));
        rows.push(Item::sub("Add Send To", buses.iter().map(send).collect()));
        rows
    }

    /// The Mix Role of a track, as the session names it.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn mix_role(&self, i: usize) -> String {
        let of = self.tracks[i].origin;
        let base = self.master.base.as_ref();
        let role = of.and_then(|o| serde_json::to_value(base?.tracks.get(o)?.mix_role).ok());
        let name = role.as_ref().and_then(|r| r.as_str());
        name.unwrap_or("normal").to_string()
    }

    #[cfg(not(all(feature = "media", not(test))))]
    pub(crate) fn mix_role(&self, _: usize) -> String {
        "normal".into()
    }

    fn bus_rows(&self) -> Vec<Item> {
        let Some(b) = self.selected_bus else {
            return Vec::new();
        };
        vec![
            Item::new("Rename Bus", &format!("row:busname:{b}:")),
            Item::new("Bus Color...", &format!("color:bus:{b}")),
            Item::new("Delete Bus", &format!("row:busdelete:{b}:")),
            Item::sep(),
            Item::new(
                "Add Bus Track",
                "menu:Multitrack > Tracks > Add Track > Bus Track",
            ),
        ]
    }

    /// Empty space in a lane, and under the last track.
    fn lane_rows(&self, bar: &Bar) -> Vec<Item> {
        let select = "Edit > Select";
        let mut picks = bar.same(
            select,
            &[
                "Select All",
                "Deselect All",
                "",
                "All Clips in Track",
                "Next Clip in Selected Track",
                "Clips to End of Track",
                "",
                "Clips to Start of Session",
                "Clips to End of Session",
            ],
        );
        picks.push(Item::sub(
            "Clips of Audio Type",
            bar.same("Edit > Select > Clips of Audio Type", &TYPES[..4]),
        ));
        picks.extend(bar.same(
            select,
            &[
                "",
                "Select Current View Time",
                "Select All Time",
                "Select Time Around Selected Clips",
                "Clear Time Selection",
            ],
        ));
        let tracks = "Multitrack > Tracks";
        let add =
            |label: &str, name: &str| bar.item(label, &format!("{tracks} > Add Track > {name}"));
        let of_track = |label: &str, name: &str| bar.item(label, &format!("{tracks} > {name}"));
        let mut track = vec![
            add("Add Mono Audio Track", "Mono Track"),
            add("Add Stereo Audio Track", "Stereo Track"),
        ];
        if self.beat.music {
            track.push(add("Add MIDI Track", "MIDI Track"));
        }
        track.extend([
            add("Add Tracks...", "Add Tracks..."),
            Item::sep(),
            add("Add Mono Bus Track", "Mono Bus Track"),
            add("Add Stereo Bus Track", "Bus Track"),
            Item::sep(),
            of_track("Delete Empty Tracks", "Delete Empty Tracks"),
            Item::sep(),
            of_track("Swap Stereo Channels", "Swap Stereo Channels"),
            of_track("Split Stereo to Center Mono", "Split Stereo to Center Mono"),
            Item::sep(),
            of_track("Delete Selected Track", "Delete Track"),
            of_track("Duplicate Selected Track", "Duplicate Track"),
        ]);
        let insert = vec![
            bar.item(
                "Files at Playhead...",
                "Multitrack > Insert Files at Playhead...",
            ),
            bar.item(
                "Files as Tracks...",
                "Multitrack > Insert Files as Tracks...",
            ),
            bar.item(
                "Selected Files as Tracks",
                "Multitrack > Insert Selected Files as Tracks",
            ),
            Item::sep(),
            bar.item("Silence...", "Multitrack > Insert Silence at Playhead..."),
        ];
        let mut marks = bar.same(
            "Edit > Markers",
            &[
                "Add Cue Marker",
                "Add Subclip Marker",
                "Add CD Track Marker",
                "Add Cart Timer Marker",
                "Add Range Marker",
                "Add Chapter Marker",
            ],
        );
        marks.push(bar.item("Add Ad Slot", "Edit > Markers > Add Ad Slot..."));
        marks.push(bar.item("Add Social Clip", "Edit > Markers > Add Social Clip"));
        let onto = "Multitrack > Bounce to New Track";
        let mut bounce = bar.same(
            onto,
            &[
                "Selected Track",
                "Time Selection",
                "Selected Clips in Time Selection",
            ],
        );
        bounce.push(bar.item("Selected Clips Only", &format!("{onto} > Selected Clips")));
        vec![
            bar.item("Paste", "Edit > Paste"),
            Item::sep(),
            Item::sub(
                "Ripple Delete",
                bar.same(
                    "Edit > Ripple Delete",
                    &[
                        "Selected Clips",
                        "Time Selection in Selected Clips",
                        "Time Selection in Selected Track",
                        "Time Selection in All Tracks",
                        "Gap Between Clips",
                    ],
                ),
            ),
            Item::sep(),
            Item::sub("Select", picks),
            Item::sub(
                "Groups",
                bar.same(
                    "Clip > Group",
                    &[
                        "Group Clips",
                        "Suspend Groups",
                        "Remove Focus Clip from Group",
                        "Ungroup Selected Clips",
                    ],
                ),
            ),
            Item::sub(
                "Stretch",
                bar.same(
                    "Clip > Stretch",
                    &["Time Stretch...", "Stretch and Pitch...", "Remove Stretch"],
                ),
            ),
            Item::sub(
                "Fit to Length",
                bar.same("Clip > Stretch", &["Fit Music to Length..."]),
            ),
            Item::sep(),
            Item::sub("Track", track),
            Item::sub(
                "Track Visibility",
                bar.same(
                    "Multitrack > Tracks > Track Visibility",
                    &[
                        "Hide Selected Track",
                        "Show All Tracks",
                        "",
                        "Show Only Tracks with Clips",
                        "Show Only Tracks with Clips within Time Selection",
                        "Show Only Tracks with Clips at Playhead",
                        "",
                        "Show Only Bus Tracks",
                        "",
                        "Load Visibility Preset...",
                        "Save Visibility Preset...",
                    ],
                ),
            ),
            Item::sub("Insert", insert),
            Item::sub("Marker", marks),
            Item::sep(),
            Item::sub(
                "Mixdown Session to New File",
                bar.same(
                    "Multitrack > Mix Down to New File",
                    &["Entire Session", "Time Selection", "Selected Clips"],
                ),
            ),
            Item::sub(
                "Export Mixdown",
                vec![
                    bar.item("Entire Session...", "File > Export > Session Mixdown..."),
                    bar.item("Time Selection...", "File > Export > Time Selection..."),
                    bar.item("Selected Clips...", "File > Export > Selected Clips..."),
                ],
            ),
            Item::sub("Bounce to New Track", bounce),
            Item::sep(),
            Item {
                shortcut: bar.item("", "Window > Properties").shortcut,
                ..Item::new("Clip Properties", "props:")
            },
            bar.item(
                "Session Properties...",
                "Multitrack > Session Properties...",
            ),
        ]
    }

    /// The ways to show a time, and snapping to the ruler.
    fn time_rows(&self, bar: &Bar) -> Vec<Item> {
        let mut names = vec!["Minutes and Seconds", "Seconds", "Samples", "Timecode"];
        if self.beat.music {
            names.push("Bars and Beats");
        }
        vec![
            Item::sub("Time Display", bar.same("View > Time Format", &names)),
            bar.item("Snap to Ruler Marks", "Edit > Snapping > To Ruler Ticks"),
        ]
    }

    fn ruler_rows(&self, bar: &Bar) -> Vec<Item> {
        let mut rows = vec![
            Item::new("Add Cue Marker Here", "ruler:cue"),
            bar.plain("Add Range Marker", "Edit > Markers > Add Range Marker"),
        ];
        if self.beat.music {
            rows.push(Item::new("Add Tempo Change at Nearest Bar", "ruler:tempo"));
        }
        rows.push(Item::sep());
        rows.extend(self.time_rows(bar));
        rows
    }

    fn mark_rows(&self, bar: &Bar, in_panel: bool) -> Vec<Item> {
        let picked = self.picked_markers.first();
        let found = picked.and_then(|id| self.master.markers.iter().find(|m| m.id == *id));
        let Some(m) = found else {
            return Vec::new();
        };
        let mark = Mark {
            range: m.duration > 0.0,
            kind: Some(m.kind),
            listed: Some(self.master.playlist.contains(&m.id)),
            clip: Some(self.marker_clip(m)),
        };
        let mut rows = marker_rows(&mark, in_panel);
        if !in_panel {
            rows.push(Item::sep());
            rows.extend(self.time_rows(bar));
        }
        rows
    }

    /// The menu of a marker of the open file.
    fn cue_rows(&self) -> Vec<Item> {
        let cues = self.wave_doc.as_ref().map(|d| d.cues()).unwrap_or_default();
        let Some(cue) = self.cue_menu.and_then(|n| cues.get(n)) else {
            return Vec::new();
        };
        let mark = Mark {
            range: cue.1 > 0,
            kind: None,
            listed: None,
            clip: None,
        };
        marker_rows(&mark, true)
    }

    /// The open file's ruler: the marker there, if there is one, and how time shows.
    fn wave_ruler_rows(&self, bar: &Bar) -> Vec<Item> {
        let mut rows = self.cue_rows();
        if !rows.is_empty() {
            rows.push(Item::sep());
        }
        rows.extend(self.time_rows(bar));
        rows
    }

    /// The open session's row in the Files panel.
    fn session_rows(&self, bar: &Bar) -> Vec<Item> {
        let list = self.session_list();
        let row = self.picked_session.and_then(|i| list.get(i));
        let front = row.is_none_or(|r| r.id.is_none());
        let dirty = row.is_some_and(|r| r.dirty);
        let show = match front {
            true => "Show in Multitrack",
            false => "Switch to This Session",
        };
        let close = match dirty {
            true => "Close Session...",
            false => "Close Session",
        };
        vec![
            Item::new(show, "session:open"),
            bar.item("Save", "File > Save").on(front),
            Item::sep(),
            Item {
                shortcut: "Delete".into(),
                ..Item::new(close, "session:close")
            },
            bar.item("Close All...", "File > Close All"),
        ]
    }

    /// A file's row in the Files panel, or the empty space there.
    fn files_rows(&self, bar: &Bar, on_file: bool) -> Vec<Item> {
        let picked = self.selected_file.is_some();
        let several = match self.picked_files().len() {
            0 | 1 => "Close Selected Files".to_string(),
            n => format!("Close {n} Selected Files"),
        };
        let close = [
            Item::new(&several, "do:close-file").on(picked),
            bar.item("Close All", "File > Close All"),
            bar.item("Remove Unused Files", "File > Close Unused Media"),
            Item::sep(),
            Item::new("Link Media...", "file:link").on(self.can_link()),
            Item::new(
                "Dismiss Error Messages for Selected Files...",
                "file:dismiss-picked",
            )
            .on(self.unread(true).next().is_some()),
            Item::new("Dismiss Error Messages for All Files...", "file:dismiss")
                .on(self.unread(false).next().is_some()),
            // A file that is being read is not in the list yet, so it cannot be picked.
            Item::new("Cancel Running Operations for Selected Files...", "file:").on(false),
            Item::new("Cancel Running Operations for All Files...", "file:cancel")
                .on(self.reading > 0),
        ];
        let import = || {
            [
                bar.item("Import Files...", "File > Import > Files..."),
                bar.item("Import Folder...", "File > Import > Folder..."),
            ]
        };
        let mut rows = Vec::new();
        if on_file {
            let insert = vec![
                Item::new("One After Another on the Selected Track", "insert:here").on(picked),
                Item::new("Each on Its Own Track, From the Playhead", "insert:each").on(picked),
                Item::new("As New Tracks", "insert:tracks").on(picked),
            ];
            rows.push(Item::new("Edit File", "do:edit-file").on(picked));
            rows.push(Item::sub("Insert into Multitrack", insert));
            let file = self.selected_file.and_then(|i| self.files.get(i));
            let path = file.and_then(|f| f.path.as_ref());
            if path.is_some_and(|p| self.listed_videos().contains(p)) {
                let here = self.scene == crate::shell::Scene::Multitrack;
                rows.push(Item::new("Use as the Session's Video", "video:file").on(here));
            }
            rows.push(Item::sep());
            rows.extend(close);
            rows.push(Item::sep());
            rows.push(bar.item(crate::drive_panel::REVEAL, "File > Show in File Manager"));
            if self.unread(true).next().is_some() {
                rows.push(Item::new("Try Reading Again", "file:retry"));
            }
            rows.push(Item::sep());
            rows.extend(import());
            rows.push(bar.item("Select All", "Edit > Select > Select All"));
        } else {
            let new = vec![
                bar.item("Multitrack Session...", "File > New Session..."),
                bar.item("Audio File...", "File > New Audio File..."),
            ];
            rows.push(Item::sub("New", new));
            rows.push(bar.item("Open...", "File > Open..."));
            rows.push(Item::sep());
            rows.extend(import());
            rows.push(Item::sep());
            rows.extend(close);
            rows.push(Item::sep());
            rows.push(bar.item("Select All", "Edit > Select > Select All"));
        }
        rows
    }

    /// The slot of the Voice Chain that is picked: its own rows, then the effects by family.
    /// Every effect by its family, the starred ones first. The Amp Model is for Music Mode.
    fn effect_families(&self, act: &str) -> Vec<Item> {
        let amp = self.beat.music || self.prefs.amp_always;
        let mut rows = effects_by_family(act, amp);
        let starred = self.saved_value("effects.favorites");
        let starred: Vec<&str> = starred
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .collect();
        let mut list: Vec<Item> = rows
            .iter()
            .flat_map(|r| &r.sub)
            .filter(|i| {
                let id = i.act.strip_prefix(act);
                id.is_some_and(|id| starred.contains(&id))
            })
            .cloned()
            .collect();
        if !list.is_empty() {
            list.sort_by_key(|i| i.label.to_lowercase());
            rows.insert(0, Item::sub("Favorites", list));
        }
        rows.insert(0, Item::search("Search effects and plug-ins"));
        rows
    }

    /// The menu of a slot in a track's header.
    fn head_slot_rows(&self) -> Vec<Item> {
        let mut all = self.effect_families("head:use:");
        let Some(s) = self.head_menu_slot() else {
            return all;
        };
        #[cfg(all(feature = "media", not(test)))]
        let window = crate::plugins::find(&s.effect).is_some_and(|p| p.info.has_editor);
        #[cfg(not(all(feature = "media", not(test))))]
        let window = false;
        let edit = match window {
            true => "Open Plug-in Window",
            false => "Edit Effect",
        };
        // In a submenu there is nothing to type in.
        all.remove(0);
        vec![
            Item::new(edit, "head:open"),
            Item::new(if s.enabled { "Bypass" } else { "Turn On" }, "head:onoff"),
            Item::new("Remove Effect", "head:remove"),
            Item::sep(),
            Item::sub("Replace With", all),
        ]
    }

    fn slot_rows(&self) -> Vec<Item> {
        let chain = self.chain_target().and_then(|t| self.chain_of(t));
        let n = self.chain_slot;
        let slot = n.and_then(|n| chain.as_ref()?.0.get(n).cloned());
        let there = slot.is_some();
        #[cfg(all(feature = "media", not(test)))]
        let plugin = slot.as_ref().and_then(|s| {
            let found = crate::plugins::find(&s.effect)?;
            Some(found.info.has_editor)
        });
        #[cfg(not(all(feature = "media", not(test))))]
        let plugin = None::<bool>;
        let edit = match plugin {
            Some(true) => "Open Plug-in Window",
            _ => "Edit Effect",
        };
        let mut rows = vec![Item::new(edit, "slot:edit").on(there)];
        if plugin.is_some() {
            rows.push(Item::new("Show Controls", "slot:controls"));
        }
        rows.push(Item::new("Remove Effect", "slot:remove").on(there));
        rows.push(Item::sep());
        rows.extend(self.effect_families("slot:use:"));
        rows
    }

    /// A row of a right-click menu was picked.
    pub fn context_act(&mut self, act: &str, w: f32, h: f32) {
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        match (what, rest) {
            ("list", rest) => self.small_act(self.list_of, rest, w, h),
            ("menu", "Edit > Delete") => self.delete_selected(),
            ("menu", "Clip > Split at Playhead") => self.split_at_playhead(),
            ("menu", path) => self.choose(path, w, h),
            ("video", rest) => self.video_act(rest),
            #[cfg(all(feature = "media", not(test)))]
            ("cut", by) => self.cut_area(by == "24", w, h),
            ("clip", name) => {
                self.clip_command(&format!("clip > {name}"));
            }
            ("header", name) => {
                self.clip_command(&format!("track-header > {name}"));
            }
            ("row", rest) => self.row_act(rest),
            ("keyboard", n) => {
                if let Ok(n) = n.parse() {
                    self.ask_keyboards(n);
                }
            }
            ("sync", n) => {
                let Ok(n) = n.parse::<usize>() else { return };
                let on = self.tracks.get(n).is_some_and(|t| t.row.sync_lock);
                let label = if on {
                    "Turn Sync Lock Off"
                } else {
                    "Turn Sync Lock On"
                };
                self.edit_rows(label, |k, r| {
                    if k == n {
                        r.sync_lock = !on;
                    }
                });
            }
            ("props", _) => self.dock.show("properties"),
            #[cfg(all(feature = "media", not(test)))]
            ("colours", _) => self.open_spectrum_colours(0),
            ("bake", n) => {
                if let Ok(n) = n.parse() {
                    self.toggle_pre_render(n);
                }
            }
            ("ruler", "cue") => {
                self.seek_sound(self.ruler_at.max(0.0));
                self.choose("Edit > Markers > Add Cue Marker", w, h);
            }
            #[cfg(all(feature = "media", not(test)))]
            ("ruler", "tempo") => self.add_tempo_at(self.ruler_at),
            ("mark", rest) => self.mark_act(rest, w, h),
            ("levels", rest) => self.set_meter_range(rest),
            ("lib", rest) => self.library_act(rest),
            #[cfg(all(feature = "media", not(test)))]
            ("vc", rest) => self.chain_menu_act(rest),
            ("drive", rest) => self.drive_act("drive", rest),
            ("qp", rest) => self.quickpass_act(rest, w, h),
            ("slot", rest) => self.slot_act(rest),
            ("head", rest) => self.corner_act(rest, w, h),
            ("do", "close-file") => self.close_picked_files(),
            ("session", what) => {
                let row = self.picked_session.unwrap_or(0);
                match what {
                    "open" => self.open_session_row(row),
                    _ => self.close_session_row(row),
                }
            }
            ("file", what) => self.unread_act(what),
            ("do", "edit-file") => {
                if let Some(i) = self.selected_file {
                    self.open_file(i);
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            ("insert", how) => self.insert_picked(how),
            #[cfg(all(feature = "media", not(test)))]
            ("do", "reverse") => self.reverse_clips(),
            #[cfg(all(feature = "media", not(test)))]
            ("lanes", n) => {
                if let Ok(n) = n.parse() {
                    self.toggle_lanes(n);
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            ("color", rest) => self.open_row_color(rest),
            #[cfg(all(feature = "media", not(test)))]
            ("role", rest) => self.set_mix_role(rest),
            _ => {}
        }
    }

    fn mark_act(&mut self, act: &str, w: f32, h: f32) {
        if self.scene == Scene::Waveform {
            return self.cue_act(act);
        }
        let Some(id) = self.picked_markers.first().cloned() else {
            return;
        };
        let Some(m) = self.master.markers.iter().find(|m| m.id == id).cloned() else {
            return;
        };
        let (what, rest) = act.split_once(':').unwrap_or((act, ""));
        match what {
            "go" => self.go_to(w, h, m.position),
            "show" => self.show_panel("markers"),
            "rename" => self.choose("Edit > Markers > Rename Selected Marker...", w, h),
            "delete" => {
                self.picked_markers = vec![id];
                self.delete_picked_markers();
            }
            "attach" | "detach" => self.attach_marker(&id, what == "attach"),
            "point" => self.change_marker("Convert to Point Marker", &id, |m| m.duration = 0.0),
            "range" => {
                let end = self.mt_selection.map(|s| s.1).filter(|e| *e > m.position);
                let long = end.map_or(5.0, |e| e - m.position);
                self.change_marker("Convert to Range Marker", &id, |m| m.duration = long);
            }
            "kind" => {
                let kind = rest.parse().ok().and_then(|n: usize| MarkKind::ALL.get(n));
                if let Some(kind) = kind {
                    self.set_marker_kind(&id, *kind);
                }
            }
            "list" => {
                let before = self.master.playlist.clone();
                let mut after = before.clone();
                match after.iter().position(|p| *p == id) {
                    Some(n) => {
                        after.remove(n);
                    }
                    None => after.push(id),
                }
                self.edit(crate::edits::Edit::Playlist {
                    before,
                    after,
                    label: "Edit Playlist",
                });
            }
            _ => {}
        }
    }

    pub(crate) fn change_marker(
        &mut self,
        label: &'static str,
        id: &str,
        f: impl Fn(&mut DemoMarker),
    ) {
        let mut after = self.master.markers.clone();
        if let Some(m) = after.iter_mut().find(|m| m.id == id) {
            f(m);
        }
        self.change_markers(label, after);
    }

    /// The same for a marker of the open file.
    fn cue_act(&mut self, act: &str) {
        let Some(n) = self.cue_menu.take() else {
            return;
        };
        let mut cues = self.wave_doc.as_ref().map(|d| d.cues()).unwrap_or_default();
        let Some(cue) = cues.get(n).cloned() else {
            return;
        };
        let rate = f64::from(self.wave.rate.max(1));
        let label = match act {
            "go" => {
                self.selection = None;
                return self.seek_sound((cue.0 as f64 / rate) as f32);
            }
            "rename" => {
                self.cue_menu = Some(n);
                let now = cue.2.clone();
                return self.ask_text(CUE_PROMPT, "Rename Marker", "Name", "Rename", now);
            }
            "delete" => {
                cues.remove(n);
                "Delete Marker"
            }
            "point" => {
                cues[n].1 = 0;
                "Convert to Point Marker"
            }
            "range" => {
                let end = self.doc_range().map(|r| r.1).filter(|e| *e > cue.0);
                cues[n].1 = end.map_or((5.0 * rate) as u64, |e| e - cue.0);
                "Convert to Range Marker"
            }
            _ => return,
        };
        self.put_cues(label, cues);
    }

    /// The name typed for a marker of the open file.
    pub(crate) fn cue_named(&mut self, name: &str) {
        let Some(n) = self.cue_menu.take() else {
            return;
        };
        let mut cues = self.wave_doc.as_ref().map(|d| d.cues()).unwrap_or_default();
        let name = name.trim();
        if let Some(c) = cues.get_mut(n).filter(|c| !name.is_empty() && c.2 != name) {
            c.2 = name.to_string();
            self.put_cues("Rename Marker", cues);
        }
    }

    pub(crate) fn slot_act(&mut self, act: &str) {
        let Some(track) = self.chain_target() else {
            return;
        };
        let mut chain = self.chain_of(track).map(|c| c.0).unwrap_or_default();
        let n = self.chain_slot.filter(|n| *n < chain.len());
        match (act.split_once(':'), n) {
            // The effect there gives way to another, in the same slot.
            (Some(("use", id)), Some(n)) => {
                chain[n] = Slot {
                    effect: id.to_string(),
                    at: chain[n].at,
                    ..Default::default()
                };
                self.set_chain(track, chain);
                #[cfg(all(feature = "media", not(test)))]
                self.open_slot_settings(track, n);
            }
            #[cfg(all(feature = "media", not(test)))]
            (Some(("use", id)), None) => self.add_effect(id),
            (_, Some(n)) if act == "remove" => {
                chain.remove(n);
                self.chain_slot = None;
                self.set_chain(track, chain);
            }
            #[cfg(all(feature = "media", not(test)))]
            (_, Some(n)) if act == "edit" => self.open_slot_settings(track, n),
            #[cfg(all(feature = "media", not(test)))]
            (_, Some(n)) if act == "controls" => self.open_fx(chain[n].id),
            _ => {}
        }
    }

    /// A right press where the Multitrack has no menu of its own. True when one opened.
    pub(crate) fn context_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let l = layout(w, h);
        if self.scene == Scene::Waveform {
            let (x0, width, top, bottom) = self.wave_box(w, h);
            let across = at.x >= x0 && at.x < x0 + width as f32;
            if self.wave_doc.is_some() && across && at.y >= top - 22.0 && at.y < bottom {
                if at.y >= top {
                    self.open_context("wave", at);
                } else {
                    self.cue_menu = self.cue_at(w, h, at.x);
                    self.open_context("wave-ruler", at);
                }
                return true;
            }
        }
        if l.markers.contains(at) {
            if let Some(id) = self.marker_under(l.markers, at) {
                let cue = id.strip_prefix("cue:").and_then(|n| n.parse().ok());
                if !self.picked_markers.contains(&id) {
                    self.picked_markers = vec![id];
                }
                self.cue_menu = cue;
                let menu = if cue.is_some() {
                    "cue-row"
                } else {
                    "marker-row"
                };
                self.open_context(menu, at);
            }
            return true;
        }
        if l.files.contains(at) && at.y > l.files.min.y + 72.0 {
            self.list.focus = true;
            if let Some(i) = self.file_row_at(w, h, at) {
                if !self.picked_files().contains(&i) {
                    self.pick_files(&[i]);
                }
                self.open_context("file", at);
            } else if let Some(i) = self.session_at(at.y - l.files.min.y) {
                self.pick_files(&[]);
                self.picked_session = Some(i);
                self.open_context("files", at);
            } else {
                self.open_context("files-blank", at);
            }
            return true;
        }
        false
    }

    /// The marker of the open file whose flag is at `x`.
    pub(crate) fn cue_at(&self, w: f32, h: f32, x: f32) -> Option<usize> {
        let (x0, width, _, _) = self.wave_box(w, h);
        let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
        let cues = self.wave_doc.as_ref()?.cues();
        let off = |c: &(u64, u64, String)| x - (x0 + ((c.0 as f64 - scroll) / spp) as f32);
        cues.iter().position(|c| (-3.0..=9.0).contains(&off(c)))
    }
}

/// The box that renames a marker of the open file.
pub(crate) const CUE_PROMPT: &str = "prompt:cue-name";

fn wave_rows(bar: &Bar) -> Vec<Item> {
    let mut rows = bar.same("Edit", &["Cut", "Copy", "Paste", "Crop"]);
    rows.insert(3, bar.item("Delete", "Edit > Delete Selection"));
    rows.push(Item::sep());
    rows.push(bar.item("Silence", "Effects > Silence"));
    rows.extend(bar.same(
        "Effects > Amplitude",
        &["Fade In", "Fade Out", "Amplify...", "Normalize..."],
    ));
    rows.push(Item::sep());
    rows.extend(bar.same("Edit > Select", &["Select All", "Deselect All"]));
    rows
}

/// Every effect in submenus by family, then the plug-ins. `act` goes before the effect's id.
fn effects_by_family(act: &str, amp: bool) -> Vec<Item> {
    let all = crate::auto_rows::catalog();
    let text = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    let mut families: Vec<(String, Vec<Item>)> = Vec::new();
    let mut plugins: Vec<(String, Vec<Item>)> = Vec::new();
    for e in all
        .iter()
        .filter(|e| amp || e["id"] != "altaudio.amp_model")
    {
        let to = if is_plugin(e) {
            &mut plugins
        } else {
            &mut families
        };
        let family = text(&e["category"]);
        let item = Item::new(&text(&e["name"]), &format!("{act}{}", text(&e["id"])));
        match to.iter_mut().find(|f| f.0 == family) {
            Some(f) => f.1.push(item),
            None => to.push((family, vec![item])),
        }
    }
    let low = |s: &str| s.to_lowercase();
    let sorted = |mut list: Vec<(String, Vec<Item>)>| -> Vec<Item> {
        list.sort_by_key(|f| low(&f.0));
        let row = |(name, mut rows): (String, Vec<Item>)| {
            rows.sort_by_key(|i| low(&i.label));
            Item::sub(&name, rows)
        };
        list.into_iter().map(row).collect()
    };
    let mut rows = sorted(families);
    if !rows.is_empty() {
        rows.push(Item::sep());
        rows.push(Item::sub("VST3 and CLAP", sorted(plugins)));
    }
    rows
}

fn is_plugin(e: &serde_json::Value) -> bool {
    e["id"].as_str().is_some_and(crate::multitrack::is_plugin)
}
