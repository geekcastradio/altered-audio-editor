// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reads a session file (`.altaudio`, versioned JSON) into what the Multitrack view draws:
//! track names, colours, and clip positions. Only the fields the view needs are read; the rest of
//! the file is ignored, so older and newer files both load. Times are in samples in the file and
//! in seconds here. Waveforms are not read from the media yet: clips draw the synthetic file.

use crate::multitrack::{DemoClip, DemoTrack};
use egui::Color32;
use serde::Deserialize;

#[derive(Deserialize, Default)]
struct FileSession {
    #[serde(default)]
    name: String,
    #[serde(default)]
    sample_rate: Option<f64>,
    #[serde(default)]
    playlist: Vec<String>,
    #[serde(default)]
    tracks: Vec<FileTrack>,
    #[serde(default)]
    media: Vec<FileMedia>,
    #[serde(default)]
    view: FileView,
    #[serde(default)]
    master: Option<FileMaster>,
    #[serde(default)]
    markers: Vec<FileMarker>,
    #[serde(default)]
    video: Option<FileVideo>,
    #[serde(default)]
    buses: Vec<FileBus>,
    #[serde(default)]
    tempo: Option<crate::tempo_map::Tempo>,
}

/// What a line moves.
#[derive(Deserialize, Default)]
struct FileTarget {
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    slot_id: Option<uuid::Uuid>,
    #[serde(default)]
    param: String,
}

/// Where a track's or bus's sound goes.
#[derive(Deserialize, Default)]
struct FileOutput {
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    bus_id: String,
}

impl FileOutput {
    fn name(&self) -> String {
        match self.kind.as_str() {
            "bus" => self.bus_id.clone(),
            "none" => "none".into(),
            _ => String::new(),
        }
    }
}

#[derive(Deserialize, Default)]
struct FileLine {
    #[serde(default)]
    target: FileTarget,
    #[serde(default = "on")]
    enabled: bool,
    #[serde(default)]
    points: Vec<FilePoint>,
}

#[derive(Deserialize, Default)]
struct FilePoint {
    #[serde(default)]
    position: f64,
    #[serde(default)]
    value: f64,
}

/// The automation mode a header shows.
fn mode_of(record: Option<&str>, lines: &[FileLine]) -> String {
    match record {
        Some(m) => m.to_string(),
        None if !lines.is_empty() && lines.iter().all(|l| !l.enabled) => "off".into(),
        None => "read".into(),
    }
}

#[derive(Deserialize, Default)]
struct FileBus {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    height: f32,
    #[serde(default)]
    volume_db: f64,
    #[serde(default)]
    pan: f64,
    #[serde(default)]
    muted: bool,
    #[serde(default)]
    solo: bool,
    #[serde(default)]
    mono: bool,
    #[serde(default)]
    output: FileOutput,
    #[serde(default)]
    envelopes: Vec<FileLine>,
    #[serde(default)]
    record_mode: Option<String>,
    #[serde(default)]
    position: Option<usize>,
    #[serde(default)]
    effects: Option<FileChain>,
}

/// What a chapter marker carries besides its name.
#[derive(Deserialize)]
struct FileChapter {
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    image: Option<String>,
}

#[derive(Deserialize, Default)]
struct FileMarker {
    #[serde(default)]
    clip_id: Option<String>,
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    position: f64,
    #[serde(default)]
    duration: f64,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    chapter: Option<FileChapter>,
    #[serde(default)]
    contracted_duration: Option<f64>,
}

/// Source Channels.
#[derive(Deserialize)]
struct FileMix {
    sends: Vec<FileSend>,
}

#[derive(Deserialize)]
struct FileSend {
    left: f64,
    right: f64,
}

#[derive(Deserialize, Default)]
struct FileVideo {
    #[serde(default)]
    path: String,
    #[serde(default)]
    offset: f64,
}

#[derive(Deserialize, Default)]
struct FileMaster {
    #[serde(default)]
    mono: bool,
    #[serde(default)]
    effects: Option<FileChain>,
    #[serde(default)]
    volume_db: f64,
}

#[derive(Deserialize, Default)]
struct FileMedia {
    /// The chosen audio stream of a file with more than one (some videos).
    #[serde(default)]
    stream: Option<u32>,
    #[serde(default)]
    sample_rate: f64,
    #[serde(default)]
    channels: u16,
    #[serde(default)]
    length: u64,
    #[serde(default)]
    id: String,
    #[serde(default)]
    path: String,
    /// Where the file is from the session file's folder: tried first, as the app does, so a
    /// session folder can move between drives and machines.
    #[serde(default)]
    relative_path: Option<String>,
}

