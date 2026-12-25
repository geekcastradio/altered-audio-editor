// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The default workspace with an empty session, drawn at a given window size: menu bar, tool
//! strip, the panels of the Default layout with their tab strips, the Multitrack editor's
//! ruler, lanes and transport, the Levels and Time Info panels, and the status line. The
//! geometry is measured from the web interface's picture at 1600 x 900 and scaled in the
//! panels that stretch (see `layout`).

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

    pub(crate) fn strong(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        self.p.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            s,
            FontId::new(size, semibold()),
            c,
        );
    }

    pub(crate) fn text_right(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        self.p.text(
            pos2(x, y),
            Align2::RIGHT_CENTER,
            s,
            FontId::proportional(size),
            c,
        );
    }

    pub(crate) fn text_center(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        self.p.text(
            pos2(x, y),
            Align2::CENTER_CENTER,
            s,
            FontId::proportional(size),
            c,
        );
    }

    pub(crate) fn width(&self, s: &str, size: f32) -> f32 {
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
        let s = Stroke::new(1.3, c);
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
            x + w + if active { 24.0 } else { 9.0 },
            rect.min.y + 24.0,
        ));
        let c = if active && focused { TEXT } else { TEXT_DIM };
        p.text(x, rect.min.y + 12.0, t, FONT_SIZE, c);
        if active {
            // The menu dots sit just after the title.
            p.dots(x + w + 10.0, rect.min.y + 12.0, TEXT_DIM);
            p.rect(
                r(x - 1.0, rect.min.y + 22.0, x + w + 14.0, rect.min.y + 24.0),
                if focused { ACCENT } else { BORDER_STRONG },
            );
            first_end = x + w + 24.0;
        }
        x += w + if active { 28.0 } else { 14.0 };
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
}

/// The file types the Format list of the export dialogs offers, in its order.
pub const EXPORT_EXTS: [&str; 7] = ["wav", "flac", "mp3", "m4a", "aiff", "caf", "aac"];

/// A file to write: the edited audio of the open file, or the session's mix.
#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub path: std::path::PathBuf,
    pub what: ExportWhat,
    pub rate: u32,
    /// Markers to keep inside a WAV file.
    pub cues: Vec<crate::waveedit::Mark>,
}

/// A session file to write: the window's tracks and the audio of what it made.
#[derive(Clone, Debug)]
pub struct SaveRequest {
    pub master: crate::multitrack::Master,
    pub original: std::path::PathBuf,
    pub target: std::path::PathBuf,
    pub tracks: Vec<crate::multitrack::DemoTrack>,
    pub added: Vec<(usize, crate::audio::MediaSrc)>,
    pub rate: u32,
    /// Older copies to keep of the file this replaces.
    pub keep: u32,
}

/// A press that may become a drag of the Multitrack time selection.
#[derive(Clone, Copy, Debug)]
struct RangeDrag {
    anchor: f32,
    start_x: f32,
    moved: bool,
    playhead: f32,
}

/// A text the window is to save where the person says (the chapter list).
#[derive(Clone, Debug)]
pub struct SaveText {
    pub name: String,
    pub ext: &'static str,
    pub filter: &'static str,
    pub content: String,
}

/// What a press in the Voice Chain panel landed on, apart from the slot rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelHit {
    Presets,
    SavePreset,
    DeletePreset,
    Input,
    Output,
    Mix,
}

