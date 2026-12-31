// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The default workspace with an empty session, drawn at a given window size: menu bar, tool
//! strip, the panels of the Default layout with their tab strips, the Multitrack editor's
//! ruler, lanes and transport, the Levels and Time Info panels, and the status line. The
//! geometry is measured from the web interface's picture at 1600 x 900 and scaled in the
//! panels that stretch (see `layout`).

use crate::context::Item;
use crate::lang::tr;
use crate::theme::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Stroke};

pub(crate) fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
}

/// Where each region sits, for a window `w` x `h`. The fixed parts (menu bar, tool strip, tab
/// strips, the side columns' width and the status line) keep their size; the middle stretches.
pub struct Layout {
    pub menu: Rect,
    pub tools: Rect,
    pub files: Rect,
    pub voice: Rect,
    pub batch: Rect,
    pub quickpass: Rect,
    pub history: Rect,
    pub markers: Rect,
    pub video: Rect,
    pub editor: Rect,
    pub levels: Rect,
    pub fx: Rect,
    pub libs: Rect,
    pub time: Rect,
    pub status: Rect,
}

pub fn layout(w: f32, h: f32) -> Layout {
    crate::dock::now(|d| {
        let at = |id: &str| d.rect(w, h, id);
        // The Mixer is the Editor's other tab: either way the group's box is the one meant.
        let editor = at("editor");
        Layout {
            menu: r(0.0, 0.0, w, 24.0),
            tools: r(0.0, 24.0, w, 54.0),
            files: at("files"),
            voice: at("voice-chain"),
            batch: at("batch-convert"),
            quickpass: at("quickpass"),
            history: at("history"),
            markers: at("markers"),
            video: at("video"),
            editor: if editor == crate::dock::HIDDEN {
                at("mixer")
            } else {
                editor
            },
            levels: at("levels"),
            fx: at("audio-fx"),
            libs: at("libraries"),
            time: at("time-info"),
            status: r(0.0, h - 22.0, w, h),
        }
    })
}

pub(crate) struct P<'a> {
    pub(crate) p: &'a egui::Painter,
}

impl P<'_> {
    pub(crate) fn rect(&self, rect: Rect, fill: Color32) {
        self.p.rect_filled(rect, 0.0, fill);
    }

    pub(crate) fn hline(&self, y: f32, x0: f32, x1: f32, c: Color32) {
        self.p.rect_filled(r(x0, y, x1, y + 1.0), 0.0, c);
    }

    pub(crate) fn vline(&self, x: f32, y0: f32, y1: f32, c: Color32) {
        self.p.rect_filled(r(x, y0, x + 1.0, y1), 0.0, c);
    }

    /// Text with its left edge at `x` and its vertical middle at `y`.
    pub(crate) fn text(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) -> f32 {
        self.own_text(x, y, &tr(s), size, c)
    }

    /// The same for a name somebody gave, which is never put in another language.
    pub(crate) fn own_text(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) -> f32 {
        let rect = self.p.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            s,
            FontId::proportional(size),
            c,
        );
        rect.width()
    }

    /// Text in the numbers' font, left edge at `x`, vertical middle at `y`.
    pub(crate) fn mono(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        self.p.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            s,
            FontId::new(size, egui::FontFamily::Monospace),
            c,
        );
    }

    pub(crate) fn mono_center(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        let font = FontId::new(size, egui::FontFamily::Monospace);
        self.p.text(pos2(x, y), Align2::CENTER_CENTER, s, font, c);
    }

    pub(crate) fn strong(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        let s = &*tr(s);
        self.p.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            s,
            FontId::new(size, semibold()),
            c,
        );
    }

    pub(crate) fn text_right(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        let s = &*tr(s);
        self.p.text(
            pos2(x, y),
            Align2::RIGHT_CENTER,
            s,
            FontId::proportional(size),
            c,
        );
    }

    pub(crate) fn strong_center(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        let s = &*tr(s);
        self.p.text(
            pos2(x, y),
            Align2::CENTER_CENTER,
            s,
            FontId::new(size, semibold()),
            c,
        );
    }

    pub(crate) fn text_center(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        let s = &*tr(s);
        self.p.text(
            pos2(x, y),
            Align2::CENTER_CENTER,
            s,
            FontId::proportional(size),
            c,
        );
    }

    pub(crate) fn width(&self, s: &str, size: f32) -> f32 {
        let s = &*tr(s);
        self.p
            .layout_no_wrap(s.to_string(), FontId::proportional(size), TEXT)
            .size()
            .x
    }

    /// The three vertical dots of a panel menu, with the middle one at (x, y).
    pub(crate) fn dots(&self, x: f32, y: f32, c: Color32) {
        for dy in [-4.0, 0.0, 4.0] {
            self.p
                .rect_filled(r(x - 1.0, y + dy - 1.0, x + 1.0, y + dy + 1.0), 0.0, c);
        }
    }

    /// A small downward chevron centred at (x, y).
    pub(crate) fn chevron(&self, x: f32, y: f32, c: Color32) {
        self.chevron_wide(x, y, 1.3, c);
    }

    pub(crate) fn chevron_wide(&self, x: f32, y: f32, wide: f32, c: Color32) {
        let s = Stroke::new(wide, c);
        self.p
            .line_segment([pos2(x - 4.0, y - 2.0), pos2(x, y + 2.0)], s);
        self.p
            .line_segment([pos2(x, y + 2.0), pos2(x + 4.0, y - 2.0)], s);
    }

    /// Text in the semibold family, left edge at `x`, vertical middle at `y`; the width.
    pub(crate) fn text_family(
        &self,
        x: f32,
        y: f32,
        s: &str,
        size: f32,
        c: Color32,
        bold: bool,
    ) -> f32 {
        let s = &*tr(s);
        let family = if bold {
            semibold()
        } else {
            egui::FontFamily::Proportional
        };
        self.p
            .text(
                pos2(x, y),
                Align2::LEFT_CENTER,
                s,
                FontId::new(size, family),
                c,
            )
            .width()
    }

    /// A one pixel outline with rounded corners.
    pub(crate) fn outline_round(&self, rect: Rect, c: Color32, radius: f32) {
        self.p
            .rect_stroke(rect, radius, Stroke::new(1.0, c), egui::StrokeKind::Inside);
    }

    pub(crate) fn outline(&self, rect: Rect, c: Color32) {
        self.p
            .rect_stroke(rect, 0.0, Stroke::new(1.0, c), egui::StrokeKind::Inside);
    }
}

/// A panel's tab strip: a title, the menu dots, and the underline under the active tab.
pub(crate) fn tab_strip(p: &P, rect: Rect, tabs: &[&str], focused: bool) -> f32 {
    tab_strip_at(p, rect, tabs, 0, focused)
}

/// A tab strip with the tab `at` active.
pub(crate) fn tab_strip_at(p: &P, rect: Rect, tabs: &[&str], at: usize, focused: bool) -> f32 {
    tab_strip_rects(p, rect, tabs, at, focused).0
}

/// A tab strip with the tab `at` active: where its first tab ends, and each tab's box.
pub(crate) fn tab_strip_rects(
    p: &P,
    rect: Rect,
    tabs: &[&str],
    at: usize,
    focused: bool,
) -> (f32, Vec<Rect>) {
    let mut boxes = Vec::new();
    p.rect(
        r(rect.min.x, rect.min.y, rect.max.x, rect.min.y + 24.0),
        SURFACE_0,
    );
    let mut x = rect.min.x + 5.0;
    let mut first_end = x;
    for (i, t) in tabs.iter().enumerate() {
        let w = p.width(t, FONT_SIZE);
        let active = i == at;
        boxes.push(r(
            x - 5.0,
            rect.min.y,
            x + w + if active { 21.0 } else { 5.0 },
            rect.min.y + 24.0,
        ));
        if active {
            p.rect(boxes[i], SURFACE_1);
        }
        let c = match (active, focused) {
            (true, true) => TEXT,
            (true, false) | (false, true) => TEXT_DIM,
            (false, false) => TEXT_FAINT,
        };
        p.text(x, rect.min.y + 12.0, t, FONT_SIZE, c);
        if active {
            // The menu dots sit just after the title.
            p.dots(x + w + 9.0, rect.min.y + 12.0, TEXT_DIM);
            p.rect(
                r(x, rect.min.y + 21.0, x + w, rect.min.y + 23.0),
                if focused { ACCENT } else { TEXT_FAINT },
            );
            first_end = x + w + 24.0;
        }
        x += w + if active { 26.0 } else { 10.0 };
    }
    (first_end, boxes)
}

/// Which state of the interface a picture shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    /// The default workspace with an empty session.
    Empty,
    /// The Waveform editor with one stereo file open.
    Waveform,
    /// The Multitrack editor with a small demo session (not yet compared with the web page).
    Multitrack,
    /// The Mixer tab of the Editor panel with the demo session.
    Mixer,
}

/// The newest steps of the undo history stay ready; older ones are packed.
const UNPACKED: usize = 4;
/// The most an undo history may take, in bytes: of memory, and of the drive (long audio that an
/// effect made). Past it the oldest steps go, but never the newest few.
const UNDO_MOST: (usize, usize) = (256 << 20, 10 << 30);
const UNDO_LEAST: (usize, usize) = (100, 5);

/// A file in the Files panel.
#[derive(Clone, Debug)]
pub struct FileRow {
    pub name: String,
    /// Where it was opened from.
    pub path: Option<std::path::PathBuf>,
    /// Its Voice Chain, heard but not written until it is applied.
    pub chain: (Vec<crate::multitrack::Slot>, crate::multitrack::Levels),
    pub wave: std::sync::Arc<crate::waveform::WaveData>,
    /// The file as a session of clips over its audio, once the audio is decoded.
    pub doc: Option<crate::waveedit::WaveDoc>,
    /// Set for a row listed because the open session uses the file: the audio it was listed
    /// with. A row edited since holds other audio and is kept when another session opens.
    pub of_session: Option<std::sync::Arc<crate::waveform::WaveData>>,
    /// The file's own undo history while another is in front.
    pub history: Option<crate::histories::Undo>,
    /// Its history is the one in front now.
    pub live: bool,
    /// This window wrote it, so Save may write over it.
    pub own: bool,
    /// Why it could not be read. Such a row has no sound; it can be looked for or let go.
    pub error: Option<String>,
    /// One more audio stream of a file that has several, listed under that file. It has no path of
    /// its own, and is read when it is first used.
    pub stream: Option<StreamOf>,
}

/// Which stream of which file a row stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamOf {
    pub path: std::path::PathBuf,
    pub id: u32,
    /// Its title or language.
    pub label: String,
}

/// A file to write: the edited audio of the open file, or the session's mix.
#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub path: std::path::PathBuf,
    pub what: ExportWhat,
    pub rate: u32,
    /// Markers to keep inside a WAV file.
    pub cues: Vec<crate::waveedit::Mark>,
}

#[cfg(all(feature = "media", not(test)))]
pub(crate) type SaveNext = (
    Box<crate::export_box::ExportBox>,
    std::sync::Arc<serde_json::Value>,
    (Vec<crate::multitrack::Slot>, crate::multitrack::Levels),
);

/// A session file to write: the window's tracks and the audio of what it made.
#[derive(Clone, Debug)]
pub struct SaveRequest {
    pub master: crate::multitrack::Master,
    pub original: std::path::PathBuf,
    pub target: std::path::PathBuf,
    pub tracks: Vec<crate::multitrack::DemoTrack>,
    pub added: Vec<(usize, crate::audio::MediaSrc)>,
    pub rate: u32,
    pub over: crate::saving::Over,
}

/// A text the window is to save where the person says (the chapter list).
#[derive(Clone, Debug)]
pub struct SaveText {
    pub name: String,
    pub ext: &'static str,
    pub filter: &'static str,
    pub content: String,
}

/// The live audio of the tracks that have a Voice Chain on, by track.
pub type LiveTracks =
    std::collections::HashMap<usize, (String, std::sync::Arc<dyn crate::audio::LiveSource>)>;

/// What an export writes.
#[derive(Clone, Debug)]
pub enum ExportWhat {
    /// Audio that is already rendered (the open file).
    Audio(crate::audio::Audio),
    /// Sources mixed as they are written (the session), so a long session needs no big buffer.
    Mix(Vec<crate::sound::Source>),
}

/// A clip that plays the whole of the window's media `number`, with nothing done to it.
pub fn plain_clip(
    name: String,
    start: f32,
    length: f32,
    number: usize,
) -> crate::multitrack::DemoClip {
    crate::multitrack::DemoClip {
        more: Default::default(),
        muted: false,
        locked: false,
        inverted: false,
        kind: Default::default(),
        stretch: None,
        looped: None,
        take: None,
        start,
        length,
        name,
        offset: 0.0,
        media: Some(number),
        origin: None,
        chain: Vec::new(),
        levels: crate::multitrack::Levels::default(),
        look: Default::default(),
    }
}

/// What the window shows and what is selected in it.
pub struct View {
    pub scene: Scene,
    pub name: String,
    pub tracks: Vec<crate::multitrack::DemoTrack>,
    pub selected_track: Option<usize>,
    pub selected_clip: Option<(usize, usize)>,
    /// Playhead in seconds.
    pub playhead: f32,
    /// Seconds from the start to the end of the last clip.
    pub end: f32,
    /// The tool chosen on the strip (an index into its buttons).
    pub tool: usize,
    /// Whether the transport is playing, recording or looping.
    pub playing: bool,
    pub recording: bool,
    pub looping: bool,
    /// Playing goes around the time selection (Skip Selection).
    pub skipping: bool,
    /// How many times taller than life the waves are, in each editor.
    pub lane_amp: f32,
    pub wave_amp: f32,
    /// The file the Waveform editor shows, and the files the clips of a session play.
    pub wave: std::sync::Arc<crate::waveform::WaveData>,
    pub media: Vec<Option<std::sync::Arc<crate::waveform::WaveData>>>,
    /// The Audio FX panel's strengths for the file in the Waveform editor.
    pub looks: crate::looks_panel::Looks,
    /// The Waveform editor's zoom, selection and a press that may become a selection.
    pub zoom: Option<(f64, f64)>,
    pub selection: Option<(f64, f64)>,
    pub anchor: Option<f64>,
    /// The made up file the demo clips play, when no real media is opened for them.
    pub synthetic: std::sync::Arc<crate::waveform::WaveData>,
    exact: std::cell::RefCell<crate::exact::Samples>,
    /// What the last step of the undo history left, for the next one to share.
    last_kept: Option<(crate::kept::Kept, crate::kept::Base)>,
    /// Files taken out of the list with their clips: Undo lists them again.
    pub(crate) taken_files: Vec<FileRow>,
    /// What Tab brought the keyboard to: its name, and which of those with that name.
    pub reach_at: Option<(String, usize)>,
    pub(crate) reach_kept: crate::reach::Kept,
    /// Files dragged over the window from another program, and where the pointer is with them when
    /// the system tells.
    pub incoming: Option<(Vec<std::path::PathBuf>, Option<Pos2>)>,
    /// The scroll bar being dragged, and how far under its thumb's top it was taken.
    pub(crate) bar_held: Option<(crate::scroll_bars::Bar, f32)>,
    /// The audio files added to the Files panel, and the one selected there.
    pub files: Vec<FileRow>,
    pub selected_file: Option<usize>,
    /// The Files panel's list: what else is picked, its columns and its preview.
    pub list: crate::files_list::FilesList,
    /// Several files dropped together go on a track each instead of one after another.
    pub(crate) drop_side_by_side: bool,
    /// How far the open file's Voice Chain meter has got.
    wave_metered: u64,
    /// How long dragged files play, as it becomes known.
    pub probed: std::cell::RefCell<
        std::collections::HashMap<std::path::PathBuf, std::sync::Arc<std::sync::OnceLock<f32>>>,
    >,
    /// Files let go over the tracks that are still being read.
    pub landings: Vec<crate::files_list::Landing>,
    /// Files dropped from outside: where, the track, and the end of the last of them.
    dropped: Option<(Pos2, usize, f32)>,
    /// The edits made in the window, with their undo.
    pub history: crate::undo_history::History<crate::edits::Edit>,
    /// The Voice Chain of an open file that has no row of its own in Files.
    pub wave_chain: (Vec<crate::multitrack::Slot>, crate::multitrack::Levels),
    /// The first slot the Voice Chain panel shows.
    pub vc: crate::chain_panel::Panel,
    /// The numbered slot the open slot menu is for.
    pub chain_free: Option<usize>,
    /// The knob being dragged: where it was picked up and its value then.
    pub dial_drag: Option<(crate::dials::Dial, Pos2, f32)>,
    /// The knob whose number is being typed.
    pub dial_asked: Option<crate::dials::Dial>,
    /// The Soundboard, Playlist, Review and Properties panels.
    pub small: crate::small_panels::Small,
    pub quick: crate::quick_controls::Quick,
    #[cfg(all(feature = "media", not(test)))]
    pub spectrum: crate::spectrum::Spectrum,
    #[cfg(all(feature = "media", not(test)))]
    pub plug: crate::plug::Plug,
    #[cfg(all(feature = "media", not(test)))]
    pub wheel: crate::phase_wheel::Wheel,
    pub drive: crate::drive_panel::Drive,
    pub mixer: crate::mixer::Mixer,
    pub(crate) rest: crate::hints::Rest,
    /// Recovered work on its way to the window, and what is looked after since the start.
    #[cfg(all(feature = "media", not(test)))]
    pub recovered: Option<crate::startup::Recovered>,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) tidy: crate::startup::Tidy,
    /// The Voice Chain being written into a long file goes once that is done.
    #[cfg_attr(any(test, not(feature = "media")), allow(dead_code))]
    pub(crate) chain_waits: bool,
    /// Hear the mix folded to mono, or one side only (0 left, 1 right). Listening only: files and
    /// exports are not changed.
    pub listen_mono: bool,
    pub listen_side: Option<usize>,
    /// The bus whose row is selected.
    pub selected_bus: Option<usize>,
    pub(crate) edge_drag: Option<crate::row_press::EdgeDrag>,
    pub(crate) row_drag: Option<crate::row_press::RowDrag>,
    /// The headers' right edge being dragged: where it was pressed and how wide they were.
    pub(crate) head_edge: Option<(f32, f32)>,
    /// How fast the session plays, in percent, and whether Settings lets it change.
    pub speed: u32,
    pub speed_allowed: bool,
    /// New markers over a clip go with it.
    pub attach_markers: bool,
    pub(crate) following: crate::follow::Following,
    /// The bit depth read from a file, for the line over the Waveform editor.
    pub(crate) depth_of: std::cell::RefCell<Option<(std::path::PathBuf, String)>>,
    /// The keyboard shortcuts in use.
    pub shortcuts: crate::shortcuts::Shortcuts,
    /// How the window kept up while playing, and the errors it showed: Help > Show Log.
    pub perf: crate::perf_log::PerfLog,
    pub errors: Vec<crate::bug_info::RecordedError>,
    /// Text for the clipboard.
    pub want_copy: Option<String>,
    /// A file of shortcuts is to be picked.
    pub want_shortcuts: bool,
    /// The open dialog that has results of its own.
    #[cfg(all(feature = "media", not(test)))]
    pub modal: Option<crate::modal::Modal>,
    /// The Loudness Match panel's own work, when it has begun.
    #[cfg(all(feature = "media", not(test)))]
    pub match_panel: Option<crate::modal::Modal>,
    #[cfg(all(feature = "media", not(test)))]
    pub analysis_panel: Option<crate::modal::Modal>,
    /// A result shown in the middle of the window.
    #[cfg(all(feature = "media", not(test)))]
    pub notice: Option<crate::notice::Notice>,
    /// What Loudness Match was last set to.
    #[cfg(all(feature = "media", not(test)))]
    pub match_choices: crate::modal_match::Choices,
    /// How much of its shown size a video's picture is made at.
    #[cfg(all(feature = "video", not(test)))]
    pub video_sharp: std::cell::Cell<crate::video::Sharpness>,
    /// Whether the video playback log is on, once Settings has been read.
    pub video_log: Option<bool>,
    /// The last change Amplify made, dB: what it asks with next.
    pub last_amplify: f64,
    /// The files and tags of the Metadata panel.
    pub meta: crate::metadata_panel::Meta,
    /// Clips selected besides `selected_clip`, and the clip they were selected with: another
    /// selection leaves them behind.
    pub also: Option<crate::picked::Also>,
    /// Ctrl is held: a press on a clip adds it to the selection.
    pub ctrl: bool,
    /// The time selection of the Multitrack editor, in seconds (start, end).
    pub mt_selection: Option<(f32, f32)>,
    /// The video bar's grip being dragged: the video as it was and where the pointer went down.
    video_drag: Option<(crate::multitrack::SessionVideo, f32)>,
    /// Stop puts the playhead back where playing began (Multitrack editor), as saved in Settings.
    pub return_on_stop: bool,
    /// The blank session the program starts with is open, and its cover has not been put away.
    pub(crate) start: bool,
    /// The cover over it was put away; the session is still nobody's.
    pub(crate) start_away: bool,
    /// A panel of the group that was last pressed: its tab is lit.
    pub(crate) lit_group: String,
    /// The clock under the editor is being typed in, and what is typed is not a time.
    pub(crate) clock_bad: bool,
    /// A name or number being typed where it stands.
    pub(crate) inline: Option<(Rect, crate::inline::Ask)>,
    /// Record was pressed with nothing open: the take goes into the new file being asked for.
    pub(crate) record_after_new: bool,
    /// The first field of the open dialog and what it held.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) modal_first: Option<(String, String)>,
    /// Steps of the playhead in a row, and when the last one was: a held key covers more.
    pub(crate) steps: Option<(u32, std::time::Instant)>,
    /// The menu bar's search and the letters typed to jump by.
    pub(crate) menu_keys: crate::menu_keys::MenuKeys,
    /// What the open file's Voice Chain makes of it, over its waveform.
    #[cfg(all(feature = "media", not(test)))]
    pub chain_wave: crate::chain_wave::ChainWave,
    /// The open dialog has had its first look: what it starts with was picked.
    #[cfg_attr(not(all(feature = "media", not(test))), allow(dead_code))]
    pub(crate) modal_met: bool,
    /// New files and new sessions asked for in this run, for their names.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) want_new_folder: bool,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) new_files: usize,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) new_sessions: usize,
    /// The made-up files of `demo` are in the window.
    pub(crate) demo: bool,
    /// The playhead and length of the editor behind: the file's while the session is in front, and
    /// the session's while the file is.
    pub(crate) behind_time: (f32, f32),
    /// Playing that began inside the time selection stops at its end.
    pub stop_at_selection: bool,
    /// Where the playhead was when playing began.
    played_from: f32,
    /// What waits for the Save question, or for the save itself.
    pub leaving: Option<crate::window_commands::After>,
    /// Closed with Don't Save: no recovery copy is wanted.
    pub discard: bool,
    /// The session's undo history while a file's is in front.
    pub parked: Option<crate::histories::Undo>,
    /// Save All (true) or Don't Save Any (false) was the answer while leaving.
    pub(crate) leave_all: Option<bool>,
    /// Those two are offered: more than one audio file has unsaved edits.
    pub(crate) leave_many: bool,
    /// What was answered Don't Save while leaving.
    pub skipped: Vec<crate::histories::Unsaved>,
    pub want_exit: bool,
    pub want_minimize: bool,
    /// A Help page to open in the browser.
    pub want_page: Option<&'static str>,
    /// Save As was chosen: the window asks where.
    pub want_save_as: bool,
    /// Where Save writes, once a place has been picked.
    pub save_to: Option<std::path::PathBuf>,
    /// The session files this window wrote, with the mark of what it put in each.
    pub written_files: std::collections::HashMap<std::path::PathBuf, u64>,
    /// How many older copies Save keeps in the Backups folder (0 keeps none).
    pub keep_copies: u32,
    /// The session was made here and has no place of its own yet.
    pub unsaved_new: bool,
    /// The question about late clips waits for another dialog to close.
    pub late_waits: bool,
    /// A session just made, for the window to load: its file, and whether it has no place of its
    /// own yet.
    pub want_session: Option<(std::path::PathBuf, bool)>,
    /// The Open Recent list.
    pub recent: Vec<String>,
    /// The last Effects command chosen, for Repeat Last Command.
    pub last_effect: Option<String>,
    /// An audio file picked from Open Recent, for the window to open.
    pub want_recent: Option<std::path::PathBuf>,
    /// The next session takes the place of the one in front, for an earlier copy of it.
    pub may_replace: bool,
    /// The file of a new session without a place, while it loads.
    pub made_at: Option<std::path::PathBuf>,
    /// The saved editor choices: snapping, crossfades, the time format.
    pub choices: crate::choices::Choices,
    /// Shift is held: nothing snaps.
    pub shift: bool,
    /// Alt is held: a line is dragged without snapping to no change.
    pub alt: bool,
    /// The level handle or line point being dragged, and the point Delete would take.
    pub(crate) line_drag: Option<crate::line_edit::LineDrag>,
    /// What the tools do over the Multitrack lanes.
    pub lane: crate::lane_tools::LaneTools,
    /// What is held in the Waveform editor.
    pub(crate) wave_hold: Option<crate::wave_tools::Hold>,
    pub(crate) turn: crate::wheel::Turn,
    /// What a wheel zoom goes toward (Settings > Appearance).
    pub(crate) wheel_anchor: String,
    /// The open session's sample rate.
    pub session_rate: u32,
    /// The last menu command chosen that nothing here answers yet.
    pub missing: Option<String>,
    /// A clip's edge or fade handle being dragged: track, clip, the clip as it was, and which.
    pub(crate) zone_drag: Option<(
        usize,
        usize,
        crate::multitrack::DemoClip,
        crate::multitrack::Zone,
    )>,
    /// The Multitrack lanes' scroll and zoom.
    pub mt_view: crate::timeline::Timeline,
    /// The picked row that was last brought into view, and how many rows there were.
    pub(crate) row_shown: Option<(usize, usize)>,
    /// A time selection being dragged out: where it started, where the pointer went down and
    /// where the playhead was (put back when the press turns into a drag).
    /// The playhead being dragged along a ruler.
    pub(crate) scrub: Option<crate::scrub::Scrub>,
    /// "Play audio while scrubbing" in the saved settings.
    pub scrub_audio: bool,
    /// The Settings pages' changes, until OK or Cancel.
    pub settings_draft: Option<serde_json::Value>,
    #[cfg(all(feature = "media", not(test)))]
    pub pages: crate::live_pages::Pages,
    #[cfg(all(feature = "media", not(test)))]
    pub surface: crate::surface::Surface,
    #[cfg(all(feature = "media", not(test)))]
    pub assistant: crate::assistant::Assistant,
    /// The window of an effect, when one is open.
    #[cfg(all(feature = "media", not(test)))]
    pub fx: Option<crate::fx_window::FxWindow>,
    /// S on a track turns the others' S off.
    pub solo_exclusive: bool,
    /// Minutes between automatic copies; none when they are off.
    pub autosave_minutes: Option<f64>,
    /// How much one press of a zoom key or button zooms, in percent.
    pub zoom_step: f32,
    /// The wheel zooms (it scrolls when off).
    pub wheel_zooms: bool,
    /// The shape a new fade has, as the settings name it.
    pub new_fade: String,
    /// The saved playback device and Waveform recording input (None is the system's default).
    pub output_name: Option<String>,
    pub wave_input: Option<String>,
    /// Hear the input while recording in the Waveform editor.
    pub wave_monitor: bool,
    pub theme: crate::skin::Choice,
    /// The computer is set to light.
    pub system_light: bool,
    /// Every track's input shows on its meter, armed or not.
    pub meter_all: bool,
    /// Seconds counted down before recording starts, and what is left of a count that runs.
    pub count_secs: u32,
    pub count_in: Option<f32>,
    pub taking: Option<crate::taking::Taking>,
    /// What was asked for while a take was still being saved.
    pub(crate) after_take: Option<crate::window_commands::After>,
    /// The armed inputs' levels by track number, and the inputs that are open for them.
    pub input_levels: std::collections::BTreeMap<String, f32>,
    pub(crate) meter_key: String,
    /// While recording: when the monitored Voice Chains were last looked at, and what they were.
    pub(crate) chains_told: Option<(std::time::Instant, String)>,
    pub(crate) monitor_note: Option<String>,
    /// What was said in this take: about inputs that went away, and the targets without sound.
    pub(crate) record_told: (Option<String>, std::collections::HashSet<String>),
    /// Lists the machine's devices, when this build has sound, and what it last found.
    pub list_devices: Option<fn() -> crate::sound::Devices>,
    /// How the Audio Devices page asks this computer.
    #[cfg(all(feature = "media", not(test)))]
    pub ask_audio: Option<crate::audio_page::Ask>,
    pub(crate) devices: crate::sound::Devices,
    /// Set when another playback device was chosen, for the window to open it.
    pub devices_changed: bool,
    /// The window's size, set by the window each frame (the pictures are 1600 x 900).
    pub size: (f32, f32),
    /// The dialog that is open: the menu choice that opened it.
    pub dialog: Option<String>,
    /// Values changed in the open dialog (check boxes, radios, ranges).
    pub dialog_fields: crate::dialogs::Fields,
    /// The select list that is open in the dialog: op index, its box, options, shown option.
    pub select_open: Option<(usize, Rect, Vec<String>, usize)>,
    /// Text typed into the dialog's text boxes, and the box that has the caret.
    pub dialog_texts: crate::dialogs::Texts,
    /// The markers picked in the Markers tab (their ids).
    pub picked_markers: Vec<String>,
    /// The Markers tab's search text, and whether the search box has the keyboard.
    pub marks: crate::markers_panel::Markers,
    pub times: crate::time_panel::Times,
    pub status: crate::status_bar::Status,
    pub prefs: crate::settings_pages::Prefs,
    /// Settings > Session Media, and the answer when it asks.
    #[cfg(all(feature = "media", not(test)))]
    pub media_rules: crate::session_media::Rules,
    #[cfg(all(feature = "media", not(test)))]
    pub copy_said: Option<bool>,
    /// The video is shown in a window of its own, and that window fills its screen.
    pub video_large: bool,
    pub video_full: bool,
    /// Its window has been on the screen for a frame.
    pub video_up: bool,
    /// The next step takes the video with it, when that takes away the last of its sound.
    pub(crate) video_goes: bool,
    /// How large that window's picture is, in screen pixels.
    #[cfg(all(feature = "video", not(test)))]
    pub(crate) video_room: std::cell::Cell<egui::Vec2>,
    #[cfg(all(feature = "video", not(test)))]
    pub video: Option<crate::video::Player>,
    #[cfg(all(feature = "video", not(test)))]
    video_asked: Option<f32>,
    #[cfg(all(feature = "video", not(test)))]
    video_serial: std::cell::Cell<u64>,
    #[cfg(all(feature = "video", not(test)))]
    video_texture: std::cell::RefCell<Option<egui::TextureHandle>>,
    #[cfg(all(feature = "video", not(test)))]
    video_window: std::cell::RefCell<crate::video::ShownWindow>,
    #[cfg(all(feature = "video", not(test)))]
    /// The last picture's cost, until the window puts it in the log.
    pub(crate) video_timing: std::cell::Cell<Option<crate::video::Timing>>,
    /// The Voice Chain presets the person saved (shared with the web page through the preferences).
    #[cfg(all(feature = "media", not(test)))]
    pub user_presets: Vec<crate::presets::Preset>,
    /// A marker flag being dragged on the ruler: the list as it was, the marker and the pointer's
    /// press, and whether it has moved.
    marker_drag: Option<(Vec<crate::multitrack::DemoMarker>, String, f32, bool)>,
    pub(crate) marker_serial: usize,
    /// The slot picked in the Voice Chain panel (for Delete), and the chain slot whose settings
    /// dialog is open: its track, its place (None for a new one) and the effect.
    pub chain_slot: Option<usize>,
    /// The last press was in the Voice Chain panel, so its keys are for the slot picked there.
    pub chain_focus: bool,
    /// The preset last loaded on each track (shown in the panel until the chain changes).
    pub preset_of: std::collections::HashMap<usize, String>,
    /// A slot being dragged to another place (from, to), and the levels being dragged (track, before).
    pub slot_drag: Option<(usize, usize)>,
    /// How far the open dialog's page is scrolled, and which dialog that is.
    pub dialog_scroll: (String, f32),
    /// Running as a window of the program, where there is another interface to go back to.
    pub in_program: bool,
    /// The usual interface is to open once this one closes.
    pub to_web: bool,
    pub levels_drag: Option<(usize, crate::multitrack::Levels)>,
    /// The tracks with a Voice Chain on, played through it as they go: the track, a stamp of its
    /// clips, and the live audio. Kept so the chain's state lasts while the clips stay as they are.
    pub live: std::cell::RefCell<LiveTracks>,
    /// A chain being tried in an open settings dialog, before Apply: heard at once.
    pub chain_preview: Option<(usize, Option<usize>, Vec<crate::multitrack::Slot>)>,
    /// The Clip Effects tab is in front (a chain on the picked clip) rather than Track Effects.
    pub clip_scope: bool,
    /// The master's Voice Chain.
    pub master: crate::multitrack::Master,
    /// Insert Files was chosen in the Multitrack editor (true: as new tracks): the window program
    /// shows the system's Open window and hands the file to `insert_audio`.
    pub want_insert: Option<bool>,
    /// The folder of the file or session opened last: where a save starts.
    pub last_dir: Option<std::path::PathBuf>,
    /// Where the playhead was when recording began, in seconds.
    pub record_from: f32,
    /// Where this take is meant to go, and the sample rate its numbers are in.
    pub(crate) record_plan: Option<(crate::recording::RecordPlan, f64)>,
    /// File > Open was chosen: the window program shows the system's Open window.
    pub want_open: bool,
    /// Import Folder was pressed: the window asks for one and opens its audio files.
    pub want_import_folder: bool,
    /// A session of another program is to be picked, or audio files to add to the list.
    pub want_import_session: bool,
    /// Search a Folder was pressed in Files Not Found.
    pub want_search: bool,
    pub want_import_files: bool,
    /// The file in this row of the Files panel is to be looked for, once one was picked.
    pub want_link: Option<usize>,
    /// A folder is to be picked for the edit lists.
    pub want_edit_folder: bool,
    /// Browse in the export dialog: the folder to write to.
    pub want_export_folder: bool,
    /// Files this window wrote that are to be listed in the Files panel.
    pub want_added: Vec<std::path::PathBuf>,
    /// Files just listed that are still to join the session.
    pub(crate) imported: Vec<(
        std::path::PathBuf,
        std::sync::Arc<crate::waveform::WaveData>,
    )>,
    /// A save that waits for the Voice Chain to be put into the file: the dialog, the file as it
    /// was, and the chain.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) save_next: Option<SaveNext>,
    /// What was asked before a save over a file, and what was answered with yes.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) save_asks: Option<crate::save_over::Question>,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) save_yes: Vec<crate::save_over::Question>,
    /// Files that could not be read, to be read again.
    pub want_retry: Vec<std::path::PathBuf>,
    /// How many files are being read, and that no more of them are wanted.
    pub reading: usize,
    /// The files of open sessions that are being read, and what stands for each until then.
    #[cfg(all(feature = "media", not(test)))]
    pub readings: Vec<crate::session_reading::Reading>,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) guessed: Vec<std::sync::Weak<crate::waveform::WaveData>>,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) streams_wanted: Vec<std::sync::Weak<crate::waveform::WaveData>>,
    #[cfg(all(feature = "media", not(test)))]
    pub waits: Vec<crate::session_reading::Waits>,
    /// The file to open in the Waveform editor once it is read.
    #[cfg(all(feature = "media", not(test)))]
    pub open_once_read: Option<std::sync::Weak<crate::waveform::WaveData>>,
    /// The panel the rows of a right-click menu are for.
    pub(crate) list_of: &'static str,
    pub stop_reading: bool,
    /// Where Cancel is in the status bar while files are read.
    pub cancel_at: std::cell::Cell<Option<Rect>>,
    /// Since when the loading box could show, and that it was closed for this load.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) box_since: std::cell::Cell<Option<std::time::Instant>>,
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) box_closed: std::cell::Cell<bool>,
    /// The QuickPass panel.
    pub quickpass: crate::quickpass::Panel,
    pub batch: crate::batch::Panel,
    pub libs: crate::libs::Panel,
    /// What the Levels panel shows.
    pub board: crate::meters::Board,
    /// Takes being recorded, as they look so far, by track number (or "wave").
    pub live_takes: std::collections::BTreeMap<String, crate::meters::LiveWave>,
    /// The seconds kept so far from each armed track's input, for the front of the next take.
    pub(crate) kept_before: std::collections::BTreeMap<String, f32>,
    /// The levels of the armed tracks' inputs.
    pub(crate) track_inputs: std::collections::BTreeMap<usize, f32>,
    /// A Speaker Balance or Sync Tracks measurement under way.
    pub mic_job: Option<crate::mics::Job>,
    /// Batch Convert asked for files, a folder of them, or the folder to save to.
    pub want_batch_files: bool,
    pub want_batch_folder: bool,
    pub want_batch_output: bool,
    /// The session file that was opened (its path and text), so a save can keep the rest of it.
    pub session_source: Option<(std::path::PathBuf, String)>,
    #[cfg(all(feature = "media", not(test)))]
    pub autosave: crate::autosave::Autosave,
    /// The open sessions behind the one in front, oldest first.
    pub asides: Vec<crate::sessions::Aside>,
    pub(crate) aside_ids: u64,
    /// The number of the session in front, among those.
    pub(crate) front_id: u64,
    /// The session row picked in the Files panel.
    pub picked_session: Option<usize>,
    /// The editor the Mixer was opened from.
    pub(crate) behind_mixer: Scene,
    /// A session file to write, taken by the window program: path and text.
    pub session_save: Option<SaveRequest>,
    /// The audio of the clips made in the window, by media number, for saving them.
    pub media_src: Vec<(usize, crate::audio::MediaSrc)>,
    /// The files behind clips whose audio only lives in memory, for the engine.
    #[cfg(all(feature = "media", not(test)))]
    pub play_files: std::sync::Arc<std::sync::Mutex<crate::session_mix::PlayFiles>>,
    /// Multitrack playback through the app's engine; without it the window's own path plays.
    #[cfg(all(feature = "sound", not(test)))]
    pub engine: Option<crate::engine_audio::EngineAudio>,
    /// Where the next clip's audio came from, when it is a file (set by the window program).
    pub pending_src: Option<crate::audio::MediaSrc>,
    /// The sound input, when the window has one, and how many recordings have been made.
    pub recorder: Option<Box<dyn crate::sound::Recorder>>,
    pub takes: u32,
    /// What Copy or Cut took from the open file, and the audio it came from.
    pub clipboard: Option<(serde_json::Value, crate::audio::Audio)>,
    /// The copied clips, and the clipboards not in use.
    pub clip_board: Option<crate::clip_board::ClipBoard>,
    pub boards: Vec<crate::clip_board::Slot>,
    pub board_now: usize,
    /// Convert Sample Type at work, and the file it made, for the window to open.
    #[cfg(all(feature = "media", not(test)))]
    pub converting: Option<crate::convert_dialog::Running>,
    pub want_converted: Option<std::path::PathBuf>,
    /// Collect Session Media at work.
    #[cfg(all(feature = "media", not(test)))]
    pub collecting: Option<crate::file_rows::Collecting>,
    /// A Bounce or Mix Down at work.
    #[cfg(all(feature = "media", not(test)))]
    pub bouncing: Option<crate::bounce::Bounce>,
    /// Clip > Group > Suspend Groups: a click picks only the clip clicked.
    pub groups_suspended: bool,
    /// File > Export > Track Stems: the window picks a folder and writes them.
    pub want_stems: bool,
    /// The Playlist panel's Export Each: the window picks the folder.
    pub want_playlist: bool,
    /// Open Video in the Video tab: the window shows the system's Open box.
    pub want_video_file: bool,
    /// Mixdown Into Video: the window asks for a name and writes it.
    pub want_video_mix: bool,
    /// The folder the saved preferences live in (set by the window; the Settings page for the
    /// experimental interface switch reads and writes the same file the web page does).
    pub settings_dir: Option<std::path::PathBuf>,
    /// The Save button of the Markers and Chapters dialog: the window asks where to put the text.
    pub want_save_text: Option<SaveText>,
    /// A session is to be asked for, to go in as one clip.
    pub want_insert_session: bool,
    /// A process chain file is to be asked for.
    pub want_chain: bool,
    /// Remove Music asks for recordings, and for the folder their results go in.
    pub want_split_files: bool,
    pub want_split_folder: bool,
    #[cfg(all(feature = "media", not(test)))]
    pub part_work: crate::clip_parts::Work,
    #[cfg(all(feature = "media", not(test)))]
    pub remix: crate::remix::Remix,
    #[cfg(all(feature = "media", not(test)))]
    pub favs: crate::favs::Favs,
    #[cfg(all(feature = "media", not(test)))]
    pub space: crate::space_panel::SpacePanel,
    #[cfg(all(feature = "media", not(test)))]
    pub midi: crate::midi_acts::Acts,
    pub keys_in: crate::keys_in::KeysIn,
    /// A take of automation, while a session plays.
    #[cfg(all(feature = "media", not(test)))]
    pub auto_take: Option<crate::auto_taking::Taking>,
    /// Where the pointer last was with its button down.
    pub last_at: Option<Pos2>,
    /// The metronome, and what of its row and the tempo strip is held.
    pub beat: crate::tempo_rows::Beat,
    /// Where the ruler was pressed for its menu, in seconds.
    pub ruler_at: f32,
    /// The corner by the ruler and what the headers show.
    pub corner: crate::corner::Corner,
    /// The automation lanes: what is picked and held there, and what the open menu is for.
    pub auto: crate::auto_rows::Look,
    pub auto_menu: Option<(usize, usize, Option<usize>)>,
    /// The MIDI lanes: what is chosen and held there.
    pub lanes: crate::midi_lane::Lanes,
    /// File > Edit File Tags: a file is to be asked for.
    pub want_tags: bool,
    /// Bytes freed by Clear Cache, once its thread is done.
    pub clearing: Option<std::sync::mpsc::Receiver<u64>>,
    #[cfg(all(feature = "media", not(test)))]
    pub updates: crate::updates::Updates,
    /// A place for a .sesx copy of the session is to be asked for.
    pub want_sesx: bool,
    /// The open file in the Waveform editor as a session of clips, when its audio is decoded.
    pub wave_doc: Option<crate::waveedit::WaveDoc>,
    /// The sound device, when the window has one, and the decoded audio of the opened files.
    pub sink: Option<Box<dyn crate::sound::Sink>>,
    pub pcm: Vec<(
        std::sync::Arc<crate::waveform::WaveData>,
        crate::audio::Audio,
    )>,
    /// Where the panels are.
    pub dock: crate::dock::Dock,
    /// Arrangements of the other workspaces, kept as they were left.
    pub docks: std::collections::BTreeMap<String, crate::dock::Dock>,
    /// The workspaces the user saved, by name.
    pub workspaces: std::collections::BTreeMap<String, crate::dock::Dock>,
    /// The arrangement changed and is to be saved.
    pub dock_changed: bool,
    /// The overview's window or the tracks' scroll bar being dragged.
    view_drag: Option<(crate::lanes_look::Hold, f32)>,
    /// The arrows of groups with more tabs than fit, as last drawn, and the one whose list is open.
    pub tab_lists: std::cell::RefCell<Vec<(Rect, Vec<String>)>>,
    pub tab_list: Option<usize>,
    /// A line between panels being dragged.
    divider: Option<crate::dock::Divider>,
    /// A panel's tab held: its panel, where it was pressed, where it is now, and whether it moved.
    pub tab_drag: Option<(String, Pos2, Pos2, bool)>,
    /// The tabs as last drawn: the panel and its box.
    pub tabs: std::cell::RefCell<Vec<(String, Rect)>>,
    pub text_focus: Option<usize>,
    /// The caret of whichever field is being typed in.
    pub caret: crate::typing::Caret,
    /// The right-click menu that is open, if any.
    pub context: Option<crate::context::OpenContext>,
    /// The marker of the open file a menu or a box is about.
    pub(crate) cue_menu: Option<usize>,
    /// The menu that is open, if any.
    pub open: Option<crate::menus::Open>,
    /// The menu item chosen last, for the status line to show.
    pub chosen: Option<String>,
}

