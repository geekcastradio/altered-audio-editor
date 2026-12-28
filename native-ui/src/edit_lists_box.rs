// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! File > Export > Edit Lists: the dialog that asks which kind, and writes the cut for another
//! editor with the app's own writers (`export/edit_lists.rs`).

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::export::edit_lists::write_edit_lists;
use crate::form::Form;
use crate::modal::{foot, working, Foot, Kind, Modal};
use crate::shell::View;
use crate::theme::*;

pub const PATH: &str = "File > Export > Edit Lists (EDL, XML, AAF, DAWproject)...";
/// Where both interfaces keep the last choices.
const KEPT: &str = "export.interchange";
const KINDS: [(&str, &str, &str); 7] = [
    ("edl", "EDL, one file per track (CMX3600)", "Opens in most editors. An EDL holds one clip at a time, so each track gets its own file."),
    ("marker-edl", "Markers as an EDL (DaVinci Resolve)", "Imports as timeline markers. Check the first import in Resolve before relying on it."),
    ("otio", "OpenTimelineIO (.otio)", "Keeps tracks, clip names, source files and markers in one file."),
    ("xmeml", "Final Cut Pro 7 XML (Premiere Pro, Resolve)", "Premiere Pro opens it with File > Import. Stereo files go on a left and a right track. Positions are rounded to whole frames."),
    ("fcpxml", "Final Cut Pro (.fcpxml)", "Final Cut Pro opens it with File > Import > XML. Clips sit on connected lanes, one per track. Positions are rounded to whole frames."),
    ("aaf", "AAF (.aaf)", "Opens in most film and television editors and mixing programs. Points at the audio files, so keep those with it. Carries clip gain, fades and markers. Stereo files go on a left and a right track."),
    ("dawproject", "DAWproject (.dawproject)", "An open project format several music and audio programs read. One file with the audio inside. Carries tracks, levels, pan, fades, markers and the tempo."),
];
const RATES: [(&str, &str); 6] = [
    ("23.976", "23.976"),
    ("24", "24"),
    ("25", "25"),
    ("29.97", "29.97"),
    ("29.97df", "29.97 drop frame"),
    ("30", "30"),
];
const COLORS: [&str; 8] = [
    "Blue", "Cyan", "Green", "Yellow", "Red", "Pink", "Purple", "Fuchsia",
];

#[derive(Clone, Debug)]
pub struct EditLists {
    kind: usize,
    rate: usize,
    color: usize,
    start: String,
    bake: bool,
    clips: bool,
    markers: bool,
    failed: Option<String>,
    /// What was written, and what the format could not carry.
    done: Option<(Vec<PathBuf>, Vec<String>)>,
}

/// "01:00:00:00", or with semicolons.
fn is_start(s: &str) -> bool {
    let parts: Vec<&str> = s.trim().split([':', ';']).collect();
    let digits = |p: &str| p.chars().all(|c| c.is_ascii_digit());
    let hours = parts.first().is_some_and(|h| matches!(h.len(), 1 | 2));
    parts.len() == 4
        && hours
        && parts[1..].iter().all(|p| p.len() == 2)
        && parts.iter().all(|p| digits(p))
}

impl EditLists {
    fn marks(&self) -> bool {
        KINDS[self.kind].0 == "marker-edl"
    }

    fn blocked(&self) -> Option<&'static str> {
        match (self.marks(), self.markers, self.clips) {
            (true, false, _) => Some("The session has no markers."),
            (false, _, false) => Some("The session has no clips."),
            _ => None,
        }
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        let free = share.is_none();
        let (_, name, hint) = KINDS[self.kind];
        let list = |on: &'static str| if free { on } else { "none" };
        let b = f.row("Format", 96.0);
        f.pick(b, name, free, list("list:kind"));
        f.small(hint);
        let which = KINDS[self.kind].0;
        let project = matches!(which, "aaf" | "dawproject");
        if which != "dawproject" {
            let b = f.row("Frame rate", 96.0);
            f.pick(b, RATES[self.rate].1, free, list("list:rate"));
            let b = f.row("Starts at", 96.0);
            f.field(b, &self.start, list("words:start"));
        }
        if self.marks() {
            let b = f.row("Marker color", 96.0);
            f.pick(b, COLORS[self.color], free, list("list:color"));
        } else {
            let b = f.at(96.0, f.width() - 96.0, 20.0);
            f.tick(b, self.bake, "Bake in Voice Chain effects", list("bake"));
            f.y += 28.0;
        }
        f.small(match self.bake && !self.marks() {
            true if project => "Each clip is rendered with its Voice Chains, gain and fades to its own audio file, so the other program plays the processed sound. This can take a while.",
            false if project => "Voice Chain effects and track automation stay behind. Tick the box to bake them into the audio instead. Clips that are stretched, reversed or looped are rendered either way.",
            true => "Each clip is rendered with its Voice Chains, gain and fades to its own audio file, in a media folder beside the edit list. The edit list points at those files, so the other editor plays the processed sound. This can take a while. Track volume and pan stay behind.",
            false => "Fades, volume automation and effects stay behind: these formats do not carry them. Tick the box to bake them into the audio instead.",
        });
        if !is_start(&self.start) {
            f.para("Start time looks like 01:00:00:00.", DANGER);
        }
        if let Some(why) = self.blocked() {
            f.para(why, DANGER);
        }
        if let Some(why) = &self.failed {
            f.para(why, DANGER);
        }
        if let Some(share) = share {
            working(f, share, "Rendering and writing");
        }
        if let Some((files, warnings)) = &self.done {
            let s = if files.len() == 1 { "" } else { "s" };
            f.para(&format!("Wrote {} file{s}:", files.len()), TEXT);
            for p in files {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                f.para(&format!("\u{2022} {name}"), TEXT_DIM);
            }
            for w in warnings {
                f.para(w, DANGER);
            }
        }
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let shut = if self.done.is_some() {
            "Close"
        } else {
            "Cancel"
        };
        let ready = self.blocked().is_none() && is_start(&self.start);
        vec![
            foot(shut, "close"),
            foot("Choose Folder and Export...", "write")
                .main()
                .when(ready),
        ]
    }

    pub(crate) fn list(which: &str) -> Vec<(String, String)> {
        let row = |(n, name): (usize, &str)| (name.to_string(), format!("{which}:{n}"));
        match which {
            "kind" => KINDS.iter().map(|k| k.1).enumerate().map(row).collect(),
            "rate" => RATES.iter().map(|k| k.1).enumerate().map(row).collect(),
            _ => COLORS.iter().copied().enumerate().map(row).collect(),
        }
    }

    pub(crate) fn typed(&mut self, text: &str) {
        self.start = text.trim().to_string();
    }
}