/// The part of a Voice Chain slot row a press landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotPart {
    Number,
    Name,
    Arrow,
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
pub(crate) fn plain_clip(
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
    /// The audio files added to the Files panel, and the one selected there.
    pub files: Vec<FileRow>,
    pub selected_file: Option<usize>,
    /// The edits made in the window, with their undo.
    pub history: crate::undo_history::History<crate::edits::Edit>,
    /// The Voice Chain of an open file that has no row of its own in Files.
    pub wave_chain: (Vec<crate::multitrack::Slot>, crate::multitrack::Levels),
    /// The first slot the Voice Chain panel shows.
    pub chain_first: usize,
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
    /// Hear the mix folded to mono, or one side only (0 left, 1 right). Listening only: files and
    /// exports are not changed.
    pub listen_mono: bool,
    pub listen_side: Option<usize>,
    /// The bus whose row is selected.
    pub selected_bus: Option<usize>,
    pub(crate) edge_drag: Option<crate::row_press::EdgeDrag>,
    /// How fast the session plays, in percent, and whether Settings lets it change.
    pub speed: u32,
    pub speed_allowed: bool,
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
    /// What Loudness Match was last set to.
    #[cfg(all(feature = "media", not(test)))]
    pub match_choices: crate::modal_match::Choices,
    /// The files and tags of the Metadata panel.
    pub meta: crate::metadata_panel::Meta,
    /// Clips selected besides `selected_clip`, and the clip they were selected with: another
    /// selection leaves them behind.
    pub also: Option<crate::picked::Also>,
    /// Ctrl is held: a press on a clip adds it to the selection.
    pub ctrl: bool,
    /// A clip being dragged: track, clip, the start it began at, and where in the clip it was taken.
    pub clip_drag: Option<(usize, usize, f32, f32)>,
    /// The time selection of the Multitrack editor, in seconds (start, end).
    pub mt_selection: Option<(f32, f32)>,
    /// The video bar's grip being dragged: the video as it was and where the pointer went down.
    video_drag: Option<(crate::multitrack::SessionVideo, f32)>,
    /// Stop puts the playhead back where playing began (Multitrack editor), as saved in Settings.
    pub return_on_stop: bool,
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
    /// What was answered Don't Save while leaving.
    pub skipped: Vec<crate::histories::Unsaved>,
    pub want_exit: bool,
    pub want_minimize: bool,
    /// A Help page to open in the browser.
    pub want_page: Option<&'static str>,
    /// Save As was chosen: the window asks where.
    pub want_save_as: bool,
    /// Frames File > Save Selection As is to write; None saves the whole file.
    save_range: Option<(u64, u64)>,
    /// Where Save writes, once a place has been picked.
    pub save_to: Option<std::path::PathBuf>,
    /// How many older copies Save keeps in the Backups folder (0 keeps none).
    pub keep_copies: u32,
    /// The session was made here and has no place of its own yet.
    pub unsaved_new: bool,
    /// A session just made, for the window to load: its file, and whether it has no place of its
    /// own yet.
    pub want_session: Option<(std::path::PathBuf, bool)>,
    /// The Open Recent list.
    pub recent: Vec<String>,
    /// The last Effects command chosen, for Repeat Last Command.
    pub last_effect: Option<String>,
    /// An audio file picked from Open Recent, for the window to open.
    pub want_recent: Option<std::path::PathBuf>,
    /// A session waiting for the answer about unsaved changes.
    pub pending_open: Option<(std::path::PathBuf, bool)>,
    /// The next session may take the open one's place without asking again.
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
    pub point_picked: Option<crate::line_edit::Picked>,
    /// The open session's sample rate.
    pub session_rate: u32,
    /// The tracks as they were when a clip was picked up.
    pub(crate) drag_before: Option<Vec<crate::multitrack::DemoTrack>>,
    /// The track and place the clip was picked up from.
    drag_home: Option<(usize, usize)>,
    /// The last menu command chosen that nothing here answers yet.
    pub missing: Option<String>,
    /// A clip's edge or fade handle being dragged: track, clip, the clip as it was, and which.
    pub(crate) zone_drag: Option<(
        usize,
        usize,
        crate::multitrack::DemoClip,
        crate::multitrack::Zone,
    )>,
    /// The open mixdown dialog is for the selected clip only.
    export_clip_only: bool,
    /// The part of the session the open mixdown dialog writes, in seconds; all of it without one.
    export_range: Option<(f32, f32)>,
    /// The Multitrack lanes' scroll and zoom.
    pub mt_view: crate::timeline::Timeline,
    /// A time selection being dragged out: where it started, where the pointer went down and
    /// where the playhead was (put back when the press turns into a drag).
    range_drag: Option<RangeDrag>,
    /// The playhead being dragged along a ruler.
    pub(crate) scrub: Option<crate::scrub::Scrub>,
    /// "Play audio while scrubbing" in the saved settings.
    pub scrub_audio: bool,
    /// The Settings pages' changes, until OK or Cancel.
    pub settings_draft: Option<serde_json::Value>,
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
    pub(crate) monitor_note: Option<String>,
    /// Lists the machine's devices, when this build has sound, and what it last found.
    pub list_devices: Option<fn() -> crate::sound::Devices>,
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
    pub marker_query: String,
    /// The video is shown large over the editor (a press on its picture switches).
    pub video_large: bool,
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
    marker_search: bool,
    /// A marker's name being typed: its id, the text and whether the first key replaces it.
    marker_edit: Option<(String, String, bool)>,
    /// A marker flag being dragged on the ruler: the list as it was, the marker and the pointer's
    /// press, and whether it has moved.
    marker_drag: Option<(Vec<crate::multitrack::DemoMarker>, String, f32, bool)>,
    pub(crate) marker_serial: usize,
    /// The slot picked in the Voice Chain panel (for Delete), and the chain slot whose settings
    /// dialog is open: its track, its place (None for a new one) and the effect.
    pub chain_slot: Option<usize>,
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
    /// A gain box in the Voice Chain panel being typed into: (true for Input, the text, whether the
    /// first key replaces the old text).
    pub level_edit: Option<(bool, String, bool)>,
    pub chain_edit: Option<(usize, Option<usize>, String)>,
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
    /// The QuickPass panel.
    pub quickpass: crate::quickpass::Panel,
    pub batch: crate::batch::Panel,
    pub libs: crate::libs::Panel,
    /// What the Levels panel shows.
    pub board: crate::meters::Board,
    /// Takes being recorded, as they look so far, by track number (or "wave").
    pub live_takes: std::collections::BTreeMap<String, crate::meters::LiveWave>,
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
    /// A file the window has been asked to write (File > Save Audio As), taken by the window program.
    pub export: Option<ExportRequest>,
    /// A Publish Package waiting for the window to make it.
    #[cfg(all(feature = "media", not(test)))]
    pub publish: Option<crate::package::PublishRequest>,
    /// A package waiting for the answer to "Replace the episode?".
    #[cfg(all(feature = "media", not(test)))]
    pub pending_publish: Option<crate::package::PublishRequest>,
    /// Scan loudness in the Publish Package dialog: the window measures the mix and says how loud.
    #[cfg(all(feature = "media", not(test)))]
    pub scan_loudness: Option<(
        Vec<crate::sound::Source>,
        u32,
        Option<crate::package::Level>,
    )>,
    /// The Browse button of the Publish Package dialog was pressed: the window picks a folder.
    pub want_folder: bool,
    /// File > Export > Track Stems: the window picks a folder and writes them.
    pub want_stems: bool,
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
    /// The right-click menu that is open, if any.
    pub context: Option<crate::context::OpenContext>,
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
            looks: Default::default(),
            wave_chain: Default::default(),
            chain_first: 0,
            zoom: None,
            selection: None,
            anchor: None,
            files: Vec::new(),
            selected_file: None,
            history: crate::undo_history::History::new(None, None, None),
            dial_drag: None,
            dial_asked: None,
            drive: Default::default(),
            mixer: Default::default(),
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
            speed: 100,
            speed_allowed: false,
            shortcuts: Default::default(),
            perf: Default::default(),
            errors: Vec::new(),
            want_copy: None,
            want_shortcuts: false,
            #[cfg(all(feature = "media", not(test)))]
            modal: None,
            #[cfg(all(feature = "media", not(test)))]
            match_choices: Default::default(),
            meta: Default::default(),
            also: None,
            ctrl: false,
            clip_drag: None,
            mt_selection: None,
            video_drag: None,
            return_on_stop: true,
            stop_at_selection: true,
            choices: Default::default(),
            shift: false,
            session_rate: 48_000,
            drag_before: None,
            drag_home: None,
            played_from: 0.0,
            leaving: None,
            discard: false,
            parked: None,
            skipped: Vec::new(),
            want_exit: false,
            want_minimize: false,
            want_page: None,
            want_save_as: false,
            save_range: None,
            save_to: None,
            keep_copies: 0,
            unsaved_new: false,
            want_session: None,
            recent: Vec::new(),
            last_effect: None,
            want_recent: None,
            pending_open: None,
            may_replace: false,
            made_at: None,
            missing: None,
            zone_drag: None,
            line_drag: None,
            point_picked: None,
            alt: false,
            export_clip_only: false,
            export_range: None,
            mt_view: Default::default(),
            range_drag: None,
            scrub: None,
            scrub_audio: false,
            settings_draft: None,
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
            monitor_note: None,
            list_devices: None,
            devices: Default::default(),
            devices_changed: false,
            size: (1600.0, 900.0),
            dialog: None,
            dialog_fields: Default::default(),
            select_open: None,
            dialog_texts: Default::default(),
            picked_markers: Vec::new(),
            marker_query: String::new(),
            video_large: false,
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
            marker_search: false,
            marker_edit: None,
            marker_drag: None,
            marker_serial: 0,
            chain_slot: None,
            preset_of: Default::default(),
            slot_drag: None,
            dialog_scroll: Default::default(),
            in_program: false,
            to_web: false,
            levels_drag: None,
            level_edit: None,
            chain_edit: None,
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
            quickpass: Default::default(),
            batch: Default::default(),
            libs: Default::default(),
            board: Default::default(),
            live_takes: Default::default(),
            track_inputs: Default::default(),
            mic_job: None,
            want_batch_files: false,
            want_batch_folder: false,
            want_batch_output: false,
            session_source: None,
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
            export: None,
            #[cfg(all(feature = "media", not(test)))]
            publish: None,
            #[cfg(all(feature = "media", not(test)))]
            pending_publish: None,
            #[cfg(all(feature = "media", not(test)))]
            scan_loudness: None,
            want_folder: false,
            want_stems: false,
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
            context: None,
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

    /// The selection Time Info shows, in seconds.
    pub fn time_info_selection(&self) -> Option<(f32, f32)> {
        self.time_info(1600.0).and_then(|t| t.selection)
    }

    /// What Time Info shows; nothing with no session or file open.
    pub(crate) fn time_info(&self, w: f32) -> Option<TimeInfo> {
        match self.scene {
            Scene::Empty => None,
            Scene::Multitrack | Scene::Mixer => Some(TimeInfo {
                playhead: self.playhead,
                selection: self.mt_selection,
                view: (0.0, self.end),
            }),
            Scene::Waveform => {
                let d = &self.wave;
                let rate = f64::from(d.rate.max(1));
                let l = layout(w, 900.0);
                let (_, width, _, _) = crate::waveform::lane_box(l.editor);
                let (scroll, spp) = self.wave_view().resolved(d.length, width);
                let secs = |f: f64| (f / rate) as f32;
                Some(TimeInfo {
                    playhead: self.playhead,
                    selection: self.selection.map(|(a, b)| (secs(a), secs(b))),
                    view: (
                        secs(scroll),
                        secs((scroll + width as f64 * spp).min(d.length as f64)),
                    ),
                })
            }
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
        Some(crate::dialogs::arranged(d, w, h, scroll))
    }

    /// The wheel with a dialog open turns its page. True while one is.
    fn dialog_wheel(&mut self, w: f32, h: f32, lines: f32) -> bool {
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
    fn wave_frame(&self, w: f32, h: f32, x: f32) -> f64 {
        let (x0, width, _, _) = self.wave_box(w, h);
        let (scroll, spp) = self.wave_view().resolved(self.wave.length, width);
        (scroll + f64::from(x - x0) * spp).clamp(0.0, self.wave.length as f64)
    }

    /// Puts the playhead at `t`, inside the session, and brings it into view.
    pub(crate) fn go_to(&mut self, w: f32, h: f32, t: f32) {
        self.playhead = t.clamp(0.0, self.end.max(0.0));
        self.seek_sound(self.playhead);
        let width = crate::multitrack::lane_width(layout(w, h).editor);
        self.mt_view = self.mt_view.following(self.playhead, width);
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

    /// Zoom and move keys in the Multitrack editor. Zoom keeps the playhead still when it is in
    /// view, and the middle when it is not.
    fn timeline_key(&mut self, w: f32, h: f32, key: WaveKey) {
        let width = crate::multitrack::lane_width(layout(w, h).editor);
        let tl = self.mt_view;
        let head = (self.playhead - tl.start) * tl.pps;
        let held = if (0.0..=width).contains(&head) {
            head
        } else {
            width / 2.0
        };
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
                tl.following(self.end, width)
            }
        };
    }

    /// The wheel turned sideways over the Multitrack lanes: `pixels` of travel moves the view.
    pub fn wheel_sideways(&mut self, w: f32, h: f32, at: Pos2, pixels: f32) {
        #[cfg(all(feature = "media", not(test)))]
        if self.roll_sideways(pixels) {
            return;
        }
        if self.scene == Scene::Multitrack && layout(w, h).editor.contains(at) && pixels != 0.0 {
            self.mt_view = self.mt_view.moved(-pixels / self.mt_view.pps);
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
        #[cfg(all(feature = "media", not(test)))]
        if self.modal_wheel(w, h, at, lines * 40.0) {
            return;
        }
        if self.dialog_wheel(w, h, lines) {
            return;
        }
        if lines != 0.0 && self.files_wheel(w, h, at, lines) {
            return;
        }
        if self.large_video_covers(w, h, at) {
            return;
        }
        if lines != 0.0 && layout(w, h).libs.contains(at) {
            self.libs.wheel(if lines > 0.0 { -3 } else { 3 });
            return;
        }
        if lines != 0.0
            && self.dock.is_front("voice-chain")
            && self.slot_row_at(layout(w, h).voice, at).is_some()
        {
            // A chain longer than its list scrolls, to one empty row past its end.
            let is = crate::panels::VoicePlaces::of(self.scene == Scene::Waveform);
            let rows = ((is.list.1 - is.list.0) / 24.0) as usize;
            let used = self
                .chain_target()
                .and_then(|t| self.chain_of(t))
                .map_or(0, |c| c.0.len());
            let most = (used + 1).min(16).saturating_sub(rows);
            self.chain_first = if lines > 0.0 {
                self.chain_first.saturating_sub(1)
            } else {
                (self.chain_first + 1).min(most)
            };
            return;
        }
        if lines != 0.0 && self.small_wheel(w, h, at, lines * 40.0) {
            return;
        }
        if lines != 0.0 && self.mixer_wheel(w, h, at, lines) {
            return;
        }
        if lines != 0.0 && layout(w, h).batch.contains(at) {
            self.batch_wheel(lines);
            return;
        }
        if lines != 0.0 && layout(w, h).quickpass.contains(at) {
            self.quickpass_wheel(lines);
            return;
        }
        // Over the level boxes of the Voice Chain panel the wheel changes the gain by half a dB.
        if self.scene == Scene::Multitrack && lines != 0.0 && layout(w, h).voice.contains(at) {
            if let (Some(track), Some(hit)) =
                (self.chain_target(), self.panel_hit(layout(w, h).voice, at))
            {
                let mut levels = self.chain_of(track).map_or_else(Default::default, |c| c.1);
                let step = if lines > 0.0 { 0.5 } else { -0.5 };
                match hit {
                    PanelHit::Input => {
                        levels.input_db = (levels.input_db + step).clamp(-24.0, 24.0)
                    }
                    PanelHit::Output => {
                        levels.output_db = (levels.output_db + step).clamp(-24.0, 24.0)
                    }
                    _ => return,
                }
                self.set_levels(track, levels);
                return;
            }
        }
        // Over the ruler the wheel zooms in time; over the lanes and headers it scrolls the tracks.
        if self.scene == Scene::Multitrack && lines != 0.0 {
            let editor = layout(w, h).editor;
            if editor.contains(at) {
                if at.y < editor.min.y + 96.0 {
                    let step = 1.0 + self.zoom_step.clamp(1.0, 100.0) / 100.0;
                    self.zoom_wheel(w, h, at, if lines > 0.0 { step } else { 1.0 / step });
                } else {
                    let head = self.timeline().head;
                    let max = crate::multitrack::max_down(
                        editor,
                        crate::rows::length(&self.tracks, &self.master.buses),
                        head,
                    );
                    self.mt_view.down = (self.mt_view.down.min(max) - lines).clamp(0.0, max);
                }
            }
            return;
        }
        if self.scene != Scene::Waveform || lines == 0.0 {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.spectrum_wheel(w, h, at, lines) {
            return;
        }
        let (x0, width, top, bottom) = self.wave_box(w, h);
        if at.y < top || at.y >= bottom || at.x < x0 || at.x >= x0 + width as f32 {
            return;
        }
        let step = 1.0 + f64::from(self.zoom_step.clamp(1.0, 100.0)) / 100.0;
        let factor = if lines > 0.0 { 1.0 / step } else { step };
        let v = self
            .wave_view()
            .zoomed(&self.wave, width, factor, f64::from(at.x - x0));
        self.zoom = v.zoom;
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

    /// Zooms the Waveform editor around its middle (keys), or moves the view by a part of its width.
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
        let next = match key {
            WaveKey::ZoomIn => v.zoomed(d, width, 0.5, width as f64 / 2.0),
            WaveKey::ZoomOut => v.zoomed(d, width, 2.0, width as f64 / 2.0),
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
            Transport::Play => {
                if !self.playing {
                    if self.playhead >= self.end {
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
        if was_playing && !self.playing && !was_recording && self.returns() {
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

    /// Puts an audio file on a track as a clip starting at `start` seconds, with its sound.
    fn add_clip(
        &mut self,
        track: usize,
        start: f32,
        wave: crate::waveform::WaveData,
        pcm: Option<(crate::audio::Audio, u32)>,
    ) {
        let length = wave.length as f32 / wave.rate.max(1) as f32;
        let name = wave.name.clone();
        let wave = std::sync::Arc::new(wave);
        self.media.push(Some(wave.clone()));
        let number = self.media.len() - 1;
        let from_file = self.pending_src.take();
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
        let now = |tracks| crate::edits::Snapshot {
            name: self.name.clone(),
            rate: self.session_rate,
            tracks,
            master: self.master.clone(),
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
            if !trying.iter().any(|s| s.enabled) {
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
    fn wave_sources(&self) -> Vec<crate::sound::Source> {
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
    fn chain_owner(&self) -> &str {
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
    fn levels_live(&mut self, track: usize, f: impl FnOnce(&mut crate::multitrack::Levels)) {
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
        self.video = None;
    }

    /// A video is open: its Video tab comes to the front.
    #[cfg(all(feature = "video", not(test)))]
    pub fn open_video(&mut self, player: crate::video::Player) {
        self.video_asked = None;
        self.video_serial.set(0);
        *self.video_texture.borrow_mut() = None;
        self.video = Some(player);
        self.video_large = false;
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
        } else if self.video_asked != Some(at) {
            self.video_asked = Some(at);
            v.request(f64::from(at));
        }
    }

    pub(crate) fn change_markers(
        &mut self,
        label: &'static str,
        after: Vec<crate::multitrack::DemoMarker>,
    ) {
        let before = self.master.markers.clone();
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
            colour: None,
        };
        self.picked_markers = vec![marker.id.clone()];
        let mut after = self.master.markers.clone();
        after.push(marker);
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
                cues.push((at, 0, next_mark_name(&cues)));
                "Add Marker"
            }
            "Edit > Markers > Add Range Marker" => {
                let Some((a, b)) = range else {
                    self.chosen = Some("Select a time range first.".into());
                    return;
                };
                cues.push((a, b - a, next_mark_name(&cues)));
                "Add Range Marker"
            }
            "Edit > Markers > Delete All Markers" if !cues.is_empty() => {
                cues.clear();
                "Delete All Markers"
            }
            "Edit > Markers > Delete All Markers" => return,
            _ => {
                self.chosen = Some("A file keeps plain and range markers only.".into());
                return;
            }
        };
        cues.sort_by_key(|c| c.0);
        let selection = self.selection;
        self.edit_doc(label, move |d| {
            let before = d.doc.clone();
            d.set_cues(&cues);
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
            self.change_markers(
                if n == 1 {
                    "Delete Marker"
                } else {
                    "Delete Markers"
                },
                after,
            );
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
        self.selected_track
            .filter(|t| *t < self.tracks.len() || *t == crate::multitrack::MASTER)
    }

    /// What is under `at` in the Voice Chain panel `rect` besides the slot rows.
    fn panel_hit(&self, rect: Rect, at: Pos2) -> Option<PanelHit> {
        self.chain_of(self.chain_target()?)?;
        let (x0, top) = (rect.min.x, rect.min.y);
        let is = crate::panels::VoicePlaces::of(self.scene == Scene::Waveform);
        let py = top + is.presets;
        if r(x0 + 56.0, py, x0 + 175.0, py + 21.0).contains(at) {
            Some(PanelHit::Presets)
        } else if r(x0 + 183.0, py + 1.0, x0 + 203.0, py + 20.0).contains(at) {
            Some(PanelHit::SavePreset)
        } else if r(x0 + 207.0, py + 1.0, x0 + 227.0, py + 20.0).contains(at) {
            Some(PanelHit::DeletePreset)
        } else if r(x0 + 84.0, top + is.input, x0 + 139.0, top + is.input + 19.0).contains(at) {
            Some(PanelHit::Input)
        } else if r(
            x0 + 84.0,
            top + is.output,
            x0 + 139.0,
            top + is.output + 19.0,
        )
        .contains(at)
        {
            Some(PanelHit::Output)
        } else if r(
            x0 + 76.0,
            top + is.mix - 10.0,
            x0 + 180.0,
            top + is.mix + 10.0,
        )
        .contains(at)
        {
            Some(PanelHit::Mix)
        } else {
            None
        }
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

    /// A press in the panel: the preset list, a level back to 0 dB, or the Mix slider (which then
    /// follows the pointer until it is let go).
    fn panel_pressed(&mut self, hit: PanelHit, rect: Rect, at: Pos2) {
        let Some(track) = self.chain_target() else {
            return;
        };
        let levels = self.chain_of(track).map_or_else(Default::default, |c| c.1);
        match hit {
            PanelHit::SavePreset => {
                #[cfg(all(feature = "media", not(test)))]
                if !self.chain_of(track).is_none_or(|c| c.0.is_empty()) {
                    let key = "prompt:preset-name";
                    crate::dialogs::prompt(key, "Save Voice Chain Preset", "Preset name", "Save");
                    self.dialog = Some(key.to_string());
                    self.dialog_fields.clear();
                    self.select_open = None;
                    self.dialog_texts.clear();
                    // The name box has the keyboard from the start.
                    self.text_focus = crate::dialogs::dialog_for(self.scene, key).and_then(|d| {
                        d.ops
                            .iter()
                            .position(|o| matches!(o, crate::dialogs::Op::Text { input: true, .. }))
                    });
                }
            }
            PanelHit::DeletePreset => {
                #[cfg(all(feature = "media", not(test)))]
                self.delete_user_preset(track);
            }
            PanelHit::Presets => {
                self.dialog = Some(crate::presets::picker().to_string());
                self.dialog_fields.clear();
                self.select_open = None;
                self.dialog_texts.clear();
                self.text_focus = None;
            }
            PanelHit::Input => {
                self.level_edit = Some((true, format!("{:.1}", levels.input_db), true));
            }
            PanelHit::Output => {
                self.level_edit = Some((false, format!("{:.1}", levels.output_db), true));
            }
            PanelHit::Mix => {
                self.levels_drag = Some((track, levels));
                self.drag_mix(rect, at);
            }
        }
    }

    /// The Mix slider follows the pointer.
    fn drag_mix(&mut self, rect: Rect, at: Pos2) {
        let Some((track, _)) = self.levels_drag else {
            return;
        };
        let mix = ((at.x - (rect.min.x + 80.0)) / 95.0).clamp(0.0, 1.0);
        self.levels_live(track, |l| l.mix = (mix * 100.0).round() / 100.0);
        self.preset_of.remove(&track);
        self.push_chain(track);
    }

    /// A preset picked from the list: the track's chain and levels become the preset's. One undo step.
    fn pick_preset(&mut self, name: &str) {
        #[cfg(all(feature = "media", not(test)))]
        let found = crate::presets::named(name)
            .cloned()
            .or_else(|| self.user_presets.iter().find(|p| p.name == name).cloned());
        #[cfg(not(all(feature = "media", not(test))))]
        let found = crate::presets::named(name).cloned();
        let (Some(track), Some(p)) = (self.chain_target(), found) else {
            return;
        };
        self.change_chain(track, p.slots.clone(), p.levels);
        self.preset_of.insert(track, p.name.clone());
        self.chain_slot = None;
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
            crate::presets::picker_with(&self.user_presets);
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

    /// The bin beside the Presets box: the person's preset shown there is deleted.
    #[cfg(all(feature = "media", not(test)))]
    fn delete_user_preset(&mut self, track: usize) {
        let (Some(name), Some(dir)) = (
            self.preset_of.get(&track).cloned(),
            self.settings_dir.clone(),
        ) else {
            return;
        };
        if !self.user_presets.iter().any(|p| p.name == name) {
            return;
        }
        self.chosen = Some(match crate::presets::delete_user(&dir, &name) {
            Ok(()) => {
                self.preset_of.remove(&track);
                format!("Deleted preset {name}.")
            }
            Err(e) => e,
        });
        self.load_user_presets();
    }

    /// The Voice Chain slot row under `at` in the panel `rect`, and which part of it.
    fn slot_row_at(&self, rect: Rect, at: Pos2) -> Option<(usize, SlotPart)> {
        let is = crate::panels::VoicePlaces::of(self.scene == Scene::Waveform);
        let list = r(
            rect.min.x + 10.0,
            rect.min.y + is.list.0,
            rect.min.x + 259.0,
            rect.min.y + is.list.1,
        );
        if !list.contains(at) || self.chain_target().is_none() {
            return None;
        }
        let row = ((at.y - list.min.y - 1.0) / 24.0).floor();
        if row < 0.0 || row >= 7.0 {
            return None;
        }
        let part = if at.x < rect.min.x + 32.0 {
            SlotPart::Number
        } else if at.x > list.max.x - 22.0 {
            SlotPart::Arrow
        } else {
            SlotPart::Name
        };
        Some((row as usize + self.chain_first, part))
    }

    /// A press on a Voice Chain slot of the selected track: the number turns it on and off, the
    /// arrow takes it out, the name opens its settings; the first empty row opens the effect list.
    fn slot_clicked(&mut self, row: usize, part: SlotPart) {
        let Some(track) = self.chain_target() else {
            return;
        };
        let Some((chain, _, _)) = self.chain_of(track) else {
            return;
        };
        if row < chain.len() {
            let mut next = chain.clone();
            match part {
                SlotPart::Number => {
                    next[row].enabled = !next[row].enabled;
                    self.set_chain(track, next);
                }
                SlotPart::Arrow => {
                    next.remove(row);
                    self.chain_slot = None;
                    self.set_chain(track, next);
                }
                SlotPart::Name => {
                    // A press picks the slot; letting go on the same row opens its settings, on
                    // another row moves it there.
                    self.chain_slot = Some(row);
                    self.slot_drag = Some((row, row));
                }
            }
        } else if row == chain.len() {
            #[cfg(all(feature = "media", not(test)))]
            self.open_effects(false);
        }
    }

    /// Puts `id` in the Voice Chain the panel shows, through its settings when it has any.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn add_effect(&mut self, id: &str) {
        let Some(track) = self.chain_target() else {
            return;
        };
        if crate::plugins::is_plugin(id) {
            return self.add_plugin(track, id);
        }
        match crate::chain::open(id) {
            Some(key) => {
                self.dialog = Some(key.clone());
                self.dialog_fields.clear();
                self.select_open = None;
                self.dialog_texts.clear();
                self.text_focus = None;
                self.chain_edit = Some((track, None, id.to_string()));
                self.refresh_effect_texts(&key);
            }
            None => {
                let mut chain = self.chain_of(track).map(|c| c.0).unwrap_or_default();
                chain.push(crate::multitrack::Slot {
                    effect: id.to_string(),
                    enabled: true,
                    params: Default::default(),
                    preset: None,
                    ..Default::default()
                });
                self.set_chain(track, chain);
            }
        }
    }

    /// Opens the settings of an existing slot, showing the values it has.
    #[cfg(all(feature = "media", not(test)))]
    pub(crate) fn open_slot_settings(&mut self, track: usize, row: usize) {
        if self.open_plugin(track, row) {
            return;
        }
        let Some(slot) = self.chain_of(track).and_then(|c| c.0.get(row).cloned()) else {
            return;
        };
        let Some(key) = crate::chain::open(&slot.effect) else {
            self.chosen = Some(format!(
                "{} has no settings",
                crate::panels::slot_label(&slot.effect)
            ));
            return;
        };
        self.dialog = Some(key.clone());
        self.dialog_fields.clear();
        self.select_open = None;
        self.dialog_texts.clear();
        self.text_focus = None;
        for b in crate::chain::bindings(&key).iter().flat_map(|v| v.iter()) {
            let Some(v) = slot.params.get(b.key) else {
                continue;
            };
            let at = if b.toggle {
                f32::from(*v >= 0.5)
            } else if b.choice {
                (*v - b.min).max(0.0) as f32
            } else {
                crate::chain::position_of(b, *v) as f32
            };
            self.dialog_fields.insert(b.control, at);
        }
        self.chain_edit = Some((track, Some(row), slot.effect));
        self.refresh_effect_texts(&key);
    }

    /// Key of the live audio of a track (clip None) or of one of its clips.
    fn live_key(track: usize, clip: Option<usize>) -> usize {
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

    /// Brings the live audio of a track up to date with its chain (or the chain being tried), so a
    /// change is heard without stopping. A track that has just got its first effect starts again.
    fn push_chain(&mut self, track: usize) {
        let Some((committed, levels, clip)) = self.chain_of(track) else {
            return;
        };
        let chain = match &self.chain_preview {
            Some((i, c, p)) if *i == track && *c == clip => p.clone(),
            _ => committed,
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
        if !self.clip_scope {
            self.preset_of.remove(&track);
        }
        let levels = self.chain_of(track).map_or_else(Default::default, |c| c.1);
        self.change_chain(track, after, levels);
    }

    /// Changes the levels around a track's Voice Chain (gain in, gain out, mix) as one undo step.
    pub fn set_levels(&mut self, track: usize, levels: crate::multitrack::Levels) {
        let slots = self.chain_of(track).map(|c| c.0).unwrap_or_default();
        self.change_chain(track, slots, levels);
    }

    fn change_chain(
        &mut self,
        track: usize,
        after: Vec<crate::multitrack::Slot>,
        levels_after: crate::multitrack::Levels,
    ) {
        let Some((before, levels_before, clip)) = self.chain_of(track) else {
            return;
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
        });
        self.push_chain(track);
    }

    /// Makes the sound device do what the transport says: play from the playhead, or stop.
    /// Puts the playhead at `t` seconds and, while playing, moves the sound there.
    pub(crate) fn seek_sound(&mut self, t: f32) {
        self.playhead = t;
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
        #[cfg(all(feature = "media", not(test)))]
        {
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
                ..Default::default()
            }))
            .filter(|_| self.playing);
        let counts = (self.tracks.len(), self.master.buses.len());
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
        if self.scene == Scene::Multitrack && self.choices.follow && self.scrub.is_none() {
            let width = crate::multitrack::lane_width(layout(self.size.0, self.size.1).editor);
            self.mt_view = if self.choices.smooth && self.playing {
                self.mt_view.gliding(self.playhead, width)
            } else {
                self.mt_view.following(self.playhead, width)
            };
        }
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
        if self.playhead >= self.end && !self.recording {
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

    fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
    }

    /// Notes an edit that has already been done (a fader dragged live, say) in the history.
    pub(crate) fn record(&mut self, e: crate::edits::Edit) {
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
        // What is playing follows an edit at once.
        if self.playing {
            self.sync_sound();
        }
    }

    /// Does an edit and records it.
    pub fn edit(&mut self, e: crate::edits::Edit) {
        crate::edits::apply(&mut self.tracks, &mut self.master, &e);
        if let crate::edits::Edit::Session { after, .. } = &e {
            self.name.clone_from(&after.name);
            self.session_rate = after.rate;
        }
        if matches!(
            e,
            crate::edits::Edit::DeleteClip { .. } | crate::edits::Edit::SplitClip { .. }
        ) {
            self.selected_clip = None;
        }
        self.record(e);
    }

    /// Takes back the last edit; the name of what was undone, if anything.
    pub fn undo(&mut self) -> Option<String> {
        let label = self.history.snapshot().undo_label?;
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
        if let Some(s) = shown {
            self.name.clone_from(&s.name);
            self.session_rate = s.rate;
        }
        if done == Ok(true) {
            self.selected_clip = None;
            if self.playing {
                self.sync_sound();
            }
            self.chosen = Some(format!("Undo {label}"));
            return Some(label);
        }
        None
    }

    /// Does the edit that was taken back again; its name, if anything.
    pub fn redo(&mut self) -> Option<String> {
        let label = self.history.snapshot().redo_label?;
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
        if let Some(s) = shown {
            self.name.clone_from(&s.name);
            self.session_rate = s.rate;
        }
        if done == Ok(true) {
            self.selected_clip = None;
            if self.playing {
                self.sync_sound();
            }
            self.chosen = Some(format!("Redo {label}"));
            return Some(label);
        }
        None
    }

    /// Moves to a point in the history (0 is the base): the History panel's row.
    pub fn jump_to(&mut self, position: usize) {
        let (tracks, master) = (&mut self.tracks, &mut self.master);
        let mut doc_back = None;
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
                (crate::undo_history::Step::Undo, e) => crate::edits::revert(tracks, master, e),
                (crate::undo_history::Step::Redo, e) => crate::edits::apply(tracks, master, e),
            }
            Ok::<(), ()>(())
        });
        if let Some((d, src)) = doc_back {
            self.set_doc(d, src);
        }
        self.selected_clip = None;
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
        let doc = crate::waveedit::WaveDoc::new(&wave.name, pcm, rate, wave.channels);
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
        self.selection = None;
        self.chosen = Some(label.to_string());
        true
    }

    /// An edit of the audio itself over the selection (the whole file without one): the audio is
    /// read a piece at a time, `f` changes each piece (see `WaveDoc::bake`), and the result is a
    /// new audio file under the file's clip. `backwards` reads the range from its end.
    fn bake_range(
        &mut self,
        label: &'static str,
        backwards: bool,
        f: &mut dyn FnMut(&[f32], bool) -> Vec<f32>,
    ) -> bool {
        let whole = self.wave_doc.as_ref().map(|d| (0, d.length()));
        let Some((a, b)) = self.doc_range().or(whole) else {
            return false;
        };
        self.bake_between(label, a, b, backwards, f)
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
        let from = self.doc_range().map_or(0, |r| r.0);
        if length == 0 {
            return false;
        }
        // The same player the preview is heard through, so what is written is what was heard.
        let live = crate::live::LiveTrack::new(self.wave_sources(), slots, levels, rate);
        let live: std::sync::Arc<dyn crate::audio::LiveSource> = live;
        let mut at = from;
        self.bake_range(label, false, &mut |piece, _| {
            let mut out = vec![0.0; piece.len()];
            live.read(at, &mut out);
            at += piece.len() as u64 / 2;
            out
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
        let Some((before, src_before)) = doc.bake(a, b, backwards, f) else {
            return false;
        };
        #[cfg(all(feature = "media", not(test)))]
        if let Some(sides) = sides {
            sides.put_back(doc);
        }
        let (after, src_after) = (doc.doc.clone(), doc.source.clone());
        self.refresh_wave();
        self.record(crate::edits::Edit::Doc {
            before,
            after,
            src_before: Some(src_before),
            src_after: Some(src_after),
            label,
        });
        self.chosen = Some(label.to_string());
        true
    }

    /// Fills a dialog's numbers from the open file where the web dialog shows them: the Normalize
    /// dialog's table of peak, average and loudness for the left, right and both sides.
    fn prepare_dialog(&mut self, path: &str) {
        self.fill_dialog(path);
        // A save starts in the folder of what was opened, named for it.
        if path == "File > Save Audio As..." {
            self.save_range = None;
        }
        if path == "File > Save Audio As..." || path == "File > Export > Session Mixdown..." {
            if let Some(d) = crate::dialogs::dialog_for(self.scene, path) {
                let mut boxes = d
                    .ops
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| matches!(o, crate::dialogs::Op::Text { input: true, .. }))
                    .map(|(i, _)| i);
                let stem = if path == "File > Save Audio As..." {
                    let name = self.wave.name.clone();
                    let base = name.rsplit_once('.').map_or(name.as_str(), |(b, _)| b);
                    format!("{base} (edited)")
                } else {
                    self.name.clone()
                };
                if let Some(i) = boxes.next() {
                    self.dialog_texts.insert(i, stem);
                }
                if let (Some(i), Some(dir)) = (boxes.next(), self.last_dir.as_ref()) {
                    self.dialog_texts.insert(i, dir.display().to_string());
                }
            }
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if path == "Edit > Settings > General" || path == "Edit > Settings > Settings..." {
            self.show_native_switch();
        }
        if path == "File > Publish Package..." {
            if let Some(d) = crate::dialogs::dialog_for(self.scene, path) {
                let mut boxes = d
                    .ops
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| matches!(o, crate::dialogs::Op::Text { input: true, .. }))
                    .map(|(i, _)| i);
                if let Some(i) = boxes.next() {
                    self.dialog_texts.insert(i, self.name.clone());
                }
                // Description, season, episode, then the folder.
                if let (Some(i), Some(dir)) = (boxes.nth(3), self.last_dir.as_ref()) {
                    self.dialog_texts.insert(i, dir.display().to_string());
                }
            }
            return;
        }
        if path != "Effects > Amplitude > Normalize..." {
            return;
        }
        let Some(doc) = self.wave_doc.as_ref() else {
            return;
        };
        let whole = (0, doc.length());
        let (a, b) = self.doc_range().unwrap_or(whole);
        let l = crate::loudness::measure_sources(&doc.clip_sources(), a, b, doc.rate);
        let Some(d) = crate::dialogs::dialog_for(self.scene, path) else {
            return;
        };
        // After each row's label come the numbers for the left side, the right side and both.
        let rows = [
            ("Peak (dB)", [l.peak[0], l.peak[1], l.peak_both]),
            ("Average (RMS) (dB)", [l.rms[0], l.rms[1], l.rms_both]),
            ("Loudness (LUFS)", [l.lufs[0], l.lufs[1], l.lufs_both]),
        ];
        for (label, values) in rows {
            let Some(at) = d
                .ops
                .iter()
                .position(|o| matches!(o, crate::dialogs::Op::Text { text, .. } if text == label))
            else {
                continue;
            };
            let slots = d.ops[at + 1..]
                .iter()
                .enumerate()
                .filter(|(_, o)| matches!(o, crate::dialogs::Op::Text { .. }))
                .take(3);
            for ((k, _), v) in slots.zip(values) {
                self.dialog_texts
                    .insert(at + 1 + k, crate::normalize::show(v));
            }
        }
    }

    #[cfg(all(feature = "media", not(test)))]
    /// The Check of the experimental interface switch on the General settings page, and its label.
    #[cfg(all(feature = "media", not(test)))]
    fn native_switch_check(d: &crate::dialogs::Snapshot) -> Option<(usize, bool)> {
        let label_y = d.ops.iter().find_map(|o| match o {
            crate::dialogs::Op::Text { text, y, .. }
                if text == "Start the native interface instead of this one" =>
            {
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
                "Saved. The native interface starts the next time the program starts".into()
            }
            Ok(()) => "Saved. The web interface starts the next time the program starts".into(),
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

    /// Makes the Markers and Chapters dialog show what its choices give (the preview and the
    /// warnings), and keeps its first choice off when there are no chapter markers.
    #[cfg(all(feature = "media", not(test)))]
    pub fn refresh_chapters_dialog(&mut self) {
        if self
            .dialog
            .as_deref()
            .is_some_and(|k| k != crate::chapters_export::KEY)
            && self.dialog.is_some()
        {
            return;
        }
        let (arrow, only, all) = crate::chapters_export::field_ops();
        let chapters = crate::chapters_export::has_chapters(&self.master.markers);
        let on = |f: &crate::dialogs::Fields, i: usize| f.get(&i).is_some_and(|v| *v > 0.5);
        let mut chapters_only = on(&self.dialog_fields, only) && chapters;
        if !chapters && on(&self.dialog_fields, only) {
            chapters_only = false;
            self.dialog_fields.insert(only, 0.0);
            self.dialog_fields.insert(all, 1.0);
        }
        let format = self.dialog_fields.get(&arrow).map_or(0, |v| *v as usize);
        crate::dialogs::set_chapters(crate::chapters_export::snapshot(
            &self.master.markers,
            format,
            chapters_only,
        ));
    }

    /// Save... in the Markers and Chapters dialog: hands the window the text and a name for it.
    #[cfg(all(feature = "media", not(test)))]
    fn save_chapters(&mut self) {
        let (arrow, only, _) = crate::chapters_export::field_ops();
        let format = self.dialog_fields.get(&arrow).map_or(0, |v| *v as usize);
        let chapters_only = self.dialog_fields.get(&only).is_some_and(|v| *v > 0.5);
        let (content, _) =
            crate::chapters_export::content(&self.master.markers, format, chapters_only);
        let (kind, ext, filter) = crate::chapters_export::FORMATS.get(format).map_or(
            (crate::markers::ChapterFormat::Timestamps, "txt", "Text"),
            |f| (f.0, f.1, f.2),
        );
        if content.is_empty() {
            return;
        }
        let word = if kind == crate::markers::ChapterFormat::PodcastJson {
            "chapters"
        } else {
            "markers"
        };
        self.want_save_text = Some(SaveText {
            name: format!("{} {word}", self.name),
            ext,
            filter,
            content,
        });
    }

    /// The window saved (or did not save) the chapter text.
    pub fn finished_save_text(&mut self, saved: Result<std::path::PathBuf, String>) {
        match saved {
            Ok(p) => {
                self.dialog = None;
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

    #[cfg(all(feature = "media", not(test)))]
    /// The choices picked in a dialog's lists, in order.
    fn dialog_picks(&self, d: &crate::dialogs::Snapshot) -> Vec<usize> {
        d.ops
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                crate::dialogs::Op::Arrow { sel, .. } => {
                    Some(self.dialog_fields.get(&i).map_or(*sel, |v| *v as usize))
                }
                _ => None,
            })
            .collect()
    }

    /// The Browse button's answer: the folder goes in the dialog's Folder box.
    pub fn set_dialog_folder(&mut self, folder: &std::path::Path) {
        let Some(key) = self.dialog.clone() else {
            return;
        };
        // Which of the dialog's boxes holds the folder.
        let place = match key.as_str() {
            "File > Publish Package..." => 4,
            "File > Save Audio As..." | "File > Export > Session Mixdown..." => 1,
            _ => return,
        };
        if let Some(d) = crate::dialogs::dialog_for(self.scene, &key) {
            let at = d
                .ops
                .iter()
                .enumerate()
                .filter(|(_, o)| matches!(o, crate::dialogs::Op::Text { input: true, .. }))
                .map(|(i, _)| i)
                .nth(place);
            if let Some(i) = at {
                self.dialog_texts.insert(i, folder.display().to_string());
            }
        }
    }

    /// Scan loudness: measures the mix as it would be written and says how loud it is and what the
    /// chosen target would do to it.
    #[cfg(all(feature = "media", not(test)))]
    fn scan_for_package(&mut self, d: &crate::dialogs::Snapshot) {
        let picks = self.dialog_picks(d);
        let level = match picks.get(7).copied().unwrap_or(1) {
            1 => Some(crate::package::Level {
                lufs: -16.0,
                peak: -1.0,
            }),
            2 => Some(crate::package::Level {
                lufs: -19.0,
                peak: -1.0,
            }),
            3 => Some(crate::package::Level {
                lufs: -14.0,
                peak: -1.0,
            }),
            4 => Some(crate::package::Level {
                lufs: -24.0,
                peak: -2.0,
            }),
            5 => Some(crate::package::Level {
                lufs: -18.0,
                peak: -1.0,
            }),
            _ => None,
        };
        let Some(rate) = self.sink.as_ref().map(|s| s.rate()) else {
            self.chosen = Some("No sound output: the session cannot be mixed".into());
            return;
        };
        let sources = self.mix_sources(rate);
        if sources.is_empty() {
            self.chosen = Some("Nothing to scan: no clip has audio that plays".into());
            return;
        }
        self.chosen = Some("Scanning the loudness...".into());
        self.scan_loudness = Some((sources, rate, level));
    }

    /// Make Package: reads the dialog and hands the window a request, or says what is missing.
    #[cfg(all(feature = "media", not(test)))]
    fn make_package(&mut self, d: &crate::dialogs::Snapshot) {
        use crate::export::encode::FormatKind;
        let boxes = self.dialog_boxes(d);
        let picks = self.dialog_picks(d);
        let explicit = d
            .ops
            .iter()
            .enumerate()
            .find_map(|(i, o)| match o {
                crate::dialogs::Op::Check { on, .. } => {
                    Some(self.dialog_fields.get(&i).map_or(*on, |v| *v > 0.5))
                }
                _ => None,
            })
            .unwrap_or(false);
        let number = |t: &str| -> Option<f64> {
            let t = t.trim();
            (!t.is_empty()).then(|| t.parse::<f64>().unwrap_or(f64::NAN))
        };
        let episode = crate::publish::EpisodeInfo {
            title: boxes
                .first()
                .map(|t| t.trim().to_string())
                .unwrap_or_default(),
            description: boxes.get(1).cloned().unwrap_or_default(),
            season: boxes.get(2).and_then(|t| number(t)),
            episode: boxes.get(3).and_then(|t| number(t)),
            kind: match picks.first() {
                Some(1) => crate::publish::EpisodeType::Trailer,
                Some(2) => crate::publish::EpisodeType::Bonus,
                _ => crate::publish::EpisodeType::Full,
            },
            explicit,
        };
        let problems = crate::publish::episode_problems(&episode);
        if let Some(p) = problems.first() {
            self.chosen = Some(p.clone());
            return;
        }
        let folder = boxes
            .get(4)
            .map(|t| t.trim().to_string())
            .unwrap_or_default();
        if folder.is_empty() {
            self.chosen = Some("Choose a folder (Browse, or type it in the Folder box)".into());
            return;
        }
        let Some(rate) = self.sink.as_ref().map(|s| s.rate()) else {
            self.chosen = Some("No sound output: the session cannot be mixed".into());
            return;
        };
        let sources = self.mix_sources(rate);
        if sources.is_empty() {
            self.chosen = Some("Nothing to publish: no clip has audio that plays".into());
            return;
        }
        // Lists: type, format, preset, sample rate, channels, bit rate mode, kbps, loudness.
        let kind = [
            FormatKind::Wav,
            FormatKind::Flac,
            FormatKind::Mp3,
            FormatKind::M4a,
            FormatKind::Aiff,
            FormatKind::Caf,
            FormatKind::Aac,
        ]
        .get(picks.get(1).copied().unwrap_or(2))
        .copied()
        .unwrap_or(FormatKind::Mp3);
        let kbps = [32, 48, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320]
            .get(picks.get(6).copied().unwrap_or(6))
            .copied()
            .unwrap_or(128);
        let level = match picks.get(7).copied().unwrap_or(1) {
            1 => Some(crate::package::Level {
                lufs: -16.0,
                peak: -1.0,
            }),
            2 => Some(crate::package::Level {
                lufs: -19.0,
                peak: -1.0,
            }),
            3 => Some(crate::package::Level {
                lufs: -14.0,
                peak: -1.0,
            }),
            4 => Some(crate::package::Level {
                lufs: -24.0,
                peak: -2.0,
            }),
            5 => Some(crate::package::Level {
                lufs: -18.0,
                peak: -1.0,
            }),
            _ => None,
        };
        // The sample rate and channel lists (the first choice of each is "Session": as mixed).
        let sample_rate = [
            None,
            Some(8_000),
            Some(11_025),
            Some(16_000),
            Some(22_050),
            Some(32_000),
            Some(44_100),
            Some(48_000),
            Some(88_200),
            Some(96_000),
        ]
        .get(picks.get(3).copied().unwrap_or(0))
        .copied()
        .flatten();
        let channels = match picks.get(4) {
            Some(1) => Some(1),
            Some(2) => Some(2),
            _ => None,
        };
        let request = crate::package::PublishRequest {
            episode,
            folder: std::path::PathBuf::from(folder),
            kind,
            mp3_kbps: kbps,
            mp3_variable: picks.get(5) == Some(&1),
            level,
            sample_rate,
            channels,
            replace: false,
            sources,
            rate,
            markers: self.master.markers.clone(),
        };
        // An episode already there is replaced only when the person says so.
        let name = format!(
            "{}.{}",
            crate::package::slug_of(&request.episode.title),
            request.kind.extension()
        );
        let exists = request
            .folder
            .join(crate::package::slug_of(&request.episode.title))
            .join(&name)
            .exists();
        if exists {
            let key = format!("ask:replace:{name}");
            crate::dialogs::ask(
                &key,
                "Replace the episode?",
                &format!(
                    "{} already has {name}. The package will replace it and its files.",
                    crate::package::slug_of(&request.episode.title)
                ),
                &["Cancel", "Replace"],
            );
            self.pending_publish = Some(request);
            self.dialog = Some(key);
            self.dialog_fields.clear();
            return;
        }
        self.dialog = None;
        self.publish = Some(request);
    }

    /// The file type picked in an export dialog's Format list.
    fn export_ext(&self, d: &crate::dialogs::Snapshot) -> &'static str {
        let pick = d
            .ops
            .iter()
            .position(|o| matches!(o, crate::dialogs::Op::Arrow { .. }));
        let n = pick
            .map(|i| match (self.dialog_fields.get(&i), &d.ops[i]) {
                (Some(v), _) => *v as usize,
                (None, crate::dialogs::Op::Arrow { sel, .. }) => *sel,
                _ => 0,
            })
            .unwrap_or(0);
        EXPORT_EXTS.get(n).copied().unwrap_or("wav")
    }

    /// Shows the picked file type after the name box, where the web dialog shows ".wav".
    fn refresh_export_ext(&mut self, key: &str) {
        if key != "File > Save Audio As..." && key != "File > Export > Session Mixdown..." {
            return;
        }
        let Some(d) = crate::dialogs::dialog_for(self.scene, key) else {
            return;
        };
        let ext = self.export_ext(d);
        if let Some(at) = d
            .ops
            .iter()
            .position(|o| matches!(o, crate::dialogs::Op::Text { text, .. } if text == ".wav"))
        {
            self.dialog_texts.insert(at, format!(".{ext}"));
        }
    }

    /// Check Loudness > Measure: measures the whole mix and writes the result into the dialog (it
    /// stays open), using the app's own targets and verdict rules.
    fn measure_loudness(&mut self, d: &crate::dialogs::Snapshot) {
        let pick = d
            .ops
            .iter()
            .position(|o| matches!(o, crate::dialogs::Op::Arrow { .. }));
        let target = pick
            .map(|i| match (self.dialog_fields.get(&i), &d.ops[i]) {
                (Some(v), _) => *v as usize,
                (None, crate::dialogs::Op::Arrow { sel, .. }) => *sel,
                _ => 0,
            })
            .unwrap_or(0);
        let line = |text: &str| {
            d.ops
                .iter()
                .position(|o| matches!(o, crate::dialogs::Op::Text { text: t, .. } if t == text))
        };
        let result = line("Measure the mix to see how it compares with the target.");
        let advice = d.ops.iter().position(
            |o| matches!(o, crate::dialogs::Op::Text { text: t, .. } if t.starts_with("Measuring:")),
        );
        let say = |this: &mut Self, first: String, second: Option<String>| {
            if let Some(i) = result {
                this.dialog_texts.insert(i, first);
            }
            if let (Some(i), Some(t)) = (advice, second) {
                this.dialog_texts.insert(i, t);
            }
        };
        let Some(rate) = self.sink.as_ref().map(|s| s.rate()) else {
            say(self, "No sound output: nothing to measure".into(), None);
            return;
        };
        let targets = crate::loudness_check::targets_for("us", -18.0, -1.0);
        let Some(t) = targets.get(target) else {
            say(
                self,
                "This target is not in the native window yet".into(),
                None,
            );
            return;
        };
        let Some(report) = crate::loudness::check_mix(&self.mix_sources(rate), rate) else {
            say(
                self,
                "Nothing to measure: no clip has audio that plays".into(),
                None,
            );
            return;
        };
        let v = crate::loudness_check::evaluate(report, t);
        let mut advice_text = v.advice.clone();
        advice_text.truncate(78);
        say(
            self,
            format!(
                "{:.1} LUFS (target {:.1}), true peak {:.1} dBTP",
                v.measured, t.lufs, report.true_peak
            ),
            Some(advice_text),
        );
    }

    /// Stretch: makes the whole file `seconds` long with its pitch kept (the app's stretcher).
    pub fn stretch_to(&mut self, seconds: f64) -> bool {
        let Some(doc) = self.wave_doc.as_mut() else {
            self.chosen = Some("Nothing to stretch: open an audio file first".into());
            return false;
        };
        let have = doc.length() as f64 / f64::from(doc.rate.max(1));
        if have <= 0.0 || !(0.125..=8.0).contains(&(seconds / have)) {
            self.chosen =
                Some("A stretch can make the file between 1/8 and 8 times as long".into());
            return false;
        }
        let (ratio, rate, total) = (seconds / have, doc.rate, doc.length());
        let mut f = crate::waveedit::stretching(ratio, rate);
        self.bake_between("Stretch", 0, total, false, &mut f)
    }

    /// An Effects menu item that names one of the app's built-in effects: runs it with its default
    /// settings over the selection (the whole file without one) in the Waveform editor, as one
    /// undoable edit. Items that are not effects (or have no effect in the app) are left alone.
    #[cfg(all(feature = "media", not(test)))]
    fn run_effect(&mut self, path: &str) -> bool {
        let label = path.rsplit(" > ").next().unwrap_or(path);
        let Some(id) = crate::chain::effect_id(label) else {
            return false;
        };
        let Some(name) = crate::chain::effect_name(id) else {
            return false;
        };
        let multitrack = self.scene == Scene::Multitrack;
        let rate = if multitrack {
            if self.selected_clip.is_none() {
                self.chosen = Some(format!("{name}: select a clip first"));
                return false;
            }
            self.sink.as_ref().map(|s| s.rate())
        } else {
            self.wave_doc.as_ref().map(|d| d.rate)
        };
        let Some(rate) = rate else {
            self.chosen = Some(format!(
                "{name}: open an audio file in the Waveform editor first"
            ));
            return false;
        };
        if let Some(key) = crate::chain::open(id) {
            self.dialog = Some(key);
            self.dialog_fields.clear();
            self.select_open = None;
            self.dialog_texts.clear();
            self.text_focus = None;
            return true;
        }
        if multitrack {
            return self.process_clip(id, &Default::default(), rate);
        }
        match crate::chain::running(id, &Default::default(), rate) {
            Ok(mut f) => self.bake_range(name, false, &mut f),
            Err(e) => {
                self.chosen = Some(format!("{name}: {e}"));
                false
            }
        }
    }

    /// Runs an effect over the selected clip of the Multitrack editor: the clip's audio is
    /// processed into a new audio file in memory and the clip plays that instead, as one undoable
    /// edit. The original file is not touched.
    #[cfg(all(feature = "media", not(test)))]
    fn process_clip(
        &mut self,
        id: &str,
        settings: &std::collections::BTreeMap<String, f64>,
        rate: u32,
    ) -> bool {
        let Some(name) = crate::chain::effect_name(id) else {
            return false;
        };
        let Some((track, index)) = self.selected_clip else {
            return false;
        };
        let Some(clip) = self
            .tracks
            .get(track)
            .and_then(|t| t.clips.get(index))
            .cloned()
        else {
            return false;
        };
        let pcm = clip
            .media
            .and_then(|i| self.media.get(i))
            .and_then(|m| m.as_ref())
            .and_then(|w| self.pcm_of(w));
        let Some(pcm) = pcm else {
            self.chosen = Some(format!("{name}: this clip has no audio that plays"));
            return false;
        };
        // The part of the file the clip plays, run through the effect a piece at a time into a new
        // audio file; the clip then plays that.
        let first = (f64::from(clip.offset) * f64::from(rate)) as u64;
        let last = (((f64::from(clip.offset) + f64::from(clip.natural())) * f64::from(rate))
            as u64)
            .min(pcm.frames());
        let mut run = match crate::chain::running(id, settings, rate) {
            Ok(r) => r,
            Err(e) => {
                self.chosen = Some(format!("{name}: {e}"));
                return false;
            }
        };
        let Some(new) = crate::waveedit::bake_stream(
            last,
            rate,
            &mut |at, out| pcm.read(at, out),
            first,
            last,
            false,
            &mut run,
        ) else {
            self.chosen = Some(format!("{name}: nothing to process"));
            return false;
        };
        // The new file holds the whole source up to the clip's end; the clip starts where it did.
        let wave = std::sync::Arc::new(crate::waveedit::wave_data_audio(&clip.name, &new, rate, 2));
        self.media.push(Some(wave.clone()));
        self.media_src.push((
            self.media.len() - 1,
            crate::audio::MediaSrc::Audio(new.clone(), format!("{} ({name})", clip.name)),
        ));
        self.set_pcm(&wave, new);
        let after = crate::multitrack::DemoClip {
            media: Some(self.media.len() - 1),
            offset: clip.offset,
            ..clip.clone()
        };
        self.edit(crate::edits::Edit::SwapClip {
            track,
            index,
            before: clip,
            after,
            label: name,
        });
        self.chosen = Some(name.to_string());
        true
    }

    /// The settings of the open effect dialog as the person set them: by key, in the effect's units.
    #[cfg(all(feature = "media", not(test)))]
    fn effect_settings(&self, key: &str) -> std::collections::BTreeMap<String, f64> {
        let mut out = std::collections::BTreeMap::new();
        for b in crate::chain::bindings(key).iter().flat_map(|v| v.iter()) {
            let set = self.dialog_fields.get(&b.control).copied();
            let v = match set {
                None => b.default,
                Some(x) if b.toggle => {
                    if x > 0.5 {
                        1.0
                    } else {
                        0.0
                    }
                }
                Some(x) if b.choice => b.min + f64::from(x.round()),
                Some(x) => crate::chain::value_at(b, f64::from(x)),
            };
            out.insert(b.key.to_string(), v);
        }
        out
    }

    /// Keeps the numbers shown beside an effect dialog's controls in step with them.
    #[cfg(all(feature = "media", not(test)))]
    fn refresh_effect_texts(&mut self, key: &str) {
        if !key.starts_with("effect:") {
            return;
        }
        let settings = self.effect_settings(key);
        for b in crate::chain::bindings(key).iter().flat_map(|v| v.iter()) {
            let (Some(at), Some(v)) = (b.value, settings.get(b.key)) else {
                continue;
            };
            let text = if b.toggle {
                if *v >= 0.5 { "On" } else { "Off" }.to_string()
            } else {
                crate::chain::show(*v, b.step, b.unit)
            };
            self.dialog_texts.insert(at, text);
        }
        // A chain slot's settings are heard as they are moved.
        if let Some((track, slot, effect)) = self.chain_edit.clone() {
            if let Some((mut chain, _, clip)) = self.chain_of(track) {
                match slot.filter(|i| *i < chain.len()) {
                    Some(i) => chain[i].params = settings.clone(),
                    None => chain.push(crate::multitrack::Slot {
                        effect,
                        enabled: true,
                        params: settings.clone(),
                        preset: None,
                        ..Default::default()
                    }),
                }
                self.chain_preview = Some((track, clip, chain));
                self.push_chain(track);
            }
        }
    }

    /// Ends the trying of a chain: what was heard goes back to the chain as it is.
    pub fn end_chain_preview(&mut self) {
        self.chain_edit = None;
        if let Some((track, _, _)) = self.chain_preview.take() {
            self.push_chain(track);
        }
    }

    /// Closes the open dialog without doing what it asks.
    pub fn close_dialog(&mut self) {
        self.dialog = None;
        self.end_chain_preview();
    }

    /// The effect dialog's Apply: runs the effect with those settings as one undoable edit.
    #[cfg(all(feature = "media", not(test)))]
    fn apply_effect_dialog(&mut self, key: &str) {
        let id = key.trim_start_matches("effect:").to_string();
        let Some(name) = crate::chain::effect_name(&id) else {
            return;
        };
        let settings = self.effect_settings(key);
        // Opened from a Voice Chain slot: the settings go into the slot.
        if let Some((track, slot, effect)) = self.chain_edit.take() {
            self.chain_preview = None;
            if let Some((mut chain, _, _)) = self.chain_of(track) {
                match slot.filter(|i| *i < chain.len()) {
                    Some(i) => chain[i].params = settings,
                    None => chain.push(crate::multitrack::Slot {
                        effect,
                        enabled: true,
                        params: settings,
                        preset: None,
                        ..Default::default()
                    }),
                }
                self.set_chain(track, chain);
            }
            return;
        }
        if self.scene == Scene::Multitrack {
            if let Some(rate) = self.sink.as_ref().map(|s| s.rate()) {
                self.process_clip(&id, &settings, rate);
            }
            return;
        }
        let Some(rate) = self.wave_doc.as_ref().map(|d| d.rate) else {
            return;
        };
        match crate::chain::running(&id, &settings, rate) {
            Ok(mut f) => {
                self.bake_range(name, false, &mut f);
            }
            Err(e) => self.chosen = Some(format!("{name}: {e}")),
        }
    }

    /// Invert: flips the sign of every sample of the selection.
    pub fn invert_range(&mut self) -> bool {
        self.bake_range("Invert", false, &mut |p, _| p.iter().map(|x| -x).collect())
    }

    /// Reverse: plays the selection backwards.
    pub fn reverse_range(&mut self) -> bool {
        // The range is read from its end and each piece is turned round.
        self.bake_range("Reverse", true, &mut |p, _| p.to_vec())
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
        self.selection = None;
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
        self.edit_doc("Delete Selection", |d| d.delete(a, b))
    }

    /// Crop: keeps only the selected part.
    pub fn crop_selection(&mut self) -> bool {
        let Some((a, b)) = self.doc_range() else {
            return false;
        };
        self.edit_doc("Crop", |d| d.crop(a, b))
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

    /// Normalize: measures the selection (the whole file without one) and raises or lowers it to
    /// the target (kind 0 peak, 1 average, 2 loudness), by the app's own `normalize` rules. The
    /// status line says what was done or why not.
    pub fn normalize(&mut self, kind: usize, target: Option<f64>, per_side: bool) -> bool {
        use crate::normalize::{plan_normalize, NormalizeKind};
        let Some(doc) = self.wave_doc.as_ref() else {
            self.chosen = Some("Nothing to normalize: open an audio file first".into());
            return false;
        };
        let Some(target) = target else {
            self.chosen = Some("Enter a target level to normalize to".into());
            return false;
        };
        let rate = doc.rate;
        let whole = (0, doc.length());
        let (a, b) = self.doc_range().unwrap_or(whole);
        let levels = crate::loudness::measure_sources(&doc.clip_sources(), a, b, rate);
        let kind = [NormalizeKind::Peak, NormalizeKind::Rms, NormalizeKind::Lufs]
            .get(kind)
            .copied()
            .unwrap_or(NormalizeKind::Peak);
        match plan_normalize(&levels, kind, target, per_side) {
            Err(why) => {
                self.chosen = Some(why);
                false
            }
            Ok(plan) if (plan.gains[0] - plan.gains[1]).abs() > 0.005 => {
                self.chosen =
                    Some("Normalizing each side on its own is not in the native window yet".into());
                false
            }
            Ok(plan) => self.edit_doc("Normalize", |d| d.amplify(a, b, plan.gains[0])),
        }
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
        self.edit(crate::edits::Edit::DeleteTrack { index, track });
        self.selected_track = if self.tracks.is_empty() {
            None
        } else {
            Some(index.min(self.tracks.len() - 1))
        };
        self.selected_clip = None;
        true
    }

    /// Save (Multitrack): asks the window to write the session with the changes made here. It is
    /// written beside the opened file as "<name> (native edit).altaudio" and never over it.
    pub fn save_session(&mut self) -> bool {
        #[cfg(all(feature = "media", not(test)))]
        self.capture_plugins();
        let Some((path, _)) = self.session_source.clone() else {
            self.chosen = Some("Nothing to save: open or make a session first".into());
            return false;
        };
        let Some(rate) = self.sink.as_ref().map(|s| s.rate()) else {
            self.chosen = Some("Nothing to save: no sound output to work at".into());
            return false;
        };
        let stem = path.file_stem().map_or_else(
            || "session".to_string(),
            |s| s.to_string_lossy().into_owned(),
        );
        if self.unsaved_new && self.save_to.is_none() {
            // It has no place yet: the window asks for one, then saves.
            self.want_save_as = true;
            return true;
        }
        // A file this window did not write is never written over.
        let target = self
            .save_to
            .clone()
            .unwrap_or_else(|| path.with_file_name(format!("{stem} (native edit).altaudio")));
        self.session_save = Some(SaveRequest {
            original: path,
            target,
            tracks: self.tracks.clone(),
            master: self.master.clone(),
            added: self.media_src.clone(),
            rate,
            keep: self.keep_copies,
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
        self.edit_doc("Cut", |d| d.delete(a, b))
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
        if let Some((a, b)) = self.doc_range() {
            return self.edit_doc("Paste", |d| {
                let before = d.delete(a, b)?;
                if d.paste(&board, a).is_none() {
                    d.doc = before;
                    return None;
                }
                Some(before)
            });
        }
        self.edit_doc("Paste", |d| d.paste(&board, at))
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
            self.dock.is_front("voice-chain"),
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

    /// Cuts the clip under the playhead on the selected track in two.
    pub fn split_at_playhead(&mut self) {
        let at = self.playhead;
        let track = self.selected_clip.map(|c| c.0).or(self.selected_track);
        let Some(track) = track else { return };
        let Some(t) = self.tracks.get(track) else {
            return;
        };
        let found = t
            .clips
            .iter()
            .enumerate()
            .find(|(_, c)| crate::edits::can_split(c, at))
            .map(|(i, c)| (i, c.clone()));
        if let Some((index, orig)) = found {
            self.edit(crate::edits::Edit::SplitClip {
                track,
                index,
                orig,
                at,
            });
        }
    }

    /// Cuts every clip the playhead passes through, on all tracks, as one step. Locked clips too,
    /// as a cut does not move them.
    pub fn split_all_at_playhead(&mut self) {
        let at = self.playhead;
        let mut after = self.tracks.clone();
        let mut cut = 0;
        for t in &mut after {
            let mut i = 0;
            while i < t.clips.len() {
                if crate::edits::can_split(&t.clips[i], at) {
                    let (a, b) = crate::edits::split(&t.clips[i], at);
                    t.clips[i] = a;
                    t.clips.insert(i + 1, b);
                    cut += 1;
                    i += 1;
                }
                i += 1;
            }
        }
        if cut == 0 {
            self.chosen = Some("No clip is under the playhead".into());
            return;
        }
        self.edit(crate::edits::Edit::Arrange {
            tracks_before: self.tracks.clone(),
            tracks_after: after,
            markers_before: self.master.markers.clone(),
            markers_after: self.master.markers.clone(),
            label: "Split All Clips",
        });
        self.selected_clip = None;
    }

    /// What the selected clip alone sounds like (its gain, fades and chains, and its track's
    /// fader), starting at zero. Mute and solo do not silence it: it was asked for by name.
    pub fn selected_clip_sources(&mut self, rate: u32) -> Vec<crate::sound::Source> {
        let Some((i, j)) = self.selected_clip else {
            return Vec::new();
        };
        let Some(mut clip) = self.tracks.get(i).and_then(|t| t.clips.get(j)).cloned() else {
            return Vec::new();
        };
        clip.start = 0.0;
        clip.muted = false;
        let all = self.tracks.clone();
        for (ti, t) in self.tracks.iter_mut().enumerate() {
            t.solo = false;
            t.muted = false;
            t.clips = if ti == i {
                vec![clip.clone()]
            } else {
                Vec::new()
            };
        }
        let out = self.mix_sources(rate);
        self.tracks = all;
        out
    }

    /// One WAV per track that has clips and is not muted, each as long as the whole mix so they
    /// line up in another program. Nothing is written over a file that is there.
    pub fn stem_requests(
        &mut self,
        folder: &std::path::Path,
        rate: u32,
    ) -> Result<Vec<ExportRequest>, String> {
        let safe = |name: &str| {
            let cleaned: String = name
                .chars()
                .map(|c| {
                    if c.is_control() || "<>:\"/\\|?*".contains(c) {
                        ' '
                    } else {
                        c
                    }
                })
                .collect();
            let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
            if cleaned.is_empty() {
                "Track".to_string()
            } else {
                cleaned
            }
        };
        let all = self.tracks.clone();
        let wanted: Vec<usize> = (0..all.len())
            .filter(|i| !all[*i].muted && all[*i].clips.iter().any(|c| !c.muted))
            .collect();
        let end = all
            .iter()
            .flat_map(|t| &t.clips)
            .map(|c| c.start + c.length)
            .fold(0.0_f32, f32::max);
        let total = (f64::from(end) * f64::from(rate)) as u64;
        let session = safe(&self.name);
        let mut out = Vec::new();
        for (n, i) in wanted.iter().enumerate() {
            for (ti, t) in self.tracks.iter_mut().enumerate() {
                t.solo = false;
                if ti != *i {
                    t.clips.clear();
                }
            }
            let mut sources = self.mix_sources(rate);
            self.tracks = all.clone();
            let Some(mut pad) = sources.first().cloned() else {
                continue;
            };
            // A silent frame at the very end, so every stem has the session's length.
            pad.start = total.saturating_sub(1);
            pad.offset = 0;
            pad.frames = 1;
            pad.gain = 0.0;
            pad.env = None;
            sources.push(pad);
            let path = folder.join(format!(
                "{session} - {:02} {}.wav",
                n + 1,
                safe(&all[*i].name)
            ));
            if path.exists() {
                return Err(format!(
                    "{} already exists: pick another folder (nothing is written over a file)",
                    path.display()
                ));
            }
            out.push(ExportRequest {
                path,
                what: ExportWhat::Mix(sources),
                rate,
                cues: Vec::new(),
            });
        }
        if out.is_empty() {
            return Err("No unmuted tracks with audio that plays".into());
        }
        Ok(out)
    }

    /// The rate of the sound output, when there is one.
    pub fn output_rate(&self) -> Option<u32> {
        self.sink.as_ref().map(|s| s.rate())
    }

    /// Moves the dragged edge or fade handle of a clip to the time `t`.
    fn drag_zone(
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
            Zone::FadeIn => {
                // The handle is drawn a little inside the clip from the fade's end.
                let at = t - 10.0 / self.mt_view.pps - before.start;
                c.look.fade_in.length = at.clamp(0.0, before.length);
            }
            Zone::FadeOut => {
                let at = end - t - 10.0 / self.mt_view.pps;
                c.look.fade_out.length = at.clamp(0.0, before.length);
            }
        }
        c.look.fade_in.length = c.look.fade_in.length.min(c.length);
        c.look.fade_out.length = c.look.fade_out.length.min(c.length);
    }

    /// A dragged clip was let go: one undo step, with the crossfades it made or took away.
    fn finish_move(
        &mut self,
        before: Vec<crate::multitrack::DemoTrack>,
        i: usize,
        j: usize,
        from: f32,
    ) {
        let Some(c) = self.tracks.get(i).and_then(|t| t.clips.get(j)) else {
            return;
        };
        let stayed = self.drag_home == Some((i, j));
        if stayed && (c.start - from).abs() <= 1e-4 {
            return;
        }
        let to = c.start;
        let mut after = self.tracks.clone();
        if self.choices.crossfade {
            crate::choices::crossfade(before.get(i), &mut after[i], j);
        }
        let several = self.chosen_clips().len() > 1;
        let fades = |t: &[crate::multitrack::DemoTrack]| {
            t[i].clips.iter().map(|c| c.look).collect::<Vec<_>>()
        };
        if stayed && !several && fades(&after) == fades(&self.tracks) {
            self.record(crate::edits::Edit::MoveClip {
                track: i,
                index: j,
                from,
                to,
            });
            return;
        }
        self.tracks = before.clone();
        let markers = self.master.markers.clone();
        self.edit(crate::edits::Edit::Arrange {
            tracks_before: before,
            tracks_after: after,
            markers_before: markers.clone(),
            markers_after: markers,
            label: if stayed {
                "Move Clip"
            } else {
                "Move Clip to Track"
            },
        });
        self.selected_clip = Some((i, j));
    }

    fn commit_clip(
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
            history: None,
            live: false,
            own: false,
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
    pub fn list_session_files(&mut self, paths: &[String]) {
        self.files.retain(|f| {
            f.of_session
                .as_ref()
                .is_none_or(|w| !std::sync::Arc::ptr_eq(w, &f.wave))
        });
        for (i, path) in paths.iter().enumerate() {
            let Some(Some(wave)) = self.media.get(i).cloned() else {
                continue;
            };
            let path = std::path::PathBuf::from(path);
            if self.files.iter().any(|f| f.path.as_ref() == Some(&path)) {
                continue;
            }
            let rate = self.sink.as_ref().map_or(48_000, |s| s.rate());
            let doc = self
                .pcm_of(&wave)
                .map(|pcm| crate::waveedit::WaveDoc::new(&wave.name, pcm, rate, wave.channels));
            self.files.push(FileRow {
                history: None,
                live: false,
                own: false,
                name: wave.name.clone(),
                path: Some(path),
                chain: Default::default(),
                of_session: Some(wave.clone()),
                wave,
                doc,
            });
        }
        self.selected_file = None;
    }

    /// Opens the file in row `i` of the Files panel in the Waveform editor.
    pub fn open_file(&mut self, i: usize) {
        let Some(f) = self.files.get(i) else { return };
        self.wave = f.wave.clone();
        self.wave_doc = f.doc.clone();
        self.zoom = None;
        self.selection = None;
        self.playhead = 0.0;
        self.end = f.wave.length as f32 / f.wave.rate.max(1) as f32;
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
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            self.roll_double(at);
            return;
        }
        if self.large_video_covers(w, h, at) {
            return;
        }
        if self.corner_double(w, h, at) || self.dial_double(w, h, at) {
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
                            c.look.fade_in.length = 0.0;
                        } else {
                            c.look.fade_out.length = 0.0;
                        }
                        self.commit_clip(i, j, before, z);
                    }
                }
                return;
            }
            if self.line_double(w, h, at) {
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
                    if let Err(e) = self.open_clip_at((i, j)) {
                        self.chosen = Some(e);
                    }
                    return;
                }
            }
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
        if layout(w, h).markers.contains(at) {
            if let Some(crate::panels::MarkersHit::Row(id)) = crate::panels::markers_hit(
                layout(w, h).markers,
                &self.master.markers,
                &self.marker_query,
                at,
            ) {
                if let Some(m) = self.master.markers.iter().find(|m| m.id == id) {
                    self.picked_markers = vec![id.clone()];
                    self.marker_edit = Some((id, m.name.clone(), true));
                    return;
                }
            }
        }
        // The dial beside a gain box goes back to 0 dB.
        if self.scene == Scene::Multitrack && layout(w, h).voice.contains(at) {
            let v = layout(w, h).voice;
            if let Some(track) = self.chain_target() {
                if let Some((_, mut levels, _)) = self.chain_of(track) {
                    let (x0, top) = (v.min.x, v.min.y);
                    if r(x0 + 61.0, top + 295.0, x0 + 79.0, top + 313.0).contains(at) {
                        levels.input_db = 0.0;
                        self.set_levels(track, levels);
                        return;
                    }
                    if r(x0 + 61.0, top + 318.0, x0 + 79.0, top + 336.0).contains(at) {
                        levels.output_db = 0.0;
                        self.set_levels(track, levels);
                        return;
                    }
                }
            }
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
            _ => self.remove_picked_file(),
        }
    }

    /// Takes the picked file off the Files list. The file on disk is not touched. The file the
    /// editor is showing stays, since closing it here could lose edits that are not saved.
    fn remove_picked_file(&mut self) {
        let Some(i) = self.selected_file.filter(|i| *i < self.files.len()) else {
            self.chosen = Some("Pick a file in the list first".into());
            return;
        };
        if std::sync::Arc::ptr_eq(&self.files[i].wave, &self.wave) {
            self.chosen = Some("That file is open in the editor. Open another one first".into());
            return;
        }
        self.files.remove(i);
        self.selected_file = None;
    }

    /// The power button under the Voice Chain: every effect off when any is on, else all on. One
    /// undo step.
    fn toggle_all_effects(&mut self) {
        let Some(track) = self.chain_target() else {
            return;
        };
        let Some((mut chain, _, _)) = self.chain_of(track) else {
            return;
        };
        let on = !chain.iter().any(|s| s.enabled);
        for slot in &mut chain {
            slot.enabled = on;
        }
        self.set_chain(track, chain);
    }

    /// The Video tab is the one in front of the left bottom group.
    fn video_tab_front(&self) -> bool {
        self.dock.is_front("video")
    }

    /// Whether the large video view is up and over `at`, so nothing under it takes the pointer.
    fn large_video_covers(&self, w: f32, h: f32, at: Pos2) -> bool {
        self.video_large
            && self.video_tab_front()
            && large_video_box(layout(w, h).editor).contains(at)
    }

    fn file_row_at(&self, w: f32, h: f32, at: Pos2) -> Option<usize> {
        let l = layout(w, h);
        if !l.files.contains(at) {
            return None;
        }
        let i = ((at.y - (l.files.min.y + 92.0)) / 20.0).floor();
        if i < 0.0 || at.y > l.files.max.y - 46.0 {
            return None;
        }
        self.shown_files().get(i as usize).copied()
    }

    /// A menu item was chosen (by click or by its shortcut): opens its dialog if it has one and does
    /// what the native window can do for it. Everything else is only noted.
    pub fn choose(&mut self, path: &str, w: f32, h: f32) {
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
        if path == "File > Export > Selected Clips..." {
            if self.scene != Scene::Multitrack || self.selected_clip.is_none() {
                self.chosen = Some("Select a clip first".into());
                return;
            }
            self.choose("File > Export > Session Mixdown...", w, h);
            self.export_clip_only = true;
            return;
        }
        self.export_clip_only = false;
        // A file's markers are not in this window yet, and the list here is the session's.
        if self.scene == Scene::Waveform && path.starts_with("Edit > Markers > ") {
            self.file_marker_command(path);
            return;
        }
        if path == "File > Export > Time Selection..." {
            let Some(range) = self
                .mt_selection
                .filter(|_| self.scene == Scene::Multitrack)
            else {
                self.chosen = Some("Drag across empty space to select a time range.".into());
                return;
            };
            self.choose("File > Export > Session Mixdown...", w, h);
            self.export_range = Some(range);
            return;
        }
        self.export_range = None;
        if path == "File > Export > Track Stems..." {
            if self.scene != Scene::Multitrack {
                self.chosen = Some("Open a session in the Multitrack editor first".into());
            } else {
                self.want_stems = true;
            }
            return;
        }
        if self.profile_command(path) || self.quick_command(path) {
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        {
            if path.starts_with("File > Export") || path.starts_with("Multitrack > Bounce") {
                self.capture_plugins();
            }
            if self.spectrum_command(path)
                || self.plug_command(path)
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
        // These two measure and act at once: no dialog.
        if path == crate::videoops::MIXDOWN && self.master.video.is_some() {
            self.want_video_mix = true;
            return;
        }
        if path == crate::mics::BREATHS {
            self.chosen = Some(path.to_string());
            self.mark_breaths();
            return;
        }
        if path == crate::mics::BALANCE || path == crate::mics::SYNC {
            self.chosen = Some(path.to_string());
            if path == crate::mics::BALANCE {
                self.speaker_balance();
            } else {
                self.sync_tracks();
            }
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if path == crate::chapters_export::KEY {
            if self.master.markers.is_empty() || self.scene != Scene::Multitrack {
                self.chosen = Some("There are no markers to export".into());
                return;
            }
            // The Chapter markers only choice is on when there are chapters; the list shows the first
            // format.
            self.dialog_fields.clear();
            let (arrow, only, all) = crate::chapters_export::field_ops();
            let chapters = crate::chapters_export::has_chapters(&self.master.markers);
            self.dialog_fields.insert(arrow, 0.0);
            self.dialog_fields
                .insert(only, if chapters { 1.0 } else { 0.0 });
            self.dialog_fields
                .insert(all, if chapters { 0.0 } else { 1.0 });
            self.refresh_chapters_dialog();
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.open_modal(path) {
            return;
        }
        if crate::dialogs::dialog_for(self.scene, path).is_some() {
            self.dialog = Some(path.to_string());
            #[cfg(all(feature = "media", not(test)))]
            let kept = (path == crate::chapters_export::KEY).then(|| self.dialog_fields.clone());
            #[cfg(not(all(feature = "media", not(test))))]
            let kept: Option<crate::dialogs::Fields> = None;
            self.dialog_fields.clear();
            if let Some(k) = kept {
                self.dialog_fields = k;
            }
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
            "View > Waveform Editor" => self.set_scene(Scene::Waveform),
            "View > Multitrack Editor" => self.set_scene(Scene::Multitrack),
            p if p.starts_with("Edit > Markers > ") && self.scene != Scene::Multitrack => {}
            "Edit > Markers > Add Cue Marker" => {
                self.add_marker(crate::multitrack::MarkKind::Cue, "Marker", "Add Marker");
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
                if let [id] = self.picked_markers.as_slice() {
                    if let Some(m) = self.master.markers.iter().find(|m| &m.id == id) {
                        self.marker_edit = Some((id.clone(), m.name.clone(), true));
                        self.show_panel("markers");
                    }
                }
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
            // A file this window did not write is never written over: Save asks where to put a copy.
            "File > Save Audio" => self.choose("File > Save Audio As...", w, h),
            "File > Save Selection As..." | "File > Export > Save Selection As..."
                if self.scene == Scene::Waveform =>
            {
                match self.doc_range() {
                    Some(range) => {
                        self.choose("File > Save Audio As...", w, h);
                        self.save_range = Some(range);
                        for text in self.dialog_texts.values_mut() {
                            *text = text.replace(" (edited)", " (selection)");
                        }
                    }
                    None => self.chosen = Some("Make a selection first".into()),
                }
            }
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
                #[cfg(all(feature = "media", not(test)))]
                if self.dialog.is_none() && path.starts_with("Effects > ") {
                    self.run_effect(path);
                }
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

    pub(crate) fn set_scene(&mut self, scene: Scene) {
        if self.scene != scene {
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
                        ("Markers", _) => row.disabled = true,
                        ("Zero Crossings", "Snap Selection to Zero Crossings") => {
                            row.disabled = !picked
                        }
                        ("Select", "Deselect All" | "Clear Time Selection")
                        | ("Export", "Save Selection As...")
                        | ("Zoom", "Zoom to Selection") => row.disabled = !picked,
                        _ => {}
                    }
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
        for menu in &mut menus {
            self.check_rows(menu);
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
                                    | ("Edit", "Silence Time Selection in Selected Clips")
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
        self.shortcuts.show(&mut menus);
        for d in menus.iter_mut().flat_map(|m| m.subs.values_mut()) {
            for row in &mut d.rows {
                if let Some(on) = crate::skin::mark(&row.label, self.theme) {
                    row.check = if on { "\u{2713}" } else { "" }.into();
                }
            }
        }
        #[cfg(all(feature = "media", not(test)))]
        crate::favs::show(&self.favs, &mut menus);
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
        if self.small_type(t) {
            return;
        }
        if let Some((_, text, fresh)) = self.marker_edit.as_mut() {
            if std::mem::take(fresh) {
                text.clear();
            }
            text.extend(t.chars().filter(|c| !c.is_control()));
            return;
        }
        if self.marker_search {
            self.marker_query
                .extend(t.chars().filter(|c| !c.is_control()));
            return;
        }
        if let Some((_, text, fresh)) = self.level_edit.as_mut() {
            if std::mem::take(fresh) {
                text.clear();
            }
            text.extend(
                t.chars()
                    .filter(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')),
            );
            return;
        }
        if let Some(i) = self.text_focus {
            if self.dialog.is_some() {
                self.dialog_texts
                    .entry(i)
                    .or_default()
                    .extend(t.chars().filter(|c| !c.is_control()));
            }
        }
    }

    /// Enter in the Description box of the Publish Package dialog starts a new line (the box is
    /// several lines tall, as the page's is).
    pub fn newline(&mut self) {
        if self.dialog.as_deref() != Some("File > Publish Package...") {
            return;
        }
        if let (Some(i), Some(d)) = (
            self.text_focus,
            crate::dialogs::dialog_for(self.scene, "File > Publish Package..."),
        ) {
            if matches!(d.ops.get(i), Some(crate::dialogs::Op::Text { h, input: true, .. }) if *h > 50.0)
            {
                self.dialog_texts.entry(i).or_default().push('\n');
            }
        }
    }

    /// Backspace in the dialog's focused text box.
    pub fn backspace(&mut self) {
        if self.small_backspace() {
            return;
        }
        if let Some((_, text, fresh)) = self.marker_edit.as_mut() {
            if std::mem::take(fresh) {
                text.clear();
            } else {
                text.pop();
            }
            return;
        }
        if self.marker_search {
            self.marker_query.pop();
            return;
        }
        if let Some((_, text, fresh)) = self.level_edit.as_mut() {
            if std::mem::take(fresh) {
                text.clear();
            } else {
                text.pop();
            }
            return;
        }
        if let Some(i) = self.text_focus {
            if let Some(t) = self.dialog_texts.get_mut(&i) {
                t.pop();
            }
        }
    }

    /// Enter in a gain box: the typed number is the new level (one undo step); text that is not a
    /// number leaves it as it was.
    pub fn commit_level_edit(&mut self) {
        let Some((input, text, _)) = self.level_edit.take() else {
            return;
        };
        let Some(track) = self.chain_target() else {
            return;
        };
        let Ok(v) = text.trim().trim_end_matches("dB").trim().parse::<f32>() else {
            return;
        };
        let Some((_, mut levels, _)) = self.chain_of(track) else {
            return;
        };
        let v = v.clamp(-24.0, 24.0);
        if input {
            levels.input_db = v;
        } else {
            levels.output_db = v;
        }
        self.set_levels(track, levels);
    }

    /// Enter in a marker's name box: the typed name is kept (one undo step); an empty one is not.
    pub fn commit_marker_edit(&mut self) {
        let Some((id, text, _)) = self.marker_edit.take() else {
            return;
        };
        let name = text.trim().to_string();
        if name.is_empty() {
            return;
        }
        let after: Vec<_> = self
            .master
            .markers
            .iter()
            .map(|m| {
                if m.id == id {
                    crate::multitrack::DemoMarker {
                        name: name.clone(),
                        ..m.clone()
                    }
                } else {
                    m.clone()
                }
            })
            .collect();
        self.change_markers("Rename Marker", after);
    }

    /// Escape in the Markers tab: the name box or the search box lets go.
    pub fn cancel_marker_input(&mut self) {
        self.marker_edit = None;
        self.marker_search = false;
    }

    /// Is a marker's name or the search text being typed?
    pub fn marker_typing(&self) -> bool {
        self.marker_edit.is_some() || self.marker_search
    }

    /// Escape in a gain box: the old level stays.
    pub fn cancel_level_edit(&mut self) {
        self.level_edit = None;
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
        if let Some(d) = self.divider.clone() {
            self.dock.drag_divider(&d, at);
            self.dock_now();
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.roll_dragged(at)
            || self.tempo_dragged(w, h, at)
            || self.midi_dragged(w, h, at)
            || self.auto_dragged(w, h, at)
            || self.space_dragged(w, h, at)
        {
            return;
        }
        if self.edge_dragged(at)
            || self.small_slide(at)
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
        if self.large_video_covers(w, h, at) {
            return;
        }
        if self.levels_drag.is_some() {
            self.drag_mix(layout(w, h).voice, at);
            return;
        }
        if let Some((from, _)) = self.slot_drag {
            let rect = layout(w, h).voice;
            let last = self
                .chain_target()
                .and_then(|t| self.chain_of(t))
                .map_or(0, |c| c.0.len().saturating_sub(1));
            let row = ((at.y - (rect.min.y + 122.0 + 1.0)) / 24.0)
                .floor()
                .max(0.0) as usize;
            self.slot_drag = Some((from, row.min(last).min(6)));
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
            #[cfg(all(feature = "media", not(test)))]
            if let Some(key) = self.dialog.clone() {
                self.refresh_effect_texts(&key);
            }
            return;
        }
        if let Some((before, id, x, moved)) = self.marker_drag.take() {
            let moved = moved || (at.x - x).abs() >= 3.0;
            if moved {
                let t =
                    crate::multitrack::time_at(layout(w, h).editor, self.mt_view, at.x).max(0.0);
                let t = self.snapped(w, h, t, None, Some(&id)).unwrap_or(t);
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
        if let Some((i, j, before, z)) = self.zone_drag.clone() {
            let t = crate::multitrack::time_at(layout(w, h).editor, self.mt_view, at.x);
            let edge = matches!(
                z,
                crate::multitrack::Zone::Start | crate::multitrack::Zone::End
            );
            let t = if edge {
                self.snapped(w, h, t, Some((i, j)), None).unwrap_or(t)
            } else {
                t
            };
            if self.corner.stretch {
                let start = z == crate::multitrack::Zone::Start;
                self.stretch_clip_to(i, j, &before, start, t);
            } else {
                self.drag_zone(i, j, &before, z, t);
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
        if let Some(mut d) = self.range_drag {
            if !d.moved && (at.x - d.start_x).abs() >= 3.0 {
                d.moved = true;
                self.playhead = d.playhead;
            }
            if d.moved {
                let t =
                    crate::multitrack::time_at(layout(w, h).editor, self.mt_view, at.x).max(0.0);
                let t = self.snapped(w, h, t, None, None).unwrap_or(t);
                self.mt_selection = Some((d.anchor.min(t), d.anchor.max(t)));
            }
            self.range_drag = Some(d);
            return;
        }
        if let Some((i, j, from, grab)) = self.clip_drag {
            let l = layout(w, h);
            let start = (crate::multitrack::time_at(l.editor, self.mt_view, at.x) - grab).max(0.0);
            let length = self
                .tracks
                .get(i)
                .and_then(|t| t.clips.get(j))
                .map_or(0.0, |c| c.length);
            let start = self.snapped_clip(w, h, start, length, (i, j));
            if let Some(c) = self.tracks.get_mut(i).and_then(|t| t.clips.get_mut(j)) {
                c.start = start;
            }
            // Several clips move together along their own tracks.
            if self.chosen_clips().len() > 1 {
                self.carry_chosen((i, j));
                return;
            }
            // Over another track, the clip goes there.
            let over = crate::multitrack::row_at(
                l.editor,
                &self.tracks,
                &self.master.buses,
                self.timeline(),
                at.y,
            );
            if let Some(to) = over.filter(|to| *to != i) {
                if self.tracks.get(i).is_some_and(|t| j < t.clips.len()) {
                    let clip = self.tracks[i].clips.remove(j);
                    // Back over its own track it takes its old place in the list.
                    let home = self
                        .drag_home
                        .filter(|(t, _)| *t == to)
                        .map_or(self.tracks[to].clips.len(), |(_, k)| k)
                        .min(self.tracks[to].clips.len());
                    self.tracks[to].clips.insert(home, clip);
                    self.clip_drag = Some((to, home, from, grab));
                    self.selected_clip = Some((to, home));
                    self.selected_track = Some(to);
                }
            }
        }
        if let Some(a) = self.anchor {
            let (_, width, _, _) = self.wave_box(w, h);
            let (_, spp) = self.wave_view().resolved(self.wave.length, width);
            let f = self.wave_frame(w, h, at.x);
            if (f - a).abs() / spp >= 3.0 {
                self.selection = Some((a.min(f), a.max(f)));
            }
        }
    }

    /// The path of the file open in the Waveform editor.
    pub fn open_file_path(&self) -> Option<&std::path::Path> {
        if self.scene != Scene::Waveform {
            return None;
        }
        self.files.get(self.selected_file?)?.path.as_deref()
    }

    /// A right press at `at`: opens the right-click menu of what is there, if it has one.
    pub fn right_click(&mut self, w: f32, h: f32, at: Pos2) {
        #[cfg(all(feature = "media", not(test)))]
        if self.modal.is_some() {
            self.roll_right(at);
            return;
        }
        #[cfg(all(feature = "media", not(test)))]
        if self.favs_right(w, at) {
            return;
        }
        self.open = None;
        self.context = None;
        if self.large_video_covers(w, h, at)
            || self.drive_right(w, h, at)
            || self.mixer_right(w, h, at)
            || self.clock_right(w, h, at)
        {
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
                    self.selected_clip = Some((i, j));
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
                crate::multitrack::Hit::Ruler(t) | crate::multitrack::Hit::VideoBar(t) => {
                    self.ruler_at = t;
                    Some("ruler")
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
        let target = target.or_else(|| {
            let row = r(
                l.files.min.x,
                l.files.min.y + 72.0,
                l.files.max.x,
                l.files.min.y + 92.0,
            );
            (self.scene != Scene::Empty && row.contains(at)).then_some("files")
        });
        if let Some(t) = target {
            self.context = crate::context::open(t, at);
        }
    }

    /// The button was let go.
    pub fn released(&mut self) {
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
        self.tab_released();
        self.line_released();
        // A trim or fade drag becomes one history entry when it is let go.
        if let Some((i, j, before, z)) = self.zone_drag.take() {
            self.commit_clip(i, j, before, z);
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
                    });
                }
            }
        }
        if let Some((from, to)) = self.slot_drag.take() {
            if let Some(track) = self.chain_target() {
                let current = self.chain_of(track).map(|c| c.0).unwrap_or_default();
                if from != to && from < current.len() {
                    let mut chain = current;
                    let slot = chain.remove(from);
                    chain.insert(to.min(chain.len()), slot);
                    self.chain_slot = Some(to);
                    self.set_chain(track, chain);
                } else {
                    #[cfg(all(feature = "media", not(test)))]
                    self.open_slot_settings(track, from);
                }
            }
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
        if let Some(d) = self.range_drag.take() {
            // A press that did not move clears the selection (the playhead already moved).
            if !d.moved {
                self.mt_selection = None;
            }
        }
        if let Some((i, j, from, _)) = self.clip_drag.take() {
            if let Some(before) = self.drag_before.take() {
                self.finish_move(before, i, j, from);
            }
        }
        self.anchor = None;
    }

    /// The pointer moved to `at`: tracks the open menu.
    pub fn pointer_moved(&mut self, at: Pos2) {
        #[cfg(all(feature = "media", not(test)))]
        {
            self.spectrum.hover = Some(at);
        }
        crate::context::pointer_moved(&mut self.context, at, self.size.0, self.size.1);
        let menus = self.live_menus();
        crate::menus::pointer_moved(&menus, &mut self.open, at);
    }

    /// A click at `at` in a window `w` x `h`: selects a track or clip, or moves the playhead.
    pub fn click(&mut self, w: f32, h: f32, at: Pos2) {
        self.last_at = Some(at);
        #[cfg(all(feature = "media", not(test)))]
        if self.in_program && back_button(layout(w, h).status).contains(at) {
            self.back_to_web();
            return;
        }
        if self.small.typing.is_some() {
            self.small_commit();
        }
        self.click_inner(w, h, at);
        #[cfg(all(feature = "media", not(test)))]
        if self.dialog.as_deref() == Some(crate::chapters_export::KEY) {
            self.refresh_chapters_dialog();
        }
    }

    fn click_inner(&mut self, w: f32, h: f32, at: Pos2) {
        #[cfg(all(feature = "media", not(test)))]
        if self.modal_pressed(w, h, at) {
            return;
        }
        if self.level_edit.is_some() {
            let same = self.scene == Scene::Multitrack
                && matches!(
                    (self.panel_hit(layout(w, h).voice, at), &self.level_edit),
                    (Some(PanelHit::Input), Some((true, _, _)))
                        | (Some(PanelHit::Output), Some((false, _, _)))
                );
            if same {
                return;
            }
            self.commit_level_edit();
        }
        if let Some(key) = self.dialog.clone() {
            if let Some((d, _)) = self.dialog_shown(w, h) {
                let d = &d;
                if let Some((i, b, opts, _)) = self.select_open.take() {
                    if let Some(n) = crate::dialogs::list_pick(b, opts.len(), h, at) {
                        self.dialog_fields.insert(i, n as f32);
                        self.refresh_export_ext(&key);
                    }
                    return;
                }
                self.text_focus = None;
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
                        if key == crate::presets::PICKER {
                            self.dialog = None;
                            if label != "Cancel" {
                                self.pick_preset(&label);
                            }
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key.starts_with("effect:") {
                            self.dialog = None;
                            if label == "Apply" {
                                self.apply_effect_dialog(&key);
                            } else {
                                self.end_chain_preview();
                            }
                            return;
                        }
                        if self.settings_act(&key, &label) || self.dialog_act(&key, &label, d) {
                            return;
                        }
                        if key == "File > Check Loudness..." && label == "Measure" {
                            self.measure_loudness(d);
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == crate::chapters_export::KEY && label == "Save..." {
                            self.save_chapters();
                            return;
                        }
                        if matches!(
                            key.as_str(),
                            "File > Publish Package..."
                                | "File > Save Audio As..."
                                | "File > Export > Session Mixdown..."
                        ) && label == "Browse\u{2026}"
                        {
                            self.want_folder = true;
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == "File > Publish Package..." && label == "Make Package" {
                            self.make_package(d);
                            return;
                        }
                        #[cfg(all(feature = "media", not(test)))]
                        if key == "File > Publish Package..." && label == "Scan loudness" {
                            self.scan_for_package(d);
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
                        if key == crate::dials::DIAL_PROMPT
                            || key == crate::mixer::BUS_NAME_PROMPT
                            || key == crate::transport_bar::CLOCK_PROMPT
                            || key == crate::metadata_panel::SET_PROMPT
                        {
                            let text = self.first_text(d);
                            self.dialog = None;
                            self.text_focus = None;
                            if label != "Cancel" {
                                if key == crate::dials::DIAL_PROMPT {
                                    self.dial_typed(&text);
                                } else if key == crate::transport_bar::CLOCK_PROMPT {
                                    self.clock_typed(&text);
                                } else if key == crate::mixer::BUS_NAME_PROMPT {
                                    self.bus_named(&text);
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
                        #[cfg(all(feature = "media", not(test)))]
                        if key == crate::favs::CLEAR_KEY {
                            self.dialog = None;
                            if label == "Remove All" {
                                self.clear_favs();
                            }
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
                        if key == crate::videoops::STARTS_PROMPT {
                            if label != "Cancel" {
                                let text = self.first_text(d);
                                self.set_video_start(&text);
                            }
                            self.dialog = None;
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
                            if label == "Paste" {
                                self.wave_paste_answer(&key, &typed);
                            }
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
                        #[cfg(all(feature = "media", not(test)))]
                        if key.starts_with("ask:replace:") {
                            self.dialog = None;
                            if let Some(mut req) = self.pending_publish.take() {
                                if label == "Replace" {
                                    req.replace = true;
                                    self.publish = Some(req);
                                }
                            }
                            return;
                        }
                        if key == "File > Export > Session Mixdown..." && label == "Export" {
                            let mut texts = d.ops.iter().enumerate().filter_map(|(i, o)| match o {
                                crate::dialogs::Op::Text {
                                    input: true, text, ..
                                } => Some(
                                    self.dialog_texts
                                        .get(&i)
                                        .cloned()
                                        .unwrap_or_else(|| text.clone()),
                                ),
                                _ => None,
                            });
                            let (name, place) = (
                                texts.next().unwrap_or_default(),
                                texts.next().unwrap_or_default(),
                            );
                            self.dialog = None;
                            let Some(rate) = self.sink.as_ref().map(|s| s.rate()) else {
                                self.chosen =
                                    Some("No sound output: the session cannot be mixed".into());
                                return;
                            };
                            let mut sources = if self.export_clip_only {
                                self.selected_clip_sources(rate)
                            } else {
                                self.mix_sources(rate)
                            };
                            if let Some((a, b)) = self.export_range {
                                let at = |t: f32| (f64::from(t) * f64::from(rate)).round() as u64;
                                let (a, b) = (at(a), at(b));
                                sources.retain_mut(|s| {
                                    let from = s.start.max(a);
                                    let to = (s.start + s.frames).min(b);
                                    if to <= from {
                                        return false;
                                    }
                                    s.offset += from - s.start;
                                    s.frames = to - from;
                                    s.start = from - a;
                                    true
                                });
                            }
                            if sources.is_empty() {
                                self.chosen =
                                    Some("Nothing to export: no clip has audio that plays".into());
                                return;
                            }
                            if place.trim().is_empty() || place.trim() == "Choose a folder" {
                                self.chosen =
                                    Some("Type the folder to save to in the Location box".into());
                                return;
                            }
                            let ext = self.export_ext(d);
                            let name = if name.to_lowercase().ends_with(&format!(".{ext}")) {
                                name
                            } else {
                                format!("{name}.{ext}")
                            };
                            let target = std::path::Path::new(place.trim()).join(name);
                            if target.exists() {
                                self.chosen = Some(format!(
                                    "{} already exists: pick another name (nothing is written over a file)",
                                    target.display()
                                ));
                                return;
                            }
                            self.export = Some(ExportRequest {
                                path: target,
                                what: ExportWhat::Mix(sources),
                                rate,
                                cues: Vec::new(),
                            });
                            return;
                        }
                        if key == "File > Save Audio As..." && label == "Save" {
                            let text = |n: usize| {
                                d.ops
                                    .iter()
                                    .enumerate()
                                    .filter_map(|(i, o)| match o {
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
                                    .nth(n)
                                    .unwrap_or_default()
                            };
                            let (name, place) = (text(0), text(1));
                            let pcm = self.wave_doc.as_ref().map(|d| d.clip_sources());
                            let rate = self.wave_doc.as_ref().map(|d| d.rate);
                            self.dialog = None;
                            if let (Some(pcm), Some(rate)) = (pcm, rate) {
                                let ext = self.export_ext(d);
                                let name = if name.to_lowercase().ends_with(&format!(".{ext}")) {
                                    name
                                } else {
                                    format!("{name}.{ext}")
                                };
                                let target = std::path::Path::new(place.trim()).join(name);
                                if target.exists() {
                                    self.chosen = Some(format!(
                                        "{} already exists: pick another name (nothing is written over a file)",
                                        target.display()
                                    ));
                                    return;
                                }
                                // The file's markers go with it; with a selection, those inside.
                                let mut cues =
                                    self.wave_doc.as_ref().map(|d| d.cues()).unwrap_or_default();
                                if let Some((a, b)) = self.save_range {
                                    cues.retain(|c| c.0 >= a && c.0 < b);
                                    for c in &mut cues {
                                        c.1 = c.1.min(b - c.0);
                                        c.0 -= a;
                                    }
                                }
                                let what = match self.save_range.take() {
                                    Some((a, b)) => {
                                        let mut out = vec![0.0; (b - a) as usize * 2];
                                        crate::sound::mix_into(
                                            &pcm,
                                            a,
                                            &mut out,
                                            &mut Vec::new(),
                                            false,
                                        );
                                        ExportWhat::Audio(crate::audio::Audio::from(out))
                                    }
                                    None => ExportWhat::Mix(pcm),
                                };
                                self.export = Some(ExportRequest {
                                    path: target,
                                    what,
                                    rate,
                                    cues,
                                });
                            } else {
                                self.chosen =
                                    Some("Nothing to save: open an audio file first".into());
                            }
                            return;
                        }
                        if key == "Effects > Amplitude > Normalize..." && label == "Normalize" {
                            let kind_at = d
                                .ops
                                .iter()
                                .position(|o| matches!(o, crate::dialogs::Op::Arrow { .. }));
                            let kind = kind_at
                                .map(|i| match (self.dialog_fields.get(&i), &d.ops[i]) {
                                    (Some(v), _) => *v as usize,
                                    (None, crate::dialogs::Op::Arrow { sel, .. }) => *sel,
                                    _ => 0,
                                })
                                .unwrap_or(0);
                            let target = d
                                .ops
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
                                .and_then(|t| t.trim().parse::<f64>().ok());
                            let per_side = d
                                .ops
                                .iter()
                                .enumerate()
                                .find_map(|(i, o)| match o {
                                    crate::dialogs::Op::Check { on, .. } => {
                                        Some(self.dialog_fields.get(&i).map_or(*on, |v| *v > 0.5))
                                    }
                                    _ => None,
                                })
                                .unwrap_or(false);
                            self.dialog = None;
                            self.normalize(kind, target, per_side);
                            return;
                        }
                        if key == "Effects > Pitch and Time > Stretch Selection or File..."
                            && label == "OK"
                        {
                            let seconds = d
                                .ops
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
                                .and_then(|t| crate::waveedit::parse_length(&t));
                            self.dialog = None;
                            match seconds {
                                Some(s) => {
                                    self.stretch_to(s);
                                }
                                None => {
                                    self.chosen =
                                        Some("Enter a new length, such as 90 or 1:30".into())
                                }
                            }
                            return;
                        }
                        if key == "Effects > Amplitude > Amplify..." && label == "OK" {
                            let db = d
                                .ops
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
                                .and_then(|t| t.trim().parse::<f64>().ok());
                            self.dialog = None;
                            if let Some(db) = db {
                                if self.amplify_range(db) {
                                    return;
                                }
                            }
                        }
                        self.chosen = Some(format!("{key} > {label}"));
                        self.dialog = None;
                    }
                    crate::dialogs::Outcome::Outside => {
                        self.end_chain_preview();
                        self.dialog = None;
                        self.select_open = None;
                        self.dialog_texts.clear();
                        self.text_focus = None;
                    }
                    crate::dialogs::Outcome::Kept => {
                        let edited = crate::dialogs::edit_field(d, &mut self.dialog_fields, at);
                        #[cfg(all(feature = "media", not(test)))]
                        self.refresh_effect_texts(&key);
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
                    let said = self.chosen.clone();
                    match what.as_str() {
                        "clip > Delete Clip" => self.delete_selected(),
                        "clip > Split at Playhead" => self.split_at_playhead(),
                        #[cfg(all(feature = "media", not(test)))]
                        "ruler > Add Tempo Change at Nearest Bar" => {
                            self.add_tempo_at(self.ruler_at);
                        }
                        _ => {
                            self.clip_command(&what);
                        }
                    }
                    if self.chosen == said {
                        self.chosen = Some(what);
                    }
                }
                crate::context::Outcome::Kept | crate::context::Outcome::Closed => {}
            }
            return;
        }
        let menus = self.live_menus();
        match crate::menus::pressed(&menus, &mut self.open, at) {
            crate::menus::Outcome::Handled => return,
            crate::menus::Outcome::Chose(what) => {
                self.choose(&what, w, h);
                return;
            }
            crate::menus::Outcome::Ignored => {}
        }
        {
            if self.tab_list_pressed(at) {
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
        if self.video_tab_front() {
            if self.large_video_covers(w, h, at) {
                self.video_large = false;
                return;
            }
            if let Some(i) = crate::videoops::buttons(layout(w, h).video)
                .iter()
                .position(|b| b.contains(at))
            {
                self.video_button(i);
                return;
            }
            if small_video_box(layout(w, h).video).contains(at) {
                self.video_large = !self.video_large;
                return;
            }
        }
        if layout(w, h).libs.contains(at) {
            self.libs_click(layout(w, h).libs, at);
            return;
        }
        if layout(w, h).batch.contains(at) {
            self.batch_click(layout(w, h).batch, at);
        }
        if layout(w, h).quickpass.contains(at) {
            self.quickpass_click(layout(w, h).quickpass, at);
            return;
        }
        if matches!(self.scene, Scene::Multitrack | Scene::Waveform)
            && self.dock.is_front("voice-chain")
        {
            let l = layout(w, h);
            if self.scene == Scene::Waveform {
                let [apply, clear] = crate::panels::VoicePlaces::wave_buttons(l.voice);
                if apply.contains(at) {
                    self.apply_wave_chain();
                    return;
                }
                if clear.contains(at) {
                    self.set_chain(crate::multitrack::WAVE, Vec::new());
                    return;
                }
            }
            let (x0, y) = (l.voice.min.x, l.voice.min.y + 31.0);
            if self.scene == Scene::Multitrack
                && self.selected_track.is_some_and(|t| t < self.tracks.len())
                && at.y >= y
                && at.y < y + 25.0
            {
                if at.x >= x0 + 37.0 && at.x < x0 + 133.0 {
                    if self.selected_track == Some(crate::multitrack::MASTER) {
                        return;
                    }
                    self.clip_scope = true;
                    self.chain_slot = None;
                    return;
                }
                if at.x >= x0 + 133.0 && at.x < x0 + 229.0 {
                    self.clip_scope = false;
                    self.chain_slot = None;
                    return;
                }
            }
            if let Some(hit) = self.panel_hit(l.voice, at) {
                self.panel_pressed(hit, l.voice, at);
                return;
            }
            if let Some((row, part)) = self.slot_row_at(l.voice, at) {
                self.slot_clicked(row, part);
                return;
            }
            if !l.voice.contains(at) {
                self.chain_slot = None;
            }
        }
        {
            let l = layout(w, h);
            if l.markers.contains(at) {
                // A press anywhere else keeps a name being typed.
                let hit = crate::panels::markers_hit(
                    l.markers,
                    &self.master.markers,
                    &self.marker_query,
                    at,
                );
                if let Some((id, _, _)) = &self.marker_edit {
                    if hit != Some(crate::panels::MarkersHit::Row(id.clone())) {
                        self.commit_marker_edit();
                    }
                }
                self.marker_search = hit == Some(crate::panels::MarkersHit::Search);
                match hit {
                    Some(crate::panels::MarkersHit::Search) => {}
                    Some(crate::panels::MarkersHit::Type(id)) => {
                        let kinds = crate::multitrack::MarkKind::ALL;
                        let after: Vec<_> = self
                            .master
                            .markers
                            .iter()
                            .map(|m| {
                                if m.id == id {
                                    let next = kinds[(kinds
                                        .iter()
                                        .position(|k| *k == m.kind)
                                        .unwrap_or(0)
                                        + 1)
                                        % kinds.len()];
                                    crate::multitrack::DemoMarker {
                                        kind: next,
                                        ..m.clone()
                                    }
                                } else {
                                    m.clone()
                                }
                            })
                            .collect();
                        self.picked_markers = vec![id];
                        self.change_markers("Marker Type", after);
                    }
                    Some(crate::panels::MarkersHit::AddCue) => {
                        self.choose("Edit > Markers > Add Cue Marker", w, h);
                    }
                    Some(crate::panels::MarkersHit::AddRange) => {
                        self.choose("Edit > Markers > Add Range Marker", w, h);
                    }
                    Some(crate::panels::MarkersHit::Delete) => self.delete_picked_markers(),
                    Some(crate::panels::MarkersHit::DeleteAll) => self.delete_all_markers(),
                    Some(crate::panels::MarkersHit::Row(id)) => {
                        if self.marker_edit.as_ref().map(|e| &e.0) != Some(&id) {
                            self.picked_markers = vec![id];
                        }
                    }
                    Some(crate::panels::MarkersHit::Remove(id)) => {
                        self.picked_markers = vec![id];
                        self.delete_picked_markers();
                    }
                    None => {}
                }
                return;
            }
        }
        {
            let l = layout(w, h);
            if l.history.contains(at) {
                let row = ((at.y - (l.history.min.y + 24.0 + 4.0)) / 22.0).floor();
                if row >= 0.0 {
                    self.jump_to(row as usize);
                }
                return;
            }
        }
        if let Some(i) = self.file_row_at(w, h, at) {
            self.selected_file = Some(i);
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
        if matches!(self.scene, Scene::Multitrack | Scene::Waveform)
            && chain_power(l.voice).contains(at)
        {
            self.toggle_all_effects();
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
                self.scene = if wave {
                    Scene::Waveform
                } else {
                    Scene::Multitrack
                };
                self.tool = default_tool(self.scene);
                self.follow_history();
                self.open = None;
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
            let (x0, width, top, bottom) = self.wave_box(w, h);
            // The time ruler sits just above the lanes.
            if at.y >= top - 22.0 && at.y < top && at.x >= x0 && at.x < x0 + width as f32 {
                let f = self.wave_frame(w, h, at.x);
                self.scrub_begin((f / f64::from(self.wave.rate.max(1))) as f32);
                return;
            }
            if at.y >= top && at.y < bottom && at.x >= x0 && at.x < x0 + width as f32 {
                let f = self.wave_frame(w, h, at.x);
                self.anchor = Some(f);
                self.selection = None;
                self.playhead = (f / f64::from(self.wave.rate.max(1))) as f32;
                if self.playing {
                    self.sync_sound();
                }
            }
            return;
        }
        if self.scene != Scene::Multitrack {
            return;
        }
        if self.stretch_pressed(w, h, at) {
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
            && self.line_pressed(w, h, at)
        {
            return;
        }
        if let Some((i, j, z)) = zone {
            if let Some(c) = self.tracks.get(i).and_then(|t| t.clips.get(j)) {
                if !c.locked {
                    self.selected_track = Some(i);
                    self.selected_clip = Some((i, j));
                    self.zone_drag = Some((i, j, c.clone(), z));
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
            crate::multitrack::Hit::Header(i) | crate::multitrack::Hit::Lane(i) => {
                self.selected_track = Some(i);
                self.selected_clip = None;
                // With the Time Selection tool a drag on empty lane space selects a stretch of time.
                if self.tool == 5
                    && matches!(
                        crate::multitrack::hit(
                            l.editor,
                            &self.tracks,
                            &self.master.buses,
                            self.timeline(),
                            at
                        ),
                        crate::multitrack::Hit::Lane(_)
                    )
                {
                    self.range_drag = Some(RangeDrag {
                        anchor: crate::multitrack::time_at(l.editor, self.mt_view, at.x).max(0.0),
                        start_x: at.x,
                        moved: false,
                        playhead: self.playhead,
                    });
                }
            }
            crate::multitrack::Hit::Clip(i, j) => {
                self.selected_track = Some(i);
                if self.pick_clip((i, j)) {
                    return;
                }
                let at_s = crate::multitrack::time_at(l.editor, self.mt_view, at.x);
                if let Some(c) = self.tracks.get(i).and_then(|t| t.clips.get(j)) {
                    if !c.locked {
                        self.clip_drag = Some((i, j, c.start, at_s - c.start));
                        self.drag_before = Some(self.tracks.clone());
                        self.drag_home = Some((i, j));
                    }
                }
            }
            crate::multitrack::Hit::Button(i, k) => {
                self.selected_track = Some(i);
                self.press_toggle(i, k);
            }
            crate::multitrack::Hit::Ruler(t) => {
                // A marker's flag is picked up (a click on it goes to it).
                let px = 1.0 / self.mt_view.pps;
                if let Some(m) = self
                    .master
                    .markers
                    .iter()
                    .find(|m| t >= m.position - 3.0 * px && t <= m.position + 9.0 * px)
                {
                    self.marker_drag =
                        Some((self.master.markers.clone(), m.id.clone(), at.x, false));
                    self.picked_markers = vec![m.id.clone()];
                    return;
                }
                // A click or drag on the ruler moves the playhead, as on the web's ruler. A
                // drag on empty lane space with the Time Selection tool selects time.
                self.mt_selection = None;
                self.scrub_begin(t.max(0.0));
            }
            crate::multitrack::Hit::VideoBar(t) => self.video_bar_pressed(w, h, at, t),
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
    crate::dock::set_now(&view.dock);
    let (panel_chain, panel_levels) = view
        .chain_target()
        .and_then(|t| view.chain_of(t))
        .map(|(c, l, _)| (c, l))
        .unwrap_or_default();
    let scene = view.scene;
    let l = layout(w, h);
    let painter = ctx.layer_painter(egui::LayerId::background());
    let p = P { p: &painter };

    // Gutter between everything.
    p.rect(r(0.0, 0.0, w, h), GUTTER);

    let menus = view.live_menus();
    menu_bar(&p, &l, w, &menus);
    let strip_on = view.wave_view_lights();
    tool_strip(&p, &l, w, scene, view.tool, strip_on, view.theme.place());
    #[cfg(all(feature = "media", not(test)))]
    crate::favs::draw(&p, view, &menus, w);
    let session = matches!(scene, Scene::Multitrack | Scene::Mixer);
    if l.files != crate::dock::HIDDEN {
        files_panel(
            &p,
            l.files,
            session,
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
            view.selected_file,
            if scene == Scene::Waveform {
                view.files
                    .iter()
                    .position(|f| std::sync::Arc::ptr_eq(&f.wave, &view.wave))
            } else {
                None
            },
        );
    }
    let large = view.video_large && view.dock.is_front("video");
    let video = video_draw(
        ctx,
        view,
        if large {
            large_video_box(l.editor).width()
        } else {
            l.video.width().max(12.0) - 12.0
        },
    );
    let large_picture = video
        .as_ref()
        .filter(|_| large && view.video_tab_front())
        .map(|v| v.picture);
    let shown = |b: Rect| b != crate::dock::HIDDEN;
    // A panel made shorter than what it holds is cut off at its own edge.
    let boxed = |b: Rect| p.p.with_clip_rect(p.p.clip_rect().intersect(b));
    if view.dock.is_front("voice-chain") {
        voice_panel(
            &P { p: &boxed(l.voice) },
            l.voice,
            session,
            view.chain_owner(),
            (scene == Scene::Waveform).then_some(view.selection.is_some()),
            &panel_chain,
            view.chain_slot,
            panel_levels,
            view.chain_target()
                .and_then(|t| view.preset_of.get(&t))
                .map(String::as_str),
            view.clip_scope && view.selected_bus.is_none(),
            view.chain_target()
                .is_some_and(|t| view.chain_of(t).is_some()),
            view.level_edit.as_ref().map(|e| (e.0, e.1.as_str())),
            (!panel_chain.is_empty(), view.preset_is_user()),
            view.chain_first,
        );
        let b = &view.board;
        let bars = view.chain_target().filter(|_| session).and_then(|t| {
            if let Some(n) = crate::multitrack::bus_number(t) {
                return b.bus_chains.get(n).copied();
            }
            match t {
                crate::multitrack::MASTER => Some(b.master_chain),
                _ if view.clip_scope => None,
                i => b.track_chains.get(i).copied(),
            }
        });
        if let Some(bars) = bars {
            let p = P { p: &boxed(l.voice) };
            crate::panels::chain_meters(&p, l.voice, false, bars, b.manner);
        }
    }
    if shown(l.batch) {
        p.rect(l.batch, SURFACE_1);
        crate::batch::draw(&P { p: &boxed(l.batch) }, l.batch, &view.batch);
    }
    if shown(l.quickpass) {
        p.rect(l.quickpass, SURFACE_1);
        crate::quickpass::draw(
            &P {
                p: &boxed(l.quickpass),
            },
            l.quickpass,
            &view.quickpass,
        );
    }
    if shown(l.history) {
        p.rect(l.history, SURFACE_1);
        crate::panels::history(
            &P {
                p: &boxed(l.history),
            },
            l.history,
            &view.history.snapshot(),
        );
    }
    if shown(l.markers) {
        p.rect(l.markers, SURFACE_1);
        crate::panels::markers(
            &P {
                p: &boxed(l.markers),
            },
            l.markers,
            &view.master.markers,
            &view.picked_markers,
            &crate::panels::MarkersState {
                query: &view.marker_query,
                searching: view.marker_search,
                editing: view
                    .marker_edit
                    .as_ref()
                    .map(|e| (e.0.as_str(), e.1.as_str())),
                range_ok: view.mt_selection.is_some(),
            },
        );
    }
    if let Some(v) = &video {
        p.rect(l.video, SURFACE_1);
        video_tab_body(&P { p: &boxed(l.video) }, l.video, v);
    }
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
                view.selected_track,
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
                (view.corner.effects, view.choices.handles),
                &view
                    .master
                    .tempo
                    .clone()
                    .unwrap_or_else(crate::midi_lane::usual_tempo),
            );
            crate::tempo_rows::draw(&p, l.editor, view, view.timeline());
            crate::corner::draw_sends(&p, w, h, view);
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
            crate::waveform::editor(
                &p,
                l.editor,
                &view.wave,
                &view.wave_view(),
                &marks,
                view.wave_amp,
                view.averages(),
            );
            #[cfg(all(feature = "media", not(test)))]
            crate::spectrum::draw(ctx, &p, w, h, view);
        }
    }
    if scene != Scene::Mixer {
        crate::transport_bar::draw(&p, l.editor, view);
    }
    if let Some(picture) = large_picture {
        large_video(&p, large_video_box(l.editor), picture);
    }
    if shown(l.levels) {
        levels_panel(
            &P {
                p: &boxed(l.levels),
            },
            l.levels,
            &view.board,
        );
    }
    if shown(l.libs) {
        libs_panel(&P { p: &boxed(l.libs) }, l.libs, &view.libs);
    }
    if shown(l.time) {
        time_panel(&P { p: &boxed(l.time) }, l.time, view.time_info(w).as_ref());
    }
    crate::small_panels::draw(&p, w, h, view);
    crate::panel_tabs::draw(&p, w, h, view);
    crate::small_panels::draw_list(&p, h, view);
    status_line(&p, l.status, session, view.chosen.as_deref());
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
            if let Some((_, b, opts, cur)) = &view.select_open {
                crate::dialogs::draw_list(&p, *b, opts, *cur, h);
            }
        }
    }
    #[cfg(all(feature = "media", not(test)))]
    if view.modal.is_some() {
        crate::modal::draw(&p, w, h, view);
        crate::small_panels::draw_list(&p, h, view);
    }
    if view.in_program {
        draw_back_button(&p, l.status);
    }
    view.draw_line_tip(p.p, ctx.input(|i| i.pointer.hover_pos()));
    if let Some(c) = &view.context {
        crate::context::draw(&p, c, w, h);
    }
    if let Some(open) = &view.open {
        crate::menus::draw(&p, &view.live_menus(), open);
    }
    crate::skin::finish(ctx, view.theme, view.system_light);
}

fn menu_bar(p: &P, l: &Layout, w: f32, menus: &[crate::menus::Menu]) {
    p.rect(l.menu, SURFACE_2);
    p.hline(23.0, 0.0, w, BORDER);
    // The same places the click areas and the lit label of an open menu use, so a name does not
    // move when its menu opens.
    for m in menus {
        p.text(m.bar.x + 9.5, 11.0, &m.label, FONT_SIZE, TEXT);
    }
    // The workspace picker at the right end.
    p.text(w - 197.0, 12.0, "Workspace", FONT_SIZE_SMALL, TEXT_DIM);
    let sel = r(w - 130.0, 2.0, w - 10.0, 21.0);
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

/// The power button under the Voice Chain slots.
pub fn chain_power(voice: Rect) -> Rect {
    r(
        voice.min.x + 12.0,
        voice.min.y + 382.0,
        voice.min.x + 32.0,
        voice.min.y + 400.0,
    )
}

/// Where the Video tab's picture sits (a 16:9 picture's place).
pub fn small_video_box(voice: Rect) -> Rect {
    let top = voice.min.y + 30.0;
    r(
        voice.min.x + 6.0,
        top,
        voice.max.x - 6.0,
        top + (voice.width() - 12.0) * 9.0 / 16.0,
    )
}

/// The large video view: the editor, leaving the transport below it free.
pub fn large_video_box(editor: Rect) -> Rect {
    r(
        editor.min.x,
        editor.min.y + 24.0,
        editor.max.x,
        editor.max.y - 36.0,
    )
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
    rect: Rect,
    session: bool,
    wave: bool,
    name: &str,
    files: &[FileRow],
    shown: &[usize],
    (query, typing): (&str, bool),
    selected: Option<usize>,
    open_row: Option<usize>,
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
    let used = p.text(x, search.center().y, words, FONT_SIZE_SMALL, ink);
    if typing {
        let x = x + used + 1.0;
        p.vline(x, search.min.y + 3.0, search.max.y - 3.0, TEXT);
    }
    // New session, new audio file, import files, import folder, remove.
    for k in 0..5 {
        let ink = if k < 4 { TEXT_DIM } else { TEXT_FAINT };
        let cx = x0 + 16.0 + k as f32 * 24.0;
        crate::icons::draw(p, &format!("files{k}"), cx, rect.min.y + 38.0, 14.0, ink);
    }
    // The column header: Name | Status.
    let hy = rect.min.y + 50.0;
    p.hline(hy, x0, x1, BORDER);
    p.rect(r(x0, hy + 1.0, x1, hy + 21.0), SURFACE_2);
    p.text(x0 + 6.0, hy + 11.0, "Name", FONT_SIZE_SMALL, TEXT);
    p.vline(x0 + 200.0, hy + 1.0, hy + 21.0, BORDER);
    p.text(x0 + 208.0, hy + 11.0, "Status", FONT_SIZE_SMALL, TEXT_DIM);
    p.hline(hy + 21.0, x0, x1, BORDER);
    // The empty message, until a file has been added.
    if files.is_empty() {
        p.text_center(
            x0 + 133.0,
            hy + 68.0,
            "Drag audio files or folders here from your file",
            FONT_SIZE,
            TEXT_FAINT,
        );
        p.text_center(
            x0 + 133.0,
            hy + 86.0,
            "manager, or use Import.",
            FONT_SIZE,
            TEXT_FAINT,
        );
    }
    if session {
        crate::panels::files_session_row(p, rect, name);
    } else if wave && open_row.is_none() {
        crate::panels::files_wave_row(p, rect, name);
    }
    for (row, i) in shown.iter().copied().enumerate() {
        crate::panels::files_list_row(
            p,
            rect,
            row,
            &files[i].name,
            selected == Some(i),
            open_row == Some(i),
        );
    }
    // The preview strip and the count at the bottom.
    for (k, name) in ["files6", "files7", "files8"].iter().enumerate() {
        let cx = x0 + 16.0 + k as f32 * 24.0;
        crate::icons::draw(p, name, cx, rect.max.y - 32.0, 13.0, TEXT_FAINT);
    }
    p.hline(rect.max.y - 45.0, x0, x1, BORDER);
    p.hline(rect.max.y - 20.0, x0, x1, BORDER);
    p.text(
        x0 + 6.0,
        rect.max.y - 10.0,
        &match files.len() {
            1 => "1 file".to_string(),
            n => format!("{n} files"),
        },
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
}

/// What the Video tab shows: the picture (as a texture the painter can draw) and some lines.
pub(crate) struct VideoDraw {
    pub picture: Option<(egui::TextureId, [usize; 2])>,
    /// Drawn over the picture.
    pub timecode: Option<String>,
    /// A session is open (its video can be set), and whether it has one.
    pub session: Option<bool>,
    pub lines: Vec<String>,
}

/// The Video tab's content for `view`, when the tab is on.
#[allow(unused_variables)]
fn video_draw(ctx: &egui::Context, view: &View, _width: f32) -> Option<VideoDraw> {
    if !view.dock.is_front("video") {
        return None;
    }
    let session = (view.scene == Scene::Multitrack).then(|| view.master.video.is_some());
    #[cfg(all(feature = "video", not(test)))]
    {
        let Some(player) = view.video.as_ref() else {
            return Some(VideoDraw {
                picture: None,
                timecode: None,
                session,
                lines: vec![
                    "No video open.".into(),
                    "Open a video file (mp4, mov, mkv) and its pictures show here.".into(),
                ],
            });
        };
        player.set_width(_width * ctx.pixels_per_point());
        // A newer picture goes into the texture.
        if let Some((n, f)) = player.take_frame(view.video_serial.get()) {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [f.width as usize, f.height as usize],
                &f.rgba,
            );
            let began = std::time::Instant::now();
            let mut tex = view.video_texture.borrow_mut();
            match tex.as_mut() {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => *tex = Some(ctx.load_texture("video", image, egui::TextureOptions::LINEAR)),
            }
            view.video_serial.set(n);
            let paint = began.elapsed().as_secs_f64() * 1000.0;
            let fps = player.info.fps;
            view.video_timing.set(Some(crate::video::Timing {
                get_ms: player.last_ms(),
                paint_ms: paint,
                took_ms: player.since_asked_ms(),
                budget_ms: if fps > 0.0 { 1000.0 / fps } else { 40.0 },
                width: f.width,
                height: f.height,
            }));
            if let Some(line) = view.video_window.borrow_mut().shown(
                std::time::Instant::now(),
                player.last_ms(),
                paint,
                f64::from(view.playhead),
            ) {
                let view_size = if view.video_large { "large" } else { "panel" };
                altered_os_video::log_page(&[format!("{line}  view={view_size}")]);
            }
        }
        let stats = player.stats();
        let i = &player.info;
        let mut lines = vec![
            player.name.clone(),
            format!(
                "{} x {}, {:.2} frames a second{}",
                i.width,
                i.height,
                i.fps,
                if i.codec.is_empty() {
                    String::new()
                } else {
                    format!(", {}", i.codec)
                }
            ),
            format!(
                "{} pictures made, {:.0} ms each on average, slowest {:.0} ms",
                stats.frames,
                stats.average_ms(),
                stats.worst_ms
            ),
            format!(
                "{} came late, {} asks skipped to keep up with the sound",
                stats.late, stats.skipped
            ),
        ];
        if let Some(e) = player.error() {
            lines.push(format!("Not shown: {e}"));
        }
        lines.push(if view.video_large {
            "Press the large picture to go back.".to_string()
        } else {
            "Press the picture for a large view.".to_string()
        });
        let offset = match &view.master.video {
            Some(m) if view.scene == Scene::Multitrack => m.offset,
            _ => 0.0,
        };
        let now = f64::from(view.playhead);
        let waiting = crate::videoops::waiting(now, offset, i.duration);
        if let Some(why) = waiting {
            lines.insert(0, why.into());
        }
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
        Some(VideoDraw {
            picture,
            timecode,
            session,
            lines,
        })
    }
    #[cfg(not(all(feature = "video", not(test))))]
    Some(VideoDraw {
        picture: None,
        timecode: None,
        session,
        lines: vec!["Video pictures are not in this build.".into()],
    })
}

/// The Video tab: the picture at the playhead under the tab strip, then what is known of the file
/// and how the decoder is doing.
/// The picture as large as fits `rect`, on black, keeping its shape.
fn large_video(p: &P, rect: Rect, picture: Option<(egui::TextureId, [usize; 2])>) {
    p.rect(rect, egui::Color32::BLACK);
    let Some((id, [w, h])) = picture else {
        return;
    };
    let scale = (rect.width() / w.max(1) as f32).min(rect.height() / h.max(1) as f32);
    let at = Rect::from_center_size(rect.center(), egui::vec2(w as f32, h as f32) * scale);
    p.p.image(id, at, r(0.0, 0.0, 1.0, 1.0), egui::Color32::WHITE);
}

fn video_tab_body(p: &P, rect: Rect, v: &VideoDraw) {
    let top = rect.min.y + 24.0 + 6.0;
    let mut y = top;
    if let Some((id, [w, h])) = v.picture {
        let width = rect.width() - 12.0;
        let height = width * h as f32 / w.max(1) as f32;
        let at = r(rect.min.x + 6.0, y, rect.min.x + 6.0 + width, y + height);
        p.p.image(id, at, r(0.0, 0.0, 1.0, 1.0), egui::Color32::WHITE);
        y += height + 8.0;
    } else {
        let at = r(
            rect.min.x + 6.0,
            y,
            rect.max.x - 6.0,
            y + (rect.width() - 12.0) * 9.0 / 16.0,
        );
        p.rect(at, egui::Color32::BLACK);
        y = at.max.y + 8.0;
    }
    if let Some(tc) = &v.timecode {
        p.text(rect.min.x + 8.0, y + 2.0, tc, FONT_SIZE_SMALL, TEXT_DIM);
        y += 16.0;
    }
    for line in &v.lines {
        p.text(rect.min.x + 8.0, y + 7.0, line, FONT_SIZE_SMALL, TEXT_DIM);
        y += 16.0;
    }
    if let Some(has) = v.session {
        let names = [
            if has { "Change..." } else { "Open..." },
            "Starts at...",
            "Remove",
        ];
        for (i, (b, name)) in crate::videoops::buttons(rect).iter().zip(names).enumerate() {
            p.rect(*b, SURFACE_2);
            let ink = if has || i == 0 { TEXT } else { TEXT_DIM };
            p.text_center(b.center().x, b.center().y, name, FONT_SIZE_SMALL, ink);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn voice_panel(
    p: &P,
    rect: Rect,
    session: bool,
    track_name: &str,
    wave: Option<bool>,
    chain: &[crate::multitrack::Slot],
    selected_slot: Option<usize>,
    levels: crate::multitrack::Levels,
    preset: Option<&str>,
    clip_scope: bool,
    clip_picked: bool,
    typing: Option<(bool, &str)>,
    icons: (bool, bool),
    first: usize,
) {
    p.rect(rect, SURFACE_1);
    if wave.is_some() {
        crate::panels::voice_session(
            p,
            rect,
            track_name,
            chain,
            selected_slot,
            levels,
            preset,
            typing,
            icons,
            wave,
            first,
        );
        return;
    }
    let y = rect.min.y + 31.0;
    let clip = r(rect.min.x + 37.0, y, rect.min.x + 133.0, y + 25.0);
    let track = r(rect.min.x + 133.0, y, rect.min.x + 229.0, y + 25.0);
    p.rect(clip, SURFACE_1);
    p.outline(clip, if clip_scope { BORDER_STRONG } else { BORDER });
    p.rect(track, SURFACE_1);
    p.outline(track, if clip_scope { BORDER } else { BORDER_STRONG });
    p.text_center(
        clip.center().x,
        clip.center().y,
        "Clip Effects",
        FONT_SIZE_SMALL,
        if clip_scope { VALUE } else { TEXT },
    );
    p.text_center(
        track.center().x,
        track.center().y,
        "Track Effects",
        FONT_SIZE_SMALL,
        if clip_scope { TEXT } else { VALUE },
    );
    if session && clip_scope && !clip_picked {
        p.text(
            rect.min.x + 10.0,
            y + 54.0,
            "Select a clip to give it effects.",
            FONT_SIZE_SMALL,
            TEXT_FAINT,
        );
        return;
    }
    if session {
        crate::panels::voice_session(
            p,
            rect,
            track_name,
            chain,
            selected_slot,
            levels,
            preset,
            typing,
            icons,
            None,
            first,
        );
        return;
    }
    p.text(
        rect.min.x + 10.0,
        y + 54.0,
        "Add a track to the session to give it effects.",
        FONT_SIZE_SMALL,
        TEXT_FAINT,
    );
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
    let header_w = 214.0;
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

/// Where each printed level sits along a meter, and its dB.
const METER_MARKS: [(f32, f32); 10] = [
    (-60.0, 0.0),
    (-48.0, 0.2),
    (-36.0, 0.4),
    (-24.0, 0.6),
    (-18.0, 0.7),
    (-12.0, 0.8),
    (-9.0, 0.85),
    (-6.0, 0.9),
    (-3.0, 0.95),
    (0.0, 1.0),
];

/// Where `linear` falls along the meter, 0 to 1.
pub fn meter_place(linear: f32) -> f32 {
    let db = 20.0 * linear.max(1e-6).log10();
    if db >= 0.0 {
        return 1.0;
    }
    METER_MARKS
        .windows(2)
        .find(|w| db < w[1].0)
        .map_or(1.0, |w| {
            let t = ((db - w[0].0) / (w[1].0 - w[0].0)).max(0.0);
            w[0].1 + t * (w[1].1 - w[0].1)
        })
}

fn levels_panel(p: &P, rect: Rect, board: &crate::meters::Board) {
    p.rect(rect, SURFACE_1);
    tab_strip(p, rect, &["Levels"], false);
    let (x0, x1) = (rect.min.x, rect.max.x);
    for (i, ch) in ["L", "R"].iter().enumerate() {
        let y = rect.min.y + 55.5 + i as f32 * 21.0;
        p.text(x0 + 10.0, y, ch, FONT_SIZE_SMALL, TEXT_DIM);
        let bar = r(x0 + 44.0, y - 5.0, x1 - 80.0, y + 5.0);
        p.rect(bar, SURFACE_0);
        let level = board.master[i];
        let peak = level.peak;
        crate::meters::bar(p, bar, level, board.manner, false, meter_place);
        let clip = r(x1 - 74.0, y - 5.0, x1 - 63.0, y + 4.0);
        if level.over {
            p.rect(clip, Color32::from_rgb(0xd9, 0x4a, 0x4a));
        }
        p.outline(clip, BORDER_STRONG);
        let value = if peak > 0.0 {
            format!("{:.1}", 20.0 * peak.log10())
        } else {
            "-inf".into()
        };
        p.text_right(x1 - 12.0, y, &value, FONT_SIZE_SMALL, VALUE);
    }
    let sy = rect.min.y + 95.0;
    for (db, f) in METER_MARKS {
        let x = x0 + 44.0 + f * (x1 - 80.0 - (x0 + 44.0));
        p.text_center(x, sy, &format!("{db:.0}"), 9.0, TEXT_FAINT);
    }
}

fn libs_panel(p: &P, rect: Rect, libs: &crate::libs::Panel) {
    p.rect(rect, SURFACE_1);
    tab_strip(p, rect, &["Libraries"], false);
    crate::libs::draw(p, rect, libs);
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

/// What the Time Info panel shows, in seconds.
pub(crate) struct TimeInfo {
    pub(crate) playhead: f32,
    pub(crate) selection: Option<(f32, f32)>,
    pub(crate) view: (f32, f32),
}

fn time_panel(p: &P, rect: Rect, info: Option<&TimeInfo>) {
    p.rect(rect, SURFACE_1);
    tab_strip(p, rect, &["Time Info"], false);
    let (x0, x1) = (rect.min.x, rect.max.x);
    p.text(
        x0 + 10.0,
        rect.min.y + 38.0,
        "Playhead",
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
    p.p.text(
        pos2(x1 - 12.0, rect.min.y + 38.0),
        Align2::RIGHT_CENTER,
        clock(info.map_or(0.0, |i| i.playhead)),
        FontId::new(14.0, egui::FontFamily::Monospace),
        VALUE,
    );
    p.text_right(
        x1 - 56.0,
        rect.min.y + 57.0,
        "Selection",
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
    p.text_right(
        x1 - 12.0,
        rect.min.y + 57.0,
        "View",
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
    let mono = |x: f32, y: f32, text: &str| {
        p.p.text(
            pos2(x, y),
            Align2::RIGHT_CENTER,
            text,
            FontId::new(12.0, egui::FontFamily::Monospace),
            VALUE,
        );
    };
    for (i, t) in ["Start", "End", "Duration"].iter().enumerate() {
        let y = rect.min.y + 75.0 + i as f32 * 18.0;
        p.text(x0 + 10.0, y, t, 10.0, TEXT_FAINT);
        match info.and_then(|n| n.selection) {
            Some((a, b)) => mono(x1 - 119.0, y, &clock([a, b, b - a][i])),
            None => p.text_right(x1 - 60.0, y, "-", 10.0, TEXT_FAINT),
        }
        match info {
            Some(n) => mono(
                x1 - 12.0,
                y,
                &clock([n.view.0, n.view.1, n.view.1 - n.view.0][i]),
            ),
            None => p.text_right(x1 - 14.0, y, "-", 10.0, TEXT_FAINT),
        }
    }
    p.text(
        x0 + 10.0,
        rect.min.y + 132.0,
        "0:00.000   48,000 Hz   32-bit   0 B",
        9.0,
        TEXT_FAINT,
    );
}

/// Whether the text is a menu choice that nothing ran behind (as opposed to a message).
fn is_menu_path(text: &str) -> bool {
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

fn status_line(p: &P, rect: Rect, session: bool, chosen: Option<&str>) {
    p.hline(rect.min.y, rect.min.x, rect.max.x, BORDER);
    p.rect(
        r(rect.min.x, rect.min.y + 1.0, rect.max.x, rect.max.y),
        SURFACE_2,
    );
    // The core's version and the session format, as the web interface shows them once the core
    // answers. The numbers stand in until this interface talks to the real core.
    let end = rect.min.x
        + 8.0
        + p.text(
            rect.min.x + 8.0,
            rect.min.y + 11.0,
            concat!("Core ", env!("AAE_VERSION")),
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
    p.text(
        end + 14.0,
        rect.min.y + 11.0,
        "Session format v1",
        FONT_SIZE_SMALL,
        TEXT_DIM,
    );
    if let Some(c) = chosen {
        // What was done last; a menu item by its own name.
        p.text(
            end + 190.0,
            rect.min.y + 11.0,
            &if is_menu_path(c) {
                let name = c.rsplit(" > ").next().unwrap_or(c);
                name.trim_end_matches("...").to_string()
            } else {
                c.to_string()
            },
            FONT_SIZE_SMALL,
            TEXT_FAINT,
        );
    }
    if session {
        p.text_right(
            back_button(rect).min.x - 14.0,
            rect.min.y + 11.0,
            "48 kHz, 32-bit",
            FONT_SIZE_SMALL,
            TEXT_DIM,
        );
    }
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
fn next_mark_name(cues: &[crate::waveedit::Mark]) -> String {
    let mut n = cues.len() + 1;
    loop {
        let name = format!("Marker {n}");
        if !cues.iter().any(|c| c.2 == name) {
            break name;
        }
        n += 1;
    }
}
