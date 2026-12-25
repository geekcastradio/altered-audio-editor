// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Clip menu's groups, Loop Clip and Make Unique Copy. The rules are the app's own
//! (`clip_edit.rs` and the session operations), so both interfaces change clips the same way.
//! Merge Clips is rendered in `bounce.rs`.

use serde_json::{json, Value};

use crate::clip_edit;
use crate::shell::{Scene, View};

impl View {
    /// Whether this Clip menu row can be used now, and its check mark. None when it is not one
    /// of them.
    pub(crate) fn arrange_row(&self, label: &str) -> Option<(bool, Option<bool>)> {
        if label == "Suspend Groups" {
            return Some((true, Some(self.groups_suspended)));
        }
        if self.scene != Scene::Multitrack {
            return None;
        }
        let chosen = self.chosen_clips();
        let clips = || chosen.iter().map(|(i, j)| &self.tracks[*i].clips[*j]);
        let free = clips().any(|c| !c.locked);
        Some(match label {
            "Group Clips" => (chosen.len() > 1, None),
            "Meter Input Signal" => (true, Some(self.meter_all)),
            "Remove Focus Clip from Group" => {
                (clips().next().is_some_and(|c| c.more.grouped), None)
            }
            "Ungroup Selected Clips" => (clips().any(|c| c.more.grouped), None),
            "Loop Clip" => (
                free,
                Some(!chosen.is_empty() && clips().all(|c| c.looped.is_some())),
            ),
            "Make Unique Copy" => (free, None),
            "Merge Clips" => (
                chosen.len() > 1
                    && chosen.iter().all(|c| c.0 == chosen[0].0)
                    && clips().all(|c| !c.locked),
                None,
            ),
            _ => return None,
        })
    }

    /// The same for rows of the Edit and File menus whose commands work from clips. `parent` is
    /// the menu or submenu the row is in.
    pub(crate) fn clip_edit_row(&self, parent: &str, label: &str) -> Option<bool> {
        if self.scene != Scene::Multitrack {
            return None;
        }
        let chosen = self.chosen_clips();
        let clips = || chosen.iter().map(|(i, j)| &self.tracks[*i].clips[*j]);
        let some = !chosen.is_empty();
        let time = self.mt_selection.is_some();
        Some(match (parent, label) {
            ("Edit", "Delete") => some,
            ("Clip", "Clip Color...") => some,
            ("Multitrack", "Duck Music Under Voice...") => self.can_duck(),
            ("Clip", "Mask to Frequency Range...") => self.maskable().is_some(),
            ("Clip", "Remove Mask") => clips().any(|c| !c.more.mask.is_empty() && !c.locked),
            ("Clip", "Show in Files Panel") => some,
            ("Clip", "Split Channels to Tracks") => self.can_split_channels(),
            ("Tracks", "Swap Stereo Channels" | "Split Stereo to Center Mono") => {
                self.can_track_stereo()
            }
            ("Clip", "Phase Align") => self.align_pair().is_some(),
            ("Clip", "Split into Frequency Bands...") => self.can_split_bands(),
            ("Edit", "Silence Time Selection in Selected Clips") => some && time,
            ("Select", "Select All") => self.tracks.iter().any(|t| {
                !t.clips.is_empty() || t.midi.as_ref().is_some_and(|m| !m.clips.is_empty())
            }),
            ("Select", "Deselect All") => some || time,
            ("Select", "Clear Time Selection") => time,
            ("Clip", "Make Takes from Selected Clips") => {
                chosen.len() > 1
                    && chosen.iter().all(|c| c.0 == chosen[0].0)
                    && clips().all(|c| !c.locked && c.take.is_none())
            }
            ("Clip", "Flatten Takes") => clips().any(|c| c.take.is_some()),
            ("Export", "Selected Clips...") => some,
            // Stretch lives in the Properties panel, as on the page.
            ("Stretch" | "Pitch and Time", "Time Stretch...") => {
                chosen.len() == 1 && clips().all(|c| !c.locked && c.looped.is_none())
            }
            ("Stretch" | "Pitch and Time", "Fit Music to Length...") => {
                chosen.len() == 1 && clips().all(|c| !c.locked && c.looped.is_none())
            }
            ("Stretch", "Stretch and Pitch...") => some,
            ("Export", "Time Selection...") => time,
            ("Markers", "Add Social Clip") => time,
            ("Stretch", "Remove Stretch") => clips().any(|c| c.stretch.is_some() && !c.locked),
            ("Clip", "Open in Waveform Editor") => chosen.len() == 1,
            ("Clip", "Edit Clip Part in Waveform Editor") => chosen.len() == 1,
            ("Multitrack", "Insert Session as Clip...") => true,
            ("Multitrack", "Run Process Chain...") => {
                self.tracks.iter().any(|t| !t.clips.is_empty())
            }
            ("Multitrack", "Insert Selected Files as Tracks") => self.selected_file.is_some(),
            _ => return None,
        })
    }

