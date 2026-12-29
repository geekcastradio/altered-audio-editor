// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Multitrack > Find Music: lists where the tracks have music in them, also under somebody
//! talking, to listen to one by one. Nothing is changed until the user picks some and says what to
//! do with them. The finding is `dsp/find_music.rs`.

use std::collections::BTreeSet;

use crate::dsp::find_music::Sense;
use crate::form::{Face, Form};
use crate::modal::{foot, working, Foot, Kind};
use crate::multitrack::{DemoMarker, DemoTrack, MarkKind};
use crate::shell::View;
use crate::theme::*;

const SENSES: [(&str, Sense); 3] = [
    ("Only what is plain", Sense::Careful),
    ("Normal", Sense::Normal),
    ("Quiet music too (more mistakes)", Sense::Thorough),
];

/// One stretch in the list. Times in seconds in the session.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Where the track was, and its name.
    pub track: usize,
    pub name: String,
    pub start: f32,
    pub end: f32,
    pub strength: f32,
}

pub struct FindMusic {
    /// Where each track is in the session, and its name.
    tracks: Vec<(usize, String)>,
    off: BTreeSet<usize>,
    sense: usize,
    rows: Option<Vec<Row>>,
    ticked: BTreeSet<usize>,
    said: String,
}

fn clock(s: f32) -> String {
    let s = s.max(0.0).round() as u32;
    match s / 3600 {
        0 => format!("{}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

fn sure(strength: f32) -> &'static str {
    match strength {
        s if s >= 2.3 => "clear",
        s if s >= 1.8 => "likely",
        _ => "maybe",
    }
}

fn stretches(n: usize) -> String {
    format!("{n} stretch{}", if n == 1 { "" } else { "es" })
}

impl FindMusic {
    pub fn of(tracks: Vec<(usize, String)>) -> Self {
        Self {
            tracks,
            off: BTreeSet::new(),
            sense: 1,
            rows: None,
            ticked: BTreeSet::new(),
            said: String::new(),
        }
    }

    pub(crate) fn body(&self, share: Option<f32>, f: &mut Form) {
        f.para("Looks for music on each track, also behind somebody talking. It listens for held notes and a steady beat, on this computer, with no internet. It can miss quiet music and it can be wrong, so play each one before you use it.", TEXT_DIM);
        let free = share.is_none();
        for (n, t) in self.tracks.iter().enumerate() {
            let b = f.at(0.0, f.width(), 22.0);
            let act = if free {
                format!("track:{n}")
            } else {
                "none".into()
            };
            f.tick(b, !self.off.contains(&n), &t.1, &act);
            f.y += 22.0;
        }
        f.y += 8.0;
        let b = f.row("Find", 60.0);
        f.pick(b, SENSES[self.sense].0, free, "list:sense");
        if let Some(share) = share {
            return working(f, share, "Listening");
        }
        if !self.said.is_empty() {
            f.advice(&self.said);
        }
        let Some(rows) = &self.rows else { return };
        if rows.is_empty() {
            return f.advice("No music found. If you can hear some, try Quiet music too.");
        }
        let all = rows.len() == self.ticked.len();
        let b = f.at(0.0, 220.0, 24.0);
        f.tick(b, all, &format!("All ({})", stretches(rows.len())), "every");
        f.y += 26.0;
        for (n, row) in rows.iter().enumerate() {
            let wide = f.width();
            let line = f.at(0.0, wide - 70.0, 24.0);
            f.press(line, &format!("one:{n}"));
            let times = format!("{} to {}", clock(row.start), clock(row.end));
            let b = f.at(0.0, 190.0, 24.0);
            f.tick(b, self.ticked.contains(&n), &times, &format!("one:{n}"));
            let b = f.at(196.0, wide - 340.0, 24.0);
            f.text(b, &row.name, FONT_SIZE, TEXT_DIM, Face::Plain);
            let b = f.at(wide - 138.0, 60.0, 24.0);
            f.text(b, sure(row.strength), FONT_SIZE, TEXT_FAINT, Face::Plain);
            let b = f.at(wide - 60.0, 60.0, 22.0);
            f.button(b, "Play", true, &format!("play:{n}"));
            f.y += 26.0;
        }
        f.y += 8.0;
        f.fine("Mark adds a marker over each. Mute cuts the clips there and mutes the pieces, voice and all. Remove Music cuts them and opens that window with the pieces selected. Each is one undo step.");
    }

    pub(crate) fn feet(&self) -> Vec<Foot> {
        let n = self.ticked.len();
        let again = if self.rows.is_some() {
            "Search Again"
        } else {
            "Search"
        };
        let first = foot(again, "run").when(self.off.len() < self.tracks.len());
        if self.rows.is_none() {
            return vec![foot("Close", "close"), first.main()];
        }
        vec![
            first,
            foot("Mark", "mark").when(n > 0),
            foot("Mute", "mute").when(n > 0),
            foot("Remove Music...", "remove").when(n > 0),
            foot("Close", "close").main(),
        ]
    }

    pub(crate) fn list(which: &str) -> Vec<(String, String)> {
        match which {
            "sense" => (0..SENSES.len())
                .map(|n| (SENSES[n].0.to_string(), format!("sense:{n}")))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn picked(&self) -> Vec<Row> {
        let rows = self.rows.iter().flatten().enumerate();
        rows.filter(|(n, _)| self.ticked.contains(n))
            .map(|(_, r)| r.clone())
            .collect()
    }
}

/// Cuts track `at`'s clips at both ends of `span`. Gives the numbers of the clips inside it. Locked
/// clips stay whole and are left out.
fn cut_out(track: &mut DemoTrack, span: (f32, f32)) -> Vec<usize> {
    for at in [span.0, span.1] {
        let cut = track
            .clips
            .iter()
            .position(|c| !c.locked && crate::edits::can_split(c, at));
        if let Some(n) = cut {
            let (a, b) = crate::edits::split(&track.clips[n], at);
            track.clips[n] = a;
            track.clips.insert(n + 1, b);
        }
    }
    let inside = |c: &crate::multitrack::DemoClip| {
        !c.locked && c.start >= span.0 - 0.02 && c.start + c.length <= span.1 + 0.02
    };
    let all = track.clips.iter().enumerate();
    all.filter(|(_, c)| inside(c)).map(|(n, _)| n).collect()
}

impl View {
    fn music_now(&mut self) -> Option<&mut FindMusic> {
        match self.modal.as_mut().map(|m| &mut m.kind) {
            Some(Kind::Music(m)) => Some(m),
            _ => None,
        }
    }

    pub(crate) fn music_act(&mut self, what: &str, rest: &str) {
        let n: usize = rest.parse().unwrap_or(0);
        let Some(m) = self.music_now() else { return };
        let flip = |set: &mut BTreeSet<usize>| {
            if !set.remove(&n) {
                set.insert(n);
            }
        };
        match what {
            "track" => flip(&mut m.off),
            "sense" => m.sense = n.min(SENSES.len() - 1),
            "one" => flip(&mut m.ticked),
            "every" => {
                let all = m.rows.as_ref().map_or(0, Vec::len);
                m.ticked = if m.ticked.len() == all {
                    BTreeSet::new()
                } else {
                    (0..all).collect()
                };
            }
            "play" => {
                let row = m.rows.as_ref().and_then(|r| r.get(n)).cloned();
                if let Some(row) = row {
                    self.play_from(row.start);
                }
            }
            "run" => self.look_for_music(),
            "mark" => self.mark_music(),
            "mute" => {
                self.take_music("Mute Music", |c| c.muted = true);
            }
            "remove" => {
                if self.take_music("Cut Out Music", |_| {}) {
                    self.split_command("Clip > Remove Music...");
                }
            }
            _ => {}
        }
    }

    fn play_from(&mut self, at: f32) {
        if self.playing {
            self.press(crate::shell::Transport::Play);
        }
        self.playhead = at;
        self.press(crate::shell::Transport::Play);
    }

    fn look_for_music(&mut self) {
        let s = match self.session_on_disk(self.rate_now()) {
            Ok(s) => s,
            Err(e) => {
                if let Some(m) = self.music_now() {
                    m.said = e;
                }
                return;
            }
        };
        let Some(m) = self.music_now() else { return };
        m.said.clear();
        m.rows = None;
        m.ticked.clear();
        let on = m.tracks.iter().enumerate();
        let ids: Vec<_> = on
            .filter(|(n, _)| !m.off.contains(n))
            .filter_map(|(_, t)| s.tracks.get(t.0).map(|own| (own.id, t.0, t.1.clone())))
            .collect();
        let sense = SENSES[m.sense].1;
        self.modal_work(move |told| {
            let just: Vec<_> = ids.iter().map(|i| i.0).collect();
            let out = crate::mic_tools::find_music(&s, &just, sense, |v| {
                told.share(v);
                !told.stopped()
            });
            let stopped = told.stopped();
            Box::new(move |v: &mut View| {
                let Some(m) = v.music_now().filter(|_| !stopped) else {
                    return;
                };
                match out {
                    Ok(found) => {
                        let rows = found.into_iter().filter_map(|(id, f)| {
                            let (_, track, name) = ids.iter().find(|i| i.0 == id)?;
                            Some(Row {
                                track: *track,
                                name: name.clone(),
                                start: f.start as f32,
                                end: f.end as f32,
                                strength: f.strength,
                            })
                        });
                        m.rows = Some(rows.collect());
                    }
                    Err(e) => m.said = e,
                }
            })
        });
    }

    fn mark_music(&mut self) {
        let Some(rows) = self.music_now().map(|m| m.picked()) else {
            return;
        };
        let mut after = self.master.markers.clone();
        let many = self.tracks.len() > 1;
        for r in &rows {
            self.marker_serial += 1;
            let name = match many {
                true => format!("Music, {}", r.name),
                false => "Music".to_string(),
            };
            after.push(DemoMarker {
                id: format!("new-{}", self.marker_serial),
                name,
                kind: MarkKind::Cue,
                position: r.start,
                duration: r.end - r.start,
                ..Default::default()
            });
        }
        after.sort_by(|a, b| a.position.total_cmp(&b.position));
        self.change_markers("Mark Music", after);
        if let Some(m) = self.music_now() {
            m.said = format!("Marked {}.", stretches(rows.len()));
        }
    }

    /// Cuts the picked stretches out of their clips, does `each` to the pieces and selects them.
    /// False when there was nothing to cut.
    fn take_music(
        &mut self,
        label: &'static str,
        each: impl Fn(&mut crate::multitrack::DemoClip),
    ) -> bool {
        let Some(rows) = self.music_now().map(|m| m.picked()) else {
            return false;
        };
        let mut tracks = self.tracks.clone();
        let mut spans: Vec<(usize, (f32, f32))> = Vec::new();
        for r in &rows {
            // The window is in the way of other edits, but undo keys may have moved the tracks.
            if let Some(t) = tracks.get_mut(r.track).filter(|t| t.name == r.name) {
                cut_out(t, (r.start, r.end));
                spans.push((r.track, (r.start, r.end)));
            }
        }
        // Counted once every cut is made, since each one moves the numbers after it.
        let mut pieces = Vec::new();
        for (t, span) in spans {
            pieces.extend(cut_out(&mut tracks[t], span).into_iter().map(|n| (t, n)));
        }
        if pieces.is_empty() {
            if let Some(m) = self.music_now() {
                m.said = "Nothing to cut there: the clips are locked or gone.".into();
            }
            return false;
        }
        for (t, n) in &pieces {
            each(&mut tracks[*t].clips[*n]);
        }
        self.replace_tracks(label, tracks);
        self.choose_clips(&pieces);
        if let Some(m) = self.music_now() {
            m.said = format!(
                "Done with {}. One undo takes it back.",
                stretches(rows.len())
            );
            m.ticked.clear();
        }
        true
    }
}