impl View {
    pub(crate) fn edit_lists_command(&mut self, path: &str) -> bool {
        if path != PATH {
            return false;
        }
        if self.scene == crate::shell::Scene::Waveform {
            self.chosen = Some("Edit lists need a multitrack session.".into());
            return true;
        }
        if self.tracks.is_empty() {
            self.chosen = Some("The session has no tracks.".into());
            return true;
        }
        let kept = self.saved_value(KEPT);
        let said = |k: &str, or: &'static str| kept[k].as_str().unwrap_or(or).to_string();
        let place =
            |all: &[&str], want: &str, or: usize| all.iter().position(|x| *x == want).unwrap_or(or);
        let effects = self
            .tracks
            .iter()
            .any(|t| !t.chain.is_empty() || t.clips.iter().any(|c| !c.chain.is_empty()));
        self.close_modal();
        self.dialog = None;
        self.modal = Some(Modal::of(Kind::EditLists(EditLists {
            kind: place(&KINDS.map(|k| k.0), &said("kind", "edl"), 0),
            rate: place(&RATES.map(|k| k.0), &said("rate", "29.97"), 3),
            color: place(&COLORS, &said("color", "Blue"), 0),
            start: said("start", "00:00:00:00"),
            bake: effects,
            clips: self.tracks.iter().any(|t| !t.clips.is_empty()),
            markers: !self.master.markers.is_empty(),
            failed: None,
            done: None,
        })));
        true
    }

    fn edit_lists(&mut self) -> Option<&mut EditLists> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::EditLists(e)) => Some(e),
            _ => None,
        }
    }

    pub(crate) fn edit_lists_act(&mut self, what: &str, rest: &str) {
        let n = rest.parse::<usize>().unwrap_or(0);
        if what == "write" {
            self.want_edit_folder = true;
            return;
        }
        let Some(e) = self.edit_lists() else { return };
        match what {
            "kind" => e.kind = n.min(KINDS.len() - 1),
            "rate" => e.rate = n.min(RATES.len() - 1),
            "color" => e.color = n.min(COLORS.len() - 1),
            "bake" => e.bake = !e.bake,
            _ => return,
        }
        (e.done, e.failed) = (None, None);
    }

    /// Writes the edit lists into the folder that was picked, beside the window.
    pub fn write_edit_lists(&mut self, folder: &Path) {
        let s = self.session_on_disk(self.rate_now()).map(|mut s| {
            s.name.clone_from(&self.name);
            s
        });
        let Some(e) = self.edit_lists() else { return };
        (e.done, e.failed) = (None, None);
        let s = match s {
            Ok(s) => s,
            Err(why) => return e.failed = Some(why),
        };
        let kept = json!({
            "kind": KINDS[e.kind].0, "rate": RATES[e.rate].0, "start": e.start, "color": COLORS[e.color],
        });
        let mut ask = kept.clone();
        ask["start"] = json!(e.start.replace(';', ":"));
        ask["bake"] = json!(e.bake && !e.marks());
        let request = match serde_json::from_value(ask) {
            Ok(r) => r,
            Err(why) => return e.failed = Some(why.to_string()),
        };
        let folder = folder.to_path_buf();
        self.modal_work(move |told| {
            let step = |done: usize, all: usize| told.share(done as f32 / all.max(1) as f32);
            let out = write_edit_lists(&s, &folder, &request, &told.stop, step);
            Box::new(move |v| {
                let mut wrote = false;
                if let Some(e) = v.edit_lists() {
                    match out {
                        Ok(r) => {
                            e.done = Some((r.files, r.warnings));
                            wrote = true;
                        }
                        Err(why) => e.failed = Some(why),
                    }
                }
                if wrote {
                    v.save_value(KEPT, kept);
                }
            })
        });
    }
}