    /// Runs one of these commands. False when `path` is none of them, or not here.
    pub(crate) fn arrange_command(&mut self, path: &str) -> bool {
        if self.scene != Scene::Multitrack && path != "Clip > Group > Suspend Groups" {
            return false;
        }
        match path {
            "Clip > Clip Color..." => self.open_clip_color(),
            "Clip > Stretch > Time Stretch..."
            | "Clip > Stretch > Stretch and Pitch..."
            | "Effects > Pitch and Time > Time Stretch..." => {
                self.small.closed.retain(|c| c != "stretch");
                self.show_panel("properties");
            }
            "Multitrack > Duck Music Under Voice..." => self.open_duck(),
            "Clip > Stretch > Fit Music to Length..."
            | "Effects > Pitch and Time > Fit Music to Length..." => self.show_remix(),
            "Clip > Phase Align" => self.phase_align(),
            "Clip > Split into Frequency Bands..." => self.open_bands(),
            "Clip > Mask to Frequency Range..." => self.open_mask(),
            "Clip > Remove Mask" => self.remove_mask(),
            "Clip > Show in Files Panel" => self.show_clip_file(),
            "Clip > Split Channels to Tracks" => self.split_clip_channels(),
            "Multitrack > Tracks > Swap Stereo Channels" => {
                self.set_track_channels("Swap Stereo Channels", true);
            }
            "Multitrack > Tracks > Split Stereo to Center Mono" => {
                self.set_track_channels("Split Stereo to Center Mono", false);
            }
            "Edit > Select > Select All" => {
                let all: Vec<_> = self
                    .tracks
                    .iter()
                    .enumerate()
                    .flat_map(|(i, t)| (0..t.clips.len()).map(move |j| (i, j)))
                    .collect();
                self.choose_clips(&all);
                self.pick_all_midi();
            }
            "Edit > Silence Time Selection in Selected Clips" => self.silence_in_clips(),
            "Edit > Markers > Add Social Clip" => {
                if self.mt_selection.is_some() {
                    self.add_marker(
                        crate::multitrack::MarkKind::SocialClip,
                        "Social Clip",
                        "Add Social Clip",
                    );
                } else {
                    self.chosen =
                        Some("Select the part to share with the Time Selection tool first.".into());
                }
            }
            "Clip > Stretch > Remove Stretch" => self.remove_stretch(),
            "Clip > Open in Waveform Editor" => {
                if let Err(e) = self.open_clip_file() {
                    self.chosen = Some(e);
                }
            }
            "Multitrack > Insert Selected Files as Tracks" => self.insert_selected_file(),
            "Clip > Group > Group Clips" => {
                if self.chosen_clips().len() > 1 {
                    let group = crate::session::model::new_id().to_string();
                    self.set_on_chosen(
                        "Group Clips",
                        self.chosen_clips(),
                        |id| json!({ "id": id, "group": group }),
                    );
                }
            }
            "Multitrack > Playback and Recording > Meter Input Signal" => {
                self.meter_all = !self.meter_all;
                self.chosen = Some(
                    if self.meter_all {
                        "Every track shows its input on its meter."
                    } else {
                        "Only armed tracks show their input."
                    }
                    .to_string(),
                );
            }
            "Clip > Group > Suspend Groups" => {
                self.groups_suspended = !self.groups_suspended;
                self.chosen = Some(
                    if self.groups_suspended {
                        "Groups are suspended: clicking a grouped clip picks only that clip."
                    } else {
                        "Groups are back on."
                    }
                    .to_string(),
                );
            }
            "Clip > Group > Remove Focus Clip from Group" => {
                let focus = self.chosen_clips().into_iter().take(1).collect();
                self.set_on_chosen(
                    "Remove Clip from Group",
                    focus,
                    |id| json!({ "id": id, "ungroup": true }),
                );
            }
            "Clip > Group > Ungroup Selected Clips" => {
                let grouped = self
                    .chosen_clips()
                    .into_iter()
                    .filter(|(i, j)| self.tracks[*i].clips[*j].more.grouped)
                    .collect();
                self.set_on_chosen(
                    "Ungroup Clips",
                    grouped,
                    |id| json!({ "id": id, "ungroup": true }),
                );
            }
            "Clip > Loop Clip" => self.loop_clips(),
            "Clip > Make Unique Copy" => {
                if let Err(e) = self.make_unique() {
                    self.chosen = Some(e);
                }
            }
            "Clip > Merge Clips" => {
                if let Err(e) = self.start_merge() {
                    self.chosen = Some(e);
                }
            }
            _ => return false,
        }
        true
    }