#[derive(Deserialize, Default)]
struct FileView {
    #[serde(default)]
    playhead: f64,
    #[serde(default)]
    samples_per_pixel: f64,
    #[serde(default)]
    scroll: f64,
    #[serde(default)]
    scroll_y: f64,
}

#[derive(Deserialize, Default)]
struct FileTrack {
    #[serde(default)]
    show_automation: bool,
    #[serde(default)]
    space: serde_json::Value,
    #[serde(default)]
    channels: Option<String>,
    #[serde(default)]
    host_profile_id: Option<String>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    clips: Vec<FileClip>,
    #[serde(default)]
    muted: bool,
    #[serde(default)]
    solo: bool,
    #[serde(default)]
    record_armed: bool,
    #[serde(default)]
    volume_db: f64,
    #[serde(default)]
    pan: f64,
    #[serde(default)]
    mono: bool,
    #[serde(default)]
    effects: Option<FileChain>,
    #[serde(default)]
    height: Option<f32>,
    #[serde(default)]
    collapsed: bool,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    monitor_input: bool,
    #[serde(default)]
    sync_lock: bool,
    #[serde(default)]
    pre_render: bool,
    #[serde(default)]
    polarity_inverted: bool,
    #[serde(default)]
    input: Option<String>,
    #[serde(default)]
    output: FileOutput,
    #[serde(default)]
    envelopes: Vec<serde_json::Value>,
    #[serde(default)]
    record_mode: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    midi_clips: Vec<crate::midi_edit::Clip>,
    #[serde(default)]
    instrument: Option<FileSlot>,
}

#[derive(Deserialize, Default)]
struct FileChain {
    #[serde(default = "on")]
    enabled: bool,
    #[serde(default)]
    slots: Vec<FileSlot>,
    #[serde(default)]
    input_gain_db: f64,
    #[serde(default)]
    output_gain_db: f64,
    #[serde(default = "one")]
    mix: f64,
    #[serde(default)]
    after_fader: bool,
}

fn slots_of(e: &FileChain) -> Vec<crate::multitrack::Slot> {
    e.slots
        .iter()
        .map(|s| crate::multitrack::Slot {
            effect: s.effect.clone(),
            enabled: s.enabled,
            params: s.params.clone(),
            preset: s.preset.clone(),
            id: s.slot_id(),
            state: s.plugin_state.clone(),
            data: s.data.as_deref().map(Into::into),
            at: s.position,
        })
        .collect()
}

fn levels_of(e: &FileChain) -> crate::multitrack::Levels {
    crate::multitrack::Levels {
        input_db: e.input_gain_db as f32,
        output_db: e.output_gain_db as f32,
        mix: e.mix as f32,
        on: e.enabled,
        after: e.after_fader,
    }
}

fn one() -> f64 {
    1.0
}

#[derive(Deserialize, Default)]
struct FileSlot {
    #[serde(default)]
    position: Option<u32>,
    #[serde(default)]
    id: Option<uuid::Uuid>,
    #[serde(default)]
    plugin_state: Option<String>,
    #[serde(default)]
    data: Option<String>,
    #[serde(default)]
    effect: String,
    #[serde(default = "on")]
    enabled: bool,
    #[serde(default)]
    params: std::collections::BTreeMap<String, f64>,
    #[serde(default)]
    preset: Option<String>,
}

impl FileSlot {
    fn slot_id(&self) -> crate::multitrack::SlotId {
        self.id.map(crate::multitrack::SlotId).unwrap_or_default()
    }
}

fn on() -> bool {
    true
}

#[derive(Deserialize)]
struct FileMask {
    #[serde(default)]
    boxes: Vec<FileMaskBox>,
}

#[derive(Deserialize)]
struct FileMaskBox {
    start: f64,
    end: f64,
    low_hz: f64,
    high_hz: f64,
}

#[derive(Deserialize, Default)]
struct FileClip {
    #[serde(default)]
    channel_mix: Option<FileMix>,
    #[serde(default)]
    id: String,
    #[serde(default)]
    spectral_mask: Option<FileMask>,
    #[serde(default)]
    envelopes: Vec<FileLine>,
    #[serde(default)]
    reversed: bool,
    #[serde(default)]
    group: Option<serde_json::Value>,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    muted: bool,
    #[serde(default)]
    locked: bool,
    #[serde(default)]
    inverted: bool,
    #[serde(default)]
    audio_type: Option<String>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    start: f64,
    #[serde(default)]
    source_in: f64,
    #[serde(default)]
    source_out: f64,
    #[serde(default)]
    media_id: String,
    #[serde(default)]
    effects: Option<FileChain>,
    #[serde(default)]
    gain_db: f64,
    #[serde(default)]
    fade_in: FileFade,
    #[serde(default)]
    fade_out: FileFade,
    #[serde(default)]
    looped: Option<FileLoop>,
    #[serde(default)]
    stretch: Option<FileStretch>,
    #[serde(default)]
    take: Option<FileTake>,
}

