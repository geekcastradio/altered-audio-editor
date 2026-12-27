// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The bar under both editors (`src/panels/editor/TransportBar.svelte`): the clock, the transport,
//! the listening checks and the zoom buttons. The transport is in the middle and the zooms are at
//! the right. In a narrow panel they go on rows of their own, so no button is ever left out.

use crate::shell::{clock, layout, r, Scene, Transport, View, WaveKey, P};
use crate::theme::*;
use egui::{pos2, Align2, Color32, FontId, Pos2, Rect};

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Transport(Transport),
    /// Skip Selection: play around the time selection.
    Skip,
    /// Hear the left (0) or right (1) side only.
    Side(usize),
    Mono,
    /// Taller or flatter waves.
    Amp(bool),
    /// Taller or shorter tracks.
    Rows(bool),
    ZoomIn,
    ZoomOut,
    ZoomSelection,
    ZoomFull,
}

/// How far each button of the transport is from the bar's middle.
const MIDDLE: [(Press, &str, f32); 9] = [
    (Press::Transport(Transport::Stop), "tp0", -181.0),
    (Press::Transport(Transport::Play), "tp2", -153.0),
    (Press::Transport(Transport::ToStart), "tp3", -114.0),
    (Press::Transport(Transport::Rewind), "tp4", -86.0),
    (Press::Transport(Transport::Forward), "tp5", -58.0),
    (Press::Transport(Transport::ToEnd), "tp6", -30.0),
    (Press::Transport(Transport::Record), "tp7", 9.0),
    (Press::Transport(Transport::Loop), "tp8", 37.0),
    (Press::Skip, "tp9", 65.0),
];
const LISTEN: [(Press, &str, f32); 3] = [
    (Press::Side(0), "L", 123.0),
    (Press::Side(1), "R", 151.0),
    (Press::Mono, "M", 179.0),
];
/// How far each zoom button is from the bar's right end.
const ZOOMS: [(Press, &str, f32); 4] = [
    (Press::ZoomIn, "tp15", 104.0),
    (Press::ZoomOut, "tp16", 76.0),
    (Press::ZoomSelection, "tp17", 48.0),
    (Press::ZoomFull, "tp18", 20.0),
];
const ROWS: [(Press, &str, f32); 2] = [
    (Press::Rows(true), "tp13", 171.0),
    (Press::Rows(false), "tp14", 143.0),
];
/// The wave height buttons, beside the row height ones or in their place.
const AMPS: [(Press, &str, f32); 2] = [
    (Press::Amp(true), "tp11", 239.0),
    (Press::Amp(false), "tp12", 210.0),
];
const ROWS_WIDE: f32 = 67.0;

/// The clock, while a time is typed in it.
pub(crate) const CLOCK: &str = "transport-clock";
/// How much wider the transport is while a take runs: its time and level sit after Record.
const RUNNING: f32 = 128.0;

/// The least widths of the clock and transport beside each other, and with the zooms.
const TWO: f32 = 536.0;
const THREE: f32 = 787.0;

/// How many rows the bar has in a panel this wide.
fn rows(wide: f32) -> u8 {
    match wide {
        w if w >= THREE => 1,
        w if w >= TWO => 2,
        _ => 3,
    }
}

/// How high the bar is with the line over it, in a panel this wide.
pub fn high(wide: f32) -> f32 {
    match rows(wide) {
        1 => 32.0,
        2 => 55.0,
        _ => 81.0,
    }
}

/// The bar at the bottom of the Editor panel.
pub fn bar(editor: Rect) -> Rect {
    r(
        editor.min.x,
        editor.max.y - high(editor.width()) + 1.0,
        editor.max.x,
        editor.max.y,
    )
}

/// The middle of the bar's row `n`.
fn row(b: Rect, n: u8) -> f32 {
    match rows(b.width()) {
        1 => b.center().y,
        _ => b.min.y + 14.0 + 26.0 * f32::from(n),
    }
}

