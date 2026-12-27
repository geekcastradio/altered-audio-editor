// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Takes panel: several recordings of one passage stacked on a track, one of them playing. The
//! rules are the app's own (`takes.rs`), and what they decide is done by its session operations.

use crate::form::{Face, Form};
use crate::multitrack::DemoClip;
use crate::shell::{r, Scene, View};
use crate::theme::*;

/// A set of takes as the panel shows it.
pub struct Set {
    pub id: String,
    pub track: usize,
    pub start: f32,
    pub end: f32,
    /// Each take's number and how much of the passage plays from it, 0 to 1.
    pub lanes: Vec<(u32, f32)>,
}

impl View {
    pub fn take_sets(&self) -> Vec<Set> {
        let mut out: Vec<Set> = Vec::new();
        for (i, t) in self.tracks.iter().enumerate() {
            let mut sets: Vec<(&str, Vec<&DemoClip>)> = Vec::new();
            for c in &t.clips {
                let Some(k) = &c.take else { continue };
                match sets.iter_mut().find(|s| s.0 == k.set) {
                    Some(s) => s.1.push(c),
                    None => sets.push((&k.set, vec![c])),
                }
            }
            for (id, clips) in sets {
                let start = clips.iter().map(|c| c.start).fold(f32::MAX, f32::min);
                let end = clips.iter().map(|c| c.start + c.length).fold(0.0, f32::max);
                let mut numbers: Vec<u32> = clips
                    .iter()
                    .filter_map(|c| c.take.as_ref().map(|k| k.number))
                    .collect();
                numbers.sort_unstable();
                numbers.dedup();
                let share = |n: u32| {
                    let on: f32 = clips
                        .iter()
                        .filter(|c| c.take.as_ref().is_some_and(|k| k.active && k.number == n))
                        .map(|c| c.length)
                        .sum();
                    (on / (end - start).max(0.001)).min(1.0)
                };
                out.push(Set {
                    id: id.to_string(),
                    track: i,
                    start,
                    end,
                    lanes: numbers.iter().map(|n| (*n, share(*n))).collect(),
                });
            }
        }
        out.sort_by(|a, b| a.start.total_cmp(&b.start));
        out
    }

    /// Whether two or more of the selected clips on one track can become takes.
    fn can_make_takes(&self) -> bool {
        let free: Vec<usize> = self
            .chosen_clips()
            .into_iter()
            .filter(|(i, j)| {
                let c = &self.tracks[*i].clips[*j];
                c.take.is_none() && !c.locked
            })
            .map(|c| c.0)
            .collect();
        free.iter()
            .any(|t| free.iter().filter(|o| *o == t).count() > 1)
    }

    pub(crate) fn takes_form(&self, f: &mut Form) {
        if !self.prefs.take_lanes {
            f.empty("Take lanes are off. Turn them on in Settings > Multitrack. Sessions with takes still play the chosen takes.");
            return;
        }
        let line = f.toolbar();
        let b = r(
            line.min.x,
            line.min.y,
            line.max.x.min(line.min.x + 174.0),
            line.max.y,
        );
        f.button(
            b,
            "Make Takes from Selected Clips",
            self.can_make_takes(),
            "make",
        );
        let sets = self.take_sets();
        if sets.is_empty() {
            f.gap(8.0);
            f.empty("No takes yet. Stack two or more clips over the same passage on one track, select them, then choose Make Takes from Selected Clips.");
            return;
        }
        let (says, wide) = match self.mt_selection {
            Some(_) => ("Use over selection", 104.0),
            None => ("Use", 34.0),
        };
        let (x0, x1) = (f.body.min.x - 8.0, f.body.max.x + 8.0);
        for s in sets {
            f.gap(6.0);
            let part = |f: &Form, a: f32, b: f32, h: f32| r(a, f.y, b, f.y + h);
            let name = &self.tracks[s.track].name;
            let b = part(f, x0 + 6.0, x1 - 60.0, 20.0);
            f.text(b, name, FONT_SIZE, TEXT, Face::Strong);
            let after = x0 + 14.0 + crate::form::measure(name, FONT_SIZE, true);
            let when = format!("{:.1} s to {:.1} s", s.start, s.end);
            let b = part(f, after, x1 - 68.0, 20.0);
            f.line(b, &when, FONT_SIZE_SMALL, TEXT_FAINT);
            let b = part(f, x1 - 57.0, x1 - 6.0, 20.0);
            f.button(b, "Flatten", true, &format!("flatten:{}", s.id));
            f.gap(24.0);
            for (n, share) in s.lanes {
                f.gap(2.0);
                let b = part(f, x0 + 6.0, x0 + 66.0, 20.0);
                f.text(b, &format!("Take {n}"), FONT_SIZE, TEXT, Face::Plain);
                let del = x1 - 6.0 - 49.0;
                let on = del - 6.0 - wide;
                let b = part(f, x0 + 72.0, (on - 6.0).max(x0 + 112.0), 8.0);
                f.bar(b.translate(egui::vec2(0.0, 6.0)), share);
                let b = part(f, on, on + wide, 20.0);
                f.button(b, says, true, &format!("use:{n}:{}", s.id));
                let b = part(f, del, x1 - 6.0, 20.0);
                f.button(b, "Delete", true, &format!("delete:{n}:{}", s.id));
                f.gap(22.0);
            }
            f.gap(6.0);
            f.fill(r(x0, f.y, x1, f.y + 1.0), BORDER);
            f.gap(1.0);
        }
    }

