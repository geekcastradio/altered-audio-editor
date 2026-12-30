// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The line at the foot of the window: the versions, what was done last, dropouts of the playback,
//! the session's format and the free space on its drive.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::Rect;

use crate::shell::{back_button, is_menu_path, r, View, P};
use crate::theme::*;
use crate::time_panel::size_text;

/// How often the drive is asked for its free space.
const AGAIN: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, Default)]
pub struct Status {
    /// Free bytes on the session's drive. A drive can be slow to answer, so it is asked on a
    /// thread of its own.
    pub free: Arc<Mutex<Option<u64>>>,
    /// When it was asked, and about which folder.
    asked: Option<(Instant, std::path::PathBuf)>,
    /// How often the sound broke up during this playback.
    pub dropouts: u64,
    /// What is said now, and since when: it goes after a while.
    said: Option<(String, Instant)>,
}

/// How long a message stays.
const STAYS: Duration = Duration::from_secs(6);

/// `48 kHz, 32-bit`.
fn format_text(rate: u32, depth: u32) -> String {
    let k = format!("{:.1}", f64::from(rate) / 1000.0);
    format!("{} kHz, {depth}-bit", k.trim_end_matches(".0"))
}

/// What a press or an edit is noted as, which the window shows by doing it.
const PLAIN: [&str; 14] = [
    "Record",
    "Recorded",
    "Play / Stop",
    "Play",
    "Pause",
    "Stop",
    "Cut",
    "Copy",
    "Paste",
    "Not saved",
    "No file picked",
    "No folder picked",
    "Settings saved",
    "Mixdown",
];

impl View {
    /// Whether the status line says `text`. The name of a command that was run, of a panel that was
    /// opened or of a step taken or taken back is no message.
    fn worth_saying(&self, text: &str) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        if self.says_opening() {
            return false;
        }
        let step = |l: &str| {
            let of = |s: &crate::undo_history::Row| s.label == l;
            self.history.snapshot().entries.iter().any(of)
        };
        !(is_menu_path(text)
            || PLAIN.contains(&text)
            || text.starts_with("Undo ")
            || text.starts_with("Redo ")
            || crate::panel_tabs::panel_named(text).is_some()
            || text == "Reset to Default Layout"
            || self.is_workspace(text)
            || step(text))
    }

    /// A workspace's name, said as one goes there.
    fn is_workspace(&self, text: &str) -> bool {
        let now = self.dock.workspace.as_str();
        now.strip_prefix("user:") == Some(text)
            || crate::docking::preset_by_id(now).is_some_and(|p| p.name == text)
    }

    /// The folder whose drive the free space is of: the session's, or Documents.
    fn free_folder(&self) -> Option<std::path::PathBuf> {
        let session = self.session_source.as_ref().filter(|_| !self.unsaved_new);
        let file = self.save_to.as_ref().or(session.map(|s| &s.0));
        let mut dir = match file {
            Some(f) => f.parent()?.to_path_buf(),
            None => dirs::document_dir().or_else(dirs::home_dir)?,
        };
        while !dir.is_dir() {
            if !dir.pop() {
                return None;
            }
        }
        Some(dir)
    }

    /// Once a frame. How long until the message in the status line goes, when there is one.
    pub fn message_tick(&mut self) -> Option<Duration> {
        let now = self.chosen.clone()?;
        match &self.status.said {
            Some((said, since)) if *said == now => {
                let left = STAYS.checked_sub(since.elapsed());
                if left.is_none() {
                    (self.chosen, self.status.said) = (None, None);
                }
                left
            }
            _ => {
                self.status.said = Some((now, Instant::now()));
                Some(STAYS)
            }
        }
    }

    pub(crate) fn status_tick(&mut self) {
        #[cfg(all(feature = "sound", not(test)))]
        if let Some(e) = self.engine.as_ref().filter(|_| self.playing) {
            self.status.dropouts = e.dropouts;
        }
        let due = |s: &Status| s.asked.as_ref().is_none_or(|a| a.0.elapsed() >= AGAIN);
        if !due(&self.status) {
            return;
        }
        let Some(dir) = self.free_folder() else {
            return;
        };
        self.status.asked = Some((Instant::now(), dir.clone()));
        #[cfg(feature = "window")]
        {
            let to = self.status.free.clone();
            std::thread::spawn(move || {
                let free = fs4::available_space(&dir).ok();
                if let Ok(mut kept) = to.lock() {
                    *kept = free;
                }
            });
        }
    }
}

pub(crate) fn draw(p: &P, rect: Rect, view: &View) {
    p.hline(rect.min.y, rect.min.x, rect.max.x, BORDER);
    p.rect(
        r(rect.min.x, rect.min.y + 1.0, rect.max.x, rect.max.y),
        SURFACE_2,
    );
    let y = rect.min.y + 11.0;
    let (small, dim) = (FONT_SIZE_SMALL, TEXT_DIM);
    let core = concat!("Core ", env!("AAE_VERSION"));
    let end = rect.min.x + 8.0 + p.text(rect.min.x + 8.0, y, core, small, dim);
    let end = end + 14.0 + p.text(end + 14.0, y, "Session format v1", small, dim);
    // From the right: free space, the session's format, dropouts.
    let mut x = back_button(rect).min.x - 14.0;
    let mut put = |text: &str, ink: egui::Color32| {
        p.text_right(x, y, text, small, ink);
        x -= p.width(text, small) + 14.0;
    };
    if let Some(free) = view.status.free.lock().ok().and_then(|f| *f) {
        put(&format!("{} free", size_text(free)), dim);
    }
    if view.has_session() {
        put(&format_text(view.session_rate, view.session_depth()), dim);
    }
    if view.status.dropouts > 0 {
        put(&format!("Dropouts: {}", view.status.dropouts), DANGER);
    }
    // What there is to say, for a while. It never runs into what is right of it. The name of a menu
    // item that was picked is no message.
    #[cfg(all(feature = "media", not(test)))]
    let end = view.draw_reading(p, end, y, x);
    if let Some(said) = view.chosen.as_deref().filter(|c| view.worth_saying(c)) {
        let b = r(end + 14.0, rect.min.y, x.max(end + 14.0), rect.max.y);
        let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(b));
        P { p: &inside }.text(b.min.x, y, said, small, dim);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_format_leaves_out_a_zero_after_the_point() {
        assert_eq!(super::format_text(48_000, 32), "48 kHz, 32-bit");
        assert_eq!(super::format_text(44_100, 24), "44.1 kHz, 24-bit");
    }
}