fn clock_box(b: Rect) -> Rect {
    let y = row(b, 0);
    r(b.min.x + 6.0, y - 11.5, b.min.x + 138.0, y + 12.5)
}

/// Every button with its picture (a letter for the listening checks) and its middle.
pub fn buttons(editor: Rect, wave: bool, running: bool) -> Vec<(Press, &'static str, Pos2)> {
    let b = bar(editor);
    let by_take = if running { RUNNING / 2.0 } else { 0.0 };
    let (mid, across, below) = match rows(editor.width()) {
        // The clock keeps its place when the panel is narrow.
        1 => (b.center().x.max(b.min.x + 150.0 + 194.0), 0, 0),
        2 => (b.max.x - 200.0 - by_take, 0, 1),
        _ => (b.center().x, 1, 2),
    };
    let (across, under) = (row(b, across), row(b, below));
    let right = b.max.x;
    let mut out: Vec<_> = MIDDLE
        .iter()
        .chain(&LISTEN)
        .map(|(p, i, dx)| {
            let by = if *dx > 10.0 { by_take } else { -by_take };
            (*p, *i, pos2(mid + dx + by, across))
        })
        .collect();
    let by = if wave { ROWS_WIDE } else { 0.0 };
    let tracks: &[_] = if wave { &[] } else { &ROWS };
    let zooms = AMPS
        .iter()
        .map(|(p, i, dx)| (*p, *i, pos2(right - dx + by, under)))
        .chain(
            tracks
                .iter()
                .chain(&ZOOMS)
                .map(|(p, i, dx)| (*p, *i, pos2(right - dx, under))),
        );
    // While a take runs the transport is wider: zooms that would lie under it wait.
    out.extend(zooms.filter(|z| under != across || z.2.x > mid + 206.0 + by_take));
    out
}

/// The button under `at`.
fn under(editor: Rect, wave: bool, running: bool, at: Pos2) -> Option<Press> {
    let all = buttons(editor, wave, running);
    let on = |c: Pos2| (at.x - c.x).abs() <= 13.0 && (at.y - c.y).abs() <= 16.0;
    all.into_iter().find(|b| on(b.2)).map(|b| b.0)
}

impl View {
    /// True when there is nothing open: only Record works then.
    fn bar_idle(&self) -> bool {
        self.scene == Scene::Empty || self.starting()
    }

    /// Whether what plays has two sides to listen to.
    fn bar_mono(&self) -> bool {
        self.scene == Scene::Waveform && self.wave.channels < 2
    }

    fn bar_works(&self, what: Press) -> bool {
        match what {
            Press::Transport(Transport::Record) => true,
            _ if self.bar_idle() => false,
            Press::Side(k) => !self.bar_mono() || self.listen_side == Some(k),
            Press::Mono => !self.bar_mono() || self.listen_mono,
            Press::ZoomSelection => match self.scene {
                Scene::Waveform => self.selection.is_some(),
                _ => self.mt_selection.is_some() || self.selected_clip.is_some(),
            },
            _ => true,
        }
    }

    fn bar_on(&self, what: Press) -> bool {
        match what {
            Press::Transport(Transport::Loop) => self.looping,
            Press::Transport(Transport::Play) => self.playing,
            Press::Transport(Transport::Record) => self.recording || self.count_in.is_some(),
            Press::Skip => self.skipping,
            Press::Side(k) => self.listen_side == Some(k),
            Press::Mono => self.listen_mono,
            _ => false,
        }
    }