    fn remove_stretch(&mut self) {
        let keep = self.chosen_clips();
        let at = keep.clone();
        self.run_ops_said("Remove Stretch", "Select a stretched clip.", |s, doc| {
            let rate = f64::from(s.sample_rate);
            let ids: Vec<String> = at.iter().filter_map(|c| View::clip_id(s, *c)).collect();
            let changes: Vec<Value> = clip_edit::find_clips(doc, &ids)
                .into_iter()
                .filter_map(|f| {
                    let media = clip_edit::media_by_id(doc, f.clip["media_id"].as_str()?);
                    crate::stretch_mix::unstretch(&f.clip, media, rate)
                })
                .collect();
            Ok(if changes.is_empty() {
                Vec::new()
            } else {
                vec![json!({ "op": "set_clips", "changes": changes })]
            })
        });
        self.choose_clips(&keep);
    }

    /// Opens the file behind the selected clip in the Waveform editor.
    fn open_clip_file(&mut self) -> Result<(), String> {
        match self.chosen_clips().as_slice() {
            [one] => self.open_clip_at(*one),
            _ => Err("Select one clip.".into()),
        }
    }

    /// Opens the whole file of the clip at (track, clip) in the Waveform editor.
    pub(crate) fn open_clip_at(&mut self, at: (usize, usize)) -> Result<(), String> {
        let rate = self.session_now()?.sample_rate;
        let s = self.session_on_disk(rate)?;
        let clip = s
            .tracks
            .get(at.0)
            .and_then(|t| t.clips.get(at.1))
            .ok_or("The clip is not there")?;
        let path = s
            .media
            .iter()
            .find(|m| m.id == clip.media_id)
            .map(|m| std::path::PathBuf::from(&m.path))
            .filter(|p| p.is_file())
            .ok_or_else(|| format!("The file for \"{}\" is missing.", clip.name))?;
        // Open already: show it, with what was done to it.
        match self
            .files
            .iter()
            .position(|f| f.path.as_deref() == Some(path.as_path()))
        {
            Some(i) => {
                self.selected_file = Some(i);
                self.open_file(i);
            }
            None => self.want_converted = Some(path),
        }
        Ok(())
    }

    /// Reverse: the picked clips play backwards, or forwards again when all of them do. Their files
    /// are left alone.
    pub(crate) fn reverse_clips(&mut self) {
        let chosen = self.chosen_clips();
        let back = |c: &(usize, usize)| self.tracks[c.0].clips[c.1].more.reversed;
        let on = !chosen.iter().all(back);
        let these: Vec<_> = chosen.into_iter().filter(|c| back(c) != on).collect();
        let label = if on {
            "Reverse Clip"
        } else {
            "Play Clip Forwards"
        };
        let keep = self.chosen_clips();
        self.run_ops_said(label, "Nothing changed", |s, _| {
            let mut changes: Vec<Value> = Vec::new();
            for (i, j) in these {
                let Some(c) = s.tracks.get(i).and_then(|t| t.clips.get(j)) else {
                    continue;
                };
                // The part it plays counts from the file's end while it is reversed.
                let long = s.media_by_id(c.media_id).map_or(c.source_out, |m| m.length);
                changes.push(json!({
                    "id": c.id,
                    "reversed": on,
                    "source_in": long.saturating_sub(c.source_out),
                    "source_out": long.saturating_sub(c.source_in),
                }));
            }
            Ok(vec![json!({ "op": "set_clips", "changes": changes })])
        });
        self.choose_clips(&keep);
    }

