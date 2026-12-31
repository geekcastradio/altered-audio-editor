// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! What the thing under the pointer is for, in a small box once the pointer has rested on it. Most
//! buttons are only a picture, so this is how a person finds out. The words are the web page's.

use std::time::{Duration, Instant};

use egui::{vec2, Color32, Pos2, Rect};

use crate::multitrack::Hit;
use crate::shell::{files_tool_at, layout, strip_hit, tool_enabled, Scene, StripHit, View, P};
use crate::theme::*;

/// How long the pointer rests before the box shows.
const REST: Duration = Duration::from_millis(600);
/// The pointer moving less than this is still resting.
const STILL: f32 = 3.0;
const WIDEST: f32 = 300.0;
const SIZE: f32 = 11.0;
const HIGH: f32 = 15.0;

/// Where the pointer has been resting since when.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rest {
    at: Option<(Pos2, Instant)>,
    /// A press puts the box away until the pointer moves on.
    pressed: bool,
}

const MODE: &str = "Automation: Off ignores the lanes, Read plays them, and Write, Latch and Touch record the moves you make while playing.";
const MONO: &str = "Mono: folds left and right into one centered signal, after the effects and before the fader and pan. Part of the mix, so exports hear it too.";
const CHECK: &str = "Mono check: hear the whole mix folded to mono, to check how it holds up. Listening only: exports are not changed (to write a mono file, pick Mono in Export).";
const FADER: &str =
    "Volume. Drag, or use the mouse wheel. Shift for fine steps. Double-click for 0 dB.";
const SEND: [&str; 5] = [
    "Turn this send on or off",
    "The bus this send goes to",
    "Pre: taken before the fader. Post: taken after it",
    "Remove send",
    "Send level. Drag sideways, Shift for fine steps, double-click for 0 dB.",
];