/// Whether a menu path is an effect, and not one of the rows there that shows a panel.
fn is_effect(path: &str) -> bool {
    path.starts_with("Effects > ")
        && ![
            "Effects > Voice Chain",
            "Effects > Audio FX",
            "Effects > Sound Types",
        ]
        .contains(&path)
        && !path.starts_with("Effects > QuickPass")
}

impl View {
    /// The demo session the reference pictures show, with the first track selected.
    pub fn demo(scene: Scene) -> View {
        View {
            scene,
            name: "Untitled Session".into(),
            tracks: crate::multitrack::demo(),
            selected_track: Some(0),
            selected_clip: None,
            playhead: if scene == Scene::Waveform { 0.0 } else { 3.2 },
            end: if scene == Scene::Waveform {
                12.0
            } else {
                17.664
            },
            tool: default_tool(scene),
            playing: false,
            recording: false,
            looping: false,
            skipping: false,
            lane_amp: 1.0,
            wave_amp: 1.0,
            wave: std::sync::Arc::new(crate::waveform::demo()),
            media: Vec::new(),
            synthetic: std::sync::Arc::new(crate::waveform::demo()),
            exact: Default::default(),
            last_kept: None,
            taken_files: Vec::new(),
            reach_at: None,
            reach_kept: Default::default(),
            incoming: None,
            bar_held: None,
            looks: Default::default(),
            wave_chain: Default::default(),
            vc: Default::default(),
            chain_free: None,
            zoom: None,
            selection: None,
            anchor: None,
            files: Vec::new(),
            selected_file: None,
            list: Default::default(),
            drop_side_by_side: true,
            wave_metered: 0,
            probed: Default::default(),
            landings: Vec::new(),
            dropped: None,
            history: crate::undo_history::History::new(None, None, None),
            dial_drag: None,
            dial_asked: None,
            drive: Default::default(),
            mixer: Default::default(),
            rest: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            recovered: None,
            #[cfg(all(feature = "media", not(test)))]
            tidy: Default::default(),
            chain_waits: false,
            listen_mono: false,
            listen_side: None,
            small: Default::default(),
            quick: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            spectrum: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            plug: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            wheel: Default::default(),
            selected_bus: None,
            edge_drag: None,
            row_drag: None,
            head_edge: None,
            speed: 100,
            speed_allowed: false,
            attach_markers: false,
            following: Default::default(),
            depth_of: Default::default(),
            shortcuts: Default::default(),
            perf: Default::default(),
            errors: Vec::new(),
            want_copy: None,
            want_shortcuts: false,
            #[cfg(all(feature = "media", not(test)))]
            modal: None,
            #[cfg(all(feature = "media", not(test)))]
            match_panel: None,
            #[cfg(all(feature = "media", not(test)))]
            analysis_panel: None,
            #[cfg(all(feature = "media", not(test)))]
            notice: None,
            #[cfg(all(feature = "media", not(test)))]
            match_choices: Default::default(),
            #[cfg(all(feature = "video", not(test)))]
            video_sharp: Default::default(),
            video_log: None,
            last_amplify: 3.0,
            meta: Default::default(),
            also: None,
            ctrl: false,
            mt_selection: None,
            video_drag: None,
            return_on_stop: true,
            start: false,
            start_away: false,
            lit_group: "editor".into(),
            clock_bad: false,
            inline: None,
            record_after_new: false,
            #[cfg(all(feature = "media", not(test)))]
            modal_first: None,
            steps: None,
            menu_keys: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            chain_wave: Default::default(),
            modal_met: false,
            #[cfg(all(feature = "media", not(test)))]
            new_files: 0,
            #[cfg(all(feature = "media", not(test)))]
            want_new_folder: false,
            #[cfg(all(feature = "media", not(test)))]
            new_sessions: 0,
            demo: true,
            behind_time: (0.0, 0.0),
            stop_at_selection: true,
            choices: Default::default(),
            shift: false,
            session_rate: 48_000,
            played_from: 0.0,
            leaving: None,
            leave_all: None,
            leave_many: false,
            discard: false,
            parked: None,
            skipped: Vec::new(),
            want_exit: false,
            want_minimize: false,
            want_page: None,
            want_save_as: false,
            save_to: None,
            written_files: Default::default(),
            keep_copies: 0,
            unsaved_new: false,
            late_waits: false,
            want_session: None,
            recent: Vec::new(),
            last_effect: None,
            want_recent: None,
            may_replace: false,
            made_at: None,
            missing: None,
            zone_drag: None,
            line_drag: None,
            lane: Default::default(),
            wave_hold: None,
            turn: Default::default(),
            wheel_anchor: "between".into(),
            alt: false,
            mt_view: Default::default(),
            row_shown: None,
            scrub: None,
            scrub_audio: false,
            settings_draft: None,
            #[cfg(all(feature = "media", not(test)))]
            pages: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            surface: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            assistant: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            fx: None,
            solo_exclusive: false,
            autosave_minutes: Some(2.0),
            zoom_step: 25.0,
            wheel_zooms: true,
            new_fade: "cosine".into(),
            output_name: None,
            wave_input: None,
            wave_monitor: false,
            meter_all: false,
            theme: Default::default(),
            system_light: false,
            count_secs: 0,
            count_in: None,
            taking: None,
            after_take: None,
            input_levels: Default::default(),
            meter_key: String::new(),
            chains_told: None,
            monitor_note: None,
            record_told: Default::default(),
            list_devices: None,
            #[cfg(all(feature = "media", not(test)))]
            ask_audio: None,
            devices: Default::default(),
            devices_changed: false,
            size: (1600.0, 900.0),
            dialog: None,
            dialog_fields: Default::default(),
            select_open: None,
            dialog_texts: Default::default(),
            picked_markers: Vec::new(),
            marks: Default::default(),
            times: Default::default(),
            status: Default::default(),
            prefs: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            media_rules: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            copy_said: None,
            video_large: false,
            video_full: false,
            video_up: false,
            video_goes: false,
            #[cfg(all(feature = "video", not(test)))]
            video_room: Default::default(),
            #[cfg(all(feature = "video", not(test)))]
            video: None,
            #[cfg(all(feature = "video", not(test)))]
            video_asked: None,
            #[cfg(all(feature = "video", not(test)))]
            video_serial: std::cell::Cell::new(0),
            #[cfg(all(feature = "video", not(test)))]
            video_texture: std::cell::RefCell::new(None),
            #[cfg(all(feature = "video", not(test)))]
            video_window: std::cell::RefCell::new(Default::default()),
            #[cfg(all(feature = "video", not(test)))]
            video_timing: std::cell::Cell::new(None),
            #[cfg(all(feature = "media", not(test)))]
            user_presets: Vec::new(),
            marker_drag: None,
            marker_serial: 0,
            chain_slot: None,
            chain_focus: false,
            preset_of: Default::default(),
            slot_drag: None,
            dialog_scroll: Default::default(),
            in_program: false,
            to_web: false,
            levels_drag: None,
            live: Default::default(),
            chain_preview: None,
            clip_scope: false,
            master: Default::default(),
            want_insert: None,
            last_dir: None,
            record_from: 0.0,
            record_plan: None,
            want_open: false,
            want_import_folder: false,
            want_import_session: false,
            want_search: false,
            want_import_files: false,
            want_link: None,
            want_edit_folder: false,
            want_export_folder: false,
            want_added: Vec::new(),
            imported: Vec::new(),
            #[cfg(all(feature = "media", not(test)))]
            save_next: None,
            #[cfg(all(feature = "media", not(test)))]
            save_asks: None,
            #[cfg(all(feature = "media", not(test)))]
            save_yes: Vec::new(),
            want_retry: Vec::new(),
            list_of: "",
            reading: 0,
            #[cfg(all(feature = "media", not(test)))]
            readings: Vec::new(),
            #[cfg(all(feature = "media", not(test)))]
            guessed: Vec::new(),
            #[cfg(all(feature = "media", not(test)))]
            streams_wanted: Vec::new(),
            #[cfg(all(feature = "media", not(test)))]
            waits: Vec::new(),
            #[cfg(all(feature = "media", not(test)))]
            open_once_read: None,
            stop_reading: false,
            cancel_at: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            box_since: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            box_closed: Default::default(),
            quickpass: Default::default(),
            batch: Default::default(),
            libs: Default::default(),
            board: Default::default(),
            live_takes: Default::default(),
            track_inputs: Default::default(),
            kept_before: Default::default(),
            mic_job: None,
            want_batch_files: false,
            want_batch_folder: false,
            want_batch_output: false,
            session_source: None,
            #[cfg(all(feature = "media", not(test)))]
            autosave: Default::default(),
            asides: Vec::new(),
            aside_ids: 0,
            front_id: 0,
            picked_session: None,
            behind_mixer: Scene::Multitrack,
            session_save: None,
            media_src: Vec::new(),
            #[cfg(all(feature = "media", not(test)))]
            play_files: Default::default(),
            #[cfg(all(feature = "sound", not(test)))]
            engine: None,
            pending_src: None,
            recorder: None,
            takes: 0,
            clipboard: None,
            clip_board: None,
            boards: Vec::new(),
            board_now: 0,
            #[cfg(all(feature = "media", not(test)))]
            converting: None,
            want_converted: None,
            #[cfg(all(feature = "media", not(test)))]
            collecting: None,
            #[cfg(all(feature = "media", not(test)))]
            bouncing: None,
            groups_suspended: false,
            want_stems: false,
            want_playlist: false,
            want_video_file: false,
            want_video_mix: false,
            settings_dir: None,
            want_save_text: None,
            want_sesx: false,
            #[cfg(all(feature = "media", not(test)))]
            updates: Default::default(),
            want_tags: false,
            want_insert_session: false,
            #[cfg(all(feature = "media", not(test)))]
            space: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            midi: Default::default(),
            keys_in: Default::default(),
            lanes: Default::default(),
            auto: Default::default(),
            corner: Default::default(),
            beat: Default::default(),
            ruler_at: 0.0,
            last_at: None,
            #[cfg(all(feature = "media", not(test)))]
            auto_take: None,
            auto_menu: None,
            want_chain: false,
            want_split_files: false,
            want_split_folder: false,
            #[cfg(all(feature = "media", not(test)))]
            favs: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            remix: Default::default(),
            #[cfg(all(feature = "media", not(test)))]
            part_work: Default::default(),
            clearing: None,
            wave_doc: None,
            sink: None,
            pcm: Vec::new(),
            dock: {
                let d = crate::dock::Dock::default();
                crate::dock::set_now(&d);
                d
            },
            docks: Default::default(),
            workspaces: Default::default(),
            dock_changed: false,
            view_drag: None,
            tab_lists: Default::default(),
            tab_list: None,
            divider: None,
            tab_drag: None,
            tabs: Default::default(),
            text_focus: None,
            caret: Default::default(),
            context: None,
            cue_menu: None,
            open: None,
            chosen: None,
        }
    }

    pub(crate) fn wave_view(&self) -> crate::waveform::WaveView {
        crate::waveform::WaveView {
            zoom: self.zoom,
            selection: self.selection,
            playhead: f64::from(self.playhead) * f64::from(self.wave.rate),
            #[cfg(all(feature = "media", not(test)))]
            share: self.spectrum_share(),
            #[cfg(not(all(feature = "media", not(test))))]
            share: None,
            follow: self.choices.follow,
            level: (!self.quick.no_hud).then(|| self.quick.level.map_or(0.0, |l| l.1)),
            #[cfg(all(feature = "media", not(test)))]
            sides: self.spectrum.sides,
            #[cfg(not(all(feature = "media", not(test))))]
            sides: [true; 2],
        }
    }

    /// The Waveform editor's pixel width, left edge and lane area for a window `w` x `h`.
    /// The open dialog as it stands in the window, and the part of it that scrolls.
    pub fn dialog_shown(
        &self,
        w: f32,
        h: f32,
    ) -> Option<(crate::dialogs::Snapshot, Option<crate::dialogs::Pane>)> {
        let key = self.dialog.as_deref()?;
        let d = crate::dialogs::dialog_for(self.scene, key)?;
        let scroll = match &self.dialog_scroll {
            (of, y) if of == key => *y,
            _ => 0.0,
        };
        #[cfg(all(feature = "media", not(test)))]
        if crate::live_pages::page(key).is_some() {
            let (mut d, _) = crate::dialogs::arranged(d, w, h, 0.0);
            crate::live_pages::clear(&mut d, w, h);
            return Some((d, None));
        }
        Some(crate::dialogs::arranged(d, w, h, scroll))
    }

