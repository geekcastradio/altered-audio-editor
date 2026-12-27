// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The window with nothing open. As in the web interface there is always a session: the program
//! starts with a blank one of six tracks, and until it is used the editor covers its lanes with
//! "Nothing open" and four buttons. It is never saved, offered for saving, or listed.

use egui::{vec2, Pos2, Rect};

use crate::shell::{layout, Scene, View, P};
use crate::theme::*;

const TITLE: &str = "Nothing open";
const SUB: &str = "Open a session or an audio file, or start a new session.";
const BUTTONS: [(&str, &str); 4] = [
    ("New Session...", "File > New Session..."),
    ("Open...", "File > Open..."),
    ("Import Files...", "File > Import > Files..."),
    ("Use an Empty Session", ""),
];
const GAP: f32 = 8.0;

/// What the cover lies over: everything under the ruler, down to the transport.
fn cover(editor: Rect) -> Rect {
    crate::shell::r(
        editor.min.x,
        editor.min.y + 95.0,
        editor.max.x,
        editor.max.y - crate::transport_bar::high(editor.width()),
    )
}

fn buttons(editor: Rect) -> Vec<(Rect, &'static str, &'static str)> {
    let area = cover(editor);
    let wide = |t: &str| (crate::form::measure(t, FONT_SIZE, false) + 18.0).round();
    let all: f32 = BUTTONS.iter().map(|b| wide(b.0)).sum::<f32>() + GAP * 3.0;
    let mut x = (area.center().x - all / 2.0).round();
    let y = (area.center().y + 18.0).round();
    let mut out = Vec::new();
    for (name, path) in BUTTONS {
        let b = Rect::from_min_size(Pos2::new(x, y), vec2(wide(name), 25.0));
        x = b.max.x + GAP;
        out.push((b, name, path));
    }
    out
}

impl View {
    /// The blank session the program starts with is in front and nobody has used it yet.
    pub(crate) fn starting(&self) -> bool {
        !self.start_away
            && matches!(self.scene, Scene::Multitrack | Scene::Mixer)
            && self.untouched()
    }

    /// Whether the start's blank session is still the one that is open, whatever is in front.
    pub(crate) fn untouched(&self) -> bool {
        self.start
            && self.unsaved_new
            && !self.session_dirty()
            && self.master.video.is_none()
            && self.tracks.iter().all(|t| t.clips.is_empty())
    }

    /// Whether the cover lies over `at`: the lanes under it take no press, right press or tip.
    pub(crate) fn covered(&self, at: Pos2) -> bool {
        let (w, h) = self.size;
        self.starting()
            && self.scene == Scene::Multitrack
            && cover(layout(w, h).editor).contains(at)
    }

    pub(crate) fn draw_start(&self, p: &P, editor: Rect, pointer: Option<Pos2>) {
        if !self.starting() || self.scene != Scene::Multitrack {
            return;
        }
        let area = cover(editor);
        p.rect(area, SURFACE_0);
        let (x, y) = (area.center().x.round(), area.center().y.round());
        p.strong_center(x, y - 32.0, TITLE, 16.0, TEXT);
        p.text_center(x, y - 2.0, SUB, FONT_SIZE, TEXT_DIM);
        for (b, name, _) in buttons(editor) {
            let over = pointer.is_some_and(|at| b.contains(at));
            p.p.rect_filled(b, 3.0, if over { SURFACE_3 } else { SURFACE_2 });
            p.outline_round(b, BORDER_STRONG, 3.0);
            p.text_center(b.center().x, b.center().y, name, FONT_SIZE, TEXT);
        }
    }

    /// A press on the cover. True when it was on it.
    pub(crate) fn start_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let editor = layout(w, h).editor;
        if !self.starting() || self.scene != Scene::Multitrack || !cover(editor).contains(at) {
            return false;
        }
        let hit = buttons(editor).into_iter().find(|b| b.0.contains(at));
        if let Some((_, name, path)) = hit {
            // As in the web interface, asking for a new session puts the empty one up already.
            if path.is_empty() || name.starts_with("New") {
                self.start_away = true;
            }
            if !path.is_empty() {
                self.choose(path, w, h);
            }
        }
        true
    }

    /// Recording or going to the Waveform editor with no file there asks for a new one first.
    /// True when it was asked.
    pub(crate) fn asks_for_a_file(&mut self) -> bool {
        let none = match self.scene {
            Scene::Waveform => !self.wave_is_open(),
            Scene::Empty => true,
            _ => self.starting(),
        };
        if none && !self.recording {
            let (w, h) = self.size;
            self.choose("File > New Audio File...", w, h);
            self.record_after_new = true;
        }
        none && !self.recording
    }
}

#[cfg(all(feature = "media", not(test)))]
impl View {
    /// Puts the blank session in the window: at the start, and when the last one was closed.
    pub fn begin_blank(&mut self) {
        let made = (|| {
            let session = crate::session_start::fresh_session("Untitled Session".into(), 48_000);
            let dir = std::env::temp_dir().join(format!("aae-new-{}", std::process::id()));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let path = dir.join(format!("{}.altaudio", session.id));
            crate::session::file::save(&session, &path, &[]).map_err(|e| e.to_string())?;
            let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            Ok::<_, String>((crate::model::load(&path)?, path, text))
        })();
        let (s, path, text) = match made {
            Ok(m) => m,
            Err(e) => {
                self.chosen = Some(format!("Could not start an empty session: {e}"));
                return;
            }
        };
        self.session_source = Some((path, text));
        self.name = s.name;
        self.session_rate = s.rate;
        self.selected_track = None;
        self.tracks = s.tracks;
        self.master = s.master;
        self.unsaved_new = true;
        (self.start, self.start_away) = (true, false);
        self.set_scene(Scene::Multitrack);
        self.history.clear(None);
    }
}