#[derive(Deserialize)]
struct FileTake {
    set: String,
    number: u32,
    active: bool,
}

#[derive(Deserialize, Default)]
struct FileLoop {
    #[serde(default)]
    length: f64,
    #[serde(default)]
    phase: f64,
}

#[derive(Deserialize)]
struct FileStretch {
    ratio: f64,
    keep_pitch: bool,
    #[serde(default)]
    pitch: f64,
    #[serde(default)]
    polyphonic: bool,
    #[serde(default)]
    rendered: bool,
    #[serde(default)]
    advanced: Option<FileStretchFine>,
}

#[derive(Deserialize)]
struct FileStretchFine {
    window_ms: f64,
    transient_sensitivity: f64,
    preserve_formants: bool,
    high_precision: bool,
}

#[derive(Deserialize, Default)]
struct FileFade {
    #[serde(default)]
    length: f64,
    #[serde(default)]
    shape: String,
    #[serde(default)]
    curve: f64,
}

/// A session ready to draw.
pub struct Loaded {
    pub name: String,
    /// The session's sample rate, for the readouts.
    pub rate: u32,
    pub tracks: Vec<DemoTrack>,
    pub playhead: f32,
    /// How the lanes were scrolled and zoomed.
    pub view: crate::timeline::Timeline,
    /// The master's Voice Chain.
    pub master: crate::multitrack::Master,
    /// Seconds from the start to the end of the last clip.
    pub end: f32,
    /// The audio files the clips play, by the index a clip's `media` holds.
    pub media_paths: Vec<String>,
    /// The audio stream each media entry plays; None is the file's default.
    pub media_streams: Vec<Option<u32>>,
    /// What the session says of each file: its rate, channels and length in frames.
    pub media_sizes: Vec<(u32, u16, u64)>,
    /// Whether each file was found when the session was read from disk.
    pub media_there: Vec<bool>,
    /// Each file's path from the session's folder, when the file says one.
    pub relative_paths: Vec<Option<String>>,
}

/// The colours the web page gives a track of base colour `c`, on a header or lane of `bg`.
pub(crate) fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * k).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// The clip colours of the palette, as `src/styles/tokens.css` has them.
pub const CLIP_TOKENS: [(&str, Color32); 6] = [
    ("--clip-1", Color32::from_rgb(0x3d, 0x8f, 0x6a)),
    ("--clip-2", Color32::from_rgb(0x3f, 0x73, 0xb8)),
    ("--clip-3", Color32::from_rgb(0x8a, 0x5b, 0xb8)),
    ("--clip-4", Color32::from_rgb(0xb8, 0x69, 0x3f)),
    ("--clip-5", Color32::from_rgb(0xb8, 0xa2, 0x3f)),
    ("--clip-6", Color32::from_rgb(0xb8, 0x4f, 0x6e)),
];

/// Part of what a chapter marker carries, or nothing.
fn link(m: &FileMarker, part: impl Fn(&FileChapter) -> &Option<String>) -> String {
    let c = m.chapter.as_ref();
    c.and_then(|c| part(c).clone()).unwrap_or_default()
}