/// The tools of the strip: name, what it is for, its row in the menus.
const TOOLS: [(&str, &str, &str); 10] = [
    (
        "Spectrum",
        "Show frequencies over time under the waveform",
        "Show Spectrum",
    ),
    (
        "Pitch",
        "Draw the voice's pitch over the spectrum",
        "Show Pitch",
    ),
    (
        "Move",
        "Select and drag clips; drag empty space to select time",
        "Move",
    ),
    (
        "Razor",
        "Click a clip to split it there; Shift splits every track",
        "Razor",
    ),
    (
        "Slip",
        "Drag inside a clip to move its audio without moving the clip",
        "Slip",
    ),
    (
        "Time Selection",
        "Drag anywhere, even over clips, to select time",
        "Time Selection",
    ),
    (
        "Box Select",
        "Drag a box on the spectrum to select an area of time and frequency",
        "Box Select (Spectrum)",
    ),
    (
        "Lasso Select",
        "Draw around a sound on the spectrum to select it",
        "Lasso Select (Spectrum)",
    ),
    (
        "Brush Select",
        "Paint over a sound on the spectrum to select it; Shift adds to the selection",
        "Brush Select (Spectrum)",
    ),
    (
        "Spot Repair",
        "Paint over a short sound (click, cough, chirp) to fill it from the audio around it",
        "Spot Repair (Spectrum)",
    ),
];
const FILES: [(&str, &str); 5] = [
    ("New Session", "New Session..."),
    ("New Audio File", "New Audio File..."),
    ("Import Files", "Import Files..."),
    ("Import Folder", "Import Folder..."),
    ("Remove from Session", ""),
];
/// What each part of the panels is for, by the panel and the start of what it asks for.
const PARTS: &[(&str, &str, &str)] = &[
    ("voice-chain", "presets:", "Presets by group, with your favorites first"),
    ("voice-chain", "star:", "Keep this preset under Favorites, or take it out"),
    ("voice-chain", "save:", "Save this chain as a preset"),
    ("voice-chain", "delete:", "Delete a saved preset"),
    ("voice-chain", "power:", "Turn every effect of the chain on or off"),
    ("voice-chain", "io:", "Show or hide the Input, Output and Mix controls"),
    ("voice-chain", "on:", "Turn this effect on or off"),
    ("voice-chain", "slot:", "Double-click to open its settings. Drag to another slot to move it, or onto a track's header to copy it."),
    ("voice-chain", "menu:", "Effect menu"),
    ("voice-chain", "knob:mix", "How much of the effected sound you hear. Double-click for 100 %."),
    ("voice-chain", "knob:", "Drag to turn (Ctrl for fine, Shift for coarse). Double-click for 0 dB."),
    ("voice-chain", "apply:", "Write the chain into the file, over the selection or all of it"),
    ("voice-chain", "clear:", "Take every effect out of the chain"),
    ("quickpass", "save:", "Save the current settings as a preset"),
    ("quickpass", "forget:", "Delete the picked preset"),
    ("quickpass", "levels:", "Measure the clips and set the levels to suit them."),
    ("quickpass", "cancel:", "Stop the scan. Nothing changes."),
    ("quickpass", "list:qp-tracks", "Pick the tracks to scan. Locked clips are always left alone."),
    ("quickpass", "ripple:", "Leaving the gap open keeps every track in step. Closing it moves later clips left."),
    ("batch-convert", "add-files:", "Add Files"),
    ("batch-convert", "add-folder:", "Add Folder"),
    ("batch-convert", "add-listed:", "Add the files picked in the Files panel"),
    ("batch-convert", "remove:", "Remove from list"),
    ("batch-convert", "clear:", "Clear finished"),
    ("batch-convert", "steps:", "Show or hide the steps this chain runs"),
    ("batch-convert", "output:", "Naming, where files go, format and tags"),
    ("batch-convert", "list:bc-chains", "A chain is the steps saved under a name: the Voice Chain preset, trim, loudness, peak and fades"),
    ("batch-convert", "list:bc-process", "A Voice Chain preset run on every file before it is saved"),
    ("batch-convert", "with-format:", "Also remember the output format"),
    ("drive-manager", "drive:back", "Back"),
    ("drive-manager", "drive:forward", "Forward"),
    ("drive-manager", "drive:up", "Up one folder (Backspace)"),
    ("drive-manager", "drive:refresh", "Refresh"),
    ("drive-manager", "drive:audio", "Hide files that are not audio"),
    ("drive-manager", "drive:autoplay", "Play each audio file when selected"),
    ("drive-manager", "drive:seek", "Click to preview from here"),
    ("drive-manager", "drive:play", "Play the selected file"),
    ("drive-manager", "drive:stop", "Stop"),
    ("libraries", "lib:libraries", "Switch library"),
    ("libraries", "lib:menu", "Library menu"),
    ("libraries", "lib:bin-new", "New bin"),
    ("libraries", "lib:art", "The library's picture and color. A picture can be dropped here"),
    ("libraries", "lib:filter-menu", "Filter"),
    ("libraries", "lib:group-menu", "Group by"),
    ("libraries", "lib:sort-menu", "Sort by"),
    ("libraries", "lib:tiles", "Show as tiles or as a list"),
    ("libraries", "lib:details", "Show or hide the details under the list"),
    ("libraries", "lib:play:", "Play or stop"),
    ("markers", "add:range", "Needs a time selection"),
    ("markers", "delete:all", "Delete every marker. Undo brings them back."),
    ("markers", "delete:picked", "Delete the picked markers. Click a row to pick one; Ctrl+click adds, Shift+click picks a run."),
    ("markers", "delete:one:", "Delete marker"),
    ("markers", "list:colour:", "Pick a color for this marker"),
    ("markers", "edge:", "Drag to resize"),
    ("video", "number:starts", "Where the video begins on the session's timeline, in seconds. 0 puts the first picture at the start of the session."),
    ("video", "video:full", "Fill the screen with the picture. Escape goes back."),
    ("video", "video:details", "The file, how its pictures are made, and the decoder"),
    ("video", "video:picture", "Double click to fill the screen"),
    ("video", "video:large", "Show the picture in a window of its own, to size or move to another screen"),
    ("properties", "type:", "Single voice suits speech and a lead vocal. Several notes suits music and chords. With Varispeed the pitch follows the speed, like tape."),
    ("properties", "list:type", "Single voice suits speech and a lead vocal. Several notes suits music and chords. With Varispeed the pitch follows the speed, like tape."),
    ("properties", "fit:", "Stretch the clip to the time selection and move it there"),
    ("properties", "number:window", "Length of each analysis frame. Longer suits music, shorter a single voice."),
    ("properties", "number:transients", "How readily a sharp attack starts a new frame. Stored for files from other editors."),
    ("playlist", "each", "Write each range as its own file, numbered in playlist order"),
    ("playlist", "from:", "Play from here"),
    ("playlist", "up:", "Move up"),
    ("playlist", "down:", "Move down"),
    ("playlist", "remove:", "Take out of the playlist (the marker stays)"),
    ("review", "prev", "Jump to the previous mark"),
    ("review", "next", "Jump to the next mark"),
    ("review", "delete:", "Delete mark"),
    ("soundboard", "change:", "Choose a different sound"),
    ("soundboard", "clear:", "Empty this pad"),
    ("takes", "make", "Select two or more clips on one track first. They become takes of one passage."),
    ("takes", "flatten:", "Delete the takes that are not playing and keep the rest as ordinary clips."),
    ("takes", "use:", "Play this take over the time selection, or over the whole stretch without one."),
    ("takes", "delete:", "Delete this take."),
    ("audio-fx", "auto:", "Apply a moment after each change. Turn off to apply with the button."),
    ("sound-types", "auto:", "Apply a moment after each change. Turn off to apply with the button."),
    ("metadata", "fill:", "Fill this file's fields from the set. Nothing is written until you save."),
    ("metadata", "all:", "Write the set's fields into every file in the list."),
];