    /// The Mix Role of a track: "track:role".
    pub(crate) fn set_mix_role(&mut self, act: &str) {
        let Some((n, role)) = act.split_once(':') else {
            return;
        };
        let Ok(n) = n.parse::<usize>() else { return };
        let label = match role {
            "foreground" => "Mix Role: Foreground",
            "background" => "Mix Role: Background",
            "ducked" => "Mix Role: Ducked",
            _ => "Clear Mix Role",
        };
        let role = role.to_string();
        self.run_ops_said(label, "Nothing changed", |s, _| {
            let t = s.tracks.get(n).ok_or("The track is gone.")?;
            Ok(vec![
                json!({ "op": "set_track", "id": t.id, "changes": { "mix_role": role } }),
            ])
        });
        self.selected_track = Some(n);
    }

    /// The file selected in the Files panel, on a new track of its own.
    fn insert_selected_file(&mut self) {
        let at = std::mem::replace(&mut self.playhead, 0.0);
        self.insert_file(true);
        self.playhead = at;
    }

    /// The same at the playhead, on a track of its own or on the selected one.
    pub(crate) fn insert_file(&mut self, as_track: bool) {
        let Some((wave, path)) = self
            .selected_file
            .and_then(|i| self.files.get(i))
            .map(|f| (f.wave.clone(), f.path.clone()))
        else {
            self.chosen = Some("Select files in the Files panel first.".into());
            return;
        };
        let rate = self.sink.as_ref().map(|s| s.rate()).unwrap_or(wave.rate);
        let pcm = self.pcm_of(&wave).map(|p| (p, rate));
        self.pending_src = path.map(crate::audio::MediaSrc::File);
        self.scene = Scene::Multitrack;
        self.insert_audio(as_track, (*wave).clone(), pcm);
    }

    /// Draws the selected clips' volume down to silence over the time selection.
    fn silence_in_clips(&mut self) {
        let Some((a, b)) = self.mt_selection else {
            return;
        };
        let keep = self.chosen_clips();
        let at = keep.clone();
        self.run_ops_said(
            "Silence Time Selection",
            "The time selection does not reach any selected clip that is not locked.",
            |s, doc| {
                let ids = at.iter().filter_map(|c| View::clip_id(s, *c)).collect();
                let rate = f64::from(s.sample_rate);
                let changes = crate::edit_ops::silence_changes(
                    doc,
                    &ids,
                    (f64::from(a) * rate).round(),
                    (f64::from(b) * rate).round(),
                );
                Ok(if changes.is_empty() {
                    Vec::new()
                } else {
                    vec![json!({ "op": "set_clips", "changes": changes })]
                })
            },
        );
        self.choose_clips(&keep);
    }

    /// One change for each of these clips, as one undo step.
    fn set_on_chosen(
        &mut self,
        label: &'static str,
        at: Vec<(usize, usize)>,
        change: impl Fn(String) -> Value,
    ) {
        if at.is_empty() {
            return;
        }
        let keep = self.chosen_clips();
        self.run_ops_said(label, "Nothing changed", |s, _| {
            let changes: Vec<Value> = at
                .iter()
                .filter_map(|c| View::clip_id(s, *c))
                .map(&change)
                .collect();
            Ok(vec![json!({ "op": "set_clips", "changes": changes })])
        });
        self.choose_clips(&keep);
    }

    fn loop_clips(&mut self) {
        let keep = self.chosen_clips();
        if keep.is_empty() {
            return;
        }
        let looped = keep
            .iter()
            .all(|(i, j)| self.tracks[*i].clips[*j].looped.is_some());
        let label = if looped {
            "Stop Looping Clip"
        } else {
            "Loop Clip"
        };
        let at = keep.clone();
        self.run_ops_said(label, "A locked or stretched clip cannot loop", |s, doc| {
            let ids: Vec<String> = at.iter().filter_map(|c| View::clip_id(s, *c)).collect();
            let (changes, _) = clip_edit::loop_changes(doc, &ids);
            Ok(if changes.is_empty() {
                Vec::new()
            } else {
                vec![json!({ "op": "set_clips", "changes": changes })]
            })
        });
        self.choose_clips(&keep);
    }