    /// The wheel with a dialog open turns its page. True while one is.
    fn dialog_wheel(&mut self, w: f32, h: f32, lines: f32) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        if self.live_page_wheel(w, h, lines) {
            return true;
        }
        let (Some(key), Some((_, pane))) = (self.dialog.clone(), self.dialog_shown(w, h)) else {
            return false;
        };
        if let Some(p) = pane {
            self.select_open = None;
            self.dialog_scroll = (key, (p.now - lines * 40.0).clamp(0.0, p.most));
        }
        true
    }

    pub(crate) fn wave_box(&self, w: f32, h: f32) -> (f32, usize, f32, f32) {
        let (x0, width, top, bottom) = crate::waveform::lane_box(layout(w, h).editor);
        let share = self.wave_view().share;
        let bottom = crate::waveform::shared_bottom(top, bottom, share);
        (x0, width, top, bottom)
    }

    /// Whether the Spectrum and the Pitch buttons are lit.
    fn wave_view_lights(&self) -> [bool; 2] {
        #[cfg(all(feature = "media", not(test)))]
        return [self.spectrum.show, self.spectrum.pitch];
        #[cfg(not(all(feature = "media", not(test))))]
        [false; 2]
    }

    /// The frame under pixel `x` of the Waveform editor.
    pub(crate) fn wave_frame(&self, w: f32, h: f32, x: f32) -> f64 {
        let (x0, width, _, _) = self.wave_box(w, h);
        let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
        (scroll + f64::from(x - x0) * spp).clamp(0.0, self.wave.length as f64)
    }

    /// Puts the playhead at `t`, inside the session, and brings it into view.
    pub(crate) fn go_to(&mut self, w: f32, h: f32, t: f32) {
        self.playhead = t.clamp(0.0, self.end.max(0.0));
        self.seek_sound(self.playhead);
        if self.scene == Scene::Waveform {
            let (_, width, _, _) = self.wave_box(w, h);
            let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
            let (head, span) = (self.wave_view().playhead, width as f64 * spp);
            if head < scroll || head > scroll + span {
                self.zoom = Some(((head - span * 0.5).max(0.0), spp));
            }
            return;
        }
        let width = crate::multitrack::lane_width(layout(w, h).editor);
        let at = if self.playhead >= self.end { 0.9 } else { 0.5 };
        self.mt_view = self.mt_view.following(self.playhead, width, at);
    }

    /// Jumps to the nearest marker, clip edge or time selection edge before (`dir` below 0) or
    /// after the playhead; markers only when asked.
    pub fn jump_edge(&mut self, w: f32, h: f32, dir: f32, markers_only: bool) {
        let mut points: Vec<f32> = self
            .master
            .markers
            .iter()
            .flat_map(|m| [m.position, m.position + m.duration])
            .collect();
        if !markers_only {
            points.extend(
                self.tracks
                    .iter()
                    .flat_map(|t| &t.clips)
                    .flat_map(|c| [c.start, c.start + c.length]),
            );
            points.extend(self.mt_selection.iter().flat_map(|(a, b)| [*a, *b]));
        }
        let at = self.playhead;
        let next = points
            .into_iter()
            .filter(|p| (p - at) * dir > 0.001)
            .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()));
        if let Some(t) = next {
            self.go_to(w, h, t);
        }
    }

    /// Zoom and move keys in the Multitrack editor. Zoom keeps the middle still.
    fn timeline_key(&mut self, w: f32, h: f32, key: WaveKey) {
        let width = crate::multitrack::lane_width(layout(w, h).editor);
        let tl = self.mt_view;
        let held = width / 2.0;
        self.mt_view = match key {
            WaveKey::ZoomIn => tl.zoomed(2.0, held),
            WaveKey::ZoomOut => tl.zoomed(0.5, held),
            // The arrows step the playhead one pixel, as on the web.
            WaveKey::Left | WaveKey::Right => {
                let by = if matches!(key, WaveKey::Left) {
                    -1.0
                } else {
                    1.0
                };
                self.go_to(w, h, self.playhead + by / tl.pps);
                self.mt_view
            }
            WaveKey::Start => {
                self.seek_sound(0.0);
                crate::timeline::Timeline { start: 0.0, ..tl }
            }
            WaveKey::End => {
                self.seek_sound(self.end);
                tl.following(self.end, width, 0.9)
            }
        };
    }

    /// The wheel turned sideways over the Multitrack lanes: `pixels` of travel moves the view.
    pub fn wheel_sideways(&mut self, w: f32, h: f32, at: Pos2, pixels: f32) {
        #[cfg(all(feature = "media", not(test)))]
        if self.roll_sideways(pixels) {
            return;
        }
        if pixels == 0.0 || !layout(w, h).editor.contains(at) {
            return;
        }
        match self.scene {
            Scene::Multitrack => self.mt_view = self.mt_view.moved(-pixels / self.mt_view.pps),
            Scene::Waveform => self.slide_wave(w, h, -pixels),
            _ => {}
        }
    }

    /// Ctrl and the wheel (or a pinch) over the Multitrack lanes zooms in time at the pointer.
    pub fn zoom_wheel(&mut self, w: f32, h: f32, at: Pos2, factor: f32) {
        #[cfg(all(feature = "media", not(test)))]
        if factor != 1.0 && self.roll_zoom(at, factor) {
            return;
        }
        let editor = layout(w, h).editor;
        if self.scene == Scene::Multitrack && factor != 1.0 && editor.contains(at) {
            let width = crate::multitrack::lane_width(editor);
            let into = (at.x - (editor.max.x - 14.0 - width)).clamp(0.0, width);
            self.mt_view = self.mt_view.zoomed(factor, into);
        }
    }

    /// The wheel turned over the Waveform editor: zooms around the pointer. `lines` above 0 zooms in.
    pub fn wheel(&mut self, w: f32, h: f32, at: Pos2, lines: f32) {
        if lines != 0.0 && self.small.list_wheel(h, lines) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.modal_wheel(w, h, at, lines * 40.0) {
            return;
        }
        if self.dialog_wheel(w, h, lines) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.fx_wheel(w, h, at, lines) {
            return;
        }
        if lines != 0.0 && self.files_wheel(w, h, at, lines) {
            return;
        }
        if lines != 0.0 && self.small_wheel(w, h, at, lines * 40.0) {
            return;
        }
        if lines != 0.0 && self.mixer_wheel(w, h, at, lines) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.scene == Scene::Waveform
            && lines != 0.0
            && !(self.alt || self.ctrl)
            && self.spectrum_wheel(w, h, at, lines)
        {
            return;
        }
        if lines != 0.0 {
            self.editor_wheel(w, h, at, lines);
        }
    }

    /// Fills the editor with the time selection, or with the selected clip when there is none.
    pub fn zoom_to_selection(&mut self, w: f32, h: f32) {
        if self.scene == Scene::Multitrack {
            let clip = self
                .selected_clip
                .and_then(|(i, j)| self.tracks.get(i)?.clips.get(j))
                .map(|c| (c.start, c.start + c.length));
            let Some((a, b)) = self.mt_selection.or(clip).filter(|(a, b)| b > a) else {
                self.chosen = Some("Make a time selection or select a clip first".into());
                return;
            };
            let width = crate::multitrack::lane_width(layout(w, h).editor);
            let pps = (width / (b - a)).clamp(crate::timeline::MIN_PPS, crate::timeline::MAX_PPS);
            self.mt_view.start = a.max(0.0);
            self.mt_view.pps = pps;
        } else if self.scene == Scene::Waveform {
            let Some((a, b)) = self.selection.filter(|(a, b)| b > a) else {
                self.chosen = Some("Make a selection first".into());
                return;
            };
            let (_, width, _, _) = self.wave_box(w, h);
            let spp = ((b - a) / width.max(1) as f64).max(1.0 / 16.0);
            self.zoom = Some((a, spp));
        }
    }

    /// Zooms the Waveform editor around the playhead (keys), or moves the view by a part of its width.
    pub fn wave_key(&mut self, w: f32, h: f32, key: WaveKey) {
        if self.scene == Scene::Multitrack {
            self.timeline_key(w, h, key);
            return;
        }
        if self.scene != Scene::Waveform {
            return;
        }
        let (_, width, _, _) = self.wave_box(w, h);
        let v = self.wave_view();
        let d = &self.wave;
        // The playhead stays where it is, or the edge it is past.
        let (scroll, spp) = v.resolved(d.length, width);
        let held = ((v.playhead - scroll) / spp).clamp(0.0, width as f64);
        let next = match key {
            WaveKey::ZoomIn => v.zoomed(d, width, 0.5, held),
            WaveKey::ZoomOut => v.zoomed(d, width, 2.0, held),
            WaveKey::Left => v.scrolled(d, width, -(width as f64) / 8.0),
            WaveKey::Right => v.scrolled(d, width, width as f64 / 8.0),
            WaveKey::Start => v.scrolled(d, width, -1e12),
            WaveKey::End => v.scrolled(d, width, 1e12),
        };
        self.zoom = next.zoom;
    }

    /// A transport button was pressed.
    pub fn press(&mut self, button: Transport) {
        #[cfg(all(feature = "media", not(test)))]
        if button == Transport::Play && self.play_area() {
            return;
        }
        if button == Transport::Record && self.asks_for_a_file() {
            return;
        }
        if !self.counting(button) {
            self.press_now(button);
        }
    }

    /// The master's MONO button.
    pub(crate) fn press_master_mono(&mut self) {
        self.listen_mono = !self.listen_mono;
        self.set_listen();
    }

    /// Hears one side only, or both again.
    pub(crate) fn press_listen(&mut self, side: usize) {
        self.listen_side = (self.listen_side != Some(side)).then_some(side);
        self.set_listen();
    }

    fn set_listen(&mut self) {
        let mute = [self.listen_side == Some(1), self.listen_side == Some(0)];
        #[cfg(all(feature = "sound", not(test)))]
        {
            crate::engine::transport::set_mono_check(self.listen_mono);
            crate::engine::transport::set_listen_mute(mute[0], mute[1]);
        }
        if let Some(sink) = self.sink.as_mut() {
            sink.listen(self.listen_mono, mute);
        }
    }

    /// Rewind and fast forward go 5 seconds, or 1 with Shift.
    fn nudge(&self) -> f32 {
        if self.shift {
            1.0
        } else {
            5.0
        }
    }

    /// The time selection of the editor in front, in seconds.
    pub(crate) fn play_span(&self) -> Option<(f32, f32)> {
        let span = match self.scene {
            Scene::Waveform => {
                let rate = f64::from(self.wave.rate.max(1));
                let secs = |f: f64| (f / rate) as f32;
                self.selection.map(|(a, b)| (secs(a), secs(b)))
            }
            _ => self.mt_selection,
        };
        span.map(|(a, b)| (a.min(b), a.max(b)))
            .filter(|(a, b)| b > a)
    }

    fn press_now(&mut self, button: Transport) {
        let was_recording = self.recording;
        let was_playing = self.playing;
        match button {
            Transport::Stop => {
                self.playing = false;
                self.recording = false;
            }
            // Space and the Play button end a recording, as Stop and Record do.
            Transport::Play if self.recording => {
                self.playing = false;
                self.recording = false;
            }
            Transport::Play => {
                if !self.playing {
                    if self.end > 0.0 && self.playhead >= self.end && !self.looping {
                        self.playhead = 0.0;
                    }
                    // With a selection, playing starts inside it (unless it is to be skipped).
                    if let Some((a, b)) = self.play_span().filter(|_| !self.skipping) {
                        if self.playhead < a || self.playhead >= b {
                            self.playhead = a;
                        }
                    }
                }
                self.playing = !self.playing;
            }
            Transport::ToStart => self.playhead = 0.0,
            Transport::Rewind => self.playhead = (self.playhead - self.nudge()).max(0.0),
            Transport::Forward => self.playhead = (self.playhead + self.nudge()).min(self.end),
            Transport::ToEnd => self.playhead = self.end,
            Transport::Record => {
                self.recording = !self.recording;
                self.playing = self.recording || self.playing;
            }
            Transport::Loop => {
                self.looping = !self.looping;
                self.skipping = false;
            }
        }
        if self.playing && !was_playing {
            self.played_from = self.playhead;
        }
        // Play pressed again only pauses: the playhead stays where it got to.
        let stops = button == Transport::Stop;
        if was_playing && !self.playing && stops && !was_recording && self.returns() {
            self.playhead = self.played_from;
        }
        if self.recording != was_recording {
            self.sync_recorder();
        }
        if button != Transport::Loop || self.playing {
            self.sync_sound();
        }
    }

    /// Only the Multitrack editor goes back to where playing began; the Waveform editor stays.
    fn returns(&self) -> bool {
        self.return_on_stop && matches!(self.scene, Scene::Multitrack | Scene::Mixer)
    }

    /// An audio file dropped on the Multitrack editor at `at`: becomes a clip on the track under the
    /// pointer (the selected track, or the first, when it is not over one), at that time. Undoable.
    pub fn drop_audio(
        &mut self,
        w: f32,
        h: f32,
        at: Pos2,
        wave: crate::waveform::WaveData,
        pcm: Option<(crate::audio::Audio, u32)>,
    ) -> bool {
        if self.scene != Scene::Multitrack || self.tracks.is_empty() {
            return false;
        }
        let l = layout(w, h);
        let track = match crate::multitrack::hit(
            l.editor,
            &self.tracks,
            &self.master.buses,
            self.timeline(),
            at,
        ) {
            crate::multitrack::Hit::Header(i)
            | crate::multitrack::Hit::Clip(i, _)
            | crate::multitrack::Hit::Lane(i)
            | crate::multitrack::Hit::Button(i, _) => i,
            _ => self.selected_track.unwrap_or(0).min(self.tracks.len() - 1),
        };
        let start = if l.editor.contains(at) {
            crate::multitrack::time_at(l.editor, self.mt_view, at.x).max(0.0)
        } else {
            0.0
        };
        // Several files dropped together arrive one by one, with the same pointer position.
        let (track, start) = match self.dropped {
            Some((p, t, _)) if p == at && self.drop_side_by_side => {
                while self.tracks.len() <= t + 1 {
                    self.selected_track = None;
                    self.add_track();
                }
                (t + 1, start)
            }
            Some((p, t, end)) if p == at && t < self.tracks.len() => (t, end),
            _ => (track, start),
        };
        let long = wave.length as f32 / wave.rate.max(1) as f32;
        self.dropped = Some((at, track, start + long));
        self.add_clip(track, start, wave, pcm);
        true
    }

    /// An audio file chosen with Insert Files: a clip at the playhead on the selected track, or at
    /// the start of a new track after it. Undoable.
    pub fn insert_audio(
        &mut self,
        as_track: bool,
        wave: crate::waveform::WaveData,
        pcm: Option<(crate::audio::Audio, u32)>,
    ) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        if as_track || self.tracks.is_empty() {
            self.add_track();
        }
        let track = self
            .selected_track
            .unwrap_or(0)
            .min(self.tracks.len().saturating_sub(1));
        let start = if as_track { 0.0 } else { self.playhead };
        self.add_clip(track, start, wave, pcm);
        true
    }

    /// Whether a clip of the session plays the file at `path`.
    #[cfg(all(feature = "media", not(test)))]
    pub fn plays_file(&self, path: &std::path::Path) -> bool {
        let row = |f: &&FileRow| f.path.as_deref() == Some(path);
        let Some(f) = self.files.iter().find(row) else {
            return false;
        };
        let its = |m: usize| {
            let w = self.media.get(m).and_then(Option::as_ref);
            w.is_some_and(|w| std::sync::Arc::ptr_eq(w, &f.wave))
        };
        let mut clips = self.tracks.iter().flat_map(|t| &t.clips);
        clips.any(|c| c.media.is_some_and(its))
    }

    /// The sound of the session's video, which is in the Files panel: a clip where the video
    /// starts, on the first track with nothing on it, else on a new one.
    #[cfg(all(feature = "media", not(test)))]
    pub fn insert_video_sound(&mut self, path: &std::path::Path) -> bool {
        if self.scene != Scene::Multitrack || self.plays_file(path) {
            return false;
        }
        let free = |t: &crate::multitrack::DemoTrack| t.midi.is_none() && t.clips.is_empty();
        let free = self.tracks.iter().position(free);
        self.selected_track = free.or(self.tracks.len().checked_sub(1));
        // One that takes another's place starts where that one did, also before it has.
        let video = self.master.video.as_ref();
        let start = video.map_or(0.0, |v| v.offset.max(0.0)) as f32;
        self.insert_listed(free.is_none(), path, Some(start))
    }

    /// The same as `insert_audio` for a file that is in the Files panel.
    #[cfg(all(feature = "media", not(test)))]
    pub fn insert_listed(
        &mut self,
        as_track: bool,
        path: &std::path::Path,
        start: Option<f32>,
    ) -> bool {
        let row = |f: &FileRow| f.path.as_deref() == Some(path) && f.error.is_none();
        let Some(i) = self.files.iter().position(row) else {
            return false;
        };
        if self.scene != Scene::Multitrack {
            return false;
        }
        if as_track || self.tracks.is_empty() {
            self.add_track();
        }
        let last = self.tracks.len().saturating_sub(1);
        let track = self.selected_track.unwrap_or(0).min(last);
        let start = start.unwrap_or(if as_track { 0.0 } else { self.playhead });
        let wave = &self.files[i].wave;
        let length = wave.length as f32 / wave.rate.max(1) as f32;
        let (number, name) = self.media_of_file(i);
        let clip = plain_clip(name, start, length, number);
        let index = self.tracks[track].clips.len();
        self.edit(crate::edits::Edit::AddClip { track, index, clip });
        self.end = self.end.max(start + length);
        self.selected_track = Some(track);
        true
    }

    /// Puts an audio file on a track as a clip starting at `start` seconds, with its sound.
    fn add_clip(
        &mut self,
        track: usize,
        start: f32,
        wave: crate::waveform::WaveData,
        pcm: Option<(crate::audio::Audio, u32)>,
    ) {
        let length = wave.length as f32 / wave.rate.max(1) as f32;
        let from_file = self.pending_src.take();
        // A clip of a file is named without the file's extension.
        let name = match &from_file {
            Some(crate::audio::MediaSrc::File(p)) => p
                .file_stem()
                .map_or_else(|| wave.name.clone(), |s| s.to_string_lossy().into_owned()),
            _ => wave.name.clone(),
        };
        let wave = std::sync::Arc::new(wave);
        self.media.push(Some(wave.clone()));
        let number = self.media.len() - 1;
        if let Some((pcm, _)) = pcm {
            self.set_pcm(&wave, pcm.clone());
            // A dropped file is saved as a pointer to it; anything else as a file of its own.
            let src = from_file.unwrap_or_else(|| crate::audio::MediaSrc::Audio(pcm, name.clone()));
            self.media_src.push((number, src));
        } else if let Some(src) = from_file {
            self.media_src.push((number, src));
        }
        let clip = plain_clip(name, start, length, number);
        let index = self.tracks[track].clips.len();
        self.edit(crate::edits::Edit::AddClip { track, index, clip });
        self.end = self.end.max(start + length);
        self.selected_track = Some(track);
    }

    /// A clip at `start` seconds of audio made in the window, which is saved with the session.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn clip_of_audio(
        &mut self,
        name: &str,
        start: f32,
        wave: crate::waveform::WaveData,
        audio: crate::audio::Audio,
    ) -> crate::multitrack::DemoClip {
        let length = wave.length as f32 / wave.rate.max(1) as f32;
        let wave = std::sync::Arc::new(wave);
        self.media.push(Some(wave.clone()));
        let number = self.media.len() - 1;
        self.set_pcm(&wave, audio.clone());
        let src = crate::audio::MediaSrc::Audio(audio, name.to_string());
        self.media_src.push((number, src));
        self.end = self.end.max(start + length);
        plain_clip(name.to_string(), start, length, number)
    }

    /// Puts a mix on a new track of its own at `start` seconds, as one undo step.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn bounced_track(
        &mut self,
        name: &str,
        start: f32,
        wave: crate::waveform::WaveData,
        audio: crate::audio::Audio,
    ) {
        let mut track = crate::model::new_track(self.tracks.len(), name);
        let clip = self.clip_of_audio(name, start, wave, audio);
        track.clips.push(clip);
        let index = self.tracks.len();
        self.edit(crate::edits::Edit::AddTrack { index, track });
        self.selected_track = Some(index);
    }

    /// Puts `tracks` in place of the session's tracks, as one undo step.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn replace_tracks(
        &mut self,
        label: &'static str,
        tracks: Vec<crate::multitrack::DemoTrack>,
    ) {
        let now = |tracks| {
            let (name, master) = (self.name.clone(), self.master.clone());
            crate::edits::Snapshot::new(name, self.session_rate, tracks, master)
        };
        let before = std::sync::Arc::new(now(self.tracks.clone()));
        let after = std::sync::Arc::new(now(tracks));
        self.edit(crate::edits::Edit::Session {
            before,
            after,
            label,
        });
    }

    /// Keeps the audio of an opened file, to be played with it.
    pub fn set_pcm(
        &mut self,
        wave: &std::sync::Arc<crate::waveform::WaveData>,
        pcm: impl Into<crate::audio::Audio>,
    ) {
        self.pcm.retain(|(w, _)| !std::sync::Arc::ptr_eq(w, wave));
        self.pcm.push((wave.clone(), pcm.into()));
    }

    pub(crate) fn pcm_of(
        &self,
        wave: &std::sync::Arc<crate::waveform::WaveData>,
    ) -> Option<crate::audio::Audio> {
        self.pcm
            .iter()
            .find(|(w, _)| std::sync::Arc::ptr_eq(w, wave))
            .map(|(_, p)| p.clone())
    }

    /// Without the app's engine there is only the window's own mix.
    #[cfg(not(all(feature = "media", not(test))))]
    pub fn mix_sources(&mut self, rate: u32) -> Vec<crate::sound::Source> {
        self.sources(rate)
    }

    /// What plays now, placed on the timeline at the device's rate: the open file in the Waveform
    /// editor, or the clips of tracks that sound (muted tracks are left out, and when any track is
    /// soloed only the soloed ones play) in the Multitrack editor.
    pub fn sources(&self, rate: u32) -> Vec<crate::sound::Source> {
        let rate_f = f64::from(rate);
        if self.scene == Scene::Waveform {
            let plain = self.wave_sources();
            let (slots, levels) = self.wave_chain_now();
            let trying = match &self.chain_preview {
                Some((i, _, p)) if *i == crate::multitrack::WAVE => p,
                _ => slots,
            };
            let trying = levels.heard(trying);
            // A long file is read from the disk through a window around the playhead, which cannot
            // follow a jump from one cut to the next in time. The cuts are then mixed ahead of it.
            let jumps = plain.len() > 1 && plain.iter().any(|s| !s.pcm.at_hand());
            if !trying.iter().any(|s| s.enabled) && !jumps {
                return plain;
            }
            // Heard through the file's Voice Chain, which is not written into it until it is applied.
            let key = Self::live_key(crate::multitrack::WAVE, None);
            return match self.live_track(key, plain.clone(), trying, *levels, rate) {
                Some(live) => {
                    let total = live.frames();
                    vec![crate::sound::Source::plain(
                        crate::audio::Audio::Live(live),
                        0,
                        0,
                        total,
                        1.0,
                    )]
                }
                None => plain,
            };
        }
        self.track_sources(rate, rate_f)
    }

    /// The open file as it is, with no Voice Chain. An edited file plays from its clips over the
    /// decoded audio; one with no edits yet (no session) plays its audio from the start.
    /// The samples under the Waveform editor when it is zoomed in past its peaks.
    fn exact_samples(&self, editor: Rect) -> Option<std::cell::Ref<'_, crate::exact::Samples>> {
        let (_, width, _, _) = crate::waveform::lane_box(editor);
        let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
        let known = self.wave_doc.is_some() || self.pcm_of(&self.wave).is_some();
        if spp > crate::exact::limit(&self.wave) || !known {
            return None;
        }
        let from = (scroll - 1.0).floor().max(0.0) as i64;
        let to = (scroll + width as f64 * spp).ceil() as i64 + 2;
        let of = std::sync::Arc::as_ptr(&self.wave) as usize;
        let mut kept = self.exact.borrow_mut();
        kept.settle(of, from, to, || self.wave_sources());
        drop(kept);
        Some(self.exact.borrow())
    }

    pub(crate) fn wave_sources(&self) -> Vec<crate::sound::Source> {
        if let Some(doc) = self.wave_doc.as_ref() {
            return doc.clip_sources();
        }
        self.pcm_of(&self.wave)
            .map(|pcm| {
                let frames = pcm.frames();
                vec![crate::sound::Source::plain(pcm, 0, 0, frames, 1.0)]
            })
            .unwrap_or_default()
    }

    /// The session's clips that sound, each track through its Voice Chain.
    fn track_sources(&self, rate: u32, rate_f: f64) -> Vec<crate::sound::Source> {
        let any_solo = self.tracks.iter().any(|t| t.solo);
        let mut out = Vec::new();
        for (ti, t) in self.tracks.iter().enumerate() {
            if t.muted || (any_solo && !t.solo) {
                continue;
            }
            let gain = 10f32.powf(t.volume_db / 20.0);
            let chain = match &self.chain_preview {
                Some((i, None, c)) if *i == ti => c.as_slice(),
                _ => t.chain.as_slice(),
            };
            let chain = t.levels.heard(chain);
            let chained = chain.iter().any(|s| s.enabled);
            let mut own = Vec::new();
            for (ci, c) in t
                .clips
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.muted && !c.waiting())
            {
                let Some(pcm) = c
                    .media
                    .and_then(|i| self.media.get(i))
                    .and_then(|m| m.as_ref())
                    .and_then(|w| self.pcm_of(w))
                else {
                    continue;
                };
                let have = pcm.frames();
                let offset = (f64::from(c.offset) * rate_f) as u64;
                let frames =
                    ((f64::from(c.length) * rate_f) as u64).min(have.saturating_sub(offset));
                let start = (f64::from(c.start) * rate_f) as u64;
                // A clip with its own chain plays through it first, as a source of its own.
                let cchain = match &self.chain_preview {
                    Some((i, Some(k), p)) if *i == ti && *k == ci => p.as_slice(),
                    _ => c.chain.as_slice(),
                };
                let cchain = c.levels.heard(cchain);
                // The clip's own gain and fades come first, before its chain and the track's fader.
                let clip_gain =
                    10f32.powf(c.look.gain_db / 20.0) * if c.inverted { -1.0 } else { 1.0 };
                let mut source = crate::sound::Source::plain(
                    pcm,
                    start,
                    offset,
                    frames,
                    (if chained { 1.0 } else { gain }) * clip_gain,
                );
                source.env = c.look.curve(c.length, rate).map(std::sync::Arc::new);
                if cchain.iter().any(|s| s.enabled) {
                    let mut plain = source.clone();
                    plain.gain = clip_gain;
                    if let Some(live) = self.live_track(
                        Self::live_key(ti, Some(ci)),
                        vec![plain],
                        cchain,
                        c.levels,
                        rate,
                    ) {
                        let total = live.frames();
                        source = crate::sound::Source::plain(
                            crate::audio::Audio::Live(live),
                            0,
                            0,
                            total,
                            if chained { 1.0 } else { gain },
                        );
                    }
                }
                own.push(source);
            }
            if chained {
                if let Some(live) =
                    self.live_track(Self::live_key(ti, None), own.clone(), chain, t.levels, rate)
                {
                    let total = live.frames();
                    out.push(crate::sound::Source::plain(
                        crate::audio::Audio::Live(live),
                        0,
                        0,
                        total,
                        gain,
                    ));
                    continue;
                }
                // No effects in this build: the clips play as they are.
                for s in &mut own {
                    s.gain = gain;
                }
            }
            out.extend(own);
        }
        // The master's chain hears the whole mix, after the track faders.
        let master = match &self.chain_preview {
            Some((i, _, p)) if *i == crate::multitrack::MASTER => p.as_slice(),
            _ => self.master.chain.as_slice(),
        };
        let master = self.master.levels.heard(master);
        if !out.is_empty() && master.iter().any(|s| s.enabled) {
            if let Some(live) = self.live_track(
                Self::live_key(crate::multitrack::MASTER, None),
                out.clone(),
                master,
                self.master.levels,
                rate,
            ) {
                let total = live.frames();
                return vec![crate::sound::Source::plain(
                    crate::audio::Audio::Live(live),
                    0,
                    0,
                    total,
                    1.0,
                )];
            }
        }
        out
    }

    /// The chain the panel shows for `track`: its slots and levels, and the clip they belong to (None
    /// for the track's own). None when the Clip Effects tab is in front and no clip of the track is
    /// picked.
    pub(crate) fn chain_of(
        &self,
        track: usize,
    ) -> Option<(
        Vec<crate::multitrack::Slot>,
        crate::multitrack::Levels,
        Option<usize>,
    )> {
        if track == crate::multitrack::MASTER {
            return Some((self.master.chain.clone(), self.master.levels, None));
        }
        if track == crate::multitrack::WAVE {
            let (slots, levels) = self.wave_chain_now();
            return Some((slots.clone(), *levels, None));
        }
        if let Some(b) = crate::multitrack::bus_number(track) {
            let b = self.master.buses.get(b)?;
            return Some((b.chain.clone(), b.levels, None));
        }
        let t = self.tracks.get(track)?;
        if !self.clip_scope {
            return Some((t.chain.clone(), t.levels, None));
        }
        let ci = self.selected_clip.filter(|(tr, _)| *tr == track)?.1;
        let c = t.clips.get(ci)?;
        Some((c.chain.clone(), c.levels, Some(ci)))
    }

    /// The name of what the Voice Chain panel shows the chain of.
    pub(crate) fn chain_owner(&self) -> &str {
        let clip = self
            .chain_target()
            .and_then(|t| Some((t, self.chain_of(t)?.2?)));
        if let Some((t, c)) = clip {
            return &self.tracks[t].clips[c].name;
        }
        match self.chain_target() {
            Some(crate::multitrack::MASTER) => "Master",
            Some(t) => match crate::multitrack::bus_number(t) {
                Some(b) => &self.master.buses[b].name,
                None => self.tracks.get(t).map_or("", |t| t.name.as_str()),
            },
            None => "",
        }
    }

    /// Sets the levels of what the panel shows, without an undo entry (for a drag in progress).
    pub(crate) fn levels_live(
        &mut self,
        track: usize,
        f: impl FnOnce(&mut crate::multitrack::Levels),
    ) {
        if track == crate::multitrack::WAVE {
            f(&mut self.wave_chain_mut().1);
            return;
        }
        let clip = self.chain_of(track).and_then(|c| c.2);
        let (tracks, master) = (&mut self.tracks, &mut self.master);
        if let Some((_, levels)) = crate::multitrack::chain_mut(tracks, master, track, clip) {
            f(levels);
        }
    }

    /// The session's video was removed: its pictures go with it.
    #[cfg(all(feature = "video", not(test)))]
    pub fn close_video(&mut self) {
        self.video_asked = None;
        *self.video_texture.borrow_mut() = None;
        #[cfg(feature = "window")]
        crate::video_gpu::forget();
        self.video = None;
    }

    /// A video is open: its Video tab comes to the front.
    #[cfg(all(feature = "video", not(test)))]
    pub fn open_video(&mut self, player: crate::video::Player) {
        self.video_asked = None;
        self.video_serial.set(0);
        *self.video_texture.borrow_mut() = None;
        #[cfg(feature = "window")]
        crate::video_gpu::forget();
        self.video = Some(player);
        self.show_panel("video");
        self.video_follow();
    }

    /// Asks the video for the picture at the playhead when the playhead has moved (the decoder
    /// works on its own thread and skips what it cannot keep up with).
    #[cfg(all(feature = "video", not(test)))]
    pub fn video_follow(&mut self) {
        let Some(v) = self.video.as_ref() else {
            return;
        };
        // The session's video starts where the session says; a video opened by itself at 0.
        let offset = match &self.master.video {
            Some(m) if self.scene == Scene::Multitrack => m.offset,
            _ => 0.0,
        };
        // Turned off in Settings, nothing is decoded.
        if !self.prefs.video_picture {
            return;
        }
        let Some(at) =
            crate::videoops::video_time(f64::from(self.playhead), offset, v.info.duration)
        else {
            return;
        };
        let at = at as f32;
        let small_back = self.playing
            && self.video_asked.is_some_and(|last| {
                crate::video::is_small_step_back(f64::from(last), f64::from(at))
            });
        if small_back {
            self.video_window.borrow_mut().held_back += 1;
        } else if self.video_asked != Some(at) || v.is_playing() != self.playing {
            self.video_asked = Some(at);
            match self.playing {
                true => v.play_at(f64::from(at)),
                false => v.request(f64::from(at)),
            }
        }
    }

    pub(crate) fn change_markers(
        &mut self,
        label: &'static str,
        mut after: Vec<crate::multitrack::DemoMarker>,
    ) {
        let before = self.master.markers.clone();
        self.attach_new(&before, &mut after);
        if before == after {
            return;
        }
        self.edit(crate::edits::Edit::Markers {
            before,
            after,
            label,
        });
    }

    /// Adds a marker at the playhead, named as the app names them ("Marker 3"), as one undo step.
    pub fn add_marker(
        &mut self,
        kind: crate::multitrack::MarkKind,
        base: &str,
        label: &'static str,
    ) {
        let list = &self.master.markers;
        let name = if kind == crate::multitrack::MarkKind::CdTrack {
            format!(
                "Track {}",
                list.iter()
                    .filter(|m| m.kind == crate::multitrack::MarkKind::CdTrack)
                    .count()
                    + 1
            )
        } else {
            let mut n = list.len() + 1;
            loop {
                let name = format!("{base} {n}");
                if !list.iter().any(|m| m.name == name) {
                    break name;
                }
                n += 1;
            }
        };
        self.marker_serial += 1;
        // A chapter or a cart timer (and the range kinds) take the time selection when there is
        // one; the others are a point at the playhead.
        let (position, duration) = match (self.mt_selection, kind) {
            (
                Some((a, b)),
                crate::multitrack::MarkKind::Chapter
                | crate::multitrack::MarkKind::CartTimer
                | crate::multitrack::MarkKind::Subclip
                | crate::multitrack::MarkKind::SocialClip,
            ) => (a, b - a),
            (Some((a, b)), crate::multitrack::MarkKind::Cue) if label == "Add Range Marker" => {
                (a, b - a)
            }
            _ => (self.playhead, 0.0),
        };
        let marker = crate::multitrack::DemoMarker {
            id: format!("new-{}", self.marker_serial),
            name,
            kind,
            position,
            duration,
            ..Default::default()
        };
        let mut after = self.master.markers.clone();
        let at = after.partition_point(|m| m.position <= marker.position);
        after.insert(at, marker);
        self.change_markers(label, after);
    }

    /// A marker command with a file in front: a WAV file keeps plain and range markers.
    fn file_marker_command(&mut self, path: &str) {
        let Some(doc) = self.wave_doc.as_ref() else {
            return;
        };
        let mut cues = doc.cues();
        let range = self.doc_range();
        let playhead = (f64::from(self.playhead) * f64::from(self.wave.rate)).max(0.0) as u64;
        let label = match path {
            "Edit > Markers > Add Cue Marker" => {
                let at = playhead.min(doc.length());
                cues.push((at, 0, next_mark_name(&cues, &self.prefs.marker)));
                "Add Marker"
            }
            "Edit > Markers > Add Range Marker" => {
                let Some((a, b)) = range else {
                    self.chosen = Some("Select a time range first.".into());
                    return;
                };
                cues.push((a, b - a, next_mark_name(&cues, "Range")));
                "Add Range Marker"
            }
            "Edit > Markers > Add Retake Marker"
            | "Edit > Markers > Add Cut This Marker"
            | "Edit > Markers > Add Great Bit Marker" => {
                let (base, label) = match path.rsplit(" > ").next() {
                    Some("Add Retake Marker") => ("Retake", "Add Retake Marker"),
                    Some("Add Cut This Marker") => ("Cut this", "Add Cut this Marker"),
                    _ => ("Great bit", "Add Great bit Marker"),
                };
                let name = next_mark_name(&cues, base);
                cues.push((playhead.min(doc.length()), 0, name));
                label
            }
            "Edit > Markers > Add Subclip Marker"
            | "Edit > Markers > Add CD Track Marker"
            | "Edit > Markers > Add Cart Timer Marker" => {
                let here = (playhead.min(doc.length()), 0);
                let span = range.map(|(a, b)| (a, b - a));
                let (kind, label) = match path.rsplit(" > ").next() {
                    Some("Add Subclip Marker") => ("subclip", "Add Subclip Marker"),
                    Some("Add CD Track Marker") => ("cd_track", "Add CD Track Marker"),
                    _ => ("cart_timer", "Add Cart Timer Marker"),
                };
                let ((at, long), name) = match (kind, span) {
                    ("subclip", None) => {
                        self.chosen = Some("Select a time range first.".into());
                        return;
                    }
                    ("subclip", Some(s)) => (s, next_mark_name(&cues, "Subclip")),
                    ("cd_track", _) => {
                        let one = |c: &&crate::waveedit::Mark| {
                            doc.cue_kind(&c.2).as_deref() == Some("cd_track")
                        };
                        let n = cues.iter().filter(one).count() + 1;
                        (here, format!("Track {n}"))
                    }
                    (_, s) => (s.unwrap_or(here), next_mark_name(&cues, "Cart")),
                };
                cues.push((at, long, name.clone()));
                return self.put_cues_of(label, cues, Some((name, kind)));
            }
            "Edit > Markers > Delete All Markers" if !cues.is_empty() => {
                cues.clear();
                "Delete All Markers"
            }
            "Edit > Markers > Delete All Markers" => return,
            "Edit > Markers > Delete Selected Markers" => {
                let ids = self.picked_markers.clone();
                return self.delete_markers(&ids);
            }
            "Edit > Markers > Rename Selected Marker..." => return self.rename_picked_marker(),
            _ => {
                self.chosen = Some("A file keeps plain and range markers only.".into());
                return;
            }
        };
        self.put_cues(label, cues);
    }

    /// The open file's markers from now on, as one step.
    pub(crate) fn put_cues(&mut self, label: &'static str, cues: Vec<(u64, u64, String)>) {
        self.put_cues_of(label, cues, None);
    }

    /// The same, with the kind of the one that is new.
    fn put_cues_of(
        &mut self,
        label: &'static str,
        mut cues: Vec<(u64, u64, String)>,
        new: Option<(String, &'static str)>,
    ) {
        cues.sort_by_key(|c| c.0);
        let selection = self.selection;
        self.edit_doc(label, move |d| {
            let before = d.doc.clone();
            d.set_cues(&cues);
            if let Some((name, kind)) = &new {
                d.set_cue_kind(name, kind);
            }
            Some(before)
        });
        // Marking does not change what is selected.
        self.selection = selection;
    }

    /// Takes the picked markers out (one undo step).
    pub fn delete_picked_markers(&mut self) {
        let picked = std::mem::take(&mut self.picked_markers);
        let after: Vec<_> = self
            .master
            .markers
            .iter()
            .filter(|m| !picked.contains(&m.id))
            .cloned()
            .collect();
        let n = self.master.markers.len() - after.len();
        if n > 0 {
            let label = match n {
                1 => "Delete Marker",
                n => crate::fx_line::kept(format!("Delete {n} Markers")),
            };
            self.change_markers(label, after);
        }
    }

    /// Takes every marker out (one undo step).
    pub fn delete_all_markers(&mut self) {
        self.picked_markers.clear();
        self.change_markers("Delete All Markers", Vec::new());
    }

    /// The track (or the master) the Voice Chain panel is working on.
    pub(crate) fn chain_target(&self) -> Option<usize> {
        if self.scene == Scene::Waveform {
            return Some(crate::multitrack::WAVE);
        }
        let bus = self.selected_bus.filter(|b| *b < self.master.buses.len());
        if let Some(b) = bus {
            return Some(crate::multitrack::BUS + b);
        }
        // A clip's own effects show wherever the clip is, whichever track is picked.
        if self.clip_scope && self.scene == Scene::Multitrack {
            if let [only] = self.chosen_clips()[..] {
                return Some(only.0);
            }
        }
        // With nothing picked it is the picked clip's track, or the first.
        let there = |t: &usize| *t < self.tracks.len();
        self.selected_track
            .filter(|t| there(t) || *t == crate::multitrack::MASTER)
            .or_else(|| self.selected_clip.map(|c| c.0).filter(there))
            .or_else(|| (!self.tracks.is_empty()).then_some(0))
    }

    /// What is in the first text box of a dialog.
    fn first_text(&self, d: &crate::dialogs::Snapshot) -> String {
        d.ops
            .iter()
            .enumerate()
            .find_map(|(i, o)| match o {
                crate::dialogs::Op::Text {
                    input: true, text, ..
                } => Some(
                    self.dialog_texts
                        .get(&i)
                        .cloned()
                        .unwrap_or_else(|| text.clone()),
                ),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Asks for one line of text, starting with `now` and the keyboard in the box.
    pub(crate) fn ask_text(&mut self, key: &str, title: &str, label: &str, ok: &str, now: String) {
        let d = crate::dialogs::prompt(key, title, label, ok);
        self.dialog = Some(key.to_string());
        self.dialog_fields.clear();
        self.select_open = None;
        self.dialog_texts.clear();
        self.text_focus = d
            .ops
            .iter()
            .position(|o| matches!(o, crate::dialogs::Op::Text { input: true, .. }));
        if let Some(i) = self.text_focus {
            self.dialog_texts.insert(i, now);
        }
    }

    /// Is the preset shown for the selected track one the person saved (so it can be deleted)?
    pub fn preset_is_user(&self) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        {
            return self
                .chain_target()
                .and_then(|t| self.preset_of.get(&t))
                .is_some_and(|n| self.user_presets.iter().any(|p| &p.name == n));
        }
        #[allow(unreachable_code)]
        false
    }

    /// Reads the person's presets from the preferences and puts them in the list the Presets box
    /// opens.
    #[cfg(all(feature = "media", not(test)))]
    pub fn load_user_presets(&mut self) {
        if let Some(dir) = self.settings_dir.clone() {
            self.user_presets = crate::presets::user(&dir);
        }
    }

    /// Save in the name box: the chain of the selected track (or the master) is kept as a preset.
    #[cfg(all(feature = "media", not(test)))]
    fn save_user_preset(&mut self, d: &crate::dialogs::Snapshot) {
        let name = self
            .dialog_boxes(d)
            .first()
            .map(|t| t.trim().to_string())
            .unwrap_or_default();
        let (Some(track), Some(dir)) = (self.chain_target(), self.settings_dir.clone()) else {
            return;
        };
        if name.is_empty() {
            return;
        }
        let Some((slots, levels, _)) = self.chain_of(track) else {
            return;
        };
        self.chosen = Some(
            match crate::presets::save_user(&dir, &name, &slots, levels) {
                Ok(()) => {
                    self.preset_of.insert(track, name.clone());
                    format!("Saved preset {name}.")
                }
                Err(e) => e,
            },
        );
        self.load_user_presets();
    }

    /// Deletes a preset the person saved.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn delete_user_preset(&mut self, name: &str) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        self.chosen = Some(match crate::presets::delete_user(&dir, name) {
            Ok(()) => {
                self.preset_of.retain(|_, n| n != name);
                format!("Deleted preset {name}.")
            }
            Err(e) => e,
        });
        self.load_user_presets();
    }

    /// An added effect shows the Voice Chain panel, unless Settings says not to.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn show_chain_after_add(&mut self) {
        if self.prefs.chain_on_add {
            self.show_panel("voice-chain");
        }
    }

    /// Puts `id` in the Voice Chain the panel shows, through its settings when it has any.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn add_effect(&mut self, id: &str) {
        let Some(track) = self.chain_target() else {
            return;
        };
        if crate::plugins::is_plugin(id) {
            self.add_plugin(track, id);
            return self.show_chain_after_add();
        }
        let Some(info) = crate::fx_window::Info::of(id) else {
            return;
        };
        let slot = crate::multitrack::Slot {
            effect: id.to_string(),
            params: info
                .params
                .iter()
                .map(|p| (p.rule.key.clone(), p.rule.default))
                .collect(),
            ..Default::default()
        };
        let new = slot.id;
        let at = self.chain_free.take();
        if self.put_effect(slot, at).is_none() {
            return;
        }
        self.show_chain_after_add();
        self.open_fx(new);
        self.chosen = Some(if track == crate::multitrack::WAVE {
            format!(
                "Added {}. Save writes it into the file; bypass the chain to save without it.",
                info.name
            )
        } else {
            format!("Added {} to {}.", info.name, self.chain_owner())
        });
    }

    /// Opens the settings of an existing slot, showing the values it has.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn open_slot_settings(&mut self, track: usize, row: usize) {
        if self.open_plugin(track, row) {
            return;
        }
        if let Some(slot) = self.chain_of(track).and_then(|c| c.0.get(row).cloned()) {
            self.open_fx(slot.id);
        }
    }

    /// Key of the live audio of a track (clip None) or of one of its clips.
    pub(crate) fn live_key(track: usize, clip: Option<usize>) -> usize {
        if track >= crate::multitrack::BUS {
            return track;
        }
        track * 100_000 + clip.map_or(0, |c| c + 1)
    }

    /// The live audio of a track played through its chain: the one already made when the clips
    /// are as they were, otherwise a new one. The chain it runs is brought up to date.
    #[cfg(all(feature = "media", not(test)))]
    fn live_track(
        &self,
        key: usize,
        clips: Vec<crate::sound::Source>,
        chain: &[crate::multitrack::Slot],
        levels: crate::multitrack::Levels,
        rate: u32,
    ) -> Option<std::sync::Arc<dyn crate::audio::LiveSource>> {
        let stamp = format!(
            "{rate}{:?}",
            clips
                .iter()
                .map(|s| {
                    (
                        s.start,
                        s.offset,
                        s.frames,
                        s.pcm.frames(),
                        s.pcm.ident(),
                        s.gain.to_bits(),
                    )
                })
                .collect::<Vec<_>>()
        );
        let mut live = self.live.borrow_mut();
        if let Some((s, l)) = live.get(&key) {
            if *s == stamp {
                l.set_chain(chain, levels);
                return Some(l.clone());
            }
        }
        let l: std::sync::Arc<dyn crate::audio::LiveSource> =
            crate::live::LiveTrack::new(clips, chain.to_vec(), levels, rate);
        live.insert(key, (stamp, l.clone()));
        Some(l)
    }

    #[cfg(not(all(feature = "media", not(test))))]
    fn live_track(
        &self,
        _track: usize,
        _clips: Vec<crate::sound::Source>,
        _chain: &[crate::multitrack::Slot],
        _levels: crate::multitrack::Levels,
        _rate: u32,
    ) -> Option<std::sync::Arc<dyn crate::audio::LiveSource>> {
        None
    }

    /// The levels going into and coming out of the open file's Voice Chain since the last look.
    fn wave_chain_heard(&mut self) -> Option<[f32; 4]> {
        let sink = self.sink.as_ref().filter(|_| self.playing)?;
        let (at, rate) = (sink.position()?, u64::from(sink.rate()));
        // Not more than a tenth of a second back, so a jump costs nothing.
        let from =
            std::mem::replace(&mut self.wave_metered, at).clamp(at.saturating_sub(rate / 10), at);
        let key = Self::live_key(crate::multitrack::WAVE, None);
        let live = self.live.borrow().get(&key).map(|(_, l)| l.clone())?;
        live.peaks(from, at)
    }

    /// Brings the live audio of a track up to date with its chain (or the chain being tried), so a
    /// change is heard without stopping. A track that has just got its first effect starts again.
    pub(crate) fn push_chain(&mut self, track: usize) {
        let Some((committed, levels, clip)) = self.chain_of(track) else {
            return;
        };
        self.push_this(track, clip, committed, levels);
    }

    /// The same for the chain of a track, or of one of its clips, whatever the panel shows.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn push_chain_at(&mut self, track: usize, clip: Option<usize>) {
        let (chain, levels) = self.fx_chain(crate::fx_window::Spot {
            track,
            clip,
            row: 0,
        });
        self.push_this(track, clip, chain, levels);
    }

    fn push_this(
        &mut self,
        track: usize,
        clip: Option<usize>,
        committed: Vec<crate::multitrack::Slot>,
        levels: crate::multitrack::Levels,
    ) {
        let chain = match &self.chain_preview {
            Some((i, c, p)) if *i == track && *c == clip => p.clone(),
            _ => committed,
        };
        // With the chain's power off nothing of it is heard, its gains included.
        let (chain, levels) = match levels.on {
            true => (chain, levels),
            false => Default::default(),
        };
        let key = Self::live_key(track, clip);
        let has_live = self.live.borrow().contains_key(&key);
        if let Some((_, l)) = self.live.borrow().get(&key) {
            l.set_chain(&chain, levels);
        }
        let chained = chain.iter().any(|s| s.enabled);
        if self.playing && chained != has_live {
            self.sync_sound();
        }
    }

    /// Changes a track's Voice Chain as one undoable edit and starts the processing it needs.
    pub fn set_chain(&mut self, track: usize, after: Vec<crate::multitrack::Slot>) {
        self.set_chain_as("Voice Chain", track, after);
    }

    /// The same, called `label` in the history. A run of changes by one panel is one step.
    pub(crate) fn set_chain_as(
        &mut self,
        label: &'static str,
        track: usize,
        after: Vec<crate::multitrack::Slot>,
    ) {
        if !self.clip_scope {
            self.preset_of.remove(&track);
        }
        let levels = self.chain_of(track).map_or_else(Default::default, |c| c.1);
        self.change_chain(label, track, after, levels);
    }

    /// Changes the chain and its levels as one undo step.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn set_chain_and(
        &mut self,
        track: usize,
        after: Vec<crate::multitrack::Slot>,
        levels: crate::multitrack::Levels,
    ) {
        if !self.clip_scope {
            self.preset_of.remove(&track);
        }
        self.change_chain("Voice Chain", track, after, levels);
    }

    /// Changes the levels around a track's Voice Chain (gain in, gain out, mix) as one undo step.
    pub fn set_levels(&mut self, track: usize, levels: crate::multitrack::Levels) {
        let slots = self.chain_of(track).map(|c| c.0).unwrap_or_default();
        self.change_chain("Voice Chain", track, slots, levels);
    }

    /// Puts the effects of a track or bus after its fader, or before it.
    pub(crate) fn effects_after(&mut self, track: usize, after: bool) {
        let Some((slots, levels, _)) = self.chain_of(track) else {
            return;
        };
        let label = if after {
            "Effects After the Fader"
        } else {
            "Effects Before the Fader"
        };
        self.vc.moving = Some(after);
        self.change_chain(label, track, slots, levels);
    }

    fn change_chain(
        &mut self,
        label: &'static str,
        track: usize,
        after: Vec<crate::multitrack::Slot>,
        levels_after: crate::multitrack::Levels,
    ) {
        let Some((before, levels_before, clip)) = self.chain_of(track) else {
            return;
        };
        // Presets, rules and copies bring effects, not which side of the fader they are on.
        let levels_after = crate::multitrack::Levels {
            after: self.vc.moving.take().unwrap_or(levels_before.after),
            ..levels_after
        };
        if before == after && levels_before == levels_after {
            return;
        }
        // The open file's chain is a preview, not an edit: Apply writes it, and that can be undone.
        if track == crate::multitrack::WAVE {
            *self.wave_chain_mut() = (after, levels_after);
            self.push_chain(track);
            return;
        }
        self.edit(crate::edits::Edit::Chain {
            track,
            clip,
            before,
            after,
            levels_before,
            levels_after,
            label,
        });
        self.push_chain(track);
    }

    /// Makes the sound device do what the transport says: play from the playhead, or stop.
    /// Puts the playhead at `t` seconds and, while playing, moves the sound there.
    pub(crate) fn seek_sound(&mut self, t: f32) {
        self.playhead = t;
        self.following.fresh();
        if self.playing {
            self.sync_sound();
        }
    }

    pub(crate) fn sync_sound(&mut self) {
        #[cfg(all(feature = "sound", not(test)))]
        if self.sync_engine() {
            return;
        }
        let Some(rate) = self.sink.as_ref().map(|s| s.rate()) else {
            return;
        };
        // The open file is not played into a take of it.
        let into_file = self.recording && self.scene == Scene::Waveform;
        if self.playing && !into_file {
            let sources = self.sources(rate);
            let from = (f64::from(self.playhead) * f64::from(rate)) as u64;
            // What is heard first is read before it starts, or its first moment would be silent.
            for s in &sources {
                if from >= s.start && from < s.start + s.frames {
                    s.pcm.ready(s.offset + from - s.start, rate);
                }
            }
            if let Some(sink) = self.sink.as_mut() {
                sink.play(sources, from);
            }
        } else if let Some(sink) = self.sink.as_mut() {
            sink.stop();
        }
    }

    /// Playback through the app's engine, for the Multitrack editor. True when the engine has it;
    /// false leaves it to the window's own path.
    #[cfg(all(feature = "sound", not(test)))]
    fn sync_engine(&mut self) -> bool {
        let Some(mut engine) = self.engine.take() else {
            return false;
        };
        let mut handled = false;
        if self.playing && matches!(self.scene, Scene::Multitrack | Scene::Mixer) {
            // A chain being tried out in a settings dialog is heard too.
            let mut tracks = self.tracks.clone();
            let mut master = self.master.clone();
            if let Some((track, clip, chain)) = &self.chain_preview {
                let found = crate::multitrack::chain_mut(&mut tracks, &mut master, *track, *clip);
                if let Some((now, _)) = found {
                    now.clone_from(chain);
                }
            }
            // What a punch-in records over is quiet from the punch point on.
            if let Some((plan, rate)) = self.record_plan.filter(|_| self.recording) {
                if let Some((from, _)) = plan.punch {
                    for t in tracks.iter_mut().filter(|t| t.armed) {
                        let from = (from / rate) as f32;
                        if let Some(clips) = crate::punch::cut_out(&t.clips, from, f32::MAX) {
                            t.clips = clips;
                        }
                    }
                }
            }
            let shown = crate::engine_audio::Shown {
                original: self.session_source.as_ref().map(|s| s.0.as_path()),
                tracks: &tracks,
                master: &master,
                added: &self.media_src,
                rate: self.sink.as_ref().map_or(48_000, |s| s.rate()),
            };
            match engine.play(
                &shown,
                f64::from(self.playhead),
                (
                    self.looping && !self.recording,
                    self.skipping && !self.recording,
                ),
                self.play_span(),
            ) {
                Ok(()) => {
                    if let Some(sink) = self.sink.as_mut() {
                        sink.stop();
                    }
                    handled = true;
                }
                Err(e) => {
                    engine.stop();
                    // Recording into an empty session has nothing to play.
                    if !self.recording {
                        self.chosen = Some(format!("Playing without the app's engine: {e}"));
                    }
                }
            }
        } else {
            engine.stop();
        }
        self.engine = Some(engine);
        handled
    }

    /// Time passed while the window was shown: moves the playhead while playing. With a sound
    /// device the playhead follows the device, so it stays with what is heard.
    pub fn tick(&mut self, seconds: f32) {
        self.rows_settle(false);
        self.markers_follow();
        self.history_follow();
        self.status_tick();
        self.preview_tick();
        #[cfg(all(feature = "media", not(test)))]
        {
            self.fx_tick();
            self.bake_tick();
            self.auto_take_tick();
            self.push_metronome();
        }
        #[cfg(all(feature = "sound", not(test)))]
        let now = self.engine.as_mut().and_then(|e| e.take_heard());
        #[cfg(not(all(feature = "sound", not(test))))]
        let now: Option<crate::meters::Readings> = None;
        // The window's own path (the Waveform editor) has the master's levels only.
        let own = self.sink.as_ref().map(|s| s.peaks());
        let now = now
            .or(own.map(|master| crate::meters::Readings {
                master,
                wave_chain: self.wave_chain_heard(),
                ..Default::default()
            }))
            .filter(|_| self.playing);
        let counts = (self.tracks.len(), self.master.buses.len());
        self.board.speakers = self.speakers_now();
        self.board
            .feed(now.as_ref(), &self.track_inputs, counts, seconds);
        self.playlist_tick();
        if let Some(left) = self.count_in.as_mut() {
            *left -= seconds;
            if *left <= 0.0 {
                self.count_in = None;
                self.press_now(Transport::Record);
            }
            return;
        }
        if !self.playing {
            self.following.fresh();
            return;
        }
        let heard = self.sink.as_ref().and_then(|s| {
            s.position()
                .map(|f| (f as f64 / f64::from(s.rate())) as f32)
        });
        #[cfg(all(feature = "sound", not(test)))]
        let heard = self
            .engine
            .as_mut()
            .and_then(|e| e.position())
            .map(|s| s as f32)
            .or(heard);
        self.playhead = heard.unwrap_or(self.playhead + seconds);
        if self.recording && self.punch_done() {
            self.press(Transport::Record);
            return;
        }
        // Playing that began before or inside the time selection stops at its end.
        let session = matches!(self.scene, Scene::Multitrack | Scene::Mixer);
        if session && self.stop_at_selection && !self.recording && !self.looping && !self.skipping {
            if let Some((a, b)) = self.mt_selection {
                if self.played_from >= a - 0.001 && self.played_from < b && self.playhead >= b {
                    self.playing = false;
                    self.playhead = if self.returns() { self.played_from } else { b };
                    self.sync_sound();
                    return;
                }
            }
        }
        self.follow_tick(Self::now_ms());
        // Skip Selection jumps over it (Waveform editor; the engine does it for a session).
        if self.skipping && self.scene == Scene::Waveform && !self.recording {
            if let Some((a, b)) = self.play_span() {
                if self.playhead >= a && self.playhead < b {
                    self.playhead = b;
                    self.sync_sound();
                }
            }
        }
        // Loop with a time selection repeats the selection (Waveform editor).
        if self.looping && self.scene == Scene::Waveform && !self.recording {
            if let Some((a, b)) = self.selection {
                let (a, b) = (a.min(b), a.max(b));
                let rate = f64::from(self.wave.rate.max(1));
                if b > a && f64::from(self.playhead) >= b / rate {
                    self.playhead = (a / rate) as f32;
                    self.sync_sound();
                    return;
                }
            }
        }
        // A recording runs on past the end; only Stop, Record or a punch-out ends it.
        // An empty session plays on, for a count or a click before anything is in it.
        if self.end > 0.0 && self.playhead >= self.end && !self.recording {
            if self.looping {
                self.playhead = 0.0;
                self.sync_sound();
            } else {
                self.playhead = self.end;
                self.playing = false;
                self.sync_sound();
            }
        }
    }

    pub(crate) fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
    }

    /// Notes an edit that has already been done (a fader dragged live, say) in the history.
    pub(crate) fn record(&mut self, e: crate::edits::Edit) {
        self.rows_settle(true);
        let e = self.with_markers(e);
        let mut e = e;
        if let Some(left) = e.share(self.last_kept.as_ref()) {
            self.last_kept = Some(left);
        }
        let label = e.label();
        let next = e.clone();
        // A change to the session belongs in the session's history even with a file in front.
        let history = match (&e, self.parked.as_mut()) {
            (crate::edits::Edit::Doc { .. }, _) | (_, None) => &mut self.history,
            (_, Some(session)) => session,
        };
        history.record(label, Self::now_ms(), e, |top| {
            crate::edits::merge(top, &next)
        });
        if let Some(old) = history.back(UNPACKED) {
            old.pack();
        }
        history.lighten(crate::edits::Edit::weight, UNDO_MOST, UNDO_LEAST);
        // What is playing follows an edit at once.
        if self.playing {
            self.sync_sound();
        }
    }

    /// Does an edit and records it.
    pub fn edit(&mut self, e: crate::edits::Edit) {
        let e = match std::mem::take(&mut self.video_goes) {
            true => self.with_its_video(e),
            false => e,
        };
        crate::edits::apply(&mut self.tracks, &mut self.master, &e);
        if let crate::edits::Edit::Session { after, .. } = &e {
            self.renamed(&after.name);
            self.session_rate = after.rate;
        }
        if matches!(
            e,
            crate::edits::Edit::DeleteClip { .. }
                | crate::edits::Edit::SplitClip { .. }
                | crate::edits::Edit::WithVideo { .. }
        ) {
            self.selected_clip = None;
        }
        self.record(e);
    }

    /// Takes back the last edit; the name of what was undone, if anything.
    pub fn undo(&mut self) -> Option<String> {
        self.rows_settle(true);
        let label = self.history.snapshot().undo_label?;
        let chosen = self.chosen_kept();
        let (tracks, master) = (&mut self.tracks, &mut self.master);
        let mut doc_back = None;
        let mut shown = None;
        let done = self.history.step(crate::undo_history::Step::Undo, |e| {
            if let crate::edits::Edit::Session { before, .. } = e {
                shown = Some(before.clone());
            }
            match e {
                crate::edits::Edit::Doc {
                    before, src_before, ..
                } => doc_back = Some((before.clone(), src_before.clone())),
                _ => crate::edits::revert(tracks, master, e),
            }
            Ok::<(), ()>(())
        });
        if let Some((d, src)) = doc_back {
            self.set_doc(d, src);
        }
        #[cfg(all(feature = "media", not(test)))]
        let whole = shown.is_some();
        if let Some(s) = shown {
            self.renamed(&s.name);
            self.session_rate = s.rate;
        }
        if done == Ok(true) {
            self.choose_kept(chosen);
            if self.playing {
                self.sync_sound();
            }
            self.chosen = Some(format!("Undo {label}"));
            self.libraries_back();
            self.files_back();
            #[cfg(all(feature = "media", not(test)))]
            if whole {
                self.files_follow_session();
            }
            return Some(label);
        }
        None
    }

    /// Does the edit that was taken back again; its name, if anything.
    pub fn redo(&mut self) -> Option<String> {
        let label = self.history.snapshot().redo_label?;
        let chosen = self.chosen_kept();
        let (tracks, master) = (&mut self.tracks, &mut self.master);
        let mut doc_back = None;
        let mut shown = None;
        let done = self.history.step(crate::undo_history::Step::Redo, |e| {
            if let crate::edits::Edit::Session { after, .. } = e {
                shown = Some(after.clone());
            }
            match e {
                crate::edits::Edit::Doc {
                    after, src_after, ..
                } => doc_back = Some((after.clone(), src_after.clone())),
                _ => crate::edits::apply(tracks, master, e),
            }
            Ok::<(), ()>(())
        });
        if let Some((d, src)) = doc_back {
            self.set_doc(d, src);
        }
        #[cfg(all(feature = "media", not(test)))]
        let whole = shown.is_some();
        if let Some(s) = shown {
            self.renamed(&s.name);
            self.session_rate = s.rate;
        }
        if done == Ok(true) {
            self.choose_kept(chosen);
            if self.playing {
                self.sync_sound();
            }
            self.chosen = Some(format!("Redo {label}"));
            self.libraries_back();
            self.files_back();
            #[cfg(all(feature = "media", not(test)))]
            if whole {
                self.files_follow_session();
            }
            return Some(label);
        }
        None
    }

    /// Moves to a point in the history (0 is the base): the History panel's row.
    pub fn jump_to(&mut self, position: usize) {
        let (tracks, master) = (&mut self.tracks, &mut self.master);
        let mut doc_back = None;
        let mut shown = None;
        let _ = self.history.jump_to(position, |step, e| {
            match (step, e) {
                (
                    crate::undo_history::Step::Undo,
                    crate::edits::Edit::Doc {
                        before, src_before, ..
                    },
                ) => doc_back = Some((before.clone(), src_before.clone())),
                (
                    crate::undo_history::Step::Redo,
                    crate::edits::Edit::Doc {
                        after, src_after, ..
                    },
                ) => doc_back = Some((after.clone(), src_after.clone())),
                (crate::undo_history::Step::Undo, e) => {
                    if let crate::edits::Edit::Session { before, .. } = e {
                        shown = Some(before.clone());
                    }
                    crate::edits::revert(tracks, master, e);
                }
                (crate::undo_history::Step::Redo, e) => {
                    if let crate::edits::Edit::Session { after, .. } = e {
                        shown = Some(after.clone());
                    }
                    crate::edits::apply(tracks, master, e);
                }
            }
            Ok::<(), ()>(())
        });
        if let Some((d, src)) = doc_back {
            self.set_doc(d, src);
        }
        #[cfg(all(feature = "media", not(test)))]
        let whole = shown.is_some();
        if let Some(s) = shown {
            self.renamed(&s.name);
            self.session_rate = s.rate;
        }
        self.selected_clip = None;
        self.libraries_back();
        self.files_back();
        #[cfg(all(feature = "media", not(test)))]
        if whole {
            self.files_follow_session();
        }
    }

    /// Keeps the audio of the file opened in the Waveform editor and makes it editable: its
    /// session is one clip over the audio. Edits then go through the app's own `wave_edit`.
    pub fn open_audio(
        &mut self,
        wave: &std::sync::Arc<crate::waveform::WaveData>,
        pcm: impl Into<crate::audio::Audio>,
        rate: u32,
    ) {
        let pcm = pcm.into();
        self.set_pcm(wave, pcm.clone());
        let doc = crate::waveedit::WaveDoc::drawn(wave, pcm, rate);
        if let Some(f) = self
            .files
            .iter_mut()
            .find(|f| std::sync::Arc::ptr_eq(&f.wave, wave))
        {
            f.doc = Some(doc.clone());
        }
        if std::sync::Arc::ptr_eq(&self.wave, wave) {
            self.wave_doc = Some(doc);
        }
    }

    /// The selection of the Waveform editor as frames of the edited file, ordered.
    pub(crate) fn doc_range(&self) -> Option<(u64, u64)> {
        let doc = self.wave_doc.as_ref()?;
        let (a, b) = self.selection?;
        let scale = f64::from(doc.rate) / f64::from(self.wave.rate.max(1));
        let (a, b) = ((a.min(b) * scale).round(), (a.max(b) * scale).round());
        (b > a).then_some((a as u64, b as u64))
    }

    /// Does an edit of the open file: `make` changes the session and returns the one before.
    pub(crate) fn edit_doc(
        &mut self,
        label: &'static str,
        make: impl FnOnce(&mut crate::waveedit::WaveDoc) -> Option<std::sync::Arc<serde_json::Value>>,
    ) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        let (sides, label) = (self.before_sides(), self.side_label(label));
        let Some(doc) = self.wave_doc.as_mut() else {
            return false;
        };
        let source = doc.source.clone();
        let Some(before) = make(doc) else {
            return false;
        };
        #[cfg(all(feature = "media", not(test)))]
        if let Some(sides) = sides {
            sides.put_back(doc);
        }
        let (after, now) = (doc.doc.clone(), doc.source.clone());
        let baked = !now.same(&source);
        self.refresh_wave();
        self.record(crate::edits::Edit::Doc {
            before,
            after,
            src_before: baked.then_some(source),
            src_after: baked.then_some(now),
            label,
        });
        self.chosen = Some(label.to_string());
        true
    }

    /// Selects a part of the open file, in its own samples, with the playhead at its start. An
    /// empty part leaves nothing selected.
    pub(crate) fn pick_doc(&mut self, a: u64, b: u64) {
        let Some(doc) = self.wave_doc.as_ref() else {
            return;
        };
        let rate = f64::from(doc.rate.max(1));
        let scale = f64::from(self.wave.rate.max(1)) / rate;
        self.selection = (b > a).then_some((a as f64 * scale, b as f64 * scale));
        self.playhead = (a as f64 / rate) as f32;
    }

    fn doc_length(&self) -> u64 {
        self.wave_doc.as_ref().map_or(0, |d| d.length())
    }

    /// Takes a part out of the open file; the playhead goes where it was.
    fn take_out(&mut self, label: &'static str, a: u64, b: u64) -> bool {
        let done = self.edit_doc(label, |d| d.delete(a, b));
        if done {
            self.pick_doc(a, a);
        }
        done
    }

    /// Runs the open file's Voice Chain over the selection (the whole file without one).
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn bake_chain(
        &mut self,
        label: &'static str,
        slots: Vec<crate::multitrack::Slot>,
        levels: crate::multitrack::Levels,
    ) -> bool {
        let Some((rate, length)) = self.wave_doc.as_ref().map(|d| (d.rate, d.length())) else {
            return false;
        };
        let (a, b) = self.doc_range().unwrap_or((0, length));
        if length == 0 {
            return false;
        }
        // The same player the preview is heard through, so what is written is what was heard.
        let live = crate::live::LiveTrack::new(self.wave_sources(), slots, levels, rate);
        let live: std::sync::Arc<dyn crate::audio::LiveSource> = live;
        let mut at = a;
        self.bake_work(label, (a, b), false, None, move || {
            Ok(Box::new(move |piece: &[f32], _| {
                let mut out = vec![0.0; piece.len()];
                live.read(at, &mut out);
                at += piece.len() as u64 / 2;
                out
            }))
        })
    }

    #[cfg(not(all(feature = "media", not(test))))]
    pub(crate) fn bake_chain(
        &mut self,
        _: &'static str,
        _: Vec<crate::multitrack::Slot>,
        _: crate::multitrack::Levels,
    ) -> bool {
        false
    }

    pub(crate) fn bake_between(
        &mut self,
        label: &'static str,
        a: u64,
        b: u64,
        backwards: bool,
        f: &mut dyn FnMut(&[f32], bool) -> Vec<f32>,
    ) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        let (sides, label) = (self.before_sides(), self.side_label(label));
        let Some(doc) = self.wave_doc.as_mut() else {
            return false;
        };
        let total = doc.length();
        let Some((before, src_before)) = doc.bake(a, b, backwards, f) else {
            return false;
        };
        #[cfg(all(feature = "media", not(test)))]
        if let Some(sides) = sides {
            sides.put_back(doc);
        }
        self.baked(label, (a, b), total, before, src_before);
        true
    }

    /// The open file has had `a..b` changed (it was `total` long): shown, and kept as one step.
    pub(crate) fn baked(
        &mut self,
        label: &'static str,
        (a, b): (u64, u64),
        total: u64,
        before: std::sync::Arc<serde_json::Value>,
        src_before: crate::audio::Audio,
    ) {
        let Some(doc) = &self.wave_doc else { return };
        let (after, src_after) = (doc.doc.clone(), doc.source.clone());
        let (rate, longer) = (doc.rate, doc.length() as f64 - total as f64);
        let picked = self.selection.is_some();
        self.refresh_wave();
        self.record(crate::edits::Edit::Doc {
            before,
            after,
            src_before: Some(src_before),
            src_after: Some(src_after),
            label,
        });
        // What was picked stays picked, as long as it is now.
        if picked {
            let scale = f64::from(self.wave.rate) / f64::from(rate.max(1));
            let (a, b) = (a as f64 * scale, (b as f64 + longer) * scale);
            self.selection = (b > a).then_some((a, b));
        }
        self.chosen = Some(label.to_string());
    }

    /// Puts what is true now in a dialog that is about to be shown.
    fn prepare_dialog(&mut self, path: &str) {
        if crate::settings_pages::page_of(path).is_some() {
            self.settings_draft = None;
            self.fill_settings(path);
        }
        #[cfg(all(feature = "media", not(test)))]
        if path == "Edit > Settings > General" || path == "Edit > Settings > Settings..." {
            self.show_native_switch();
        }
    }

    /// The Check of the experimental interface switch on the General settings page, and its label.
    #[cfg(all(feature = "media", not(test)))]
    fn native_switch_check(d: &crate::dialogs::Snapshot) -> Option<(usize, bool)> {
        let label_y = d.ops.iter().find_map(|o| match o {
            crate::dialogs::Op::Text { text, y, .. } if text == "Start with the Rust interface" => {
                Some(*y)
            }
            _ => None,
        })?;
        d.ops
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                crate::dialogs::Op::Check { y, on, .. } => Some((i, *on, (*y - label_y).abs())),
                _ => None,
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(i, on, _)| (i, on))
    }

    /// The General page opens with the experimental switch as it is saved.
    #[cfg(all(feature = "media", not(test)))]
    fn show_native_switch(&mut self) {
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        let Some(d) = crate::dialogs::dialog_for(self.scene, "Edit > Settings > General") else {
            return;
        };
        if let Some((i, _)) = Self::native_switch_check(d) {
            let on = crate::ui_switch::setting_native(&dir);
            self.dialog_fields.insert(i, if on { 1.0 } else { 0.0 });
        }
    }

    /// The switch was pressed: it is saved at once (the web page's does the same), and the status
    /// line says when it takes effect.
    #[cfg(all(feature = "media", not(test)))]
    fn save_native_switch(&mut self, d: &crate::dialogs::Snapshot) {
        let Some((i, on)) = Self::native_switch_check(d) else {
            return;
        };
        let Some(dir) = self.settings_dir.clone() else {
            return;
        };
        let now = self.dialog_fields.get(&i).map_or(on, |v| *v > 0.5);
        self.chosen = Some(match crate::ui_switch::set_setting_native(&dir, now) {
            Ok(()) if now => {
                "Saved. The Rust interface starts the next time the program starts".into()
            }
            Ok(()) => "Saved. The normal view starts the next time the program starts".into(),
            Err(e) => format!("Could not save the setting: {e}"),
        });
    }

    /// Turns the native interface off and closes it, the usual one opening in its place. Unsaved
    /// work is asked about first.
    #[cfg(all(feature = "media", not(test)))]
    pub fn back_to_web(&mut self) {
        if let Some(dir) = self.settings_dir.clone() {
            if let Err(e) = crate::ui_switch::set_setting_native(&dir, false) {
                self.chosen = Some(format!("Could not save the setting: {e}"));
            }
        }
        self.dialog = None;
        self.close_modal();
        self.to_web = true;
        self.leave(crate::window_commands::After::Exit);
    }

    /// The window saved (or did not save) the chapter text.
    pub fn finished_save_text(&mut self, saved: Result<std::path::PathBuf, String>) {
        match saved {
            Ok(p) => {
                self.dialog = None;
                #[cfg(all(feature = "media", not(test)))]
                if matches!(
                    self.modal.as_ref().map(|m| &m.kind),
                    Some(crate::modal::Kind::Markers(_))
                ) {
                    self.close_modal();
                }
                self.chosen = Some(format!(
                    "Saved {}.",
                    p.file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                ));
            }
            Err(e) => self.chosen = Some(e),
        }
    }

    #[cfg(all(feature = "media", not(test)))]
    /// The text boxes of a dialog in order, as typed (a box that held only its hint is empty).
    fn dialog_boxes(&self, d: &crate::dialogs::Snapshot) -> Vec<String> {
        d.ops
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                crate::dialogs::Op::Text {
                    input: true,
                    text,
                    empty,
                    ..
                } => Some(self.dialog_texts.get(&i).cloned().unwrap_or_else(|| {
                    if *empty {
                        String::new()
                    } else {
                        text.clone()
                    }
                })),
                _ => None,
            })
            .collect()
    }

    /// Stretch: makes the whole file `seconds` long with its pitch kept (the app's stretcher).
    pub fn stretch_to(&mut self, seconds: f64) -> bool {
        let Some(doc) = self.wave_doc.as_mut() else {
            self.chosen = Some("Nothing to stretch: open an audio file first".into());
            return false;
        };
        let (rate, total) = (doc.rate, doc.length());
        let (a, b) = self.doc_range().unwrap_or((0, total));
        let have = (b - a) as f64 / f64::from(rate.max(1));
        if have <= 0.0 || !(0.25..=4.0).contains(&(seconds / have)) {
            self.chosen = Some("Stretch works from a quarter to four times the length.".into());
            return false;
        }
        let said = format!(
            "Stretch: {have:.3} s became {seconds:.3} s ({:.1}%). Changes past about 25% can sound processed.",
            100.0 * seconds / have
        );
        // It comes out a few samples long or short; the length typed is what it gets.
        let mut stretch = None;
        let mut left = (seconds * f64::from(rate)).round() as usize * 2;
        let f = move |piece: &[f32], last: bool| {
            let run =
                stretch.get_or_insert_with(|| crate::waveedit::stretching(seconds / have, rate));
            let mut out = run(piece, last);
            out.truncate(left);
            if last {
                out.resize(left, 0.0);
            }
            left -= out.len();
            out
        };
        self.change_over("Stretch", (a, b), false, Some(said), f)
    }

    /// Closes the open dialog without doing what it asks.
    pub fn close_dialog(&mut self) {
        self.dialog = None;
    }

    /// Invert: flips the sign of every sample of the selection.
    pub fn invert_range(&mut self) -> bool {
        let flip = |p: &[f32], _| p.iter().map(|x| -x).collect();
        self.change_picked("Invert", false, flip)
    }

    /// Reverse: plays the selection backwards.
    pub fn reverse_range(&mut self) -> bool {
        // The range is read from its end and each piece is turned round.
        self.change_picked("Reverse", true, |p: &[f32], _| p.to_vec())
    }

    /// Changes the selection, or the whole file, a piece at a time.
    fn change_picked(
        &mut self,
        label: &'static str,
        backwards: bool,
        f: impl FnMut(&[f32], bool) -> Vec<f32> + Send + 'static,
    ) -> bool {
        let whole = self.wave_doc.as_ref().map(|d| (0, d.length()));
        let range = self.doc_range().or(whole);
        range.is_some_and(|r| self.change_over(label, r, backwards, None, f))
    }

    /// Changes a range of the open file a piece at a time: beside the window when it is long.
    fn change_over(
        &mut self,
        label: &'static str,
        range: (u64, u64),
        backwards: bool,
        said: Option<String>,
        f: impl FnMut(&[f32], bool) -> Vec<f32> + Send + 'static,
    ) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        {
            self.bake_work(label, range, backwards, said, move || Ok(Box::new(f)))
        }
        #[cfg(not(all(feature = "media", not(test))))]
        {
            let mut f = f;
            let done = self.bake_between(label, range.0, range.1, backwards, &mut f);
            if let (true, Some(said)) = (done, said) {
                self.chosen = Some(said);
            }
            done
        }
    }

    /// Puts a session back (undo and redo of an edit of the open file).
    fn set_doc(
        &mut self,
        doc: std::sync::Arc<serde_json::Value>,
        source: Option<crate::audio::Audio>,
    ) {
        if let Some(d) = self.wave_doc.as_mut() {
            d.doc = doc;
            if let Some(s) = source {
                d.source = s;
            }
        }
        self.refresh_wave();
    }

    /// Makes what is drawn and played the open file as it is now edited.
    pub(crate) fn refresh_wave(&mut self) {
        let Some(doc) = self.wave_doc.clone() else {
            return;
        };
        let wave = std::sync::Arc::new(doc.wave_data());
        let old = std::mem::replace(&mut self.wave, wave.clone());
        let old_rate = f64::from(old.rate.max(1));
        // The view stays as it was when the file gets longer or shorter.
        if self.zoom.is_none() && old.length > 0 && old.length != wave.length {
            let (w, h) = self.size;
            let (_, width, _, _) = self.wave_box(w, h);
            self.zoom = Some((0.0, old.length as f64 / width.max(1) as f64));
        }
        if let Some(f) = self
            .files
            .iter_mut()
            .find(|f| std::sync::Arc::ptr_eq(&f.wave, &old))
        {
            f.wave = wave.clone();
            f.doc = Some(doc.clone());
        }
        self.pcm.retain(|(w, _)| !std::sync::Arc::ptr_eq(w, &old));
        self.pcm.push((wave.clone(), doc.source.clone()));
        self.end = wave.length as f32 / wave.rate.max(1) as f32;
        self.playhead = self.playhead.min(self.end);
        // What is selected stays so, as far as the file still goes.
        let new = f64::from(wave.rate.max(1));
        let most = wave.length as f64;
        self.selection = self
            .selection
            .map(|(a, b)| {
                (
                    (a / old_rate * new).min(most),
                    (b / old_rate * new).min(most),
                )
            })
            .filter(|(a, b)| a != b);
        if self.playing {
            self.sync_sound();
        }
    }

    /// Delete Selection: takes the selected part out of the open file and closes the gap.
    pub fn delete_range(&mut self) -> bool {
        let Some((a, b)) = self.doc_range() else {
            return false;
        };
        // One side cannot get shorter than the other: deleting from one silences it.
        #[cfg(all(feature = "media", not(test)))]
        if self.one_side().is_some() {
            return self.edit_doc("Delete Selection", |d| d.silence(a, b));
        }
        self.take_out("Delete Selection", a, b)
    }

    /// Crop: keeps only the selected part.
    pub fn crop_selection(&mut self) -> bool {
        let Some((a, b)) = self.doc_range() else {
            return false;
        };
        let done = self.edit_doc("Crop", |d| d.crop(a, b));
        if done {
            self.pick_doc(0, b - a);
        }
        done
    }

    /// Silence: mutes the selected part, keeping its length.
    pub fn silence_selection(&mut self) -> bool {
        let Some((a, b)) = self.doc_range() else {
            return false;
        };
        self.edit_doc("Silence", |d| d.silence(a, b))
    }

    /// Amplify: raises or lowers the selection, or the whole file without one, by `db`.
    pub fn amplify_range(&mut self, db: f64) -> bool {
        let whole = self.wave_doc.as_ref().map(|d| (0, d.length()));
        let Some((a, b)) = self.doc_range().or(whole) else {
            return false;
        };
        self.edit_doc("Amplify", |d| d.amplify(a, b, db))
    }

    /// Multitrack > Tracks > Add Track: an empty track after the selected one (at the end without
    /// one). Undoable.
    pub fn add_track(&mut self) -> bool {
        if self.scene != Scene::Multitrack {
            return false;
        }
        let index = self
            .selected_track
            .map_or(self.tracks.len(), |i| i + 1)
            .min(self.tracks.len());
        let name = format!("Track {}", self.tracks.len() + 1);
        let track = crate::model::new_track(self.tracks.len(), &name);
        self.edit(crate::edits::Edit::AddTrack { index, track });
        self.selected_track = Some(index);
        true
    }

    /// Multitrack > Tracks > Delete Track: the selected track, with its clips. Undoable.
    pub fn delete_track(&mut self) -> bool {
        let Some(index) = self.selected_track.filter(|i| *i < self.tracks.len()) else {
            return false;
        };
        if self.scene != Scene::Multitrack {
            return false;
        }
        let track = self.tracks[index].clone();
        self.taking_video(|v| v.edit(crate::edits::Edit::DeleteTrack { index, track }));
        self.selected_track = if self.tracks.is_empty() {
            None
        } else {
            Some(index.min(self.tracks.len() - 1))
        };
        self.selected_clip = None;
        true
    }

    /// Save (Multitrack): asks the window to write the session with the changes made here. It is
    /// written over the opened file, which is kept as a backup first.
    pub fn save_session(&mut self) -> bool {
        // The copies come first, so the file names them.
        #[cfg(all(feature = "media", not(test)))]
        if self.shrink_before_save() || self.collect_before_save() {
            return true;
        }
        self.write_session()
    }

    /// The mark of the text of the session file at `target` as this window read or wrote it last.
    fn known_text(&self, target: &std::path::Path) -> Option<u64> {
        if let Some(k) = self.written_files.get(target) {
            return Some(*k);
        }
        let (path, text) = self.session_source.as_ref()?;
        (path == target && !text.is_empty()).then(|| crate::saving::mark(text))
    }

    /// The session was written to `target`.
    pub fn session_saved(&mut self, target: &std::path::Path, saved: &crate::saving::Saved) {
        if let Ok(text) = std::fs::read_to_string(target) {
            let mark = crate::saving::mark(&text);
            self.written_files.insert(target.to_path_buf(), mark);
        }
        if let (Some(at), Some(source)) = (&saved.opened, self.session_source.as_mut()) {
            source.0.clone_from(at);
        }
        self.save_to = Some(target.to_path_buf());
        self.unsaved_new = false;
        self.saved();
    }

    /// Asks the window to write the session as it is.
    pub(crate) fn write_session(&mut self) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        self.capture_plugins();
        let Some((path, _)) = self.session_source.clone() else {
            self.chosen = Some("Nothing to save: open or make a session first".into());
            return false;
        };
        // Without a sound output the audio was read at the usual rate.
        let rate = self.sink.as_ref().map_or(48_000, |s| s.rate());
        if self.unsaved_new && self.save_to.is_none() {
            // It has no place yet: the window asks for one, then saves.
            self.want_save_as = true;
            return true;
        }
        let target = self.save_to.clone().unwrap_or_else(|| path.clone());
        let known = self.known_text(&target);
        self.session_save = Some(SaveRequest {
            original: path,
            target,
            tracks: self.tracks.clone(),
            master: self.master.clone(),
            added: self.media_src.clone(),
            rate,
            over: crate::saving::Over {
                keep: self.keep_copies as usize,
                known,
            },
        });
        true
    }

    #[cfg(all(feature = "media", not(test)))]
    fn make_session(&mut self, name: &str) {
        if let Err(e) = self.new_session(name) {
            self.chosen = Some(format!("Could not make a session: {e}"));
        }
    }

    #[cfg(not(all(feature = "media", not(test))))]
    fn make_session(&mut self, _name: &str) {}

    /// Copy: keeps the selected part of the open file for Paste.
    pub fn copy_selection(&mut self) -> bool {
        let Some((a, b)) = self.doc_range() else {
            return false;
        };
        let Some(doc) = self.wave_doc.as_ref() else {
            return false;
        };
        let Some(board) = doc.copy(a, b) else {
            return false;
        };
        self.clipboard = Some((board, doc.source.clone()));
        #[cfg(all(feature = "media", not(test)))]
        {
            self.spectrum.board_side = self.one_side();
        }
        self.chosen = Some("Copy".to_string());
        true
    }

    /// Cut: copies the selection and takes it out.
    pub fn cut_selection(&mut self) -> bool {
        if !self.copy_selection() {
            return false;
        }
        let Some((a, b)) = self.doc_range() else {
            return false;
        };
        #[cfg(all(feature = "media", not(test)))]
        if self.one_side().is_some() {
            return self.edit_doc("Cut", |d| d.silence(a, b));
        }
        self.take_out("Cut", a, b)
    }

    /// Paste: puts the copied audio in at the playhead, moving what follows along.
    pub fn paste_at_playhead(&mut self) -> bool {
        let Some((board, from)) = self.clipboard.clone() else {
            return false;
        };
        let Some(doc) = self.wave_doc.as_ref() else {
            return false;
        };
        if !from.same(&doc.source) {
            #[cfg(all(feature = "media", not(test)))]
            return self.paste_from_elsewhere(&board, &from);
            #[cfg(not(all(feature = "media", not(test))))]
            return false;
        }
        #[cfg(all(feature = "media", not(test)))]
        if let Some(done) = self.paste_on_side(&board) {
            return done;
        }
        let Some(doc) = self.wave_doc.as_ref() else {
            return false;
        };
        let at = (f64::from(self.playhead) * f64::from(doc.rate)).round() as u64;
        // With a selection Paste replaces it; without one it goes in at the playhead.
        // What was pasted is selected after.
        let was = self.doc_length();
        let over = self.doc_range();
        let (at, left) = over.map_or((at, was), |(a, b)| (a, was - (b.min(was) - a.min(was))));
        let done = self.edit_doc("Paste", |d| {
            let Some((a, b)) = over else {
                return d.paste(&board, at);
            };
            let before = d.delete(a, b)?;
            if d.paste(&board, a).is_none() {
                d.doc = before;
                return None;
            }
            Some(before)
        });
        if done {
            let long = self.doc_length().saturating_sub(left);
            self.pick_doc(at, at + long);
        }
        done
    }

    /// A fade over the selection (the whole file without one).
    pub fn fade_range(&mut self, dir: &str, linear: bool) -> bool {
        let whole = self.wave_doc.as_ref().map(|d| (0, d.length()));
        let Some((a, b)) = self.doc_range().or(whole) else {
            return false;
        };
        let label = if dir == "in" { "Fade In" } else { "Fade Out" };
        self.edit_doc(label, |d| d.fade(a, b, dir, linear))
    }

    /// Deletes the selected clip.
    pub fn delete_selected(&mut self) {
        #[cfg(all(feature = "media", not(test)))]
        if self.delete_auto_points() || self.delete_midi() {
            return;
        }
        // With a Voice Chain slot picked in the panel, Delete takes the slot out.
        if let (Scene::Multitrack, true, Some(slot), Some(track)) = (
            self.scene,
            self.chain_focus && self.dock.is_front("voice-chain"),
            self.chain_slot,
            self.chain_target(),
        ) {
            if let Some((mut chain, _, _)) = self.chain_of(track).filter(|c| slot < c.0.len()) {
                chain.remove(slot);
                self.chain_slot = None;
                self.set_chain(track, chain);
                return;
            }
        }
        // In the Waveform editor Delete is about the file only, never the session behind it.
        if self.scene == Scene::Waveform {
            self.delete_range();
            return;
        }
        if self.close_picked_gap() {
            return;
        }
        self.taking_video(Self::delete_picked_clips);
    }

    fn delete_picked_clips(&mut self) {
        if self.chosen_clips().len() > 1 {
            self.delete_chosen();
            return;
        }
        if let Some((track, index)) = self.selected_clip {
            if let Some(clip) = self
                .tracks
                .get(track)
                .and_then(|t| t.clips.get(index))
                .cloned()
            {
                self.edit(crate::edits::Edit::DeleteClip { track, index, clip });
            }
        }
    }

    /// Cuts the chosen clips the playhead passes through, or every clip it passes through when none
    /// of those is chosen.
    pub fn split_at_playhead(&mut self) {
        let under = self.clips_under_playhead();
        let chosen = self.chosen_clips();
        let mine: Vec<_> = under
            .iter()
            .copied()
            .filter(|c| chosen.contains(c))
            .collect();
        self.cut_under(if mine.is_empty() { under } else { mine });
    }

    /// Cuts every clip the playhead passes through, on all tracks, as one step. Locked clips too,
    /// as a cut does not move them.
    pub fn split_all_at_playhead(&mut self) {
        self.cut_under(self.clips_under_playhead());
    }

    fn clips_under_playhead(&self) -> Vec<(usize, usize)> {
        let at = self.playhead;
        let mut all = Vec::new();
        for (i, t) in self.tracks.iter().enumerate() {
            let under = |c: &crate::multitrack::DemoClip| crate::edits::can_split(c, at);
            let found = t.clips.iter().enumerate().filter(|(_, c)| under(c));
            all.extend(found.map(|(j, _)| (i, j)));
        }
        all
    }

    fn cut_under(&mut self, these: Vec<(usize, usize)>) {
        let at = self.playhead;
        // The first part of a cut clip stays chosen, as it is still the same clip.
        let moved = |(i, j): (usize, usize)| {
            let before = these.iter().filter(|c| c.0 == i && c.1 < j).count();
            (i, j + before)
        };
        let still: Vec<_> = self.chosen_clips().into_iter().map(moved).collect();
        match these[..] {
            [] => self.chosen = Some("Move the playhead inside a clip to split it.".into()),
            [(track, index)] => {
                let orig = self.tracks[track].clips[index].clone();
                self.edit(crate::edits::Edit::SplitClip {
                    track,
                    index,
                    orig,
                    at,
                });
            }
            _ => {
                let mut after = self.tracks.clone();
                // From the last one, so the places of those before it hold.
                for (i, j) in these.iter().rev() {
                    let clips = &mut after[*i].clips;
                    let (a, b) = crate::edits::split(&clips[*j], at);
                    clips[*j] = a;
                    clips.insert(j + 1, b);
                }
                self.edit(crate::edits::Edit::Arrange {
                    tracks_before: self.tracks.clone().into(),
                    tracks_after: after.into(),
                    markers_before: self.master.markers.clone(),
                    markers_after: self.master.markers.clone(),
                    label: "Split Clips",
                });
            }
        }
        self.choose_clips(&still);
    }

    /// The rate of the sound output, when there is one.
    pub fn output_rate(&self) -> Option<u32> {
        self.sink.as_ref().map(|s| s.rate())
    }

    /// Moves the dragged edge or fade handle of a clip to the time `t`.
    pub(crate) fn drag_zone(
        &mut self,
        i: usize,
        j: usize,
        before: &crate::multitrack::DemoClip,
        zone: crate::multitrack::Zone,
        t: f32,
    ) {
        use crate::multitrack::Zone;
        // How much audio the clip's file holds; an unknown file cannot be trimmed outward.
        let source = before
            .media
            .and_then(|m| self.media.get(m))
            .and_then(|m| m.as_ref())
            .map_or(before.offset + before.length, |w| {
                (w.length as f64 / f64::from(w.rate.max(1))) as f32
            });
        let Some(c) = self.tracks.get_mut(i).and_then(|t| t.clips.get_mut(j)) else {
            return;
        };
        let end = before.start + before.length;
        *c = before.clone();
        match zone {
            Zone::Start => {
                let first = if before.looped.is_some() {
                    0.0
                } else {
                    (before.start - before.offset * before.ratio()).max(0.0)
                };
                let a = t.clamp(first, (end - 0.05).max(first));
                c.start = a;
                c.move_in(a - before.start);
                c.offset = c.offset.max(0.0);
                c.length = end - a;
            }
            Zone::End => {
                let last = if before.looped.is_some() {
                    f32::MAX
                } else {
                    before.start + ((source - before.offset) * before.ratio()).max(before.length)
                };
                c.length = t.clamp(before.start + 0.05, last.max(before.start + 0.05)) - c.start;
            }
            // A fade ends where the pointer is, and never runs into the other one.
            Zone::FadeIn => {
                let most = (before.length - before.look.fade_out.length).max(0.0);
                c.look.fade_in.length = (t - before.start).clamp(0.0, most);
            }
            Zone::FadeOut => {
                let most = (before.length - before.look.fade_in.length).max(0.0);
                c.look.fade_out.length = (end - t).clamp(0.0, most);
            }
        }
        // A new fade takes the shape picked in Settings > General.
        for (now, was) in [
            (&mut c.look.fade_in, &before.look.fade_in),
            (&mut c.look.fade_out, &before.look.fade_out),
        ] {
            let plain = was.length <= 0.0 && was.shape == crate::multitrack::FadeShape::Linear;
            if plain && now.length > 0.0 {
                now.shape = crate::choices::new_fade();
            }
        }
        c.look.fade_in.length = c.look.fade_in.length.min(c.length);
        c.look.fade_out.length = c.look.fade_out.length.min(c.length);
    }

    pub(crate) fn commit_clip(
        &mut self,
        i: usize,
        j: usize,
        before: crate::multitrack::DemoClip,
        zone: crate::multitrack::Zone,
    ) {
        use crate::multitrack::Zone;
        let Some(c) = self.tracks.get_mut(i).and_then(|t| t.clips.get_mut(j)) else {
            return;
        };
        let after = std::mem::replace(c, before.clone());
        if (
            after.start,
            after.offset,
            after.length,
            after.look,
            after.stretch,
        ) == (
            before.start,
            before.offset,
            before.length,
            before.look,
            before.stretch,
        ) {
            return;
        }
        self.edit(crate::edits::Edit::SwapClip {
            track: i,
            index: j,
            before,
            after,
            label: match zone {
                Zone::Start | Zone::End if self.corner.stretch => "Stretch Clip",
                Zone::Start | Zone::End => "Trim Clip",
                Zone::FadeIn => "Fade In",
                Zone::FadeOut => "Fade Out",
            },
        });
    }

    /// After an edit of the session called `name`. A saved one goes by its file's name, which an
    /// edit does not change.
    fn renamed(&mut self, name: &str) {
        let saved = self.save_to.is_some() || !self.unsaved_new;
        if !saved || self.name.is_empty() {
            self.name = name.to_string();
        }
    }

    /// Once a frame: a row that was just picked is scrolled into view when it is outside, so a new
    /// track under the ones on show is seen.
    pub fn show_picked_row(&mut self, w: f32, h: f32) {
        use crate::rows::What;
        if self.scene != Scene::Multitrack {
            return;
        }
        let rows = self.tracks.len() + self.master.buses.len();
        let now = self.selected_track.map(|t| (t, rows));
        if now == self.row_shown {
            return;
        }
        self.row_shown = now;
        let Some((picked, _)) = now else { return };
        let what = match crate::multitrack::bus_number(picked) {
            Some(b) => What::Bus(b),
            None => What::Track(picked),
        };
        let places = crate::rows::places(&self.tracks, &self.master.buses);
        let Some(row) = places.iter().find(|p| p.what == what) else {
            return;
        };
        let (rect, tl) = (layout(w, h).editor, self.timeline());
        let long = crate::rows::length(&self.tracks, &self.master.buses);
        let down = crate::multitrack::scrolled(rect, long, tl);
        let shown = rect.height() - 96.0 - tl.head - crate::transport_bar::high(rect.width());
        self.mt_view.down = if row.top < down || row.high > shown {
            row.top
        } else {
            down.max(row.top + row.high - shown)
        };
    }

    /// The Multitrack's scroll and zoom, with room for the video bar when the session has one.
    pub fn timeline(&self) -> crate::timeline::Timeline {
        let (met, strip) = self.beat_rows();
        let video = if self.master.video.is_some() {
            crate::timeline::VIDEO_ROW
        } else {
            0.0
        };
        crate::timeline::Timeline {
            head: met + strip + video,
            met,
            strip,
            volume: self.choices.volume,
            pan: self.choices.pan,
            fx: self.choices.fx,
            heads_fx: self.corner.effects,
            ..self.mt_view
        }
    }

    /// The session video's length in seconds, or 0 while it is not known.
    pub(crate) fn video_duration(&self) -> f32 {
        #[cfg(all(feature = "video", not(test)))]
        if let Some(v) = &self.video {
            return v.info.duration as f32;
        }
        0.0
    }

    /// The button went down on the video bar's row: the grip moves the start, anywhere else
    /// scrubs like the ruler.
    fn video_bar_pressed(&mut self, w: f32, h: f32, at: Pos2, t: f32) {
        let editor = layout(w, h).editor;
        let x1 = editor.max.x - 14.0;
        let lane_x = x1 - crate::multitrack::lane_width(editor);
        let tl = self.timeline();
        if let Some(v) = self.master.video.clone() {
            let offset = v.offset as f32;
            let grip = tl.x(lane_x, offset);
            if at.x >= grip.max(lane_x) && at.x < grip + crate::timeline::VIDEO_GRIP {
                self.video_drag = Some((v, at.x));
                return;
            }
        }
        self.mt_selection = None;
        self.scrub_begin(t);
    }

    /// Adds a file to the Files panel and opens it in the Waveform editor.
    pub fn add_file(&mut self, wave: crate::waveform::WaveData) {
        let wave = std::sync::Arc::new(wave);
        self.files.push(FileRow {
            stream: None,
            history: None,
            live: false,
            own: false,
            error: None,
            path: None,
            chain: Default::default(),
            name: wave.name.clone(),
            wave,
            doc: None,
            of_session: None,
        });
        let i = self.files.len() - 1;
        self.selected_file = Some(i);
        self.open_file(i);
    }

    /// Lists the audio of a session that has just opened in the Files panel, one row a file.
    /// The rows the session before it listed go first, unless they were edited since.
    pub fn list_session_files(&mut self, paths: &[String], streams: &[Option<u32>]) {
        let mut files = std::mem::take(&mut self.files);
        files.retain(|f| {
            let edited = |w| !std::sync::Arc::ptr_eq(w, &f.wave);
            f.of_session.as_ref().is_none_or(edited) || self.aside_plays(&f.wave)
        });
        self.files = files;
        for (i, path) in paths.iter().enumerate() {
            let path = std::path::PathBuf::from(path);
            // One of a file's other streams has a row of its own under it.
            if let (Some(id), Some(wave)) = (
                streams.get(i).copied().flatten(),
                self.media.get(i).cloned().flatten(),
            ) {
                let label = format!("Audio {id}");
                self.push_stream(StreamOf { path, id, label }, wave, true);
                continue;
            }
            // Another open session plays the same file: both share its sound.
            let same = |f: &&FileRow| f.path.as_ref() == Some(&path);
            let row = self.files.iter().find(same).and_then(|f| {
                let w = f.of_session.as_ref()?;
                std::sync::Arc::ptr_eq(w, &f.wave).then(|| w.clone())
            });
            if let (Some(w), Some(m)) = (row, self.media.get_mut(i)) {
                *m = Some(w);
                continue;
            }
            let Some(Some(wave)) = self.media.get(i).cloned() else {
                self.list_unread(&path, None, true);
                continue;
            };
            if self.files.iter().any(|f| f.path.as_ref() == Some(&path)) {
                continue;
            }
            let rate = self.sink.as_ref().map_or(48_000, |s| s.rate());
            let doc = self
                .pcm_of(&wave)
                .map(|pcm| crate::waveedit::WaveDoc::drawn(&wave, pcm, rate));
            self.files.push(FileRow {
                stream: None,
                history: None,
                live: false,
                own: false,
                error: None,
                name: wave.name.clone(),
                path: Some(path),
                chain: Default::default(),
                of_session: Some(wave.clone()),
                wave,
                doc,
            });
        }
        self.selected_file = None;
        self.drop_unused_sound();
    }

    /// Opens the file in row `i` of the Files panel in the Waveform editor.
    pub fn open_file(&mut self, i: usize) {
        let Some(f) = self.files.get(i) else { return };
        if let Some(why) = &f.error {
            self.chosen = Some(format!("{}: {why}", f.name));
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.opens_later(i) {
            return;
        }
        let f = &self.files[i];
        let (wave, doc) = (f.wave.clone(), f.doc.clone());
        self.change_sides(Scene::Waveform);
        self.wave = wave;
        self.wave_doc = doc;
        self.zoom = None;
        self.selection = None;
        self.playhead = 0.0;
        self.end = self.wave.length as f32 / self.wave.rate.max(1) as f32;
        self.front_editor();
        self.scene = Scene::Waveform;
        self.tool = default_tool(Scene::Waveform);
        self.open = None;
        self.follow_history();
        #[cfg(all(feature = "media", not(test)))]
        if let Some(path) = self.files.get(i).and_then(|f| f.path.clone()) {
            self.load_cues(&path);
        }
    }

    /// A double press at `at`: a file row opens in the Waveform editor.
    pub fn double_click(&mut self, w: f32, h: f32, at: Pos2) {
        if self.covered(at) {
            return;
        }
        if self.text_double(at) {
            return;
        }
        if self.library_double(w, h, at) {
            return;
        }
        let files = layout(w, h).files;
        if self.nothing_open() && files.contains(at) && at.y < files.max.y - 46.0 {
            if let Some(i) = self.session_at(at.y - files.min.y) {
                return self.open_session_row(i);
            }
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            self.roll_double(at);
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.dialog.is_none() && self.fx_double(w, h, at) {
            return;
        }
        if self.corner_double(w, h, at) || self.dial_double(w, h, at) || self.video_double(w, h, at)
        {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.tempo_double(w, h, at) || self.midi_double(w, h, at) || self.auto_double(w, h, at) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.space_double(w, h, at) {
            return;
        }
        if self.drive_double(w, h, at) || self.mixer_double(w, h, at) {
            return;
        }
        // A double press on a fade handle takes the fade away.
        if self.scene == Scene::Multitrack {
            use crate::multitrack::Zone;
            let editor = layout(w, h).editor;
            if let Some((i, j, z @ (Zone::FadeIn | Zone::FadeOut))) = crate::multitrack::zone(
                editor,
                &self.tracks,
                &self.master.buses,
                self.timeline(),
                at,
            ) {
                self.zone_drag = None;
                if let Some(c) = self.tracks.get_mut(i).and_then(|t| t.clips.get_mut(j)) {
                    if !c.locked {
                        let before = c.clone();
                        if z == Zone::FadeIn {
                            (c.look.fade_in.length, c.look.fade_in.curve) = (0.0, 0.0);
                        } else {
                            (c.look.fade_out.length, c.look.fade_out.curve) = (0.0, 0.0);
                        }
                        self.commit_clip(i, j, before, z);
                    }
                }
                return;
            }
            if self.line_double(w, h, at) || self.gap_double(w, h, at) {
                return;
            }
            #[cfg(all(feature = "media", not(test)))]
            {
                // A double press on a clip opens its file in the Waveform editor.
                if let crate::multitrack::Hit::Clip(i, j) = crate::multitrack::hit(
                    editor,
                    &self.tracks,
                    &self.master.buses,
                    self.timeline(),
                    at,
                ) {
                    let open = match self.prefs.clip_part {
                        true => {
                            self.choose_clips(&[(i, j)]);
                            self.edit_clip_part()
                        }
                        false => self.open_clip_at((i, j)),
                    };
                    if let Err(e) = open {
                        self.chosen = Some(e);
                    }
                    return;
                }
            }
        }
        if self.scene == Scene::Multitrack && self.name_double(w, h, at) {
            return;
        }
        // A double press on the waveform selects the part in view.
        if self.scene == Scene::Waveform {
            let (x0, width, top, bottom) = self.wave_box(w, h);
            if at.y >= top && at.y < bottom && at.x >= x0 && at.x < x0 + width as f32 {
                let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
                let end = (scroll + width as f64 * spp).min(self.wave.length as f64);
                self.selection = Some((scroll, end));
                return;
            }
        }
        // A double press on a marker's row in the Markers tab lets its name be typed.
        if self.nothing_open() && self.marker_double(w, h, at) {
            return;
        }
        if self.chain_double(w, h, at) {
            return;
        }
        if let Some(i) = self.file_row_at(w, h, at) {
            self.selected_file = Some(i);
            self.open_file(i);
        }
    }

    /// A button of the Files toolbar: new session, new audio file, import files, import folder,
    /// remove.
    fn press_files_tool(&mut self, button: usize, w: f32, h: f32) {
        match button {
            0 => self.choose("File > New Session...", w, h),
            1 => self.choose("File > New Audio File...", w, h),
            2 => self.want_open = true,
            3 => self.want_import_folder = true,
            _ => self.close_picked_files(),
        }
    }

    pub(crate) fn file_row_at(&self, w: f32, h: f32, at: Pos2) -> Option<usize> {
        let l = layout(w, h);
        if !l.files.contains(at) {
            return None;
        }
        let i = ((at.y - (l.files.min.y + self.first_file())) / 20.0).floor();
        if i < 0.0 || at.y > l.files.max.y - 46.0 {
            return None;
        }
        self.shown_files().get(i as usize).copied()
    }

    /// A menu item was chosen (by click or by its shortcut): opens its dialog if it has one and does
    /// what the native window can do for it. Everything else is only noted.
    pub fn choose(&mut self, path: &str, w: f32, h: f32) {
        // A row that says what a press does next is run by its lasting name.
        let lasting = match path.rsplit_once(" > ") {
            Some((above, last)) => format!("{above} > {}", crate::menus::steady(last)),
            None => path.to_string(),
        };
        let path = lasting.as_str();
        // The menu Settings can have on the bar is the Edit menu's.
        if path.starts_with("Settings > ") {
            return self.choose(&format!("Edit > {path}"), w, h);
        }
        // Repeat runs one with no box of its own; Repeat Dialog opens the box again too.
        if path == "Edit > Repeat Last Command" || path == "Edit > Repeat Last Command Dialog" {
            let again = self
                .last_effect
                .clone()
                .filter(|last| path.ends_with("Dialog") || !last.ends_with("..."));
            match again {
                Some(last) => self.choose(&last, w, h),
                None => self.chosen = Some("Run an effect first.".into()),
            }
            return;
        }
        if is_effect(path) {
            self.last_effect = Some(path.to_string());
        }
        // A file's markers are not in this window yet, and the list here is the session's.
        if self.scene == Scene::Waveform && path.starts_with("Edit > Markers > ") {
            self.file_marker_command(path);
            return;
        }
        if path == "File > Export > Track Stems..." {
            if self.scene != Scene::Multitrack {
                self.chosen = Some("Open a session in the Multitrack editor first".into());
            } else {
                self.want_stems = true;
            }
            return;
        }
        if self.area_command(path) || self.profile_command(path) || self.quick_command(path) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        {
            if path.starts_with("File > Export") || path.starts_with("Multitrack > Bounce") {
                self.capture_plugins();
            }
            if self.spectrum_command(path)
                || self.plug_command(path)
                || self.surface_command(path)
                || self.edit_lists_command(path)
                || self.export_command(path)
                || self.publish_command(path)
                || self.loudness_command(path)
                || self.noise_command(path)
                || self.theme_command(path)
                || self.split_command(path)
                || self.chain_command(path)
                || self.space_command(path)
                || self.midi_command(path)
                || self.fav_command(path, w, h)
                || self.part_command(path)
                || self.file_command(path)
                || self.update_command(path)
            {
                return;
            }
        }
        if [
            "Clip > ",
            "clip > ",
            "Multitrack > Tracks > ",
            "track-header > ",
        ]
        .iter()
        .any(|p| path.starts_with(p))
        {
            let said = self.chosen.clone();
            if self.clip_command(path) {
                if self.chosen == said {
                    self.chosen = Some(path.to_string());
                }
                return;
            }
        }
        let said = self.chosen.clone();
        if self.window_command(path, w, h) {
            if self.chosen == said && self.dialog.is_none() {
                self.chosen = Some(path.rsplit(" > ").next().unwrap_or(path).to_string());
            }
            return;
        }
        // These measure and act at once: no dialog.
        if path == crate::videoops::MIXDOWN && self.master.video.is_some() {
            self.want_video_mix = true;
            return;
        }
        if path == crate::mics::BREATHS {
            self.chosen = Some(path.to_string());
            self.mark_breaths();
            return;
        }
        if path == crate::mics::BALANCE {
            self.chosen = Some(path.to_string());
            self.speaker_balance();
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.open_modal(path) {
            return;
        }
        if crate::dialogs::dialog_for(self.scene, path).is_some() {
            self.dialog = Some(path.to_string());
            self.dialog_fields.clear();
            self.select_open = None;
            self.dialog_texts.clear();
            self.text_focus = None;
        }
        if self.dialog.as_deref() == Some(path) {
            self.prepare_dialog(path);
        }
        // A handler that says something in the status line keeps it; otherwise the choice is shown.
        let said = self.chosen.clone();
        // The Undo and Redo rows carry the edit's name once there is one.
        let path = if path.starts_with("Edit > Undo") {
            "Edit > Undo"
        } else if path.starts_with("Edit > Redo") {
            "Edit > Redo"
        } else {
            path
        };
        match path {
            "View > Waveform Editor" => self.go_waveform(w, h),
            "View > Multitrack Editor" => self.set_scene(Scene::Multitrack),
            p if p.starts_with("Edit > Markers > ") && self.scene != Scene::Multitrack => {}
            "Edit > Markers > Add Cue Marker" => {
                let base = self.prefs.marker.clone();
                self.add_marker(crate::multitrack::MarkKind::Cue, &base, "Add Marker");
            }
            "Edit > Markers > Add Retake Marker" => {
                self.add_marker(
                    crate::multitrack::MarkKind::Cue,
                    "Retake",
                    "Add Retake Marker",
                );
            }
            "Edit > Markers > Add Cut This Marker" => {
                self.add_marker(
                    crate::multitrack::MarkKind::Cue,
                    "Cut this",
                    "Add Cut this Marker",
                );
            }
            "Edit > Markers > Add Great Bit Marker" => {
                self.add_marker(
                    crate::multitrack::MarkKind::Cue,
                    "Great bit",
                    "Add Great bit Marker",
                );
            }
            "Edit > Markers > Add CD Track Marker" => {
                self.add_marker(
                    crate::multitrack::MarkKind::CdTrack,
                    "",
                    "Add CD Track Marker",
                );
            }
            "Edit > Markers > Add Cart Timer Marker" => {
                self.add_marker(
                    crate::multitrack::MarkKind::CartTimer,
                    "Cart",
                    "Add Cart Timer Marker",
                );
            }
            "Edit > Markers > Add Range Marker" => {
                if self.mt_selection.is_some() {
                    self.add_marker(
                        crate::multitrack::MarkKind::Cue,
                        "Range",
                        "Add Range Marker",
                    );
                }
            }
            "Edit > Markers > Add Subclip Marker" => {
                if self.mt_selection.is_some() {
                    self.add_marker(
                        crate::multitrack::MarkKind::Subclip,
                        "Subclip",
                        "Add Subclip Marker",
                    );
                }
            }
            "Edit > Markers > Add Chapter Marker" => {
                self.add_marker(
                    crate::multitrack::MarkKind::Chapter,
                    "Chapter",
                    "Add Chapter Marker",
                );
            }
            "Edit > Markers > Rename Selected Marker..." => {
                self.rename_picked_marker();
            }
            "Edit > Markers > Delete Selected Markers" => self.delete_picked_markers(),
            "Edit > Markers > Delete All Markers" => self.delete_all_markers(),
            "View > Zoom > Zoom to Selection" => self.zoom_to_selection(w, h),
            "View > Zoom > Zoom to Session" if self.scene == Scene::Multitrack => {
                let width = crate::multitrack::lane_width(layout(w, h).editor);
                self.mt_view = crate::timeline::Timeline::fit(self.end, width);
            }
            "View > Zoom > Zoom In" => self.wave_key(w, h, WaveKey::ZoomIn),
            "View > Zoom > Zoom Out" => self.wave_key(w, h, WaveKey::ZoomOut),
            "View > Zoom > Zoom Out Full" | "View > Zoom > Zoom Reset (All Axes)" => {
                if self.scene == Scene::Multitrack {
                    let width = crate::multitrack::lane_width(layout(w, h).editor);
                    self.mt_view = crate::timeline::Timeline::fit(self.end, width);
                    if path.ends_with("(All Axes)") {
                        self.resize_rows(|_| 124.0);
                    }
                }
                self.zoom = None;
            }
            "Edit > Select > Select All" | "Edit > Select > Select All Time" => {
                if self.scene == Scene::Waveform {
                    self.selection = Some((0.0, self.wave.length as f64));
                }
            }
            "Edit > Select > Deselect All" | "Edit > Select > Clear Time Selection" => {
                self.selection = None;
                self.mt_selection = None;
                self.selected_clip = None;
            }
            "Edit > Delete" | "Edit > Ripple Delete > Selected Clips" => self.delete_selected(),
            "Effects > Invert" => {
                self.invert_range();
            }
            "Effects > Reverse" => {
                self.reverse_range();
            }
            "File > Open..." => self.want_open = true,
            "Multitrack > Insert Files at Playhead..." => self.want_insert = Some(false),
            "Multitrack > Insert Files as Tracks..." => self.want_insert = Some(true),
            "Multitrack > Tracks > Add Track" => {
                self.add_track();
            }
            "Multitrack > Tracks > Delete Track" => {
                self.delete_track();
            }
            // Not a file Save can write as it was: it asks where to put a copy.
            "File > Save Audio" => self.choose("File > Save Audio As...", w, h),
            "File > Save" | "File > Save As..." => {
                self.save_session();
            }
            "Edit > Cut" => {
                self.cut_selection();
            }
            "Edit > Copy" => {
                self.copy_selection();
            }
            "Edit > Paste" => {
                self.paste_at_playhead();
            }
            "Edit > Delete Selection" => {
                self.delete_range();
            }
            "Edit > Crop" => {
                self.crop_selection();
            }
            "Edit > Silence Time Selection in Selected Clips" | "Effects > Silence" => {
                self.silence_selection();
            }
            "Effects > Amplitude > Fade In" => {
                self.fade_range("in", false);
            }
            "Effects > Amplitude > Fade Out" => {
                self.fade_range("out", false);
            }
            "Effects > Amplitude > Fade In (Linear)" => {
                self.fade_range("in", true);
            }
            "Effects > Amplitude > Fade Out (Linear)" => {
                self.fade_range("out", true);
            }
            "Clip > Split at Playhead" => self.split_at_playhead(),
            "Clip > Split All Clips at Playhead" => self.split_all_at_playhead(),
            "Edit > Undo" => {
                self.undo();
            }
            "Edit > Redo" => {
                self.redo();
            }
            "Edit > Tool > Move" => self.pick_tool(2),
            "Edit > Tool > Razor" => self.pick_tool(3),
            "Edit > Tool > Slip" => self.pick_tool(4),
            "Edit > Tool > Time Selection" => self.pick_tool(5),
            _ => {
                // Said plainly, and counted by the parity check (tests/parity.rs).
                if self.dialog.is_none() && self.chosen == said {
                    let name = path.rsplit(" > ").next().unwrap_or(path);
                    self.missing = Some(path.to_string());
                    self.chosen = Some(format!("{name} is not in the native interface yet"));
                }
            }
        }
        if self.chosen == said && self.dialog.is_none() {
            self.chosen = Some(path.to_string());
        }
    }

    fn pick_tool(&mut self, i: usize) {
        if tool_enabled(self.scene, i) {
            self.tool = i;
        }
    }

    /// The Waveform editor with the file that is open in it. With none open it asks for a new one,
    /// as the web interface does.
    fn go_waveform(&mut self, w: f32, h: f32) {
        if self.scene == Scene::Waveform {
            self.front_editor();
        } else if self.wave_is_open() {
            self.set_scene(Scene::Waveform);
        } else {
            self.choose("File > New Audio File...", w, h);
        }
    }

    /// The Waveform editor has a file of the list in it.
    pub(crate) fn wave_is_open(&self) -> bool {
        let open = |f: &FileRow| std::sync::Arc::ptr_eq(&f.wave, &self.wave);
        self.demo || self.files.iter().any(open)
    }

    /// The session and the file each have a playhead of their own. Going from one to the other
    /// stops what is playing and brings its own back.
    pub(crate) fn change_sides(&mut self, to: Scene) {
        if is_waveform(self.scene) == is_waveform(to) {
            return;
        }
        if self.playing || self.recording {
            self.press(Transport::Stop);
        }
        std::mem::swap(&mut self.playhead, &mut self.behind_time.0);
        std::mem::swap(&mut self.end, &mut self.behind_time.1);
    }

    pub(crate) fn set_scene(&mut self, scene: Scene) {
        self.front_editor();
        if self.scene != scene {
            self.change_sides(scene);
            self.scene = scene;
            self.tool = default_tool(scene);
            self.open = None;
            self.follow_history();
        }
    }

    /// Puts the check marks where the choices are, not where they were when the menus were read.
    fn check_rows(&self, menu: &mut crate::menus::Menu) {
        let mark = |on: bool| if on { "✓".to_string() } else { String::new() };
        if menu.label == "Edit" {
            for row in &mut menu.dropdown.rows {
                let last = self.last_effect.as_deref();
                match row.label.as_str() {
                    "Repeat Last Command" => {
                        row.disabled = last.is_none_or(|l| l.ends_with("..."));
                    }
                    "Repeat Last Command Dialog" => row.disabled = last.is_none(),
                    _ => {}
                }
            }
        }
        #[cfg(all(feature = "media", not(test)))]
        self.fill_recent(menu);
        #[cfg(all(feature = "media", not(test)))]
        self.fill_workspaces(menu);
        for row in &mut menu.dropdown.rows {
            #[cfg(all(feature = "media", not(test)))]
            if menu.label == "Effects" {
                if let Some(on) = self.wave_fill_row(&row.label) {
                    row.disabled = !on;
                    continue;
                }
                if let Some(on) = self.fx_row(&row.label) {
                    row.disabled = !on;
                    continue;
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            if menu.label == "File" {
                if let Some(on) = self.file_row(&row.label) {
                    row.disabled = !on;
                    continue;
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            if menu.label == "Edit" {
                if let Some(on) = self.wave_paste_row(&row.label) {
                    row.disabled = !on;
                    continue;
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            if let Some(on) = self.clip_edit_row(&menu.label, &row.label) {
                row.disabled = !on;
                continue;
            }
            #[cfg(all(feature = "media", not(test)))]
            if menu.label == "Clip" {
                if let Some((on, checked)) = self.arrange_row(&row.label) {
                    row.disabled = !on;
                    row.check = mark(checked == Some(true));
                    continue;
                }
            }
            #[cfg(all(feature = "media", not(test)))]
            if let Some((on, ticked)) = self.spectrum_row(&row.label) {
                row.disabled = !on;
                row.check = mark(ticked);
                continue;
            }
            if let Some((on, ticked)) = self.quick_row(&row.label) {
                row.disabled = !on;
                row.check = mark(ticked);
                continue;
            }
            if let Some(on) = self.choices.checked("", &row.label) {
                row.check = mark(on);
            }
            if self.scene == Scene::Waveform && self.wave_doc.is_some() {
                match (menu.label.as_str(), row.label.as_str()) {
                    ("File", "Save Selection As...") => row.disabled = self.selection.is_none(),
                    ("File", "Export") => row.disabled = false,
                    ("View", "Zoom to Selection") => row.disabled = self.selection.is_none(),
                    _ => {}
                }
            }
            // The menus were recorded with no file open, so the Waveform editor turns these on.
            if menu.label == "Analysis" && self.scene == Scene::Waveform {
                row.disabled = self.wave_doc.is_none();
            }
            if menu.label == "Window" {
                if let Some(id) = crate::panel_tabs::panel_named(&row.label) {
                    row.check = mark(self.dock.is_open(id));
                }
            }
        }
        let names: Vec<(String, String)> = menu
            .subs
            .keys()
            .map(|k| (k.clone(), menu.sub_path(k)))
            .collect();
        for (k, path) in &names {
            let Some(sub) = menu.subs.get_mut(k) else {
                continue;
            };
            let parent = path.rsplit(" > ").next().unwrap_or_default();
            for row in &mut sub.rows {
                if let Some((on, ticked)) = self.quick_row(&row.label) {
                    row.disabled = !on;
                    row.check = mark(ticked);
                    continue;
                }
                #[cfg(all(feature = "media", not(test)))]
                if let Some((on, ticked)) = self.spectrum_row(&row.label) {
                    row.disabled = !on;
                    row.check = mark(ticked);
                    continue;
                }
                if self.scene == Scene::Waveform && self.wave_doc.is_some() {
                    let picked = self.selection.is_some();
                    let marked = self.wave_doc.as_ref().is_some_and(|d| !d.cues().is_empty());
                    match (parent, row.label.as_str()) {
                        ("Select", "Select All Time") => row.disabled = false,
                        ("Markers", "Add Cue Marker") => row.disabled = false,
                        ("Markers", "Add Range Marker") => row.disabled = !picked,
                        ("Markers", "Delete All Markers") => row.disabled = !marked,
                        ("Markers", "Delete Selected Markers") => {
                            row.disabled =
                                !self.picked_markers.iter().any(|m| m.starts_with("cue:"));
                        }
                        ("Markers", "Rename Selected Marker...") => {
                            let one = self.picked_markers.len() == 1;
                            row.disabled = !(one && self.picked_markers[0].starts_with("cue:"));
                        }
                        ("Markers", "Add Subclip Marker") => row.disabled = !picked,
                        (
                            "Markers",
                            "Add Retake Marker"
                            | "Add Cut This Marker"
                            | "Add Great Bit Marker"
                            | "Add CD Track Marker"
                            | "Add Cart Timer Marker",
                        ) => row.disabled = false,
                        ("Markers", _) => row.disabled = true,
                        ("Zero Crossings", "Snap Selection to Zero Crossings") => {
                            row.disabled = !picked
                        }
                        (
                            "Select",
                            "Deselect All"
                            | "Clear Time Selection"
                            | "Clear In Point"
                            | "Clear Out Point",
                        )
                        | ("Export", "Save Selection As...")
                        | ("Zoom", "Zoom to Selection") => row.disabled = !picked,
                        _ => {}
                    }
                }
                if self.scene == Scene::Multitrack && row.label == "Zoom to Selection" {
                    row.disabled = self.mt_selection.is_none();
                    continue;
                }
                #[cfg(all(feature = "media", not(test)))]
                if let Some(on) = self.ripple_row(parent, &row.label) {
                    row.disabled = !on;
                    continue;
                }
                #[cfg(all(feature = "media", not(test)))]
                if let Some(on) = self.bounce_row(parent, &row.label) {
                    row.disabled = !on;
                    continue;
                }
                #[cfg(all(feature = "media", not(test)))]
                if let Some(on) = self.clip_edit_row(parent, &row.label) {
                    row.disabled = !on;
                    continue;
                }
                #[cfg(all(feature = "media", not(test)))]
                if parent == "Group" {
                    if let Some((on, checked)) = self.arrange_row(&row.label) {
                        row.disabled = !on;
                        row.check = mark(checked == Some(true));
                        continue;
                    }
                }
                #[cfg(all(feature = "media", not(test)))]
                if menu.label == "Effects" {
                    if let Some(on) = self.fx_row(&row.label) {
                        row.disabled = !on;
                        continue;
                    }
                }
                if let Some((on, checked)) = self.go_row(parent, &row.label) {
                    row.disabled = !on;
                    row.check = mark(checked);
                    continue;
                }
                let on = match (parent, row.label.as_str()) {
                    ("Timecode Rate", l) => l
                        .strip_suffix(" frames a second")
                        .and_then(|f| f.parse::<f64>().ok())
                        .map(|f| f == self.choices.fps),
                    (_, "Return to Start on Stop") => Some(self.return_on_stop),
                    (_, "Stop at End of Selection") => Some(self.stop_at_selection),
                    (_, "Loop Playback") => {
                        // The row does what the Loop button does, so it is never greyed.
                        row.disabled = false;
                        Some(self.looping)
                    }
                    (_, "Skip Selection") => {
                        row.disabled = false;
                        Some(self.skipping)
                    }
                    ("Workspace", l) => crate::docking::registry()
                        .presets
                        .iter()
                        .find(|p| p.name == l)
                        .map(|p| p.id == self.dock.workspace),
                    ("Set Current Clipboard", l) => l
                        .strip_prefix("Clipboard ")
                        .and_then(|n| n.parse::<usize>().ok())
                        .map(|n| n == self.board_now + 1),
                    (p, l) => self.choices.checked(p, l),
                };
                if let Some(on) = on {
                    row.check = mark(on);
                }
            }
        }
    }

    /// The menus as they stand now: Edit > Undo and Redo are on, with the edit's name, when the
    /// history has something to take back or do again.
    pub fn live_menus(&self) -> std::borrow::Cow<'static, [crate::menus::Menu]> {
        let base = crate::menus::menus_for(self.scene);
        let snap = self.history.snapshot();
        // Edits of the open file that need a selection.
        let selected = self.scene == Scene::Waveform && self.doc_range().is_some();
        let track_chosen = self.scene == Scene::Multitrack && self.selected_track.is_some();
        let any_markers = self.scene == Scene::Multitrack
            && (!self.master.markers.is_empty() || self.mt_selection.is_some());
        let picked_markers = self.scene == Scene::Multitrack && !self.picked_markers.is_empty();
        let mut menus = base.to_vec();
        self.music_rows(&mut menus);
        if self.prefs.settings_menu {
            crate::menus::with_settings(&mut menus);
        }
        for menu in &mut menus {
            self.check_rows(menu);
            if menu.label == "Multitrack" {
                self.pad_rows(menu);
            }
            if menu.label == "File"
                && self.scene == Scene::Multitrack
                && self.master.video.is_some()
            {
                for sub in menu.subs.values_mut() {
                    for row in &mut sub.rows {
                        if row.label == "Mixdown Into Video..." {
                            row.disabled = false;
                        }
                    }
                }
            }
            if menu.label == "File" && any_markers {
                for sub in menu.subs.values_mut() {
                    for row in &mut sub.rows {
                        if row.label == "Markers and Chapters..." {
                            row.disabled = false;
                        }
                    }
                }
            }
            if menu.label == "Edit" {
                for sub in menu.subs.values_mut() {
                    for row in &mut sub.rows {
                        if matches!(
                            row.label.as_str(),
                            "Add Range Marker" | "Add Subclip Marker"
                        ) && self.scene == Scene::Multitrack
                            && self.mt_selection.is_some()
                        {
                            row.disabled = false;
                        }
                        if row.label == "Delete All Markers"
                            && any_markers
                            && self.scene != Scene::Waveform
                        {
                            row.disabled = false;
                        }
                        if row.label == "Delete Selected Markers" && picked_markers {
                            row.disabled = false;
                        }
                        if row.label == "Rename Selected Marker..."
                            && self.picked_markers.len() == 1
                            && self.scene == Scene::Multitrack
                        {
                            row.disabled = false;
                        }
                    }
                }
            }
            if self.scene == Scene::Multitrack {
                crate::clipops::enable(menu, self.selected_clip.is_some(), track_chosen);
            }
            if track_chosen && menu.label == "Multitrack" {
                for sub in menu.subs.values_mut() {
                    for row in &mut sub.rows {
                        if row.label == "Delete Track" {
                            row.disabled = false;
                        }
                    }
                }
            }
            for row in &mut menu.dropdown.rows {
                let (on, name, label) = match row.label.split(' ').next() {
                    Some("Undo") if menu.label == "Edit" => {
                        (snap.can_undo, "Undo", snap.undo_label.as_deref())
                    }
                    Some("Redo") if menu.label == "Edit" => {
                        (snap.can_redo, "Redo", snap.redo_label.as_deref())
                    }
                    _ => {
                        if selected
                            && matches!(
                                (menu.label.as_str(), row.label.as_str()),
                                ("Edit", "Delete Selection")
                                    | ("Edit", "Cut")
                                    | ("Edit", "Copy")
                                    | ("Edit", "Crop")
                                    | ("Effects", "Silence")
                            )
                        {
                            row.disabled = false;
                        }
                        if self.scene == Scene::Multitrack
                            && menu.label == "Edit"
                            && match row.label.as_str() {
                                "Cut" | "Copy" => self.selected_clip.is_some(),
                                "Paste" => self.clip_board.is_some(),
                                _ => false,
                            }
                        {
                            row.disabled = false;
                        }
                        if self.wave_doc.is_some()
                            && self.scene == Scene::Waveform
                            && self.clipboard.is_some()
                            && (menu.label.as_str(), row.label.as_str()) == ("Edit", "Paste")
                        {
                            row.disabled = false;
                        }
                        continue;
                    }
                };
                if row.label == name || row.label.starts_with(&format!("{name} ")) {
                    row.disabled = !on;
                    row.label = label.map_or(name.to_string(), |l| format!("{name} {l}"));
                }
            }
        }
        for m in &mut menus {
            self.settle_rows(m);
        }
        // A submenu is off when everything in it is.
        for m in &mut menus {
            let mut keys: Vec<String> = m.subs.keys().cloned().collect();
            keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
            for k in keys {
                let on = |r: &crate::menus::Row| {
                    r.kind != crate::menus::Kind::Sep
                        && r.kind != crate::menus::Kind::Search
                        && !r.disabled
                };
                let off = !m.subs[&k].rows.iter().any(on);
                // The list of recent files says itself when it is empty.
                let off = off && !(m.label == "File" && m.sub_path(&k) == "Open Recent");
                let (above, row) = k.rsplit_once('/').unwrap_or(("", &k));
                let rows = match above {
                    "" => Some(&mut m.dropdown.rows),
                    a => m.subs.get_mut(a).map(|d| &mut d.rows),
                };
                let row = row.parse::<usize>().ok().and_then(|i| rows?.get_mut(i));
                if let Some(row) = row {
                    row.disabled = off;
                }
            }
        }
        self.shortcuts.show(&mut menus);
        for d in menus.iter_mut().flat_map(|m| m.subs.values_mut()) {
            for row in &mut d.rows {
                if let Some(on) = crate::skin::mark(&row.label, self.theme) {
                    row.check = if on { "\u{2713}" } else { "" }.into();
                }
            }
        }
        for m in &mut menus {
            let subs = m.subs.values_mut().flat_map(|d| &mut d.rows);
            for row in m.dropdown.rows.iter_mut().chain(subs) {
                let on = match row.label.as_str() {
                    "Record" => self.recording,
                    _ => !row.check.is_empty(),
                };
                if let Some(now) = crate::menus::turned(&row.label, on) {
                    row.label = now.into();
                }
            }
        }
        #[cfg(all(feature = "media", not(test)))]
        crate::favs::show(&self.favs, &mut menus);
        self.menu_found(&mut menus);
        crate::menus::spread(&mut menus);
        if let Some(m) = self.open.and_then(|o| menus.get_mut(o.menu)) {
            crate::menus::fit(m, self.size);
        }
        std::borrow::Cow::Owned(menus)
    }

    /// The program's version, for About and the log.
    pub fn version(&self) -> &'static str {
        let said = include_str!("../../package.json");
        said.split("\"version\": \"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .unwrap_or("unknown")
    }

    /// Typed text goes into the dialog's focused text box.
    pub fn type_text(&mut self, t: &str) {
        self.text_typed(t);
    }

    /// Enter in a field of several lines starts a new one. False in any other.
    pub fn newline(&mut self) -> bool {
        let area = |t: &(_, String, _, _)| t.1.starts_with("area:");
        self.small.typing.as_ref().is_some_and(area) && self.text_typed("\n")
    }

    /// Backspace in the dialog's focused text box.
    pub fn backspace(&mut self) {
        self.text_key(&crate::keys::Press {
            key: "Backspace".into(),
            ..Default::default()
        });
    }

    /// A key was pressed: the menu item with that shortcut is chosen, if it is on.
    pub fn key_pressed(&mut self, press: &crate::keys::Press, w: f32, h: f32) {
        if self.dialog.is_some() {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if press.key == "Escape" && self.fx.is_some() {
            return self.close_fx();
        }
        if self.files_key(w, h, press)
            || self.library_key(press)
            || self.quickpass_key(press)
            || self.batch_key(press)
            || self.chain_key(press)
            || self.drive_key(press)
        {
            return;
        }
        if !press.ctrl
            && !press.alt
            && !press.shift
            && matches!(press.key.as_str(), "Delete" | "Backspace")
            && self.scene == Scene::Multitrack
            && self.delete_point()
        {
            return;
        }
        // A command's row that is greyed takes its key and does nothing with it.
        let how = self.command_for(press);
        if let Some(path) = how.or_else(|| crate::keys::choice_for(self.scene, press)) {
            if !path.is_empty() {
                self.choose(&path, w, h);
            }
            return;
        }
        // Delete has no menu row of its own either.
        if !press.ctrl
            && !press.alt
            && !press.shift
            && matches!(press.key.as_str(), "Delete" | "Backspace")
        {
            return self.delete_selected();
        }
        // The playhead keys, which have no menu row in this window yet.
        if self.scene == Scene::Multitrack {
            let markers_only = press.ctrl;
            match (press.alt, press.shift, press.key.as_str()) {
                (true, false, "ArrowLeft") => self.jump_edge(w, h, -1.0, markers_only),
                (true, false, "ArrowRight") => self.jump_edge(w, h, 1.0, markers_only),
                (false, false, "PageUp" | "PageDown") if !press.ctrl => {
                    let width = crate::multitrack::lane_width(layout(w, h).editor);
                    let page = width / self.mt_view.pps;
                    let by = if press.key == "PageUp" { -page } else { page };
                    self.go_to(w, h, self.playhead + by);
                }
                _ => {}
            }
        }
    }

    /// The pointer moved to `at` with the button down or up: drags a fader, or tracks the open menu.
    pub fn pointer_dragged(&mut self, w: f32, h: f32, at: Pos2) {
        self.last_at = Some(at);
        if self.bar_dragged(at) || self.text_dragged(at) {
            return;
        }
        if self.middle_dragged(at) || self.files_dragged(w, h, at) || self.library_dragged(at) {
            return;
        }
        if let Some(d) = self.divider.clone() {
            self.dock.drag_divider(&d, at);
            self.dock_now();
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.fx_dragged(w, h, at)
            || self.roll_dragged(at)
            || self.tempo_dragged(w, h, at)
            || self.midi_dragged(w, h, at)
            || self.auto_dragged(w, h, at)
            || self.space_dragged(w, h, at)
        {
            return;
        }
        if self.edge_dragged(at)
            || self.head_dragged(w, h, at)
            || self.small_slide(at)
            || self.marker_dragged(w, h, at)
            || self.time_dragged(at)
            || self.dial_dragged(at, self.shift)
            || self.mixer_dragged(w, h, at, self.shift)
        {
            return;
        }
        if self.quick_dragged(at) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.spectrum_dragged(w, h, at) {
            return;
        }
        if let Some((hold, all)) = self.view_drag {
            let tl = self.timeline();
            self.mt_view = crate::lanes_look::dragged(
                layout(w, h).editor,
                crate::rows::length(&self.tracks, &self.master.buses),
                tl,
                all,
                hold,
                at,
            );
            return;
        }
        if let Some((_, from, now, moved)) = &mut self.tab_drag {
            *now = at;
            *moved |= from.distance(at) >= 6.0;
            return;
        }
        if self.heads_rolled(w, h, at) || self.chain_held(at) || self.chain_dragged(at) {
            return;
        }
        if let Some(d) = self
            .dialog
            .is_some()
            .then(|| self.dialog_shown(w, h))
            .flatten()
        {
            // A range follows the pointer while the button is down.
            crate::dialogs::drag_range(&d.0, &mut self.dialog_fields, at);
            return;
        }
        if let Some((before, id, x, moved)) = self.marker_drag.take() {
            let moved = moved || (at.x - x).abs() >= 3.0;
            if moved {
                // From where it was, so it does not jump to the pointer when picked up.
                let was = before
                    .iter()
                    .find(|m| m.id == id)
                    .map_or(0.0, |m| m.position);
                let t = (was + (at.x - x) / self.mt_view.pps).max(0.0);
                let t = self.snapped(w, h, t, &[], Some(&id)).unwrap_or(t);
                if let Some(m) = self.master.markers.iter_mut().find(|m| m.id == id) {
                    m.position = t;
                }
            }
            self.marker_drag = Some((before, id, x, moved));
            return;
        }
        if self.line_dragged(at) {
            return;
        }
        if self.lane_dragged(w, h, at) {
            return;
        }
        if let Some((i, j, before, z)) = self.zone_drag.clone() {
            let t = crate::multitrack::time_at(layout(w, h).editor, self.mt_view, at.x);
            let edge = matches!(
                z,
                crate::multitrack::Zone::Start | crate::multitrack::Zone::End
            );
            // The edge keeps its distance from the pointer, so it does not jump when picked up.
            let was = if z == crate::multitrack::Zone::Start {
                before.start
            } else {
                before.start + before.length
            };
            let several = edge && self.trims_several((i, j));
            let t = if edge {
                let t = was + t - self.lane.press.map_or(t, |p| p.time);
                let skip = if several {
                    self.chosen_clips()
                } else {
                    vec![(i, j)]
                };
                self.snapped(w, h, t, &skip, None).unwrap_or(t)
            } else {
                t
            };
            if self.corner.stretch {
                let start = z == crate::multitrack::Zone::Start;
                self.stretch_clip_to(i, j, &before, start, t);
            } else {
                self.drag_zone(i, j, &before, z, t);
                if several {
                    let k = &self.tracks[i].clips[j];
                    let edge = if z == crate::multitrack::Zone::Start {
                        k.start
                    } else {
                        k.start + k.length
                    };
                    self.trim_with((i, j), z, was, edge);
                }
                if !edge {
                    self.bend_fade(i, j, &before, z, at);
                }
            }
            return;
        }
        if let Some((before, from)) = &self.video_drag {
            let by = f64::from((at.x - from) / self.mt_view.pps);
            let offset = ((before.offset + by).max(0.0) * 1000.0).round() / 1000.0;
            if let Some(v) = self.master.video.as_mut() {
                v.offset = offset;
            }
            return;
        }
        if self.scrub.is_some() {
            let t = if self.scene == Scene::Waveform {
                (self.wave_frame(w, h, at.x) / f64::from(self.wave.rate.max(1))) as f32
            } else {
                crate::multitrack::time_at(layout(w, h).editor, self.mt_view, at.x).max(0.0)
            };
            self.scrub_to(t);
            return;
        }
        self.wave_dragged(w, h, at);
    }

    /// The path of the file open in the Waveform editor.
    pub fn open_file_path(&self) -> Option<&std::path::Path> {
        if self.scene != Scene::Waveform {
            return None;
        }
        self.files.get(self.shown_file()?)?.path.as_deref()
    }

    /// A right press at `at`: opens the right-click menu of what is there, if it has one.
    pub fn right_click(&mut self, w: f32, h: f32, at: Pos2) {
        if self.dialog.is_none() {
            // The menu's rows are about the panel that was pressed.
            self.list.focus = layout(w, h).files.contains(at);
            self.libs.focus = self.dock.rect(w, h, crate::libs::ID).contains(at);
            self.batch.focus = self.dock.rect(w, h, "batch-convert").contains(at);
        }
        self.keys_in.at = at;
        self.right_pressed(w, h, at);
        self.list_as_menu(at);
    }

    /// Whatever a right press opens is a menu, not the list of a picker.
    pub(crate) fn list_as_menu(&mut self, at: Pos2) {
        let Some((id, _, rows)) = self.small.list.take() else {
            return;
        };
        let row = |(label, act): (String, String)| {
            let name = label.strip_prefix("\u{2713} ");
            Item::new(name.unwrap_or(&label).trim_start(), &format!("list:{act}"))
                .check(name.is_some())
                .on(!act.is_empty())
        };
        let rows = rows.into_iter().map(row).collect();
        self.list_of = id;
        self.context = Some(crate::context::OpenContext::new("list", at, rows));
    }

    fn right_pressed(&mut self, w: f32, h: f32, at: Pos2) {
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            self.roll_right(at);
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.dialog.is_none() && self.fx_right(w, h, at) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.favs_right(w, at) {
            return;
        }
        self.open = None;
        self.context = None;
        if self.drive_right(w, h, at)
            || self.library_right(w, h, at)
            || self.quickpass_right(w, h, at)
            || self.chain_right(w, h, at)
            || self.levels_right(w, h, at)
            || self.mixer_right(w, h, at)
            || self.clock_right(w, h, at)
        {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.wheel_right(w, h, at) {
            return;
        }
        if self.covered(at) {
            self.open_context("lane", at);
            return;
        }
        if self.corner_right(w, h, at) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.tempo_right(w, h, at) || self.midi_right(w, h, at) || self.auto_right(w, h, at) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.spectrum_right(w, h, at) {
            return;
        }
        let l = layout(w, h);
        let target = if self.scene == Scene::Multitrack {
            match crate::multitrack::hit(
                l.editor,
                &self.tracks,
                &self.master.buses,
                self.timeline(),
                at,
            ) {
                crate::multitrack::Hit::Clip(i, j) => {
                    self.selected_track = Some(i);
                    if !self.chosen_clips().contains(&(i, j)) {
                        self.selected_clip = Some((i, j));
                    }
                    if self.line_right(w, h, at) {
                        return;
                    }
                    Some("clip")
                }
                crate::multitrack::Hit::Header(i) | crate::multitrack::Hit::Button(i, _) => {
                    self.selected_track = Some(i);
                    Some("track-header")
                }
                crate::multitrack::Hit::Lane(i) => {
                    self.selected_track = Some(i);
                    Some("lane")
                }
                crate::multitrack::Hit::Ruler(t) => {
                    self.ruler_at = t;
                    match self.marker_flag_at(t) {
                        Some(id) => {
                            self.picked_markers = vec![id];
                            Some("marker")
                        }
                        None => Some("ruler"),
                    }
                }
                crate::multitrack::Hit::VideoBar(t) => {
                    self.ruler_at = t;
                    Some("video-bar")
                }
                crate::multitrack::Hit::Bus(b)
                | crate::multitrack::Hit::BusButton(b, _)
                | crate::multitrack::Hit::BusPick(b, _) => {
                    self.selected_track = None;
                    self.selected_clip = None;
                    self.selected_bus = Some(b);
                    Some("bus")
                }
                crate::multitrack::Hit::Fold(i)
                | crate::multitrack::Hit::Edge(i)
                | crate::multitrack::Hit::Pick(i, _) => {
                    self.selected_track = Some(i);
                    Some("track-header")
                }
                _ => None,
            }
        } else {
            None
        };
        let target = target.or_else(|| self.in_lanes_scene(w, h, at).then_some("lane"));
        match target {
            Some(t) => self.open_context(t, at),
            None => {
                self.context_right(w, h, at);
            }
        }
    }

    /// Whether `at` is over the Multitrack's lanes.
    fn in_lanes_scene(&self, w: f32, h: f32, at: Pos2) -> bool {
        self.scene == Scene::Multitrack && self.in_lanes(w, h, at)
    }

    /// The marker whose flag is at time `t` on the Multitrack's ruler.
    fn marker_flag_at(&self, t: f32) -> Option<String> {
        let px = 1.0 / self.mt_view.pps;
        let on = |m: &&crate::multitrack::DemoMarker| {
            t >= m.position - 3.0 * px && t <= m.position + 9.0 * px
        };
        self.master.markers.iter().find(on).map(|m| m.id.clone())
    }

    /// The button was let go.
    pub fn released(&mut self) {
        self.bar_held = None;
        self.text_released();
        self.files_released();
        self.library_released();
        self.head_released();
        self.quick_released();
        #[cfg(all(feature = "media", not(test)))]
        self.space_released();
        #[cfg(all(feature = "media", not(test)))]
        {
            self.midi_released();
            self.auto_released();
            self.tempo_released();
            self.roll_released();
        }
        #[cfg(all(feature = "media", not(test)))]
        self.spectrum_released();
        self.divider = None;
        self.view_drag = None;
        self.dial_released();
        self.small.slide = None;
        self.small.slide_act = None;
        self.marker_let_go();
        self.time_let_go();
        #[cfg(all(feature = "media", not(test)))]
        self.fx_released();
        self.tab_released();
        self.line_released();
        // A trim or fade drag becomes one history entry when it is let go.
        if let Some((i, j, before, z)) = self.zone_drag.take() {
            self.trim_released(i, j, before, z);
        }
        if let Some(at) = self.last_at {
            self.corner_released(self.size.0, self.size.1, at);
        }
        // A dragged video start becomes one history entry when it is let go.
        if let Some((before, _)) = self.video_drag.take() {
            let after = self.master.video.clone();
            self.master.video = Some(before);
            self.change_video("Move Video", after);
        }
        if let Some((track, before)) = self.levels_drag.take() {
            if let Some((slots, after, clip)) = self.chain_of(track) {
                if after != before {
                    self.record(crate::edits::Edit::Chain {
                        track,
                        clip,
                        before: slots.clone(),
                        after: slots,
                        levels_before: before,
                        levels_after: after,
                        label: "Voice Chain",
                    });
                }
            }
        }
        self.vc.held = None;
        if self.slot_drag.is_some() {
            let (w, h) = self.size;
            // A press with no move after it is let go where it was.
            let at = self.last_at.unwrap_or_default();
            self.chain_dropped(w, h, at);
        }
        self.edge_released();
        self.mixer_released();
        if let Some((before, id, _, moved)) = self.marker_drag.take() {
            if moved {
                let after = self.master.markers.clone();
                if before != after {
                    self.record(crate::edits::Edit::Markers {
                        before,
                        after,
                        label: "Move Marker",
                    });
                }
            } else if let Some(m) = self.master.markers.iter().find(|m| m.id == id) {
                self.playhead = m.position;
                if self.playing {
                    self.sync_sound();
                }
            }
        }
        self.scrub_end();
        self.lane_released();
        self.wave_released();
        self.middle_released();
        self.anchor = None;
    }

    /// The pointer moved to `at`: tracks the open menu.
    pub fn pointer_moved(&mut self, at: Pos2) {
        self.hint_moved(at);
        // At rest it leaves what the keys have lit in a menu.
        let rests = self.small.over.replace(at) == Some(at);
        #[cfg(all(feature = "media", not(test)))]
        {
            self.spectrum.hover = Some(at);
        }
        if rests {
            return;
        }
        crate::context::pointer_moved(&mut self.context, at, self.size.0, self.size.1);
        let menus = self.live_menus();
        crate::menus::pointer_moved(&menus, &mut self.open, at);
    }

    /// A click at `at` in a window `w` x `h`: selects a track or clip, or moves the playhead.
    pub fn click(&mut self, w: f32, h: f32, at: Pos2) {
        self.hint_pressed();
        self.last_at = Some(at);
        self.chain_focus =
            self.dock.is_front("voice-chain") && self.dock.rect(w, h, "voice-chain").contains(at);
        // The Edit menu works on the panel pressed before the menu bar.
        if self.open.is_none() && at.y >= 24.0 {
            self.list.focus = false;
            self.libs.focus = false;
            self.quickpass.focus = false;
            self.drive.focus = false;
            self.batch.focus = false;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.in_program && back_button(layout(w, h).status).contains(at) {
            self.back_to_web();
            return;
        }
        let before = self.text_field();
        if self.small.typing.is_some() && !self.clock_left(w, h, at) {
            self.small_commit();
        }
        self.light_group(w, h, at);
        self.click_inner(w, h, at);
        self.text_pressed(before.as_deref(), at);
    }

    fn click_inner(&mut self, w: f32, h: f32, at: Pos2) {
        #[cfg(all(feature = "media", not(test)))]
        if self.notice_pressed(w, h, at) || self.reading_pressed(at) {
            return;
        }
        if self.scroll_bar_pressed(w, h, at) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.modal_pressed(w, h, at) {
            return;
        }
        if let Some(key) = self.dialog.clone() {
            #[cfg(all(feature = "media", not(test)))]
            {
                // Its open list takes the press first.
                if self
                    .small
                    .list
                    .as_ref()
                    .is_some_and(|l| l.0 == crate::live_pages::ID)
                {
                    self.small_pressed(w, h, at);
                    return;
                }
                if self.live_page_pressed(w, h, at) {
                    return;
                }
            }
            if let Some((d, _)) = self.dialog_shown(w, h) {
                let d = &d;
                if let Some((i, b, opts, _)) = self.select_open.take() {
                    if let Some(n) = crate::dialogs::list_pick(b, opts.len(), h, at) {
                        self.dialog_fields.insert(i, n as f32);
                    }
                    return;
                }
                self.text_focus = None;
                if self.settings_dimmed(&key, d).iter().any(|b| b.contains(at)) {
                    return;
                }
                if let Some((i, now)) = crate::dialogs::text_at(d, &self.dialog_texts, at) {
                    self.dialog_texts.insert(i, now);
                    self.text_focus = Some(i);
                    return;
                }
                if let Some(sel) = crate::dialogs::select_at(d, &self.dialog_fields, at) {
                    self.select_open = Some(sel);
                    return;
                }
                let live = crate::dialogs::live(&key, d, &self.dialog_texts);
                match crate::dialogs::pressed(&live, at) {
                    crate::dialogs::Outcome::Button(label) => {
                        // The Settings dialog's page list: another page of the same dialog.
                        let page = format!("Edit > Settings > {label}");
                        if key.starts_with("Edit > Settings > ")
                            && crate::dialogs::dialog_for(self.scene, &page).is_some()
                        {
                            self.keep_settings(&key);
                            self.dialog = Some(page.clone());
                            self.dialog_fields.clear();
                            self.select_open = None;
                            self.dialog_texts.clear();
                            self.text_focus = None;
                            self.fill_settings(&page);
                            #[cfg(all(feature = "media", not(test)))]
                            if page == "Edit > Settings > General" {
                                self.show_native_switch();
                            }
                            return;
                        }
                        if self.settings_act(&key, &label) {
                            return;
                        }
                        if let crate::go_commands::TIME_PROMPT | crate::go_commands::VIS_SAVE =
                            key.as_str()
                        {
                            let text = self.first_text(d);
                            self.dialog = None;
                            self.text_focus = None;
                            if label != "Cancel" && key == crate::go_commands::TIME_PROMPT {
                                self.go_typed(&text, w, h);
                            } else if label != "Cancel" {
                                self.vis_named(&text);
                            }
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key.starts_with(crate::spectrum::PROMPT) {
                            let (key, text) = (key.clone(), self.first_text(d));
                            self.dialog = None;
                            self.text_focus = None;
                            if label != "Cancel" {
                                self.spectrum_typed(&key, &text);
                            }
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == crate::fx_window::SAVE {
                            let text = self.first_text(d);
                            self.dialog = None;
                            self.text_focus = None;
                            if label != "Cancel" {
                                self.fx_save(&text);
                            }
                            return;
                        }
                        if key == crate::mixer::BUS_NAME_PROMPT
                            || key == crate::context_rows::CUE_PROMPT
                            || key == crate::metadata_panel::SET_PROMPT
                            || key == crate::quickpass::PRESET_PROMPT
                        {
                            let text = self.first_text(d);
                            self.dialog = None;
                            self.text_focus = None;
                            if label != "Cancel" {
                                if key == crate::context_rows::CUE_PROMPT {
                                    self.cue_named(&text);
                                } else if key == crate::mixer::BUS_NAME_PROMPT {
                                    self.bus_named(&text);
                                } else if key == crate::quickpass::PRESET_PROMPT {
                                    self.quickpass_named(&text);
                                } else {
                                    self.save_set(&text);
                                }
                            }
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == crate::midi_acts::NAME_PROMPT {
                            let text = self.first_text(d);
                            self.dialog = None;
                            self.text_focus = None;
                            if label != "Cancel" {
                                self.midi_clip_named(&text);
                            }
                            return;
                        }
                        if key.starts_with(crate::files_list::IN_USE) {
                            return self.remove_used(&label);
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == crate::favs::CLEAR_KEY {
                            self.dialog = None;
                            if label == "Remove All" {
                                self.clear_favs();
                            }
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == crate::recent::CLEAR_KEY {
                            self.dialog = None;
                            if label == "Clear" {
                                self.clear_recent();
                            }
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key.starts_with(crate::session_media::PROMPT) {
                            self.dialog = None;
                            self.copy_said = Some(label == "Copy");
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key.starts_with(crate::save_over::PROMPT) {
                            self.save_answer(&label);
                            return;
                        }
                        if key.starts_with(crate::window_commands::CLOSE_PROMPT) {
                            self.answer_leave(&label);
                            return;
                        }
                        if key == crate::window_commands::NEW_PROMPT {
                            let text = self.first_text(d);
                            self.dialog = None;
                            self.text_focus = None;
                            if label != "Cancel" {
                                self.make_session(&text);
                            }
                            return;
                        }
                        if key == crate::clipops::GAIN_PROMPT || key == crate::clipops::NAME_PROMPT
                        {
                            if label != "Cancel" {
                                let text = self.first_text(d);
                                self.clip_prompt(&key, &text);
                            }
                            self.dialog = None;
                            self.text_focus = None;
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key.starts_with("prompt:mix-paste")
                            || key.starts_with("prompt:paste-crossfade")
                        {
                            let typed = self.dialog_boxes(d).first().cloned().unwrap_or_default();
                            self.dialog = None;
                            self.text_focus = None;
                            if label == "OK" {
                                self.wave_paste_answer(&key, &typed);
                            }
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        let typed = self.dialog_boxes(d).first().cloned();
                        #[cfg(not(all(feature = "media", not(test))))]
                        let typed = None;
                        if self.library_dialog(&key, &label, typed) {
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == "prompt:save-workspace" {
                            let typed = self.dialog_boxes(d).first().cloned().unwrap_or_default();
                            self.dialog = None;
                            self.text_focus = None;
                            if label == "Save" {
                                self.save_workspace_as(&typed);
                            }
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == "prompt:preset-name" {
                            if label == "Save" {
                                self.save_user_preset(d);
                            }
                            self.dialog = None;
                            self.text_focus = None;
                            return;
                        }
                        if !matches!(label.as_str(), "\u{d7}" | "Cancel" | "Close") {
                            self.chosen = Some(format!("{key} > {label}"));
                        }
                        self.dialog = None;
                    }
                    crate::dialogs::Outcome::Outside => {
                        self.dialog = None;
                        self.select_open = None;
                        self.dialog_texts.clear();
                        self.text_focus = None;
                    }
                    crate::dialogs::Outcome::Kept => {
                        let edited = crate::dialogs::edit_field(d, &mut self.dialog_fields, at);
                        #[cfg(all(feature = "media", not(test)))]
                        if edited && key == "Edit > Settings > General" {
                            if let Some(d) = crate::dialogs::dialog_for(self.scene, &key) {
                                self.save_native_switch(d);
                            }
                        }
                        #[cfg(not(all(feature = "media", not(test))))]
                        let _ = edited;
                    }
                }
                return;
            }
            self.dialog = None;
        }
        if self.small.list.is_some() {
            self.small_pressed(w, h, at);
            return;
        }
        if self.context.is_some() {
            match crate::context::pressed(&mut self.context, at, w, h) {
                crate::context::Outcome::Chose(what) => {
                    self.context_act(&what, w, h);
                }
                crate::context::Outcome::Kept | crate::context::Outcome::Closed => {}
            }
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.open.is_none() && workspace_box(w).contains(at) {
            self.workspace_list(w);
            return;
        }
        let menus = self.live_menus();
        // A greyed command says why, and what to do first.
        let off = self
            .open
            .and_then(|o| crate::menus::off_under(&menus, &o, at));
        if let Some(path) = off {
            self.open = None;
            self.chosen = Some(self.why_off(&path));
            return;
        }
        let was = self.open;
        let took = crate::menus::pressed(&menus, &mut self.open, at);
        if was.map(|o| o.menu) != self.open.map(|o| o.menu)
            && took == crate::menus::Outcome::Handled
        {
            self.menu_keys = Default::default();
        }
        match took {
            crate::menus::Outcome::Handled => return,
            crate::menus::Outcome::Chose(what) => {
                self.open = was;
                self.menu_chose(&what, false, w, h);
                return;
            }
            crate::menus::Outcome::Ignored => {}
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.fx_pressed(w, h, at) {
            return;
        }
        {
            if self.tab_list_pressed(at) || self.session_tab_pressed(layout(w, h).editor, at) {
                return;
            }
            let hit = self
                .tabs
                .borrow()
                .iter()
                .find(|(_, b)| b.contains(at))
                .map(|(id, _)| id.clone());
            if let Some(id) = hit {
                self.tab_pressed(&id, at);
                return;
            }
            if self.start_pressed(w, h, at) {
                return;
            }
            let editor = layout(w, h).editor;
            if self.scene == Scene::Multitrack {
                let whole = r(
                    editor.max.x - 27.0,
                    editor.min.y + 51.0,
                    editor.max.x,
                    editor.min.y + 73.0,
                );
                if whole.contains(at) {
                    self.choose("View > Zoom > Zoom to Session", w, h);
                    return;
                }
                let tl = self.timeline();
                if let Some((hold, next)) = crate::lanes_look::pressed(
                    editor,
                    crate::rows::length(&self.tracks, &self.master.buses),
                    tl,
                    self.end,
                    at,
                ) {
                    self.mt_view = next;
                    self.view_drag = Some((hold, crate::lanes_look::total(editor, tl, self.end)));
                    return;
                }
            }
            if let Some(d) = self.dock.divider_at(w, h, at) {
                self.divider = Some(d);
                return;
            }
        }
        if self.levels_pressed(w, h, at) || self.header_light(w, h, at) {
            return;
        }
        if !layout(w, h).voice.contains(at) {
            self.chain_slot = None;
        }
        if self.files_pressed(w, h, at) {
            return;
        }
        let l = layout(w, h);
        if self.quick_pressed(w, h, at) {
            return;
        }
        if let Some(button) = files_tool_at(l.files, at) {
            self.press_files_tool(button, w, h);
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.favs_pressed(w, h, at) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if (27.0..51.0).contains(&at.y) && at.x >= w - 95.0 {
            use crate::skin::Choice;
            let all = [Choice::Light, Choice::System, Choice::Dark];
            self.pick_theme(all[(((at.x - w + 95.0) / 29.5) as usize).min(2)]);
            return;
        }
        match strip_hit(at) {
            Some(StripHit::Switch(wave)) => {
                self.open = None;
                self.choose(
                    match wave {
                        true => "View > Waveform Editor",
                        false => "View > Multitrack Editor",
                    },
                    w,
                    h,
                );
                return;
            }
            #[cfg(all(feature = "media", not(test)))]
            Some(StripHit::Tool(i)) if is_waveform(self.scene) && !(2..=5).contains(&i) => {
                match i {
                    0 => self.choose("View > Show Spectrum", w, h),
                    1 => self.choose("View > Show Pitch", w, h),
                    _ => self.pick_spectral_tool(i),
                }
                return;
            }
            Some(StripHit::Tool(i)) => {
                if tool_enabled(self.scene, i) && i >= 2 {
                    self.tool = i;
                }
                return;
            }
            None => {}
        }
        if matches!(self.scene, Scene::Multitrack | Scene::Mixer) {
            let l = layout(w, h);
            if at.y >= l.editor.min.y && at.y < l.editor.min.y + 24.0 {
                let dx = at.x - l.editor.min.x;
                if dx >= 0.0 && dx < l.editor.width() {
                    return;
                }
            }
        }
        if self.bar_pressed(w, h, at) {
            return;
        }
        if self.small_pressed(w, h, at)
            || self.beat_pressed(w, h, at)
            || self.corner_pressed(w, h, at)
            || self.dial_pressed(w, h, at)
        {
            return;
        }
        if self.scene == Scene::Mixer {
            self.mixer_pressed(w, h, at);
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.scene == Scene::Waveform
            && (self.side_pressed(w, h, at) || self.spectrum_pressed(w, h, at))
        {
            return;
        }
        if self.scene == Scene::Waveform {
            self.wave_pressed(w, h, at);
            return;
        }
        if self.scene != Scene::Multitrack {
            return;
        }
        if self.tool_pressed(w, h, at) || self.stretch_pressed(w, h, at) {
            return;
        }
        let l = layout(w, h);
        let zone = crate::multitrack::zone(
            l.editor,
            &self.tracks,
            &self.master.buses,
            self.timeline(),
            at,
        );
        use crate::multitrack::Zone;
        if !matches!(zone, Some((_, _, Zone::FadeIn | Zone::FadeOut)))
            && (self.chip_pressed(w, h, at) || self.line_pressed(w, h, at))
        {
            return;
        }
        if let Some((i, j, z)) = zone {
            if let Some(c) = self.tracks.get(i).and_then(|t| t.clips.get(j)) {
                if !c.locked {
                    let c = c.clone();
                    self.selected_track = Some(i);
                    if !self.chosen_clips().contains(&(i, j)) {
                        self.selected_clip = Some((i, j));
                    }
                    self.lane.before = Some(self.tracks.clone());
                    self.zone_drag = Some((i, j, c, z));
                    return;
                }
            }
        }
        let hit = crate::multitrack::hit(
            l.editor,
            &self.tracks,
            &self.master.buses,
            self.timeline(),
            at,
        );
        #[cfg(all(feature = "media", not(test)))]
        if self.midi_pressed(w, h, at, hit) || self.auto_pressed(w, h, at, hit) {
            return;
        }
        if self.row_pressed(w, h, at, hit) {
            return;
        }
        if hit != crate::multitrack::Hit::Nothing {
            self.selected_bus = None;
        }
        match hit {
            crate::multitrack::Hit::Header(i) => {
                self.selected_track = Some(i);
                self.selected_clip = None;
            }
            crate::multitrack::Hit::Lane(i) => {
                self.selected_track = Some(i);
                self.empty_pressed(w, h, at);
            }
            crate::multitrack::Hit::Clip(i, j) => {
                if self.slip_pressed((i, j)) {
                    return;
                }
                self.selected_track = Some(i);
                if self.pick_to((i, j)) || self.pick_clip((i, j)) {
                    return;
                }
                if self.tracks.get(i).is_some_and(|t| !t.clips[j].locked) {
                    self.hold_clips((i, j));
                }
            }
            // The header's buttons do their own work and leave the picked track alone.
            crate::multitrack::Hit::Button(i, k) => {
                self.press_toggle(i, k);
            }
            crate::multitrack::Hit::Ruler(_) if self.ruler_hand(w, h, at) => {}
            crate::multitrack::Hit::Ruler(t) => {
                // A marker's flag is picked up (a click on it goes to it).
                if let Some(id) = self.marker_flag_at(t) {
                    self.marker_drag = Some((self.master.markers.clone(), id.clone(), at.x, false));
                    self.picked_markers = vec![id];
                    return;
                }
                // A click or drag on the ruler moves the playhead, as on the web's ruler. A
                // drag on empty lane space with the Time Selection tool selects time.
                self.mt_selection = None;
                self.scrub_begin(t.max(0.0));
            }
            crate::multitrack::Hit::VideoBar(t) => self.video_bar_pressed(w, h, at, t),
            // A bus's lane, the Master's, or under the last track.
            _ if self.lane.press.is_some_and(|p| self.in_lanes(w, h, p.at)) => {
                self.empty_pressed(w, h, at);
            }
            _ => {}
        }
    }
}

/// The whole picture, for the demo session.
pub fn draw(ctx: &egui::Context, w: f32, h: f32, scene: Scene) {
    draw_view(ctx, w, h, &View::demo(scene));
}

/// The whole picture for `view`.
pub fn draw_view(ctx: &egui::Context, w: f32, h: f32, view: &View) {
    view.set_readouts();
    crate::skin::begin(view.theme, view.system_light);
    #[cfg(not(test))]
    crate::theme::text_weight(ctx, !crate::skin::is_light());
    crate::dock::set_now(&view.dock);
    let scene = view.scene;
    let l = layout(w, h);
    let painter = ctx.layer_painter(egui::LayerId::background());
    let p = P { p: &painter };

    crate::typing::begin(view.caret_now());

    // Gutter between everything.
    p.rect(r(0.0, 0.0, w, h), GUTTER);

    let menus = view.live_menus();
    menu_bar(&p, &l, w, &menus, view.alt || view.open.is_some());
    let strip_on = view.wave_view_lights();
    tool_strip(&p, &l, w, scene, view.tool, strip_on, view.theme.place());
    #[cfg(all(feature = "media", not(test)))]
    crate::favs::draw(&p, view, &menus, w);
    if l.files != crate::dock::HIDDEN {
        files_panel(
            &p,
            (l.files, view.file_columns(l.files)[1]),
            (
                view.session_list().len(),
                view.rows_before(),
                view.files_down(),
            ),
            scene == Scene::Waveform,
            if scene == Scene::Waveform {
                &view.wave.name
            } else if view.name.is_empty() {
                "Untitled Session"
            } else {
                &view.name
            },
            &view.files,
            &view.shown_files(),
            (view.files_query(), view.finding_files()),
            &view.picked_files(),
            if scene == Scene::Waveform {
                view.files
                    .iter()
                    .position(|f| std::sync::Arc::ptr_eq(&f.wave, &view.wave))
            } else {
                None
            },
            &view.auto,
        );
        view.draw_files(&p, l.files);
    }
    let stage = view.video_stage(l.video).unwrap_or(Rect::NOTHING);
    let video = video_draw(ctx, view, stage);
    let shown = |b: Rect| b != crate::dock::HIDDEN;
    // A panel made shorter than what it holds is cut off at its own edge.
    let boxed = |b: Rect| p.p.with_clip_rect(p.p.clip_rect().intersect(b));
    match scene {
        Scene::Empty => {
            editor_frame(&p, l.editor);
            crate::corner::draw(&p, l.editor, view);
        }
        Scene::Mixer => crate::mixer::draw(&p, l.editor, view),
        Scene::Multitrack => {
            editor_frame(&p, l.editor);
            crate::corner::draw(&p, l.editor, view);
            crate::multitrack::tracks(
                &p,
                l.editor,
                &view.tracks,
                &view.master.buses,
                view.selected_bus,
                &view.media,
                &view.synthetic,
                view.playhead,
                (view.selected_track, view.marked_row()),
                &view.chosen_clips(),
                &view.master.markers,
                view.mt_selection,
                (view.master.volume_db, view.listen_mono),
                view.timeline(),
                &view.board,
                &view.live_now(),
                view.lane_amp,
                &view.lanes,
                (&view.auto, f64::from(view.session_rate)),
                (view.corner.effects, view.choices.handles, view.in_3d()),
                &view.pcm,
                &view
                    .master
                    .tempo
                    .clone()
                    .unwrap_or_else(crate::midi_lane::usual_tempo),
            );
            view.draw_tools(&p, w, h, ctx.input(|i| i.pointer.hover_pos()));
            crate::tempo_rows::draw(&p, l.editor, view, view.timeline());
            crate::corner::draw_sends(&p, w, h, view);
            crate::head_fx::draw(&p, w, h, view);
            crate::row_press::draw_held(&p, l.editor, view);
            crate::lanes_look::draw(
                &p,
                l.editor,
                &view.tracks,
                &view.master.buses,
                view.timeline(),
                view.playhead,
                view.end,
            );
            p.text_right(
                l.editor.max.x - 10.0,
                l.editor.min.y + 37.0,
                &format!("{} kHz", f64::from(view.session_rate) / 1000.0),
                11.0,
                TEXT_FAINT,
            );
            let chosen = view.chosen_clips().len();
            if chosen > 1 {
                p.text_right(
                    l.editor.max.x - 60.0,
                    l.editor.min.y + 37.0,
                    &format!("{chosen} clips selected"),
                    11.0,
                    TEXT_DIM,
                );
            }
            if let Some(v) = &view.master.video {
                let name = v
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                crate::multitrack::video_bar(
                    &p,
                    l.editor,
                    view.timeline(),
                    v.offset as f32,
                    view.video_duration(),
                    &name,
                );
            }
        }
        Scene::Waveform => {
            let marks = view.wave_doc.as_ref().map(|d| d.cues()).unwrap_or_default();
            let mut about = view.about_file();
            #[cfg(all(feature = "media", not(test)))]
            let made = view.chain_wave.columns();
            #[cfg(all(feature = "media", not(test)))]
            let chained = |at: f64, spp: f64, side: usize| made.and_then(|m| m.at(at, spp, side));
            #[cfg(all(feature = "media", not(test)))]
            if made.is_some() {
                about.chained = Some(&chained);
            }
            #[cfg(not(all(feature = "media", not(test))))]
            {
                about.chained = None;
            }
            let samples = view.exact_samples(l.editor);
            about.samples = samples.as_deref();
            crate::waveform::editor(
                &p,
                l.editor,
                &view.wave,
                &view.wave_view(),
                &marks,
                view.wave_amp,
                &about,
            );
            #[cfg(all(feature = "media", not(test)))]
            crate::spectrum::draw(ctx, &p, w, h, view);
        }
    }
    if scene != Scene::Mixer {
        view.draw_inline(&p);
        view.draw_start(&p, l.editor, ctx.input(|i| i.pointer.hover_pos()));
        crate::transport_bar::draw(&p, l.editor, view);
    }
    if shown(l.levels) {
        crate::levels_panel::draw(
            &P {
                p: &boxed(l.levels),
            },
            l.levels,
            view,
        );
    }
    crate::small_panels::draw(&p, w, h, view);
    let bars = view.files_bar(l.files);
    view.draw_bars(&p, &bars);
    if let (Some(v), Some(stage)) = (&video, view.video_stage(l.video)) {
        if l.video != crate::dock::HIDDEN {
            video_in_tab(&P { p: &boxed(l.video) }, stage, v);
        }
    }
    crate::panel_tabs::draw(&p, w, h, view);
    view.draw_session_tabs(&p, l.editor);
    crate::small_panels::draw_list(&p, h, view);
    crate::status_bar::draw(&p, l.status, view);
    #[cfg(all(feature = "media", not(test)))]
    if view.fx.is_some() {
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        crate::fx_window::draw(&p, w, h, view, pointer);
        if view
            .small
            .list
            .as_ref()
            .is_some_and(|l| l.0 == crate::fx_window::ID)
        {
            crate::small_panels::draw_list(&p, h, view);
        }
    }
    if let Some(key) = &view.dialog {
        if let Some((d, pane)) = view.dialog_shown(w, h) {
            let live = crate::dialogs::live(key, &d, &view.dialog_texts);
            crate::dialogs::draw(
                &p,
                &live,
                pane.as_ref(),
                &view.dialog_fields,
                &view.dialog_texts,
                view.text_focus,
            );
            for b in view.settings_dimmed(key, &d) {
                p.p.rect_filled(b, 0.0, SURFACE_1.gamma_multiply(0.55));
            }
            #[cfg(all(feature = "media", not(test)))]
            {
                crate::live_pages::draw(&p, w, h, view);
                if view
                    .small
                    .list
                    .as_ref()
                    .is_some_and(|l| l.0 == crate::live_pages::ID)
                {
                    crate::small_panels::draw_list(&p, h, view);
                }
            }
            if let Some((_, b, opts, cur)) = &view.select_open {
                crate::dialogs::draw_list(&p, *b, opts, *cur, h);
            }
        }
    }
    #[cfg(all(feature = "media", not(test)))]
    view.draw_reading_box(&p);
    #[cfg(all(feature = "media", not(test)))]
    if view.modal.is_some() {
        crate::modal::draw(&p, w, h, view);
        crate::small_panels::draw_list(&p, h, view);
    }
    #[cfg(all(feature = "media", not(test)))]
    view.draw_notice(&p, w, h);
    if view.in_program {
        draw_back_button(&p, l.status);
    }
    if let Some(b) = view.reach_ring(w, h) {
        // Dark, then light, so it shows on anything.
        let b = b.expand(2.0);
        let edge = egui::StrokeKind::Outside;
        p.p.rect_stroke(b, 3.0, egui::Stroke::new(3.0, GUTTER), edge);
        p.p.rect_stroke(b, 3.0, egui::Stroke::new(2.0, ACCENT), edge);
    }
    view.draw_drop_places(&p, w, h);
    view.draw_files_drag(&p, w, h);
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    view.draw_line_tip(p.p, pointer);
    if let (Some(text), Some(at)) = (&view.lane.tip, pointer) {
        crate::lane_tools::tip(p.p, at, text);
    }
    if let Some(c) = &view.context {
        crate::context::draw(&p, c, w, h);
    }
    if let Some(open) = &view.open {
        crate::menus::draw(&p, &view.live_menus(), open);
    }
    view.draw_hint(&p, w, h, pointer);
    crate::skin::finish(ctx, view.theme, view.system_light);
}

/// The workspace picker in the menu bar.
pub fn workspace_box(w: f32) -> Rect {
    r(w - 130.0, 2.0, w - 10.0, 21.0)
}

fn menu_bar(p: &P, l: &Layout, w: f32, menus: &[crate::menus::Menu], letters: bool) {
    p.rect(l.menu, SURFACE_2);
    p.hline(23.0, 0.0, w, BORDER);
    // The same places the click areas and the lit label of an open menu use, so a name does not
    // move when its menu opens.
    for m in menus {
        crate::menus::bar_name(p, m, letters);
    }
    // The workspace picker at the right end.
    let sel = workspace_box(w);
    if crate::lang::is_on() {
        p.text_right(
            sel.min.x - 7.0,
            12.0,
            "Workspace",
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
    } else {
        p.text(w - 197.0, 12.0, "Workspace", FONT_SIZE_SMALL, TEXT_DIM);
    }
    p.rect(sel, SURFACE_1);
    p.outline(sel, BORDER);
    let name = crate::dock::now(|d| match d.workspace.strip_prefix("user:") {
        Some(name) => name.to_string(),
        None => crate::docking::preset_by_id(&d.workspace)
            .map_or_else(|| "Default".to_string(), |p| p.name.clone()),
    });
    p.text(sel.min.x + 4.0, 11.5, &name, FONT_SIZE_SMALL, TEXT);
    p.chevron(sel.max.x - 8.0, 11.5, TEXT);
}

/// The centres of the tool buttons along the strip: Spectrum and Pitch views, the four tools, the
/// four spectral tools. Measured from the web interface's picture.
pub(crate) const TOOL_CENTRES: [f32; 10] = [
    224.0, 254.0, 299.0, 329.0, 359.0, 389.0, 428.0, 458.0, 489.0, 518.0,
];

/// Whether the Waveform editor (and not the Multitrack editor) is shown in this scene.
pub(crate) fn is_waveform(scene: Scene) -> bool {
    scene == Scene::Waveform
}

/// Which of the ten tool buttons are on, in a scene. Index 0 and 1 are the Spectrum and Pitch views,
/// 2 to 5 the four tools (move, razor, slip, time selection) and 6 to 9 the spectral tools.
pub(crate) fn tool_enabled(scene: Scene, i: usize) -> bool {
    if is_waveform(scene) {
        !(2..=4).contains(&i)
    } else {
        (2..=5).contains(&i)
    }
}

/// The tool that is chosen when a scene is entered.
pub fn default_tool(scene: Scene) -> usize {
    if is_waveform(scene) {
        5
    } else {
        2
    }
}

/// What a click on the strip hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripHit {
    /// The Waveform (true) or Multitrack (false) half of the editor switch.
    Switch(bool),
    /// A tool button, by index.
    Tool(usize),
}

/// The Files toolbar button under `at`: 0 to 4 from the left.
pub fn files_tool_at(files: Rect, at: Pos2) -> Option<usize> {
    let x = at.x - (files.min.x + 4.0);
    let y = at.y - files.min.y;
    ((26.0..50.0).contains(&y) && (0.0..120.0).contains(&x)).then_some((x / 24.0) as usize)
}

/// What is under `at` on the tool strip, if anything.
pub(crate) fn strip_hit(at: Pos2) -> Option<StripHit> {
    if !(27.0..51.0).contains(&at.y) {
        return None;
    }
    if (8.0..192.0).contains(&at.x) {
        return Some(StripHit::Switch(at.x < 100.0));
    }
    TOOL_CENTRES
        .iter()
        .position(|c| (at.x - c).abs() <= 13.0)
        .map(StripHit::Tool)
}

fn tool_strip(
    p: &P,
    l: &Layout,
    w: f32,
    scene: Scene,
    tool: usize,
    shown: [bool; 2],
    theme: Option<usize>,
) {
    p.rect(l.tools, SURFACE_1);
    p.hline(53.0, 0.0, w, BORDER);
    // The editor switch: two halves in a rounded frame; the shown one is lit and underlined.
    let wave = is_waveform(scene);
    let frame = r(8.0, 27.0, 192.0, 51.0);
    let left = r(9.0, 28.0, 100.0, 50.0);
    let right = r(101.0, 28.0, 191.0, 50.0);
    p.rect(left, if wave { SURFACE_3 } else { SURFACE_2 });
    p.rect(right, if wave { SURFACE_2 } else { SURFACE_3 });
    p.outline_round(frame, BORDER_STRONG, 3.0);
    p.vline(100.0, 28.0, 50.0, BORDER_STRONG);
    let bar = if wave {
        r(12.0, 48.0, 100.0, 50.0)
    } else {
        r(101.0, 48.0, 189.0, 50.0)
    };
    p.rect(bar, ACCENT);
    crate::icons::draw(
        p,
        "tool0",
        26.0,
        39.0,
        16.0,
        if wave { TEXT } else { TEXT_DIM },
    );
    crate::icons::draw(
        p,
        "tool1",
        118.0,
        39.0,
        16.0,
        if wave { TEXT_DIM } else { TEXT },
    );
    p.text_center(
        65.0,
        39.0,
        "Waveform",
        FONT_SIZE_SMALL,
        if wave { TEXT } else { TEXT_DIM },
    );
    p.text_center(
        159.0,
        39.0,
        "Multitrack",
        FONT_SIZE_SMALL,
        if wave { TEXT_DIM } else { TEXT },
    );
    // The dividers between the groups.
    for x in [202.0, 276.0, 409.0] {
        p.vline(x, 31.0, 48.0, BORDER);
    }
    for (i, cx) in TOOL_CENTRES.iter().enumerate() {
        let on = tool_enabled(scene, i);
        let chosen = on && ((i >= 2 && i == tool) || (i < 2 && shown[i]));
        let b = r(cx - 13.0, 27.0, cx + 13.0, 51.0);
        if chosen {
            p.rect(b, Color32::from_rgb(0x2c, 0x3f, 0x51));
            p.outline_round(b, ACCENT, 3.0);
        }
        let colour = if chosen {
            TEXT
        } else if on {
            TEXT_DIM
        } else {
            Color32::from_rgb(0x4e, 0x4e, 0x55)
        };
        crate::icons::draw(p, &format!("tool{}", i + 2), *cx, 39.0, 14.5, colour);
    }
    // The theme switch at the right end: three boxes, the chosen one lit.
    for (i, x) in [w - 95.0, w - 66.0, w - 36.0].iter().enumerate() {
        let b = r(*x, 27.0, *x + 27.0, 51.0);
        if theme == Some(i) {
            p.rect(b, SURFACE_3);
            p.outline(b, ACCENT);
        } else {
            p.outline(b, SURFACE_1);
        }
        crate::icons::draw(
            p,
            &format!("tool{}", i + 12),
            b.center().x,
            b.center().y,
            16.0,
            if theme == Some(i) { ACCENT } else { TEXT_DIM },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn files_panel(
    p: &P,
    (rect, split): (Rect, f32),
    (sessions, before, down): (usize, usize, f32),
    wave: bool,
    name: &str,
    files: &[FileRow],
    shown: &[usize],
    (query, typing): (&str, bool),
    selected: &[usize],
    open_row: Option<usize>,
    look: &crate::auto_rows::Look,
) {
    p.rect(rect, SURFACE_1);
    tab_strip(p, rect, &["Files"], false);
    let x0 = rect.min.x;
    let x1 = rect.max.x;
    // The toolbar row.
    p.rect(r(x0, rect.min.y + 24.0, x1, rect.min.y + 50.0), SURFACE_1);
    let search = r(x0 + 128.0, rect.min.y + 29.0, x1 - 4.0, rect.min.y + 47.0);
    p.rect(search, SURFACE_0);
    p.outline(search, if typing { ACCENT } else { BORDER });
    let (words, ink) = if query.is_empty() && !typing {
        ("Search", TEXT_FAINT)
    } else {
        (query, TEXT)
    };
    let x = search.min.x + 6.0;
    if typing {
        let font = egui::FontId::proportional(FONT_SIZE_SMALL);
        crate::typing::line(p, search, x, search.center().y, words, font, TEXT);
    } else {
        p.text(x, search.center().y, words, FONT_SIZE_SMALL, ink);
    }
    // New session, new audio file, import files, import folder, remove.
    for k in 0..5 {
        let ink = if k < 4 { TEXT_DIM } else { TEXT_FAINT };
        let cx = x0 + 16.0 + k as f32 * 24.0;
        crate::icons::draw(p, &format!("files{k}"), cx, rect.min.y + 38.0, 14.0, ink);
    }
    // The headings are drawn by the list (`files_list.rs`).
    let hy = rect.min.y + 50.0;
    p.hline(hy, x0, x1, BORDER);
    p.hline(hy + 21.0, x0, x1, BORDER);
    // The empty message, until a file has been added.
    if files.is_empty() {
        let hint = hy + 48.0 + 20.0 * before.max(1) as f32;
        let words = format!(
            "Drag audio files or folders here from {}, or use Import.",
            crate::drive_panel::BROWSER
        );
        let x = ((x0 + x1) / 2.0).round();
        for (n, line) in crate::form::wrap(&words, FONT_SIZE, false, x1 - x0 - 24.0)
            .iter()
            .enumerate()
        {
            p.text_center(x, hint + 18.0 * n as f32, line, FONT_SIZE, TEXT_FAINT);
        }
    }
    if sessions == 0 && wave && open_row.is_none() {
        crate::panels::files_wave_row(p, rect, name);
    }
    for (row, i) in shown.iter().copied().enumerate() {
        let of = files[i].stream.as_ref().map(|s| &s.path);
        let under = files.iter().any(|f| of.is_some() && f.path.as_ref() == of);
        crate::panels::files_list_row(
            p,
            (rect, split),
            72.0 + (before + row) as f32 * 20.0 - down,
            &files[i],
            selected.contains(&i),
            open_row == Some(i),
            (
                files[i]
                    .wave
                    .is_stand_in()
                    .then(|| (look.share_of(&files[i].wave) * 100.0) as u32),
                under,
            ),
        );
    }
    // The preview strip (`files_list.rs`) and the count at the bottom.
    p.hline(rect.max.y - 45.0, x0, x1, BORDER);
    p.hline(rect.max.y - 20.0, x0, x1, BORDER);
    p.text(
        x0 + 6.0,
        rect.max.y - 10.0,
        &match files.iter().filter(|f| f.stream.is_none()).count() {
            1 => "1 file".to_string(),
            n => format!("{n} files"),
        },
        FONT_SIZE_SMALL,
        TEXT_FAINT,
    );
}

/// What the Video tab shows: the picture (as a texture the painter can draw) and some lines.
pub(crate) struct VideoDraw {
    pub picture: Option<(egui::TextureId, [usize; 2])>,
    /// Drawn over the picture.
    pub timecode: Option<String>,
}

/// The Video tab's content for `view`, when the tab is on.
#[allow(unused_variables)]
pub(crate) fn video_draw(ctx: &egui::Context, view: &View, _stage: Rect) -> Option<VideoDraw> {
    if !view.dock.is_front("video") && !view.video_large {
        return None;
    }
    if !view.prefs.video_picture {
        return None;
    }
    #[cfg(all(feature = "video", not(test)))]
    {
        let player = view.video.as_ref()?;
        // A picture as wide as it is shown, inside the box with its shape kept.
        let i = &player.info;
        let shape = i.width.max(1) as f32 / i.height.max(1) as f32;
        let fits = |s: egui::Vec2| s.x.min(s.y * shape).max(16.0);
        // Made once, for the larger of the two places it is shown.
        let mut wide = fits(_stage.size() * ctx.pixels_per_point());
        if view.video_large {
            wide = wide.max(fits(view.video_room.get()));
        }
        // It is sharp again as soon as nothing plays.
        let share = match view.playing {
            true => view.video_sharp.get().share,
            false => 1.0,
        };
        player.set_width(wide * share);
        let card_wide = wide.round() as u32;
        let _ = card_wide;
        if !view.playing {
            player.sharpen();
        }
        // A newer picture goes into the texture.
        if let Some((n, f)) = player.take_frame(view.video_serial.get()) {
            let began = std::time::Instant::now();
            let card = f.planes.is_some();
            #[cfg_attr(not(feature = "window"), allow(unused_mut))]
            let mut size = [f.width, f.height];
            if let Some(p) = f.planes {
                #[cfg(feature = "window")]
                if let Some((_, [w, h])) = crate::video_gpu::show(Some(p), card_wide) {
                    size = [w as u32, h as u32];
                }
                #[cfg(not(feature = "window"))]
                drop(p);
                *view.video_texture.borrow_mut() = None;
            } else {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [f.width as usize, f.height as usize],
                    &f.rgba,
                );
                let mut tex = view.video_texture.borrow_mut();
                match tex.as_mut() {
                    Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        *tex = Some(ctx.load_texture("video", image, egui::TextureOptions::LINEAR));
                    }
                }
            }
            view.video_serial.set(n);
            let paint = began.elapsed().as_secs_f64() * 1000.0;
            let fps = player.info.fps;
            // The card makes it as sharp as it is shown, at no cost worth measuring.
            if view.playing && !card {
                let mut sharp = view.video_sharp.get();
                let budget = if fps > 0.0 { 1000.0 / fps } else { 40.0 };
                sharp.record(player.last_ms() + paint, budget);
                view.video_sharp.set(sharp);
            }
            view.video_timing.set(Some(crate::video::Timing {
                get_ms: player.last_ms(),
                paint_ms: paint,
                took_ms: player.since_asked_ms(),
                budget_ms: if fps > 0.0 { 1000.0 / fps } else { 40.0 },
                width: size[0],
                height: size[1],
            }));
            if let Some(line) = view.video_window.borrow_mut().shown(
                std::time::Instant::now(),
                player.last_ms(),
                paint,
                f64::from(view.playhead),
            ) {
                let view_size = if view.video_large { "window" } else { "panel" };
                let how = if card { "-card" } else { "" };
                altered_os_video::log_page(&[format!("{line}{how}  view={view_size}")]);
            }
        }
        let i = &player.info;
        let offset = match &view.master.video {
            Some(m) if view.scene == Scene::Multitrack => m.offset,
            _ => 0.0,
        };
        let now = f64::from(view.playhead);
        let waiting = crate::videoops::waiting(now, offset, i.duration);
        let timecode = Some(
            crate::videoops::video_time(now, offset, i.duration).map_or_else(
                || "--:--:--:--".into(),
                |t| crate::videoops::timecode(t, i.fps),
            ),
        );
        // Outside the video there is black, not a stale picture.
        let picture = view
            .video_texture
            .borrow()
            .as_ref()
            .filter(|_| waiting.is_none())
            .map(|t| (t.id(), t.resolution()));
        #[cfg(feature = "window")]
        let picture = match view.video_texture.borrow().is_none() && waiting.is_none() {
            true => crate::video_gpu::show(None, card_wide),
            false => picture,
        };
        Some(VideoDraw { picture, timecode })
    }
    #[cfg(not(all(feature = "video", not(test))))]
    None
}

/// The picture as large as fits `rect`, on black, keeping its shape.
pub(crate) fn large_video(p: &P, rect: Rect, picture: Option<(egui::TextureId, [usize; 2])>) {
    p.rect(rect, egui::Color32::BLACK);
    let Some((id, [w, h])) = picture else {
        return;
    };
    let scale = (rect.width() / w.max(1) as f32).min(rect.height() / h.max(1) as f32);
    let at = Rect::from_center_size(rect.center(), egui::vec2(w as f32, h as f32) * scale);
    p.p.image(id, at, r(0.0, 0.0, 1.0, 1.0), egui::Color32::WHITE);
}

/// The picture in the Video tab's box, with the time in it over a corner.
fn video_in_tab(p: &P, stage: Rect, v: &VideoDraw) {
    large_video(p, stage, v.picture);
    if let Some(tc) = &v.timecode {
        let wide = p.width(tc, FONT_SIZE_SMALL) + 10.0;
        let b = r(
            stage.min.x + 6.0,
            stage.max.y - 23.0,
            stage.min.x + 6.0 + wide,
            stage.max.y - 6.0,
        );
        p.p.rect_filled(b, 2.0, egui::Color32::from_black_alpha(160));
        p.text(
            b.min.x + 5.0,
            b.center().y,
            tc,
            FONT_SIZE_SMALL,
            egui::Color32::WHITE,
        );
    }
}

pub(crate) fn editor_frame(p: &P, rect: Rect) {
    let (x0, x1) = (rect.min.x, rect.max.x);
    p.rect(rect, SURFACE_1);
    tab_strip(p, rect, &["Editor - Untitled Session", "Mixer"], true);
    // The add-track row.
    let ay = rect.min.y + 24.0;
    p.rect(r(x0, ay, x1, ay + 26.0), SURFACE_1);
    let mut x = x0 + 11.0;
    for t in ["+ Mono", "+ Stereo", "+ MIDI", "+ Bus"] {
        x += p.width(t, FONT_SIZE_SMALL) + 12.0;
        p.text(
            x - p.width(t, FONT_SIZE_SMALL) - 12.0 + 0.0,
            ay + 13.0,
            t,
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
    }
    p.hline(rect.min.y + 50.0, x0, x1, BORDER);
    // The overview strip.
    p.rect(r(x0, rect.min.y + 51.0, x1, rect.min.y + 73.0), SURFACE_0);
    let view = r(x0 + 2.0, rect.min.y + 53.0, x0 + 300.0, rect.min.y + 70.0);
    p.outline(view, BORDER_STRONG);
    p.hline(rect.min.y + 73.0, x0, x1, BORDER);
    // The ruler row.
    let ry = rect.min.y + 74.0;
    p.rect(r(x0, ry, x1, ry + 21.0), SURFACE_2);
    let header_w = crate::multitrack::header_w();
    for i in 0..9 {
        let x = x0 + header_w + i as f32 * 93.8;
        p.vline(x, ry + 8.0, ry + 21.0, BORDER_STRONG);
        p.text(
            x + 3.0,
            ry + 8.0,
            &format!("0:{:02}", i * 2),
            11.0,
            TEXT_DIM,
        );
        for k in 1..5 {
            p.vline(x + k as f32 * 18.76, ry + 15.0, ry + 21.0, BORDER);
        }
    }
    p.hline(ry + 21.0, x0, x1, BORDER);
    // The lanes area with its header column darker.
    let ly = ry + 22.0;
    let lb = rect.max.y - 32.0;
    p.rect(r(x0, ly, x1, lb), SURFACE_0);
    p.rect(r(x0, ly, x0 + header_w, lb), hex_dark());
    // The playhead.
    p.vline(x0 + header_w, ry + 8.0, lb, PLAYHEAD);
    // The scroll bar on the right.
    p.vline(x1 - 14.0, ly, lb, BORDER);
    p.rect(
        r(x1 - 13.0, ly + 3.0, x1 - 1.0, lb - 3.0),
        Color32::from_rgb(0x35, 0x35, 0x39),
    );
    p.vline(
        x1 - 13.0,
        ly + 3.0,
        lb - 3.0,
        Color32::from_rgb(0xb4, 0xb4, 0xbc),
    );
    p.vline(
        x1 - 1.0,
        ly + 3.0,
        lb - 3.0,
        Color32::from_rgb(0xb4, 0xb4, 0xbc),
    );
    p.hline(lb, x0, x1, BORDER);
}

/// The transport buttons that do something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Stop,
    Play,
    ToStart,
    Rewind,
    Forward,
    ToEnd,
    Record,
    Loop,
}

fn hex_dark() -> Color32 {
    Color32::from_rgb(0x14, 0x14, 0x17)
}

/// Keys the Waveform editor answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveKey {
    ZoomIn,
    ZoomOut,
    Left,
    Right,
    Start,
    End,
}

/// Whether the text is a menu choice that nothing ran behind (as opposed to a message).
pub(crate) fn is_menu_path(text: &str) -> bool {
    [
        "File",
        "Edit",
        "Multitrack",
        "Clip",
        "Effects",
        "Analysis",
        "Favorites",
        "View",
        "Window",
        "Help",
    ]
    .iter()
    .any(|m| text.starts_with(&format!("{m} > ")))
}

/// The way back to the usual interface, at the right end of the bottom line. It is over any dialog,
/// so nothing that goes wrong here can shut someone in.
pub fn back_button(status: Rect) -> Rect {
    let mid = status.center().y;
    r(
        status.max.x - 172.0,
        mid - 10.0,
        status.max.x - 4.0,
        mid + 10.0,
    )
}

fn draw_back_button(p: &P, status: Rect) {
    let b = back_button(status);
    p.rect(b, SURFACE_3);
    p.outline_round(b, ACCENT, 3.0);
    let c = b.center();
    p.text_center(c.x, c.y, "Back to the Normal View", FONT_SIZE_SMALL, TEXT);
}

#[allow(dead_code)]
fn unused(_: Pos2) -> egui::Vec2 {
    vec2(0.0, 0.0)
}

/// A time in the chosen format, like the web page's time readouts.
pub(crate) fn clock(seconds: f32) -> String {
    crate::choices::readout(f64::from(seconds.max(0.0)))
}

/// "Marker 3", or the next number no other marker in the file has.
fn next_mark_name(cues: &[crate::waveedit::Mark], base: &str) -> String {
    let mut n = cues.len() + 1;
    loop {
        let name = format!("{base} {n}");
        if !cues.iter().any(|c| c.2 == name) {
            break name;
        }
        n += 1;
    }
}