    pub(crate) fn takes_act(&mut self, what: &str, rest: &str) {
        let (n, set) = rest.split_once(':').unwrap_or(("0", rest));
        let n: u32 = n.parse().unwrap_or(0);
        match what {
            "make" => self.make_takes(),
            "flatten" => self.flatten_takes(&[rest.to_string()]),
            "use" => self.use_take(set, n),
            _ => self.delete_take(set, n),
        }
    }

    /// The menu's two rows for takes. False when `path` is neither.
    pub(crate) fn takes_command(&mut self, path: &str) -> bool {
        let name = path
            .strip_prefix("Clip > ")
            .or_else(|| path.strip_prefix("clip > "));
        match name {
            Some("Make Takes from Selected Clips" | "Flatten Takes") if !self.prefs.take_lanes => {
                self.chosen = Some("Take lanes are off in Settings > Multitrack.".into());
            }
            Some("Make Takes from Selected Clips") => {
                self.make_takes();
                self.show_panel("takes");
            }
            Some("Flatten Takes") => {
                let mut sets: Vec<String> = self
                    .chosen_clips()
                    .into_iter()
                    .filter_map(|(i, j)| Some(self.tracks[i].clips[j].take.as_ref()?.set.clone()))
                    .collect();
                sets.sort();
                sets.dedup();
                if sets.is_empty() {
                    self.chosen = Some("Select a clip that is one of a set of takes first.".into());
                } else {
                    self.flatten_takes(&sets);
                }
            }
            _ => return false,
        }
        self.scene == Scene::Multitrack
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    fn make_takes(&mut self) {
        let picked = self.chosen_clips();
        self.run_ops_said(
            "Make Takes",
            "Select two or more clips on one track that are not locked and not takes yet.",
            |s, doc| {
                let ids: Vec<String> = picked.iter().filter_map(|c| View::clip_id(s, *c)).collect();
                let op = crate::takes::make_takes_ops(doc, &ids, &mut || {
                    crate::session::model::new_id().to_string()
                });
                Ok(op.into_iter().collect())
            },
        );
    }

    fn use_take(&mut self, set: &str, number: u32) {
        let Some(shown) = self.take_sets().into_iter().find(|s| s.id == set) else {
            return;
        };
        let (a, b) = self.mt_selection.unwrap_or((shown.start, shown.end));
        let whole = self.mt_selection.is_none();
        self.run_ops_said(
            "Use Take",
            "That take has no audio in the selected stretch.",
            |s, doc| {
                let rate = f64::from(s.sample_rate);
                // The whole passage is taken from the session itself, to the sample.
                let sets = crate::takes::take_sets(doc);
                let own = sets.iter().find(|x| x["set"] == set).filter(|_| whole);
                let at = |v: f32, key: &str| {
                    own.and_then(|o| o[key].as_f64())
                        .unwrap_or((f64::from(v) * rate).round())
                };
                crate::takes::pick_range_ops(
                    doc,
                    set,
                    f64::from(number),
                    at(a, "start"),
                    at(b, "end"),
                    &mut || crate::session::model::new_id().to_string(),
                )
                .map_err(|_| "A take in that stretch is locked. Unlock it first.".to_string())
            },
        );
    }

    fn flatten_takes(&mut self, sets: &[String]) {
        self.run_ops_said("Flatten Takes", "There are no takes there.", |_, doc| {
            Ok(sets
                .iter()
                .flat_map(|s| crate::takes::flatten_ops(doc, s))
                .collect())
        });
    }

    fn delete_take(&mut self, set: &str, number: u32) {
        let done = self.run_ops_said("Delete Take", "There is no such take.", |_, doc| {
            Ok(crate::takes::delete_take_ops(doc, set, f64::from(number)))
        });
        let silent = self
            .take_sets()
            .iter()
            .any(|s| s.id == set && s.lanes.iter().map(|l| l.1).sum::<f32>() < 0.999);
        if done && silent {
            self.chosen = Some("Part of that stretch now has no take playing, so it is silent. Undo brings the take back.".into());
        }
    }
}

#[cfg(not(all(feature = "media", not(test))))]
impl View {
    fn make_takes(&mut self) {}
    fn use_take(&mut self, _: &str, _: u32) {}
    fn flatten_takes(&mut self, _: &[String]) {}
    fn delete_take(&mut self, _: &str, _: u32) {}
}