    /// A click on a grouped clip selects its whole group, unless groups are suspended.
    pub(crate) fn follow_group(&mut self, at: (usize, usize)) {
        if self.groups_suspended
            || !self
                .tracks
                .get(at.0)
                .and_then(|t| t.clips.get(at.1))
                .is_some_and(|c| c.more.grouped)
        {
            return;
        }
        let Ok(s) = self.session_now() else {
            return;
        };
        let (Ok(doc), Some(id)) = (serde_json::to_value(&s), View::clip_id(&s, at)) else {
            return;
        };
        let want = clip_edit::with_groups(&doc, std::slice::from_ref(&id), false);
        let mut picked = vec![at];
        for (i, t) in s.tracks.iter().enumerate() {
            for (j, c) in t.clips.iter().enumerate() {
                if (i, j) != at && want.contains(&c.id.to_string()) {
                    picked.push((i, j));
                }
            }
        }
        self.choose_clips(&picked);
    }

    /// Gives each selected clip a file of its own holding just the part it plays.
    fn make_unique(&mut self) -> Result<(), String> {
        let place = self
            .save_to
            .clone()
            .or_else(|| {
                (!self.unsaved_new)
                    .then(|| self.session_source.as_ref().map(|s| s.0.clone()))
                    .flatten()
            })
            .and_then(|p| Some(p.parent()?.join("Clip Copies")))
            .ok_or("Save the session first. Clip copies are kept in a folder next to it.")?;
        let at: Vec<_> = self
            .chosen_clips()
            .into_iter()
            .filter(|(i, j)| !self.tracks[*i].clips[*j].locked)
            .collect();
        if at.is_empty() {
            return Err("Select a clip that is not locked.".into());
        }
        let rate = self.session_now()?.sample_rate;
        let s = self.session_on_disk(rate)?;
        std::fs::create_dir_all(&place)
            .map_err(|e| format!("Could not create {}: {e}", place.display()))?;
        let play_at = self.sink.as_ref().map(|s| s.rate());
        let mut tracks = self.tracks.clone();
        for &(i, j) in &at {
            let clip = s
                .tracks
                .get(i)
                .and_then(|t| t.clips.get(j))
                .ok_or("The clip is not there")?;
            let media = s
                .media
                .iter()
                .find(|m| m.id == clip.media_id)
                .ok_or_else(|| format!("The file for \"{}\" is missing.", clip.name))?;
            let path =
                crate::export::mixdown::unique_path(&place, &format!("{} Copy", clip.name), "wav");
            crate::export::region::copy_region_stream(
                std::path::Path::new(&media.path),
                media.stream,
                clip.source_in,
                clip.source_out,
                &path,
            )
            .map_err(|e| e.to_string())?;
            let wave = std::sync::Arc::new(crate::media::wave_data_stream(&path, None)?);
            self.media.push(Some(wave.clone()));
            let number = self.media.len() - 1;
            if let Some(out) = play_at {
                if let Ok(pcm) = crate::sound::decode_stream(&path, out, None) {
                    self.set_pcm(&wave, pcm);
                }
            }
            self.media_src
                .push((number, crate::audio::MediaSrc::File(path)));
            let c = &mut tracks[i].clips[j];
            // It stays the same clip (its group, take and the rest), on a file that now begins
            // where its old part did.
            c.media = Some(number);
            match c.looped {
                Some((from, long)) => {
                    c.offset -= from;
                    c.looped = Some((0.0, long));
                }
                None => c.offset = 0.0,
            }
        }
        let label = if at.len() == 1 {
            "Make Unique Copy"
        } else {
            "Make Unique Copies"
        };
        self.replace_tracks(label, tracks);
        self.choose_clips(&at);
        self.chosen = Some(format!(
            "Copied to {}",
            place.file_name().unwrap_or_default().to_string_lossy()
        ));
        Ok(())
    }
}