    /// What a button of the bar is for.
    pub(crate) fn bar_hint(&self, w: f32, h: f32, at: Pos2) -> Option<String> {
        let editor = layout(w, h).editor;
        if self.scene == Scene::Mixer || !bar(editor).contains(at) {
            return None;
        }
        let hit = under(editor, self.scene == Scene::Waveform, self.recording, at);
        let Some(what) = hit else {
            let clock = clock_box(bar(editor)).contains(at);
            return clock.then(|| "Playhead position. Click to type a time and jump there. Right-click to change how the time is shown.".into());
        };
        let selected = match self.bar_works(Press::ZoomSelection) {
            true => "",
            false => ". Make a time selection to use it.",
        };
        let (label, row) = match what {
            Press::Transport(Transport::Stop) => ("Stop", "Stop"),
            Press::Transport(Transport::Play) if self.playing => ("Pause", "Play / Stop"),
            Press::Transport(Transport::Play) => ("Play", "Play / Stop"),
            Press::Transport(Transport::ToStart) => ("Go to Start", ""),
            Press::Transport(Transport::Rewind) => ("Rewind 5 seconds (Shift: 1 second)", ""),
            Press::Transport(Transport::Forward) => {
                ("Fast Forward 5 seconds (Shift: 1 second)", "")
            }
            Press::Transport(Transport::ToEnd) => ("Go to End", ""),
            Press::Transport(Transport::Record) if self.recording => ("Stop Recording", "Record"),
            Press::Transport(Transport::Record) => ("Record: armed tracks record their inputs (in the Waveform editor, records into the file at the playhead)", "Record"),
            Press::Transport(Transport::Loop) => {
                return Some(format!("Loop Playback: repeat the time selection{selected}"));
            }
            Press::Skip => {
                return Some(format!("Skip Selection: play around the time selection to hear a cut before you make it{selected}"));
            }
            Press::Side(_) | Press::Mono if self.bar_mono() => {
                ("This audio has one channel, so there are no sides to compare.", "")
            }
            Press::Side(0) => ("Hear the left side only, on both speakers. Click again for both. Listening only: the file and exports are not changed.", ""),
            Press::Side(_) => ("Hear the right side only, on both speakers. Click again for both. Listening only: the file and exports are not changed.", ""),
            Press::Mono => ("Mono: hear the mix folded to mono. Listening only: the file and exports are not changed.", ""),
            Press::Amp(true) => ("Zoom In Amplitude (Alt + mouse wheel)", ""),
            Press::Amp(false) => ("Zoom Out Amplitude (Alt + mouse wheel)", ""),
            Press::Rows(true) => ("Taller Tracks", ""),
            Press::Rows(false) => ("Shorter Tracks", ""),
            Press::ZoomIn => ("Zoom In", "Zoom In"),
            Press::ZoomOut => ("Zoom Out", "Zoom Out"),
            Press::ZoomSelection => ("Zoom to Selection", "Zoom to Selection"),
            Press::ZoomFull => ("Zoom Out Full", "Zoom Out Full"),
        };
        Some(self.keyed(label, row))
    }

    /// A press on the bar. True when it was on it.
    pub(crate) fn bar_pressed(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let editor = layout(w, h).editor;
        if self.scene == Scene::Mixer || !bar(editor).contains(at) {
            return false;
        }
        let hit = under(editor, self.scene == Scene::Waveform, self.recording, at);
        let Some(what) = hit else {
            if clock_box(bar(editor)).contains(at) && !self.bar_idle() {
                let now = clock(self.playhead);
                self.clock_bad = false;
                self.small.typing = Some((CLOCK, "number:clock".into(), now, true));
            }
            return true;
        };
        if !self.bar_works(what) {
            return true;
        }
        match what {
            Press::Transport(t) => self.press(t),
            Press::Skip => self.toggle_skip(),
            Press::Side(k) => self.press_listen(k),
            Press::Mono => self.press_master_mono(),
            Press::Amp(up) => self.zoom_amp(up),
            Press::Rows(up) => {
                let name = if up { "In" } else { "Out" };
                self.choose(&format!("View > Zoom > Zoom {name} Vertically"), w, h);
            }
            Press::ZoomIn => self.wave_key(w, h, WaveKey::ZoomIn),
            Press::ZoomOut => self.wave_key(w, h, WaveKey::ZoomOut),
            Press::ZoomSelection => self.zoom_to_selection(w, h),
            Press::ZoomFull => self.choose("View > Zoom > Zoom Out Full", w, h),
        }
        true
    }