/// A colour as a session writes it: a palette token or `#rrggbb`.
pub fn parse_hex(s: &str) -> Option<Color32> {
    if let Some((_, c)) = CLIP_TOKENS.iter().find(|(name, _)| *name == s) {
        return Some(*c);
    }
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// The color a track without one of its own has, by its place (`default_track_color`).
fn default_colour(row: usize) -> Color32 {
    CLIP_TOKENS[row % CLIP_TOKENS.len()].1
}

/// An empty track in the look the page gives track number `index`.
pub fn new_track(index: usize, name: &str) -> DemoTrack {
    let colour = default_colour(index);
    let lane = if index.is_multiple_of(2) {
        Color32::from_rgb(0x23, 0x23, 0x28)
    } else {
        Color32::from_rgb(0x2b, 0x2b, 0x31)
    };
    DemoTrack {
        profile: String::new(),
        name: name.to_string(),
        colour,
        fill: mix(lane, colour, 0.2),
        wave: mix(colour, Color32::WHITE, 0.55),
        clips: Vec::new(),
        muted: false,
        solo: false,
        armed: false,
        volume_db: 0.0,
        pan: 0.0,
        mono: false,
        origin: None,
        chain: Vec::new(),
        levels: crate::multitrack::Levels::default(),
        midi: None,
        auto: Default::default(),
        // As high as the page makes a new track.
        row: crate::rows::RowLook {
            height: 124.0,
            ..Default::default()
        },
    }
}

/// A clip's automation points for `what`, in seconds.
fn line_of(lines: &[FileLine], what: &str, rate: f64) -> Vec<(f32, f64)> {
    let line = lines.iter().find(|l| l.target.kind == what && l.enabled);
    let point = |p: &FilePoint| ((p.position / rate) as f32, p.value);
    line.map(|l| l.points.iter().map(point).collect())
        .unwrap_or_default()
}

/// The lines of a clip that move an effect's setting.
fn fx_lines(lines: &[FileLine], rate: f64) -> Vec<crate::multitrack::FxLine> {
    let point = |p: &FilePoint| ((p.position / rate) as f32, p.value);
    lines
        .iter()
        .filter(|l| l.target.kind == "effect_param" && l.enabled)
        .filter_map(|l| {
            Some(crate::multitrack::FxLine {
                slot: l.target.slot_id?,
                param: l.target.param.clone(),
                points: l.points.iter().map(point).collect(),
            })
        })
        .collect()
}

/// Reads the JSON text of a session file.
pub fn parse(text: &str) -> Result<Loaded, String> {
    let f: FileSession =
        serde_json::from_str(text).map_err(|e| format!("not a session file: {e}"))?;
    let rate = f.sample_rate.filter(|r| *r > 0.0).unwrap_or(48_000.0);
    let secs = |v: f64| (v / rate) as f32;
    let mut end = 0.0_f32;
    let tempo = f
        .tempo
        .clone()
        .unwrap_or_else(crate::midi_lane::usual_tempo);
    for c in f.tracks.iter().flat_map(|t| &t.midi_clips) {
        end = end.max(crate::tempo_map::beats_to_seconds(&tempo, c.start + c.length) as f32);
    }
    let tracks = f
        .tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let colour = t
                .color
                .as_deref()
                .and_then(parse_hex)
                .unwrap_or(default_colour(i));
            let odd = i % 2 == 0;
            let lane = if odd {
                Color32::from_rgb(0x23, 0x23, 0x28)
            } else {
                Color32::from_rgb(0x2b, 0x2b, 0x31)
            };
            let clips = t
                .clips
                .iter()
                .enumerate()
                .map(|(j, c)| {
                    // Places in a file count in its own samples, which can differ from the session's.
                    let own = f
                        .media
                        .iter()
                        .find(|m| m.id == c.media_id)
                        .map(|m| m.sample_rate)
                        .filter(|r| *r > 0.0)
                        .unwrap_or(rate);
                    let in_file = |v: f64| (v / own) as f32;
                    let region = in_file((c.source_out - c.source_in).max(0.0));
                    let stretch = c.stretch.as_ref().map(|s| crate::multitrack::Stretch {
                        ratio: s.ratio,
                        keep_pitch: s.keep_pitch,
                        pitch: s.pitch,
                        polyphonic: s.polyphonic,
                        rendered: s.rendered,
                        advanced: s.advanced.as_ref().map(|a| {
                            (
                                a.window_ms,
                                a.transient_sensitivity,
                                a.preserve_formants,
                                a.high_precision,
                            )
                        }),
                    });
                    let length = match (&c.looped, &stretch) {
                        (Some(l), _) => secs(l.length),
                        (None, Some(s)) => region * s.ratio.clamp(0.25, 4.0) as f32,
                        (None, None) => region,
                    };
                    end = end.max(secs(c.start) + length);
                    DemoClip {
                        start: secs(c.start),
                        length,
                        name: c.name.clone(),
                        offset: in_file(c.source_in + c.looped.as_ref().map_or(0.0, |l| l.phase)),
                        stretch,
                        take: c.take.as_ref().map(|t| crate::multitrack::Take {
                            set: t.set.clone(),
                            number: t.number,
                            active: t.active,
                        }),
                        looped: c.looped.as_ref().map(|_| (in_file(c.source_in), region)),
                        media: f.media.iter().position(|m| m.id == c.media_id),
                        origin: Some((i, j)),
                        muted: c.muted,
                        locked: c.locked,
                        inverted: c.inverted,
                        kind: c
                            .audio_type
                            .as_deref()
                            .map(crate::multitrack::ClipKind::from_file)
                            .unwrap_or_default(),
                        chain: c
                            .effects
                            .as_ref()
                            .map(|e| {
                                e.slots
                                    .iter()
                                    .map(|s| crate::multitrack::Slot {
                                        effect: s.effect.clone(),
                                        enabled: s.enabled,
                                        params: s.params.clone(),
                                        preset: s.preset.clone(),
                                        id: s.slot_id(),
                                        state: s.plugin_state.clone(),
                                        data: s.data.as_deref().map(Into::into),
                                        at: s.position,
                                    })
                                    .collect()
                            })
                            .unwrap_or_default(),
                        levels: c.effects.as_ref().map(levels_of).unwrap_or_default(),
                        more: crate::multitrack::ClipMore {
                            id: c.id.clone(),
                            mix: c
                                .channel_mix
                                .as_ref()
                                .map(|m| m.sends.iter().map(|s| (s.left, s.right)).collect()),
                            volume: line_of(&c.envelopes, "volume", rate),
                            pan: line_of(&c.envelopes, "pan", rate),
                            fx: fx_lines(&c.envelopes, rate),
                            reversed: c.reversed,
                            grouped: c.group.as_ref().is_some_and(|g| !g.is_null()),
                            tint: c.color.as_deref().and_then(parse_hex),
                            mask: c.spectral_mask.as_ref().map_or_else(Vec::new, |m| {
                                m.boxes
                                    .iter()
                                    .map(|b| crate::multitrack::MaskPart {
                                        from: b.start / rate,
                                        to: b.end / rate,
                                        low: b.low_hz,
                                        high: b.high_hz,
                                    })
                                    .collect()
                            }),
                        },
                        look: crate::multitrack::ClipLook {
                            gain_db: c.gain_db as f32,
                            fade_in: crate::multitrack::DemoFade {
                                length: secs(c.fade_in.length),
                                shape: crate::multitrack::FadeShape::from_file(&c.fade_in.shape),
                                curve: c.fade_in.curve as f32,
                            },
                            fade_out: crate::multitrack::DemoFade {
                                length: secs(c.fade_out.length),
                                shape: crate::multitrack::FadeShape::from_file(&c.fade_out.shape),
                                curve: c.fade_out.curve as f32,
                            },
                        },
                    }
                })
                .collect();
            let lines: Vec<FileLine> = t
                .envelopes
                .iter()
                .filter_map(|e| serde_json::from_value(e.clone()).ok())
                .collect();
            DemoTrack {
                profile: t.host_profile_id.clone().unwrap_or_default(),
                name: t.name.clone(),
                colour,
                fill: mix(lane, colour, 0.2),
                wave: mix(colour, Color32::WHITE, 0.55),
                clips,
                muted: t.muted,
                solo: t.solo,
                armed: t.record_armed,
                volume_db: t.volume_db as f32,
                pan: t.pan as f32,
                mono: t.mono,
                auto: crate::auto_rows::Auto {
                    shown: t.show_automation,
                    lanes: t.envelopes.clone(),
                    space: t.space.clone(),
                    one_side: t.channels.as_deref() == Some("mono"),
                },
                midi: (t.kind.as_deref() == Some("midi")).then(|| crate::midi_lane::Midi {
                    clips: t.midi_clips.clone(),
                    instrument: t
                        .instrument
                        .iter()
                        .map(|s| crate::multitrack::Slot {
                            effect: s.effect.clone(),
                            enabled: s.enabled,
                            params: s.params.clone(),
                            preset: s.preset.clone(),
                            id: s.slot_id(),
                            state: s.plugin_state.clone(),
                            data: s.data.as_deref().map(Into::into),
                            at: s.position,
                        })
                        .collect(),
                }),
                origin: Some(i),
                row: crate::rows::RowLook {
                    height: t.height.unwrap_or(124.0),
                    folded: t.collapsed,
                    unfolded: false,
                    hidden: t.hidden,
                    monitor: t.monitor_input,
                    sync_lock: t.sync_lock,
                    pre_render: t.pre_render,
                    inverted: t.polarity_inverted,
                    output: t.output.name(),
                    input: t.input.clone().unwrap_or_default(),
                    auto: mode_of(t.record_mode.as_deref(), &lines),
                },
                chain: t
                    .effects
                    .as_ref()
                    .map(|e| {
                        e.slots
                            .iter()
                            .map(|s| crate::multitrack::Slot {
                                effect: s.effect.clone(),
                                enabled: s.enabled,
                                params: s.params.clone(),
                                preset: s.preset.clone(),
                                id: s.slot_id(),
                                state: s.plugin_state.clone(),
                                data: s.data.as_deref().map(Into::into),
                                at: s.position,
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                levels: t.effects.as_ref().map(levels_of).unwrap_or_default(),
            }
        })
        .collect();
    let master_effects = f.master.as_ref().and_then(|m| m.effects.as_ref());
    Ok(Loaded {
        rate: rate as u32,
        name: if f.name.is_empty() {
            "Untitled Session".into()
        } else {
            f.name
        },
        tracks,
        view: crate::timeline::Timeline {
            start: secs(f.view.scroll.max(0.0)),
            pps: match f.view.samples_per_pixel {
                spp if spp > 0.0 => {
                    ((rate / spp) as f32).clamp(crate::timeline::MIN_PPS, crate::timeline::MAX_PPS)
                }
                _ => crate::timeline::DEFAULT_PPS,
            },
            down: f.view.scroll_y.max(0.0) as f32,
            ..Default::default()
        },
        master: crate::multitrack::Master {
            libraries: Vec::new(),
            base: None,
            media_ids: Vec::new(),
            tempo: f.tempo,
            volume_db: f.master.as_ref().map_or(0.0, |m| m.volume_db as f32),
            mono: f.master.as_ref().is_some_and(|m| m.mono),
            buses: f
                .buses
                .iter()
                .map(|b| crate::multitrack::DemoBus {
                    id: b.id.clone(),
                    name: b.name.clone(),
                    colour: b
                        .color
                        .as_deref()
                        .and_then(parse_hex)
                        .unwrap_or(crate::multitrack::DemoBus::default().colour),
                    volume_db: b.volume_db as f32,
                    pan: b.pan as f32,
                    muted: b.muted,
                    solo: b.solo,
                    mono: b.mono,
                    height: b.height,
                    position: b.position,
                    output: b.output.name(),
                    auto: mode_of(b.record_mode.as_deref(), &b.envelopes),
                    chain: b.effects.as_ref().map(slots_of).unwrap_or_default(),
                    levels: b.effects.as_ref().map(levels_of).unwrap_or_default(),
                })
                .collect(),
            playlist: f.playlist.clone(),
            video: f.video.filter(|v| !v.path.is_empty()).map(|v| {
                crate::multitrack::SessionVideo {
                    path: v.path.into(),
                    offset: v.offset,
                }
            }),
            markers: f
                .markers
                .iter()
                .map(|k| crate::multitrack::DemoMarker {
                    id: k.id.clone(),
                    name: k.name.clone(),
                    kind: crate::multitrack::MarkKind::from_file(&k.kind),
                    position: secs(k.position),
                    duration: secs(k.duration),
                    colour: k.color.as_deref().and_then(parse_hex),
                    clip: k.clip_id.clone().unwrap_or_default(),
                    description: k.description.clone(),
                    url: link(k, |c| &c.url),
                    image: link(k, |c| &c.image),
                    contracted: k.contracted_duration.map(secs),
                })
                .collect(),
            chain: master_effects
                .map(|e| {
                    e.slots
                        .iter()
                        .map(|s| crate::multitrack::Slot {
                            effect: s.effect.clone(),
                            enabled: s.enabled,
                            params: s.params.clone(),
                            preset: s.preset.clone(),
                            id: s.slot_id(),
                            state: s.plugin_state.clone(),
                            data: s.data.as_deref().map(Into::into),
                            at: s.position,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            levels: master_effects.map(levels_of).unwrap_or_default(),
        },
        playhead: secs(f.view.playhead),
        end,
        media_paths: f.media.iter().map(|m| m.path.clone()).collect(),
        media_streams: f.media.iter().map(|m| m.stream).collect(),
        media_there: Vec::new(),
        media_sizes: f
            .media
            .iter()
            .map(|m| (m.sample_rate as u32, m.channels, m.length))
            .collect(),
        relative_paths: f.media.iter().map(|m| m.relative_path.clone()).collect(),
    })
}

/// What the app's own reading of the session says: its text, with the clips of an older one counted
/// from where the sound of their files begins (see `late_starts`), and where each audio file is,
/// with whether it is there. None when the app cannot read it.
#[cfg(all(feature = "media", not(test)))]
#[allow(clippy::type_complexity)]
fn settled(path: &std::path::Path, text: &str) -> Option<(Option<String>, Vec<(String, bool)>)> {
    let o = crate::opened::fresh(path).ok()?;
    let older = !text.contains("\"sound_starts\": {}");
    let settled = older.then(|| serde_json::to_string(&o.session).ok());
    let there = |m: &crate::session::model::MediaRef| !o.missing.contains(&m.id);
    let files = o.session.media.iter();
    let files = files.map(|m| (m.path.display().to_string(), there(m)));
    Some((settled.flatten(), files.collect()))
}

#[cfg(not(all(feature = "media", not(test))))]
#[allow(clippy::type_complexity)]
fn settled(_: &std::path::Path, _: &str) -> Option<(Option<String>, Vec<(String, bool)>)> {
    None
}

/// Reads a session file from disk.
pub fn load(path: &std::path::Path) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let known = settled(path, &text);
    let own = known.as_ref().and_then(|k| k.0.as_ref());
    let mut s = parse(own.unwrap_or(&text))?;
    if let Some((_, files)) = known.filter(|k| k.1.len() == s.media_paths.len()) {
        (s.media_paths, s.media_there) = files.into_iter().unzip();
        return Ok(s);
    }
    // The path from the session's folder comes first when the file is there, then the saved path.
    if let Some(dir) = path.parent() {
        for (p, rel) in s.media_paths.iter_mut().zip(&s.relative_paths) {
            if let Some(found) = rel.as_ref().map(|r| dir.join(r)).filter(|f| f.exists()) {
                *p = found.display().to_string();
            }
        }
    }
    let there = |p: &String| std::path::Path::new(p).is_file();
    s.media_there = s.media_paths.iter().map(there).collect();
    Ok(s)
}

/// The session file's text with the changes made in the window: each track's mute, solo, arm
/// and volume, and its clips (moved, cut, deleted). Everything else in the file is kept as it was.
/// A clip that was cut in two keeps its first part's id; the second part is a copy with a new id.
/// A clip whose audio is not one of the session's files (dropped, recorded or processed here)
/// cannot be written yet, so the save says so instead of leaving it out.
pub fn edited_json(original: &str, tracks: &[DemoTrack]) -> Result<String, String> {
    use serde_json::{json, Value};
    let mut doc: Value =
        serde_json::from_str(original).map_err(|e| format!("not a session file: {e}"))?;
    let rate = doc
        .get("sample_rate")
        .and_then(Value::as_f64)
        .filter(|r| *r > 0.0)
        .unwrap_or(48_000.0);
    let media_ids: Vec<String> = doc
        .get("media")
        .and_then(Value::as_array)
        .map(|m| {
            m.iter()
                .map(|x| {
                    x.get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string()
                })
                .collect()
        })
        .unwrap_or_default();
    let frames = |s: f32| (f64::from(s) * rate).round();
    let file_tracks = doc
        .get_mut("tracks")
        .and_then(Value::as_array_mut)
        .ok_or("the session has no tracks")?;
    if file_tracks.len() != tracks.len() {
        return Err(
            "tracks were added or removed in this window, which cannot be saved yet".into(),
        );
    }
    for (t, shown) in file_tracks.iter_mut().zip(tracks) {
        let originals: Vec<Value> = t
            .get("clips")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut used = vec![false; originals.len()];
        let mut clips = Vec::new();
        for c in &shown.clips {
            let media = c.media.and_then(|i| media_ids.get(i));
            let from = frames(c.offset);
            // The original clip whose audio this one plays.
            let found = originals.iter().position(|o| {
                let (i, e) = (
                    o.get("source_in").and_then(Value::as_f64).unwrap_or(0.0),
                    o.get("source_out").and_then(Value::as_f64).unwrap_or(0.0),
                );
                o.get("media_id").and_then(Value::as_str) == media.map(String::as_str)
                    && from >= i - 1.0
                    && from < e
            });
            let Some(k) = found else {
                return Err(format!(
                    "clip \"{}\" on track \"{}\" was made in this window (dropped, recorded or run through an effect) and cannot be saved yet",
                    c.name, shown.name
                ));
            };
            let mut clip = originals[k].clone();
            if let Some(o) = clip.as_object_mut() {
                if used[k] {
                    o.insert("id".into(), json!(uuid::Uuid::new_v4().to_string()));
                }
                o.insert("start".into(), json!(frames(c.start)));
                o.insert("source_in".into(), json!(from));
                o.insert("source_out".into(), json!(from + frames(c.length)));
            }
            used[k] = true;
            clips.push(clip);
        }
        if let Some(o) = t.as_object_mut() {
            o.insert("clips".into(), Value::Array(clips));
            o.insert("muted".into(), json!(shown.muted));
            o.insert("solo".into(), json!(shown.solo));
            o.insert("record_armed".into(), json!(shown.armed));
            o.insert("volume_db".into(), json!(f64::from(shown.volume_db)));
        }
    }
    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_session_keeps_the_rest_of_the_file_and_reads_back() {
        let json = r##"{"schema_version":3,"name":"Ep 1","sample_rate":1000,"media":[{"id":"m","path":"a.wav"}],
            "tracks":[{"id":"t","name":"Host","extra":{"keep":true},"clips":[
              {"id":"c1","name":"a","media_id":"m","start":0,"source_in":0,"source_out":4000,"gain_db":2}]}]}"##;
        let s = parse(json).unwrap();
        let mut tracks = s.tracks;
        // Cut the clip at 1 s into two parts, move the second to 5 s and mute the track.
        let (a, b) = crate::edits::split(&tracks[0].clips[0], 1.0);
        let mut b = b;
        b.start = 5.0;
        tracks[0].clips = vec![a, b];
        tracks[0].muted = true;
        let text = edited_json(json, &tracks).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema_version"], 3);
        assert_eq!(v["tracks"][0]["extra"]["keep"], true);
        assert_eq!(v["tracks"][0]["muted"], true);
        let clips = v["tracks"][0]["clips"].as_array().unwrap();
        assert_eq!(clips.len(), 2);
        assert_eq!(clips[0]["id"], "c1");
        assert_ne!(clips[1]["id"], "c1", "the second part has its own id");
        assert_eq!(clips[1]["start"], 5000.0);
        assert_eq!(clips[1]["source_in"], 1000.0);
        assert_eq!(clips[1]["source_out"], 4000.0);
        assert_eq!(clips[1]["gain_db"], 2, "other fields come along");
        // And it reads back the same.
        let back = parse(&text).unwrap();
        assert!((back.tracks[0].clips[1].start - 5.0).abs() < 1e-6);
    }

    #[test]
    fn a_clip_made_in_the_window_stops_the_save_instead_of_vanishing() {
        let json = r##"{"name":"Ep","sample_rate":1000,"media":[{"id":"m","path":"a.wav"}],
            "tracks":[{"name":"Host","clips":[{"id":"c1","name":"a","media_id":"m","start":0,"source_in":0,"source_out":4000}]}]}"##;
        let mut tracks = parse(json).unwrap().tracks;
        tracks[0].clips[0].media = Some(5);
        let err = edited_json(json, &tracks).unwrap_err();
        assert!(
            err.contains("cannot be saved yet") && err.contains("Host"),
            "{err}"
        );
    }

    #[test]
    fn a_media_file_is_found_by_its_path_from_the_session_folder_first() {
        let dir = std::env::temp_dir().join(format!("aae-native-rel-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("media")).unwrap();
        std::fs::write(dir.join("media/a.wav"), b"x").unwrap();
        let session = dir.join("ep.altaudio");
        std::fs::write(
            &session,
            r##"{"name":"Ep","media":[{"id":"m","path":"/gone/a.wav","relative_path":"media/a.wav"},
                 {"id":"n","path":"/gone/b.wav","relative_path":"media/b.wav"}],"tracks":[]}"##,
        )
        .unwrap();
        let s = load(&session).unwrap();
        assert_eq!(
            s.media_paths[0],
            dir.join("media/a.wav").display().to_string()
        );
        // A relative path that is not there leaves the saved one.
        assert_eq!(s.media_paths[1], "/gone/b.wav");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reads_tracks_and_clips_in_seconds() {
        let json = r##"{"name":"Ep 1","sample_rate":48000,"tracks":[
            {"name":"Host","color":"#3d8f6a","clips":[{"name":"a","start":24000,"source_in":0,"source_out":288000}]},
            {"name":"Guest","color":null,"clips":[]}],
            "view":{"playhead":153600},"unknown":1}"##;
        let s = parse(json).unwrap();
        assert_eq!(s.name, "Ep 1");
        assert_eq!(s.tracks.len(), 2);
        assert!((s.tracks[0].clips[0].start - 0.5).abs() < 1e-6);
        assert!((s.tracks[0].clips[0].length - 6.0).abs() < 1e-6);
        assert!((s.playhead - 3.2).abs() < 1e-6);
        assert!((s.end - 6.5).abs() < 1e-6);
        // The derived colours match the web page's for the Host track.
        assert_eq!(s.tracks[0].fill, Color32::from_rgb(0x28, 0x39, 0x35));
    }

    #[test]
    fn rejects_text_that_is_not_json() {
        assert!(parse("nope").is_err());
    }
}