/// The words for what asks for `act` in the panel `id`.
pub(crate) fn part(id: &str, act: &str) -> Option<&'static str> {
    let of = |p: &&(&str, &str, &str)| p.0 == id && act.starts_with(p.1);
    PARTS.iter().find(of).map(|p| p.2)
}

thread_local! {
    /// Names only: the keys are looked up in all the menus, once for every button.
    static BARE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` with hints that leave the keys out.
pub(crate) fn bare<T>(f: impl FnOnce() -> T) -> T {
    let was = BARE.replace(true);
    let out = f();
    BARE.set(was);
    out
}

impl View {
    /// `label` with the keys that do the menu row `row`, when it has some.
    pub(crate) fn keyed(&self, label: &str, row: &str) -> String {
        if BARE.get() {
            return label.to_string();
        }
        let menus = self.live_menus();
        let drops = menus
            .iter()
            .flat_map(|m| std::iter::once(&m.dropdown).chain(m.subs.values()));
        let mut rows = drops.flat_map(|d| &d.rows);
        match rows.find(|r| r.label == row && !r.shortcut.is_empty()) {
            Some(r) => format!("{label} ({})", r.shortcut),
            None => label.to_string(),
        }
    }

    /// What the thing at `at` is for. Nothing where a menu, a list or a dialog of the old kind is.
    pub fn hint_at(&self, w: f32, h: f32, at: Pos2) -> Option<String> {
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            let p = self.modal_placed(w, h)?;
            return p.body.hint(at).filter(|_| p.inside.contains(at));
        }
        if let Some(o) = &self.open {
            let off = crate::menus::off_under(&self.live_menus(), o, at)?;
            return Some(self.why_off(&off));
        }
        if self.dialog.is_some() || self.context.is_some() || self.covered(at) {
            return None;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.fx.is_some() {
            return None;
        }
        if self.small.list.is_some() || self.small.typing.is_some() {
            return None;
        }
        if crate::shell::workspace_box(w).contains(at) {
            return Some("Switch workspace".into());
        }
        self.session_tab_hint(layout(w, h).editor, at)
            .or_else(|| self.strip_hint(w, at))
            .or_else(|| self.bar_hint(w, h, at))
            .or_else(|| self.files_hint(w, h, at))
            .or_else(|| self.panel_hint(w, h, at))
            .or_else(|| match self.scene {
                Scene::Mixer => self.mixer_hint(w, h, at),
                Scene::Multitrack => self.head_hint(w, h, at),
                #[cfg(all(feature = "media", not(test)))]
                Scene::Waveform => self.spectrum_hint(w, h, at).map(str::to_string),
                _ => None,
            })
    }

    fn strip_hint(&self, w: f32, at: Pos2) -> Option<String> {
        #[cfg(not(all(feature = "media", not(test))))]
        let _ = w;
        #[cfg(all(feature = "media", not(test)))]
        if let Some(s) = self.favs_hint(w, at) {
            return Some(s);
        }
        let (label, help, row) = match strip_hit(at)? {
            StripHit::Switch(true) => ("Waveform Editor", "Edit one audio file", "Waveform Editor"),
            StripHit::Switch(false) => (
                "Multitrack Editor",
                "Arrange and mix the session",
                "Multitrack Editor",
            ),
            StripHit::Tool(i) => TOOLS[i],
        };
        let off = matches!(strip_hit(at), Some(StripHit::Tool(i)) if i > 5 && !tool_enabled(self.scene, i));
        let more = match off {
            true => ". Open a file in the Waveform editor first.",
            false => "",
        };
        Some(format!("{}: {help}{more}", self.keyed(label, row)))
    }

    fn files_hint(&self, w: f32, h: f32, at: Pos2) -> Option<String> {
        let rect = self.dock.rect(w, h, "files");
        if let Some((label, row)) = files_tool_at(rect, at).and_then(|n| FILES.get(n)) {
            return Some(self.keyed(label, row));
        }
        if !rect.contains(at) {
            return None;
        }
        if at.y > rect.max.y - 46.0 {
            return self.preview_hint(rect, at).map(String::from);
        }
        let f = self.files.get(self.file_row_at(w, h, at)?)?;
        let path = f.path.as_ref().map(|p| p.display().to_string());
        let path = path.unwrap_or_else(|| f.name.clone());
        Some(match &f.error {
            Some(e) => format!("{path}\n{e}"),
            None => path,
        })
    }

    fn panel_hint(&self, w: f32, h: f32, at: Pos2) -> Option<String> {
        #[cfg(all(feature = "media", not(test)))]
        if let Some(words) = self.space_hint(w, h, at) {
            return Some(words);
        }
        for id in crate::small_panels::BUILT {
            let rect = self.dock.rect(w, h, id);
            if !rect.contains(at) || at.y < rect.min.y + 24.0 {
                continue;
            }
            let form = self.small_form(id, rect);
            let act = form.hit(at);
            match (id, act.as_deref()) {
                ("voice-chain", Some("bake:")) => return Some(self.bake_hint()),
                ("voice-chain", Some("fader:")) => return Some(self.fader_hint().into()),
                _ => {}
            }
            let words = act.as_deref().and_then(|a| part(id, a));
            return words.map(String::from).or_else(|| form.hint(at));
        }
        None
    }

    fn mixer_hint(&self, w: f32, h: f32, at: Pos2) -> Option<String> {
        use crate::mixer::Who;
        let (who, p) = self.mixer_under(layout(w, h).editor, at)?;
        let bus = matches!(who, Who::Bus(_));
        if p.fader.contains(at) {
            return Some(FADER.into());
        }
        if who == Who::Master {
            return p.out.contains(at).then(|| CHECK.into());
        }
        if let Some(k) = p.buttons.iter().position(|b| b.contains(at)) {
            return Some(
                match (k, bus) {
                    (0, _) => "Mute",
                    (1, true) => "Solo: plays this bus and everything feeding it",
                    (1, _) => "Solo",
                    (2, _) => MONO,
                    (_, true) => return None,
                    _ => "Arm for recording",
                }
                .into(),
            );
        }
        if let Some(k) = p
            .sends
            .iter()
            .find_map(|s| s.iter().position(|b| b.contains(at)))
        {
            return Some(SEND[k].into());
        }
        let words = [
            (p.pan, "Pan. Drag left or right, double-click to center."),
            (p.out, "Where its sound goes after its fader"),
            (p.add, "Send a copy of its sound to a bus, at its own level"),
        ];
        if let Some(t) = words.iter().find(|t| t.0.contains(at)) {
            return Some(t.1.into());
        }
        let name = match who {
            Who::Track(i) => self.tracks.get(i)?.name.clone(),
            Who::Bus(b) => format!(
                "{} (bus). Double-click to rename, right-click for more.",
                self.master.buses.get(b)?.name
            ),
            Who::Master => return None,
        };
        p.name.contains(at).then_some(name)
    }

    /// The headers' corner and the buttons of each header.
    fn head_hint(&self, w: f32, h: f32, at: Pos2) -> Option<String> {
        let editor = layout(w, h).editor;
        if let Some(words) = self.corner_hint(editor, at) {
            return Some(words);
        }
        if let Some(words) = self.head_fx_hint(w, h, at) {
            return Some(words);
        }
        if at.x > editor.min.x + crate::multitrack::header_w() + 1.0 {
            return None;
        }
        let hit = crate::multitrack::hit(
            editor,
            &self.tracks,
            &self.master.buses,
            self.timeline(),
            at,
        );
        // The effects view has a list in place of everything under the name.
        if let Hit::Button(i, 2) = hit {
            if let Some(secs) = self.kept_before.get(&i.to_string()).filter(|s| **s > 0.0) {
                let secs = secs.floor() as i64;
                return Some(format!("Armed. The last {secs} s are in memory. Press Record and they are saved at the front of the take, behind the clip's left edge."));
            }
        }
        let words = match hit {
            Hit::Button(i, k) => {
                let row = &self.tracks.get(i)?.row;
                match k {
                    0 => "Mute",
                    1 => "Solo",
                    2 if self.tracks[i].midi.is_some() => crate::keys_in::ARM,
                    2 => "Arm for recording: Record records this track's input",
                    3 => MONO,
                    4 => "Monitor Input: hear this track's input through the speakers while it is armed. Use headphones: speakers feed back into the mic.",
                    5 if row.sync_lock => "Sync Lock on: ripple edits keep this track in step. Click to turn off.",
                    5 => "Sync Lock off. Click to keep this track in step with ripple edits.",
                    6 => "Invert Polarity: flips the track's waveform, to fix a mic wired backwards or two mics fighting each other",
                    _ => "Unfold or Fold Layers: show each overlapping clip in a band of its own",
                }
            }
            Hit::BusButton(_, 0) => "Mute",
            Hit::BusButton(_, 1) => "Solo: plays this bus and everything feeding it",
            Hit::BusButton(..) => MONO,
            Hit::Fold(_) => "Collapse the track to its name, or expand it",
            Hit::Edge(_) => "Drag to change the track height",
            Hit::Grip => "Drag to make the track headers wider or narrower",
            Hit::Lanes(_) => "Show or hide automation lanes: draw volume, pan or effect settings over time",
            Hit::Pick(_, 0) => "The input this track records from",
            Hit::Pick(_, 1) | Hit::BusPick(_, 0) => "Where its sound goes after its fader: the master or a bus",
            Hit::Pick(..) | Hit::BusPick(..) => MODE,
            Hit::Header(i) => return Some(format!(
                "{}. Click to select the track (its effects show in the Voice Chain). Drag to move it up or down. Double-click the name to rename.",
                self.tracks.get(i)?.name
            )),
            Hit::Bus(b) => return Some(format!(
                "{}: sums the tracks routed or sent to it, then runs its own Voice Chain and fader. Drag to move it up or down.",
                self.master.buses.get(b)?.name
            )),
            Hit::Master => "Master: every track and bus ends here. Click to show its Voice Chain.",
            _ => return None,
        };
        Some(words.into())
    }

    /// The pointer is at `at` now.
    pub(crate) fn hint_moved(&mut self, at: Pos2) {
        let still = self.rest.at.is_some_and(|(p, _)| p.distance(at) < STILL);
        if !still {
            self.rest = Rest {
                at: Some((at, Instant::now())),
                pressed: false,
            };
        }
    }

    /// The pointer left the window.
    pub fn hint_gone(&mut self) {
        self.rest.at = None;
    }

    pub(crate) fn hint_pressed(&mut self) {
        // The pointer takes over from the keyboard.
        self.reach_at = None;
        self.rest.pressed = true;
    }

    /// How long until the box would show, so the window can wake for it.
    pub fn hint_due(&self) -> Option<Duration> {
        let (_, since) = self.rest.at.filter(|_| !self.rest.pressed)?;
        REST.checked_sub(since.elapsed())
    }

    pub(crate) fn draw_hint(&self, p: &P, w: f32, h: f32, pointer: Option<Pos2>) {
        let Some((at, since)) = self.rest.at.filter(|_| !self.rest.pressed) else {
            return;
        };
        let here = pointer.is_none_or(|p| p.distance(at) < STILL);
        if !here || since.elapsed() < REST {
            return;
        }
        let Some(words) = self.hint_at(w, h, at) else {
            return;
        };
        let (rect, lines) = placed(&words, at, w, h);
        p.p.rect_filled(rect, 3.0, Color32::from_rgb(14, 14, 16));
        p.outline_round(rect, BORDER_STRONG, 3.0);
        for (n, l) in lines.iter().enumerate() {
            let y = rect.min.y + 5.0 + HIGH * (n as f32 + 0.5);
            p.text(rect.min.x + 8.0, y, l, SIZE, Color32::from_gray(0xf2));
        }
    }
}

/// The box and its lines: under the pointer, or over it near the bottom, and inside the window.
fn placed(words: &str, at: Pos2, w: f32, h: f32) -> (Rect, Vec<String>) {
    let wrap = |l: &str| crate::form::wrap(l, SIZE, false, WIDEST);
    let lines: Vec<String> = words.split('\n').flat_map(wrap).collect();
    let wide = |l: &String| crate::form::measure(l, SIZE, false);
    // A path has no spaces to break at: the box is as wide as it needs, up to the window.
    let wide = lines.iter().map(wide).fold(0.0, f32::max).min(w - 24.0);
    let size = vec2(wide + 18.0, lines.len() as f32 * HIGH + 10.0);
    let x = at.x.min(w - size.x - 4.0).max(4.0);
    let y = match at.y + 20.0 + size.y > h {
        true => at.y - 10.0 - size.y,
        false => at.y + 20.0,
    };
    (Rect::from_min_size(egui::pos2(x, y.max(2.0)), size), lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_stays_in_the_window() {
        for at in [(5.0, 5.0), (1595.0, 895.0), (800.0, 450.0)] {
            let at = egui::pos2(at.0, at.1);
            let (b, lines) = placed(MONO, at, 1600.0, 900.0);
            assert!(lines.len() > 1);
            assert!(b.min.x >= 0.0 && b.max.x <= 1600.0, "{b:?}");
            assert!(b.min.y >= 0.0 && b.max.y <= 900.0, "{b:?}");
            assert!(!b.contains(at), "the pointer is not covered");
        }
    }
}