    /// Skip Selection on or off. It and Loop Playback take each other's place.
    pub(crate) fn toggle_skip(&mut self) {
        self.skipping = !self.skipping;
        if self.skipping {
            self.looping = false;
        }
        if self.playing {
            self.sync_sound();
        }
    }

    /// Twice as tall waves in the editor in front, or half; never flatter than they are.
    pub(crate) fn zoom_amp(&mut self, up: bool) {
        let amp = match self.scene {
            Scene::Waveform => &mut self.wave_amp,
            _ => &mut self.lane_amp,
        };
        *amp = (*amp * if up { 2.0 } else { 0.5 }).clamp(1.0, 16.0);
    }

    /// The time typed in the clock's box: the playhead goes there.
    /// Nothing moves, and false, when it is not one.
    pub(crate) fn clock_typed(&mut self, text: &str) -> bool {
        let (format, fps) = self.time_reading();
        let rate = match self.scene {
            Scene::Waveform => f64::from(self.wave.rate),
            _ => f64::from(self.session_rate),
        };
        let bars = self.bars_typed(text, rate);
        match bars.or_else(|| crate::time_input::parse_time(text, rate, format, fps)) {
            Some(at) => {
                let to = (at / rate.max(1.0)) as f32;
                self.seek_sound(to.clamp(0.0, self.end));
            }
            None => {
                self.chosen =
                    Some("Not a time. Try 90 (seconds), 1:30 or 1:02:03.5. Escape cancels.".into());
                return false;
            }
        }
        true
    }

    /// A press away from the clock being typed in leaves the playhead where it is. False when it
    /// is on it, or no time is being typed.
    pub(crate) fn clock_left(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let typing = matches!(self.small.typing, Some((CLOCK, ..)));
        if typing && !clock_box(bar(layout(w, h).editor)).contains(at) {
            self.small_cancel();
        }
        typing
    }

    /// A right press on the clock: the ways to show a time.
    pub(crate) fn clock_right(&mut self, w: f32, h: f32, at: Pos2) -> bool {
        let editor = layout(w, h).editor;
        if self.scene == Scene::Mixer || !bar(editor).contains(at) {
            return false;
        }
        if clock_box(bar(editor)).contains(at) {
            let mut names = vec!["Minutes and Seconds", "Seconds", "Samples", "Timecode"];
            if self.beat.music {
                names.insert(2, "Bars and Beats");
            }
            let row = |f: &&str| {
                let on = self.choices.checked("Time Format", f) == Some(true);
                let tick = if on { "\u{2713} " } else { "" };
                let (first, rest) = f.split_at(1);
                let says = format!("{tick}{first}{}", rest.to_lowercase());
                (says, format!("format:0:{f}"))
            };
            let rows: Vec<_> = names.iter().map(row).collect();
            let from = Rect::from_min_size(at, egui::vec2(150.0, 0.0));
            self.small.list = Some((crate::row_press::ID, from, rows));
        }
        true
    }
}

pub(crate) fn draw(p: &P, editor: Rect, view: &View) {
    let b = bar(editor);
    p.rect(b, SURFACE_1);
    let wave = view.scene == Scene::Waveform;
    let all = buttons(editor, wave, view.recording);
    for (what, icon, at) in &all {
        let (what, x, y) = (*what, at.x, at.y);
        let on = view.bar_on(what);
        let colour = match what {
            Press::Transport(Transport::Record) => DANGER,
            _ if !view.bar_works(what) => TEXT_DIM.gamma_multiply(0.35),
            Press::Transport(Transport::Play) if on => PLAYS,
            _ if on => ACCENT,
            _ => TEXT_DIM,
        };
        if on && !matches!(what, Press::Transport(Transport::Play)) {
            let b = r(x - 13.0, y - 12.0, x + 13.0, y + 12.0);
            let record = what == Press::Transport(Transport::Record);
            // Record blinks while it runs, half a second at a time.
            let lit = !record || View::now_ms() / 500 % 2 == 0;
            if lit {
                p.p.rect_filled(
                    b,
                    3.0,
                    colour.gamma_multiply(if record { 0.25 } else { 0.18 }),
                );
            }
            p.outline_round(b, colour, 3.0);
        }
        match what {
            Press::Side(_) | Press::Mono => {
                p.text_center(x, y, icon, FONT_SIZE_SMALL, colour);
            }
            _ => {
                let icon = match what {
                    Press::Transport(Transport::Play) if on => "tp1",
                    _ => icon,
                };
                crate::icons::draw(p, icon, x + 1.0, y, 14.0, colour);
            }
        }
    }
    let of = |what: Press| all.iter().find(|b| b.0 == what).map(|b| b.2);
    let listening = view.listen_mono || view.listen_side.is_some();
    if let Some(Pos2 { x, y }) = of(Press::Side(0)) {
        let ink = if listening { YELLOW } else { TEXT_FAINT };
        crate::icons::draw(p, "tp10", x - 24.0, y, 14.0, ink);
    }
    // A line between the groups.
    for (what, dx) in [
        (Press::Transport(Transport::ToStart), -20.0),
        (Press::Transport(Transport::Record), -19.0),
        (Press::Side(0), -40.0),
        (Press::Rows(true), -21.0),
        (Press::ZoomIn, -21.0),
    ] {
        if let Some(Pos2 { x, y }) = of(what) {
            p.vline(x + dx, y - 11.0, y + 11.0, BORDER);
        }
    }
    if let (true, Some(Pos2 { x, y })) = (view.recording, of(Press::Transport(Transport::Record))) {
        let (seconds, peak) = view.take_now();
        let s = seconds.max(0.0) as u32;
        let font = FontId::new(FONT_SIZE_SMALL, egui::FontFamily::Monospace);
        let words = format!("REC {}:{:02}", s / 60, s % 60);
        p.p.text(pos2(x + 17.0, y), Align2::LEFT_CENTER, words, font, DANGER);
        let level = r(x + 80.0, y - 3.0, x + 140.0, y + 3.0);
        p.p.rect_filled(level, 2.0, SURFACE_0);
        let to = level.min.x + level.width() * peak.clamp(0.0, 1.0);
        let ink = if peak > 0.9 { DANGER } else { PLAYS };
        p.p.rect_filled(level.with_max_x(to), 2.0, ink);
    }
    let y = row(b, 0);
    let font = FontId::new(19.0, egui::FontFamily::Monospace);
    match &view.small.typing {
        Some((CLOCK, _, text, _)) => {
            let at = clock_box(b);
            p.p.rect_filled(at, 3.0, SURFACE_0);
            p.outline_round(at, if view.clock_bad { DANGER } else { ACCENT }, 3.0);
            crate::typing::line(p, at, b.min.x + 12.0, y, text, font, VALUE);
        }
        _ => {
            let at = pos2(b.min.x + 12.0, y);
            p.p.text(at, Align2::LEFT_CENTER, clock(view.playhead), font, VALUE);
        }
    }
    // The count before a recording, over the middle of the lanes.
    if let Some(left) = view.count_in {
        let at = pos2(editor.center().x, editor.center().y);
        p.p.circle_filled(at, 64.0, Color32::from_black_alpha(190));
        p.p.text(
            at,
            Align2::CENTER_CENTER,
            format!("{}", left.ceil().max(1.0) as u32),
            FontId::new(72.0, egui::FontFamily::Proportional),
            TEXT,
        );
    }
}

/// The green of a running transport.
const PLAYS: Color32 = Color32::from_rgb(0x3d, 0x8f, 0x6a);
const YELLOW: Color32 = Color32::from_rgb(0xd9, 0xa4, 0x41);
