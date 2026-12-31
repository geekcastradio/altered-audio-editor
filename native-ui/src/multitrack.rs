// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Multitrack editor with a small demo session: track headers (name, M, S, R, volume, pan,
//! input and a level meter), lanes with stereo clips drawn from the same synthetic file the
//! Waveform editor shows, the Master row and the playhead. It draws over the empty editor frame
//! (`shell::editor_frame`). Geometry and colours are measured from the web page's picture of the
//! same session (`reference/mock-core.js` with `__AAE_MULTITRACK__`, picture `multitrack-*.png`).

use crate::meters::{Level, Manner};
use crate::shell::{r, P};
use crate::theme::*;
use crate::waveform::WaveData;
use egui::{pos2, Align2, Color32, FontId, Rect, Stroke};

/// One clip: start and length in seconds, a name and where in the source file it begins.
#[derive(Clone, Debug, PartialEq)]
pub struct DemoClip {
    pub start: f32,
    pub length: f32,
    pub name: String,
    pub offset: f32,
    /// Which opened file the clip plays (an index into the view's media), or none for the demo file.
    pub media: Option<usize>,
    /// Where the clip came from in the session file that was opened: its track and its place in
    /// that track's clips. None for a clip made in the window. A clip cut in two keeps it on both.
    pub origin: Option<(usize, usize)>,
    /// The clip's own Voice Chain (Clip Effects), run before its track's.
    pub chain: Vec<Slot>,
    pub levels: Levels,
    /// The clip's gain and fades, as the session file holds them.
    pub look: ClipLook,
    /// Not heard.
    pub muted: bool,
    /// Held where it is on the timeline.
    pub locked: bool,
    /// Plays with its polarity flipped.
    pub inverted: bool,
    pub kind: ClipKind,
    /// Plays longer or shorter, or higher or lower, than its file. Not used while it loops.
    pub stretch: Option<Stretch>,
    /// Repeats a part of its file: where the part starts and how long it is, in the file's seconds.
    /// `offset` is then where in the file the clip's left edge falls.
    pub looped: Option<(f32, f32)>,
    /// One of several takes of a passage.
    pub take: Option<Take>,
    pub more: ClipMore,
}

/// What a clip shows that few clips have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipMore {
    /// Its Source Channels, when it has its own: how much of each goes left and right.
    pub mix: Option<Vec<(f64, f64)>>,
    /// The id the session gives it; empty for one it has not been given yet.
    pub id: String,
    /// The volume line's points: seconds into the clip, and dB.
    pub volume: Vec<(f32, f64)>,
    /// The pan line's points: seconds into the clip, and -100 to 100.
    pub pan: Vec<(f32, f64)>,
    /// The lines that move a setting of an effect in the clip's own Voice Chain.
    pub fx: Vec<FxLine>,
    pub reversed: bool,
    pub grouped: bool,
    /// A colour of its own instead of its track's.
    pub tint: Option<Color32>,
    /// The Voice Chain acts only inside these.
    pub mask: Vec<MaskPart>,
}

/// An effect setting that moves over a clip: the chain's slot, the control, and its points.
#[derive(Clone, Debug, PartialEq)]
pub struct FxLine {
    pub slot: uuid::Uuid,
    pub param: String,
    pub points: Vec<(f32, f64)>,
}

impl ClipMore {
    /// Every line the clip has.
    pub fn lines_mut(&mut self) -> impl Iterator<Item = &mut Vec<(f32, f64)>> {
        let fx = self.fx.iter_mut().map(|l| &mut l.points);
        [&mut self.volume, &mut self.pan].into_iter().chain(fx)
    }
}

/// One box of a clip's frequency mask: seconds from the clip's left edge, and Hz.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MaskPart {
    pub from: f64,
    pub to: f64,
    pub low: f64,
    pub high: f64,
}

/// An automation line's part from `from` to `to` seconds, with its value kept at each end.
pub fn cut_line(points: &[(f32, f64)], from: f32, to: f32) -> Vec<(f32, f64)> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let at = |t: f32| {
        if t <= first.0 {
            return first.1;
        }
        points.windows(2).find(|w| t <= w[1].0).map_or(last.1, |w| {
            let share = f64::from((t - w[0].0) / (w[1].0 - w[0].0).max(1e-6));
            w[0].1 + (w[1].1 - w[0].1) * share
        })
    };
    let mut out = vec![(0.0, at(from))];
    let inside = points.iter().filter(|p| p.0 > from && p.0 < to);
    out.extend(inside.map(|p| (p.0 - from, p.1)));
    out.push((to - from, at(to)));
    out
}

/// A bus track: what is routed or sent to it, through its own Voice Chain and fader.
#[derive(Clone, Debug, PartialEq)]
pub struct DemoBus {
    pub id: String,
    pub name: String,
    pub colour: Color32,
    pub volume_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub solo: bool,
    pub mono: bool,
    pub height: f32,
    /// Below this many tracks; none is below them all.
    pub position: Option<usize>,
    pub output: String,
    pub auto: String,
    pub chain: Vec<Slot>,
    pub levels: Levels,
}

impl Default for DemoBus {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            colour: c(0x8a, 0x5b, 0xb8),
            volume_db: 0.0,
            pan: 0.0,
            muted: false,
            solo: false,
            mono: false,
            height: 72.0,
            position: None,
            output: String::new(),
            auto: "read".into(),
            chain: Vec::new(),
            levels: Levels::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    pub set: String,
    pub number: u32,
    /// The one that is heard; the others wait on the track, silent.
    pub active: bool,
}

/// How a stretched or pitch shifted clip plays, as the session file holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// Its length over its natural length.
    pub ratio: f64,
    pub keep_pitch: bool,
    pub pitch: f64,
    pub polyphonic: bool,
    pub rendered: bool,
    /// The analysis window in ms, transients, voice character and high precision, when set.
    pub advanced: Option<(f64, f64, bool, bool)>,
}

impl DemoClip {
    /// Seconds on the timeline for one second of the file.
    pub fn ratio(&self) -> f32 {
        match (self.looped, self.stretch) {
            (None, Some(s)) => s.ratio.clamp(0.25, 4.0) as f32,
            _ => 1.0,
        }
    }

    /// How long it would play with no stretch.
    pub fn natural(&self) -> f32 {
        self.length / self.ratio()
    }

    /// Whether it is a take that is not the one playing.
    pub fn waiting(&self) -> bool {
        self.take.as_ref().is_some_and(|t| !t.active)
    }

    /// Moves its left edge `by` seconds along the timeline within its file.
    pub fn move_in(&mut self, by: f32) {
        self.offset += by / self.ratio();
        if let Some((from, long)) = self.looped {
            self.offset = from + (self.offset - from).rem_euclid(long.max(0.001));
        }
        // The automation keeps its place in the sound.
        for line in self.more.lines_mut() {
            if !line.is_empty() && by != 0.0 {
                let end = line.last().map_or(0.0, |p| p.0);
                let mut moved = if by > 0.0 {
                    cut_line(line, by, end.max(by + 0.001))
                } else {
                    line.iter().map(|p| (p.0 - by, p.1)).collect()
                };
                std::mem::swap(line, &mut moved);
            }
        }
        // So does the mask.
        for m in &mut self.more.mask {
            m.from = (m.from - f64::from(by)).max(0.0);
            m.to = (m.to - f64::from(by)).max(0.0);
        }
    }
}

/// What a clip is, as the session file holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClipKind {
    #[default]
    None,
    Dialogue,
    Music,
    Sfx,
    Ambience,
}

impl ClipKind {
    /// The kind the menus call `label`.
    pub fn from_label(label: &str) -> Option<ClipKind> {
        Some(match label {
            "Dialogue" => ClipKind::Dialogue,
            "Music" => ClipKind::Music,
            "Sound Effects" => ClipKind::Sfx,
            "Ambience" => ClipKind::Ambience,
            _ => return None,
        })
    }

    /// The name the session file uses.
    pub fn from_file(name: &str) -> ClipKind {
        match name {
            "dialogue" => ClipKind::Dialogue,
            "music" => ClipKind::Music,
            "sfx" => ClipKind::Sfx,
            "ambience" => ClipKind::Ambience,
            _ => ClipKind::None,
        }
    }
}

/// A clip's gain and its two fades.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClipLook {
    pub gain_db: f32,
    pub fade_in: DemoFade,
    pub fade_out: DemoFade,
}

/// A fade: how long (seconds), its shape and its bend.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DemoFade {
    pub length: f32,
    pub shape: FadeShape,
    pub curve: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FadeShape {
    #[default]
    Linear,
    Logarithmic,
    Cosine,
    Exponential,
    EqualPower,
}

impl FadeShape {
    pub fn from_file(s: &str) -> Self {
        match s {
            "logarithmic" => FadeShape::Logarithmic,
            "cosine" => FadeShape::Cosine,
            "exponential" => FadeShape::Exponential,
            "equal_power" => FadeShape::EqualPower,
            _ => FadeShape::Linear,
        }
    }
}

impl ClipLook {
    /// The clip's volume curve for the mixer: (frames from the clip's start, dB), with the fades
    /// worked out at `rate` over `length` seconds; None when there are no fades.
    pub fn curve(&self, length: f32, rate: u32) -> Option<Vec<(f64, f64)>> {
        let (fin, fout) = (self.fade_in.length.max(0.0), self.fade_out.length.max(0.0));
        if fin <= 0.0 && fout <= 0.0 {
            return None;
        }
        let at = |t: f32| -> f32 {
            let a = if fin > 0.0 && t < fin {
                self.fade_in.gain(t / fin)
            } else {
                1.0
            };
            let b = if fout > 0.0 && t > length - fout {
                self.fade_out.gain((length - t) / fout)
            } else {
                1.0
            };
            a * b
        };
        // Points through each fade (and the ends), straight in dB between them.
        const STEPS: usize = 48;
        let mut times = vec![0.0f32, length];
        for k in 0..=STEPS {
            let f = k as f32 / STEPS as f32;
            if fin > 0.0 {
                times.push((fin * f).min(length));
            }
            if fout > 0.0 {
                times.push((length - fout * f).max(0.0));
            }
        }
        times.sort_by(f32::total_cmp);
        times.dedup();
        Some(
            times
                .into_iter()
                .map(|t| {
                    let g = at(t);
                    let db = if g <= 0.001 {
                        -60.0
                    } else {
                        20.0 * f64::from(g).log10()
                    };
                    (f64::from(t) * f64::from(rate), db)
                })
                .collect(),
        )
    }
}

impl DemoFade {
    /// The gain of the fade `t` of the way through it (0 is silent, 1 full), the way the app's own
    /// engine works it out.
    pub fn gain(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let bend = if self.curve.is_finite() {
            self.curve.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let t = if bend == 0.0 {
            t
        } else {
            t.powf(4f32.powf(-bend))
        };
        match self.shape {
            FadeShape::Linear => t,
            FadeShape::Logarithmic => 1.0 - (1.0 - t) * (1.0 - t),
            FadeShape::Cosine => 0.5 - 0.5 * (std::f32::consts::PI * t).cos(),
            FadeShape::Exponential => t * t,
            FadeShape::EqualPower => (std::f32::consts::FRAC_PI_2 * t).sin(),
        }
    }
}

/// What a session holds besides its tracks: the master's Voice Chain (it runs on the whole mix,
/// after every track) and the markers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Master {
    pub chain: Vec<Slot>,
    pub levels: Levels,
    pub volume_db: f32,
    pub markers: Vec<DemoMarker>,
    /// The range markers in the playlist, by id, in order.
    pub playlist: Vec<String>,
    /// Libraries an undo or a redo put back, for the window to write.
    pub libraries: Vec<(std::path::PathBuf, std::sync::Arc<serde_json::Value>)>,
    /// The session as the last edit made by the app's own operations left it (see `doc`). None
    /// until there is one: the file that was opened is then what the window's edits are put in.
    pub base: crate::doc::Base,
    /// The media entry's id for each of the window's media numbers, once `base` is set.
    pub media_ids: Vec<(usize, String)>,
    /// The session's tempo and its changes; none is 120 in 4/4.
    pub tempo: Option<crate::tempo_map::Tempo>,
    /// The reference video the session is scored against.
    pub video: Option<SessionVideo>,
    pub buses: Vec<DemoBus>,
    /// The Master folded to one centred signal.
    pub mono: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionVideo {
    pub path: std::path::PathBuf,
    /// Session time, in seconds, at which the video's first picture plays.
    pub offset: f64,
}

/// What a marker marks. The names and colours are the app's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkKind {
    #[default]
    Cue,
    Subclip,
    Chapter,
    AdSlot,
    SocialClip,
    CdTrack,
    CartTimer,
}

impl MarkKind {
    pub const ALL: [MarkKind; 7] = [
        MarkKind::Cue,
        MarkKind::Subclip,
        MarkKind::Chapter,
        MarkKind::AdSlot,
        MarkKind::SocialClip,
        MarkKind::CdTrack,
        MarkKind::CartTimer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MarkKind::Cue => "Cue",
            MarkKind::Subclip => "Subclip",
            MarkKind::Chapter => "Chapter",
            MarkKind::AdSlot => "Ad Slot",
            MarkKind::SocialClip => "Social Clip",
            MarkKind::CdTrack => "CD Track",
            MarkKind::CartTimer => "Cart Timer",
        }
    }

    /// The name the session file gives the kind.
    pub fn file_name(self) -> &'static str {
        match self {
            MarkKind::Cue => "cue",
            MarkKind::Subclip => "subclip",
            MarkKind::Chapter => "chapter",
            MarkKind::AdSlot => "ad_slot",
            MarkKind::SocialClip => "social_clip",
            MarkKind::CdTrack => "cd_track",
            MarkKind::CartTimer => "cart_timer",
        }
    }

    pub fn from_file(s: &str) -> MarkKind {
        MarkKind::ALL
            .into_iter()
            .find(|k| k.file_name() == s)
            .unwrap_or_default()
    }

    /// The colour of the kind (the page's `--clip-N` tokens).
    pub fn colour(self) -> Color32 {
        match self {
            MarkKind::Cue => c(0xb8, 0xa2, 0x3f),
            MarkKind::Subclip => c(0x3d, 0x8f, 0x6a),
            MarkKind::Chapter => c(0x8a, 0x5b, 0xb8),
            MarkKind::AdSlot => c(0xb8, 0x69, 0x3f),
            MarkKind::SocialClip => c(0xb8, 0x4f, 0x6e),
            MarkKind::CdTrack => c(0x3f, 0x73, 0xb8),
            MarkKind::CartTimer => c(0x3f, 0xa3, 0xb8),
        }
    }
}

/// A marker on the session timeline. Times are in seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DemoMarker {
    /// The id the session file gives it (a new marker has one of its own until it is saved).
    pub id: String,
    pub name: String,
    pub kind: MarkKind,
    pub position: f32,
    /// 0 for a point marker.
    pub duration: f32,
    /// Its own colour, when it has one.
    pub colour: Option<Color32>,
    /// The id of the clip it moves with.
    pub clip: String,
    pub description: String,
    /// A chapter's link and the address of its picture; empty without one.
    pub url: String,
    pub image: String,
    /// How long an ad slot is to be, in seconds.
    pub contracted: Option<f32>,
}

impl DemoMarker {
    pub fn shown_colour(&self) -> Color32 {
        self.colour.unwrap_or_else(|| self.kind.colour())
    }
}

/// Stands for the master where a track number is expected (a Voice Chain target).
pub const MASTER: usize = usize::MAX;
/// Stands for the file open in the Waveform editor, whose Voice Chain is heard but not written until
/// it is applied.
pub const WAVE: usize = usize::MAX - 1;
/// Bus number `b` is `BUS + b` where a track number is expected.
pub const BUS: usize = usize::MAX / 2;

/// The bus a track number stands for.
pub fn bus_number(track: usize) -> Option<usize> {
    track.checked_sub(BUS).filter(|b| *b < 100_000)
}

/// The Voice Chain of a track, one of its clips, a bus or the master.
pub fn chain_mut<'a>(
    tracks: &'a mut [DemoTrack],
    master: &'a mut Master,
    track: usize,
    clip: Option<usize>,
) -> Option<(&'a mut Vec<Slot>, &'a mut Levels)> {
    if track == MASTER {
        return Some((&mut master.chain, &mut master.levels));
    }
    if let Some(b) = bus_number(track) {
        let b = master.buses.get_mut(b)?;
        return Some((&mut b.chain, &mut b.levels));
    }
    let t = tracks.get_mut(track)?;
    match clip.and_then(|c| t.clips.get_mut(c)) {
        Some(c) => Some((&mut c.chain, &mut c.levels)),
        None => Some((&mut t.chain, &mut t.levels)),
    }
}

/// The levels around a Voice Chain: gain into it, gain out of it (both in dB) and how much of what
/// comes out is the effect (1 is all effect, 0 all dry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub input_db: f32,
    pub output_db: f32,
    pub mix: f32,
    /// The chain's own power: off, none of it is heard and its gains do nothing.
    pub on: bool,
    /// Tracks and buses: the effects come after the fader and pan.
    pub after: bool,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            input_db: 0.0,
            output_db: 0.0,
            mix: 1.0,
            on: true,
            after: false,
        }
    }
}

impl Levels {
    /// What of a chain is heard: nothing while its power is off.
    pub fn heard<'a>(&self, chain: &'a [Slot]) -> &'a [Slot] {
        if self.on {
            chain
        } else {
            &[]
        }
    }
}

/// An effect id that is a plug-in's, VST3 or CLAP.
pub fn is_plugin(id: &str) -> bool {
    id.starts_with("vst3:") || id.starts_with("clap:")
}

/// Which slot this is, for the plug-in that runs in it. It says nothing about what the slot does,
/// so two slots that do the same are equal whatever theirs are.
#[derive(Clone, Copy, Debug)]
pub struct SlotId(pub uuid::Uuid);

impl PartialEq for SlotId {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Default for SlotId {
    fn default() -> Self {
        Self(uuid::Uuid::new_v4())
    }
}

/// One effect in a track's Voice Chain: which effect, whether it is on, and its settings by key.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub id: SlotId,
    pub effect: String,
    pub enabled: bool,
    pub params: std::collections::BTreeMap<String, f64>,
    /// The preset or panel that made it, as the session file names it.
    pub preset: Option<String>,
    /// What was set in a plug-in's own window, as the plug-in gave it.
    pub state: Option<String>,
    /// What an effect has loaded that is no setting (an amp capture, a room), as the session file
    /// keeps it.
    pub data: Option<std::sync::Arc<str>>,
    /// Which of the sixteen numbered slots it sits in. Nothing is the one after the effect before.
    pub at: Option<u32>,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            id: SlotId::default(),
            effect: String::new(),
            enabled: true,
            params: Default::default(),
            preset: None,
            state: None,
            data: None,
            at: None,
        }
    }
}

impl Slot {
    /// A plug-in rather than an effect of the app's own.
    pub fn is_plugin(&self) -> bool {
        is_plugin(&self.effect)
    }
}

/// A short stamp of a chain's settings (the slots that are on), to tell whether audio processed by
/// it is still current.
pub fn signature(slots: &[Slot]) -> String {
    let on: Vec<_> = slots
        .iter()
        .filter(|s| s.enabled)
        .map(|s| (&s.effect, &s.params, &s.state))
        .collect();
    format!("{on:?}")
}

/// One track, with the colours the page derives from the track colour.
#[derive(Clone, Debug, PartialEq)]
pub struct DemoTrack {
    pub name: String,
    /// The host profile applied to it, as the session file names it; empty without one.
    pub profile: String,
    /// The clip outline.
    pub colour: Color32,
    /// The clip body.
    pub fill: Color32,
    /// The waveform.
    pub wave: Color32,
    pub clips: Vec<DemoClip>,
    /// The M, S and R buttons and the volume in dB.
    pub muted: bool,
    pub solo: bool,
    pub armed: bool,
    pub volume_db: f32,
    /// -1 is all left, 1 all right.
    pub pan: f32,
    /// Folded to one centred signal before the fader.
    pub mono: bool,
    /// This track's place in the session file that was opened; None for one made in the window.
    pub origin: Option<usize>,
    /// The track's Voice Chain, first effect first.
    pub chain: Vec<Slot>,
    pub levels: Levels,
    /// Its automation lanes.
    pub auto: crate::auto_rows::Auto,
    /// Its notes and instrument, when it is a MIDI track.
    pub midi: Option<crate::midi_lane::Midi>,
    /// How its row shows.
    pub row: crate::rows::RowLook,
}

/// The text for a volume: one decimal, and a plus in front of a gain.
pub fn volume_text(db: f32) -> String {
    let t = format!("{db:.1}");
    if db > 0.05 {
        format!("+{t}")
    } else if t == "-0.0" {
        "0.0".to_string()
    } else {
        t
    }
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Three tracks over the synthetic file; the same session `mock-core.js` serves the web page.
pub fn demo() -> Vec<DemoTrack> {
    vec![
        DemoTrack {
            profile: String::new(),
            name: "Host".into(),
            colour: c(0x3d, 0x8f, 0x6a),
            fill: c(0x28, 0x39, 0x35),
            wave: c(0xa8, 0xcd, 0xbc),
            muted: false,
            solo: false,
            armed: false,
            volume_db: 0.0,
            pan: 0.0,
            mono: false,
            origin: None,
            chain: Vec::new(),
            levels: Levels::default(),
            midi: None,
            auto: Default::default(),
            row: Default::default(),
            clips: vec![
                DemoClip {
                    muted: false,
                    locked: false,
                    inverted: false,
                    kind: Default::default(),
                    stretch: None,
                    looped: None,
                    take: None,
                    more: Default::default(),
                    start: 0.5,
                    length: 6.0,
                    name: "host-intro".into(),
                    offset: 0.0,
                    media: None,
                    origin: None,
                    chain: Vec::new(),
                    levels: Levels::default(),
                    look: Default::default(),
                },
                DemoClip {
                    muted: false,
                    locked: false,
                    inverted: false,
                    kind: Default::default(),
                    stretch: None,
                    looped: None,
                    take: None,
                    more: Default::default(),
                    start: 8.0,
                    length: 7.5,
                    name: "host-main".into(),
                    offset: 2.0,
                    media: None,
                    origin: None,
                    chain: Vec::new(),
                    levels: Levels::default(),
                    look: Default::default(),
                },
            ],
        },
        DemoTrack {
            profile: String::new(),
            name: "Guest".into(),
            colour: c(0x4a, 0x7f, 0xc4),
            fill: c(0x31, 0x3b, 0x4e),
            wave: c(0xae, 0xc5, 0xe4),
            muted: false,
            solo: false,
            armed: false,
            volume_db: 0.0,
            pan: 0.0,
            mono: false,
            origin: None,
            chain: Vec::new(),
            levels: Levels::default(),
            midi: None,
            auto: Default::default(),
            row: Default::default(),
            clips: vec![DemoClip {
                muted: false,
                locked: false,
                inverted: false,
                kind: Default::default(),
                stretch: None,
                looped: None,
                take: None,
                more: Default::default(),
                start: 5.0,
                length: 9.0,
                name: "guest-answer".into(),
                offset: 1.0,
                media: None,
                origin: None,
                chain: Vec::new(),
                levels: Levels::default(),
                look: Default::default(),
            }],
        },
        DemoTrack {
            profile: String::new(),
            name: "Music".into(),
            colour: c(0xb0, 0x7a, 0x3a),
            fill: c(0x3f, 0x34, 0x2c),
            wave: c(0xdb, 0xc3, 0xa6),
            muted: false,
            solo: false,
            armed: false,
            volume_db: 0.0,
            pan: 0.0,
            mono: false,
            origin: None,
            chain: Vec::new(),
            levels: Levels::default(),
            midi: None,
            auto: Default::default(),
            row: Default::default(),
            clips: vec![DemoClip {
                muted: false,
                locked: false,
                inverted: false,
                kind: Default::default(),
                stretch: None,
                looped: None,
                take: None,
                more: Default::default(),
                start: 0.0,
                length: 12.0,
                name: "theme-bed".into(),
                offset: 0.0,
                media: None,
                origin: None,
                chain: Vec::new(),
                levels: Levels::default(),
                look: Default::default(),
            }],
        },
    ]
}

use crate::timeline::{Timeline, VIDEO_GRIP};

/// How narrow and how wide the headers can be.
pub const HEADER_W: f32 = 214.0;
pub const HEADER_MOST: f32 = 520.0;

thread_local! {
    /// How much wider than that they are now. The one window sets it before it draws or answers.
    static WIDER: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// The room of one more button at the top of a header.
const LAYERS_ROOM: f32 = 23.0;
/// Where the Mono button is when it has gone up to the other buttons.
const MONO_UP: (f32, f32) = (167.0, 23.0);

/// How wide the headers are now.
pub fn header_w() -> f32 {
    HEADER_W + wider()
}

/// How far what sits at a header's right end is from its place in the narrowest one.
pub(crate) fn wider() -> f32 {
    WIDER.get()
}

pub fn set_header_w(w: f32) {
    WIDER.set((w.round().clamp(HEADER_W, HEADER_MOST)) - HEADER_W);
}

/// The Mono and Invert Polarity buttons of a track, from the header's left. Side by side and slim
/// in the narrowest header.
fn tail(e: f32) -> [(f32, f32); 2] {
    if e < 24.0 {
        [(156.0 + e, 15.0), (172.0 + e, 15.0)]
    } else {
        [(144.0 + e, 20.0), (167.0 + e, 20.0)]
    }
}

/// A bus's automation mode list, when there is room for it, and its Mono button.
fn bus_tail(e: f32) -> (Option<(f32, f32)>, (f32, f32)) {
    if e < 60.0 {
        (None, (166.0 + e, 21.0))
    } else {
        (Some((166.0, e - 13.0)), (156.0 + e, 31.0))
    }
}
pub const PX_PER_SECOND: f32 = crate::timeline::DEFAULT_PPS;
const HEAD_ODD: Color32 = c(0x30, 0x30, 0x36);
const HEAD_EVEN: Color32 = c(0x37, 0x37, 0x3e);
const LANE_ODD: Color32 = c(0x23, 0x23, 0x28);
const LANE_EVEN: Color32 = c(0x2b, 0x2b, 0x31);
const LANE_SELECTED: Color32 = c(0x3d, 0x3d, 0x46);
pub(crate) const BELOW: Color32 = c(0x14, 0x14, 0x17);
/// The Invert Polarity button when it is on.
const INVERTED: Color32 = c(0xb8, 0x69, 0x3f);
/// A bus's own colour, when it has not been given one.
const BUS_COLOUR: Color32 = c(0x8a, 0x5b, 0xb8);
const MASTER_LANE: Color32 = c(0x20, 0x26, 0x2d);

/// The Mono buttons, whose words are smaller than the other buttons'.
/// A header's button: filled, with its edge and corners.
fn boxed(p: &P, b: Rect, fill: Color32) {
    p.p.rect_filled(b, 2.0, fill);
    p.outline_round(b, BORDER_STRONG, 2.0);
}

fn small_toggle(p: &P, b: Rect, label: &str, on: bool) {
    boxed(p, b, if on { ACCENT_DIM } else { SURFACE_3 });
    let ink = if on { Color32::WHITE } else { TEXT_DIM };
    p.strong_center(b.center().x, b.center().y, label, 8.0, ink);
}

/// The knob; its pointer turns `deg` degrees from straight up, with an arc from there to it.
pub(crate) fn knob(p: &P, cx: f32, cy: f32, deg: f32) {
    // Drawn for a box of 16 pixels and shown in one of 19.
    const K: f32 = 19.0 / 16.0;
    let on = |a: f32, far: f32| pos2(cx + far * K * a.sin(), cy - far * K * a.cos());
    p.p.circle_filled(pos2(cx, cy), 7.2 * K, SURFACE_0);
    let edge = Stroke::new(1.4 * K, c(0x55, 0x55, 0x5a));
    p.p.circle_stroke(pos2(cx, cy), 6.5 * K, edge);
    if deg.abs() >= 0.5 {
        let n = (deg.abs() / 9.0).ceil().max(1.0) as usize;
        let arc = (0..=n)
            .map(|i| on((deg * i as f32 / n as f32).to_radians(), 6.5))
            .collect();
        p.p.add(egui::Shape::line(arc, Stroke::new(1.6 * K, VALUE)));
    }
    let tip = on(deg.to_radians(), 4.5);
    p.p.line_segment([pos2(cx, cy), tip], Stroke::new(1.5 * K, TEXT));
}

/// A mute, solo or arm button: when on, mute is blue, solo yellow and arm red, with a white letter.
#[allow(clippy::too_many_arguments)]
pub(crate) fn toggle(p: &P, x: f32, y: f32, w: f32, h: f32, label: &str, kind: usize, on: bool) {
    let b = r(x, y, x + w, y + h);
    let fill = match (on, kind) {
        (false, _) => SURFACE_3,
        (true, 0) => ACCENT_DIM,
        (true, 1) => c(0xb8, 0xa2, 0x3f),
        (true, _) => DANGER,
    };
    boxed(p, b, fill);
    let ink = match (on, kind) {
        (false, _) => TEXT_DIM,
        (true, 1) => c(0x1a, 0x1a, 0x1e),
        (true, _) => Color32::WHITE,
    };
    p.strong_center(x + w / 2.0, y + h / 2.0, label, 10.0, ink);
}

/// A header's meter: the two lights over it, then the bars, 15 pixels wide in all. `y` is the bars'
/// top.
fn meter(p: &P, x: f32, y: f32, h: f32, levels: [Level; 2], m: Manner, armed: bool) {
    let edge = if armed { ARMED_EDGE } else { BORDER_STRONG };
    p.p.rect_filled(r(x, y, x + 15.0, y + h), 2.0, SURFACE_0);
    for (k, l) in levels.into_iter().enumerate() {
        let left = x + 2.0 + k as f32 * 6.0;
        let b = r(left, y + 2.0, left + 5.0, y + h - 2.0);
        crate::meters::bar(p, b, l, m, true, |v| crate::meters::share(v, -60.0));
        let left = x + k as f32 * 8.0;
        let light = r(left, y - 8.0, left + 7.0, y - 2.0);
        p.rect(light, if l.over { DANGER } else { SURFACE_0 });
        p.outline(light, if l.over { DANGER } else { BORDER_STRONG });
    }
    p.outline_round(r(x, y, x + 15.0, y + h), edge, 2.0);
}

/// The master's meter in a 3D Space session: a bar and a light for each speaker channel, up to
/// `right`.
fn speaker_meter(p: &P, right: f32, y: f32, h: f32, board: &crate::meters::Board) {
    let n = board.speakers.len() as f32;
    let x = right - n * 3.0 - 4.0;
    p.rect(r(x, y, right, y + h), c(0x1f, 0x1f, 0x23));
    for (k, l) in board.bed.iter().enumerate() {
        let left = x + 2.0 + k as f32 * 3.0;
        let b = r(left, y + 2.0, left + 2.0, y + h - 2.0);
        let place = |v: f32| crate::meters::share(v, -60.0);
        crate::meters::bar(p, b, *l, board.manner, true, place);
        let light = r(left, y - 9.0, left + 2.0, y - 3.0);
        p.rect(light, if l.over { DANGER } else { BORDER_STRONG });
    }
    p.outline(r(x, y, right, y + h), BORDER_STRONG);
}

/// A meter's edge while it shows the input of an armed track.
const ARMED_EDGE: Color32 = c(0xa0, 0x4e, 0x4b);

/// The Master's header: the theme's, with some of the accent in it.
fn master_head(p: &P, rect: Rect) {
    crate::skin::as_drawn(p.p, || {
        let accent = crate::skin::shown(ACCENT);
        p.rect(rect, crate::skin::tint(HEAD_ODD, accent, 0.2));
    });
}

/// The colour strip at a header's left, ribbed: every fourth line a little darker.
fn strip(p: &P, x0: f32, y0: f32, w: f32, high: f32, colour: Color32) {
    let colour = crate::skin::tint(HEAD_ODD, colour, 0.62);
    crate::skin::as_drawn(p.p, || {
        p.rect(r(x0, y0, x0 + w, y0 + high), colour);
        let mut y = y0 + 3.0;
        while y < y0 + high {
            p.hline(y, x0, x0 + w, Color32::from_black_alpha(46));
            y += 4.0;
        }
    });
}

/// The little ramp by a volume knob.
pub(crate) fn ramp(p: &P, x0: f32, y0: f32) {
    for i in 0..5 {
        let (bx, bh) = (x0 + 15.0 + i as f32 * 2.0, 2.0 + i as f32 * 1.6);
        p.rect(r(bx, y0 + 40.0 - bh, bx + 1.0, y0 + 40.0), TEXT_FAINT);
    }
}

/// The volume and pan line of a header: a little ramp, a double arrow, and the knobs.
/// A MIDI track has no Monitor button: Mute, Solo and Arm move up to the Sync Lock.
fn midi_shift(t: &DemoTrack, button: usize) -> f32 {
    if t.midi.is_some() && button < 3 {
        1.0
    } else {
        0.0
    }
}

fn mix_line(p: &P, x0: f32, y0: f32, volume_db: f32, pan: Option<f32>) {
    ramp(p, x0, y0);
    let y = y0 + 34.5;
    knob(p, x0 + 37.5, y, crate::dials::angle(volume_db, -60.0, 12.0));
    p.mono(x0 + 50.0, y, &volume_text(volume_db), 11.0, VALUE);
    let Some(pan) = pan else {
        // In a 3D Space session a track has a spot in the room instead.
        toggle(p, x0 + 87.0, y0 + 25.5, 26.0, 17.0, "3D", 0, false);
        return;
    };
    p.hline(y0 + 34.0, x0 + 87.0, x0 + 95.0, TEXT_FAINT);
    for (ax, dir) in [(x0 + 86.5, 1.0), (x0 + 95.5, -1.0)] {
        for dy in [-2.0, 2.0] {
            p.p.line_segment(
                [pos2(ax, y0 + 34.5), pos2(ax + 2.0 * dir, y0 + 34.5 + dy)],
                Stroke::new(1.0, TEXT_FAINT),
            );
        }
    }
    knob(p, x0 + 108.5, y, crate::dials::angle(pan, -100.0, 100.0));
    p.mono(x0 + 121.0, y, &crate::dials::pan_text(pan), 11.0, VALUE);
}

/// A list box in a header.
pub(crate) fn picker(p: &P, b: Rect, icon: &str, shown: &str, menu: bool) {
    boxed(p, b, c(0x29, 0x29, 0x2e));
    let y = b.center().y;
    let mut x = b.min.x + 6.0;
    if !icon.is_empty() {
        p.text(x, y, icon, FONT_SIZE_SMALL, TEXT_DIM);
        if icon == "\u{2190}" {
            // Where the sound goes: into something.
            p.rect(r(x - 1.5, y - 4.0, x - 0.5, y + 4.0), TEXT_DIM);
        }
        x += 15.0;
    }
    let inside =
        p.p.with_clip_rect(
            p.p.clip_rect()
                .intersect(r(b.min.x, b.min.y, b.max.x - 14.0, b.max.y)),
        );
    P { p: &inside }.text(x, y, shown, FONT_SIZE_SMALL, TEXT);
    if menu {
        p.text_center(b.max.x - 6.0, y - 0.5, "›", FONT_SIZE, TEXT_DIM);
    } else {
        p.chevron(b.max.x - 9.0, y, TEXT);
    }
}

/// An automation mode as the lists name it.
pub fn auto_name(mode: &str) -> &'static str {
    match mode {
        "off" => "Off",
        "write" => "Write",
        "latch" => "Latch",
        "touch" => "Touch",
        _ => "Read",
    }
}

/// The name of where a track's or bus's sound goes.
pub fn output_name(buses: &[DemoBus], to: &str) -> String {
    match to {
        "" => "Master".into(),
        "none" => "None".into(),
        id => {
            let bus = buses.iter().find(|b| b.id == id);
            bus.map_or("Missing bus".into(), |b| b.name.clone())
        }
    }
}

/// Marks the row whose effects the Voice Chain shows: a line around it and a sideways FX on the
/// grab strip.
fn voice_mark(p: &P, rect: Rect, tag: bool) {
    p.outline(rect, ACCENT);
    if !tag || rect.height() < 22.0 {
        return;
    }
    let tag = r(
        rect.min.x,
        rect.max.y - 17.0,
        rect.min.x + 10.0,
        rect.max.y - 3.0,
    );
    p.rect(tag, ACCENT);
    let words = p.p.layout_no_wrap(
        "FX".into(),
        egui::FontId::new(8.0, semibold()),
        Color32::WHITE,
    );
    let (long, tall) = (words.size().x, words.size().y);
    let at = pos2(tag.center().x - tall / 2.0, tag.center().y + long / 2.0);
    let turned = egui::epaint::TextShape::new(at, words, Color32::WHITE)
        .with_angle(-std::f32::consts::FRAC_PI_2);
    p.p.add(turned);
}

/// Shows and hides a track's automation lanes.
fn lanes_button(p: &P, x: f32, y: f32, t: &DemoTrack) {
    let b = r(x, y, x + 20.0, y + 18.0);
    let shown = t.auto.shown;
    boxed(p, b, if shown { ACCENT_DIM } else { SURFACE_3 });
    let ink = if shown {
        Color32::WHITE
    } else if t.auto.lanes.is_empty() {
        TEXT_DIM
    } else {
        ACCENT
    };
    let zig = [(3.5, 13.0), (7.0, 8.0), (11.0, 11.0), (15.5, 5.0)];
    let zig = zig.map(|(x, y)| pos2(b.min.x + x, b.min.y + y)).to_vec();
    p.p.add(egui::Shape::line(zig, Stroke::new(1.3, ink)));
}

#[allow(clippy::too_many_arguments)]
fn header(
    p: &P,
    x0: f32,
    y0: f32,
    full: f32,
    t: &DemoTrack,
    odd: bool,
    (selected, chained): (bool, bool),
    to: &str,
    levels: ([Level; 2], Manner),
    kept: Option<f32>,
    (effects, space): (bool, bool),
) {
    let high = full - crate::rows::GAP;
    let e = wider();
    let rect = r(x0, y0, x0 + 211.0 + wider(), y0 + high);
    p.rect(
        rect,
        match (selected, odd) {
            (true, _) => LANE_SELECTED,
            (_, true) => HEAD_ODD,
            _ => HEAD_EVEN,
        },
    );
    strip(p, x0, y0, 8.0, high, t.colour);
    if chained {
        voice_mark(p, rect, true);
    }
    let folded = t.row.folded;
    if folded {
        // The arrow lies on its side when only the name shows.
        let (cx, cy) = (x0 + 21.0, y0 + 12.0);
        let s = Stroke::new(1.4, TEXT_DIM);
        p.p.line_segment([pos2(cx - 1.5, cy - 3.0), pos2(cx + 1.5, cy)], s);
        p.p.line_segment([pos2(cx + 1.5, cy), pos2(cx - 1.5, cy + 3.0)], s);
    } else {
        crate::icons::draw(p, "ep10", x0 + 21.0, y0 + 12.0, 10.0, TEXT_DIM);
    }
    // A header with no volume line has its Mono button beside the others.
    let up = if folded || effects { MONO_UP.1 } else { 0.0 };
    {
        let less = if crate::layers::offered(t) {
            LAYERS_ROOM + up
        } else {
            up
        };
        let face = if selected {
            semibold()
        } else {
            egui::FontFamily::Proportional
        };
        // A name too long for its room ends in three dots.
        let mut job = egui::text::LayoutJob::simple_singleline(
            t.name.clone(),
            egui::FontId::new(FONT_SIZE, face),
            TEXT,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((42.0 + e - less).max(23.0));
        let words = p.p.layout_job(job);
        let at = pos2(x0 + 31.0, y0 + 11.5 - words.size().y / 2.0);
        p.p.galley(at, words, TEXT);
    }
    if up > 0.0 {
        let b = r(
            x0 + MONO_UP.0 + e,
            y0 + 3.0,
            x0 + MONO_UP.0 + e + 20.0,
            y0 + 21.0,
        );
        small_toggle(p, b, "MO", t.mono);
    }
    let e_all = e;
    let e = e - up;
    // The layers button takes its room from the name.
    let left = if crate::layers::offered(t) {
        toggle(
            p,
            x0 + 167.0 + e,
            y0 + 3.0,
            20.0,
            18.0,
            "LY",
            0,
            t.row.unfolded,
        );
        e - LAYERS_ROOM
    } else {
        e
    };
    let on = [t.muted, t.solo, t.armed, t.row.monitor, t.row.sync_lock];
    for (k, label) in ["M", "S", "R", "", ""].iter().enumerate() {
        // An armed MIDI track is always heard.
        if t.midi.is_some() && k == 3 {
            continue;
        }
        let bx = x0 + 75.0 + left + (k as f32 + midi_shift(t, k)) * 23.0;
        toggle(
            p,
            bx,
            y0 + 3.0,
            20.0,
            18.0,
            label,
            if k > 2 { 0 } else { k },
            on[k],
        );
        let ink = if on[k] { Color32::WHITE } else { TEXT_DIM };
        match k {
            // A line under the R fills as the time before Record is kept.
            2 if on[k] => {
                if let Some(full) = kept {
                    let (x, y) = (bx + 3.0, y0 + 17.5);
                    p.rect(r(x, y, x + 14.0 * full.clamp(0.0, 1.0), y + 2.0), ink);
                }
            }
            3 => crate::icons::draw(p, "ep11", bx + 10.0, y0 + 12.0, 12.0, ink),
            4 => crate::icons::draw(p, "ep17", bx + 10.0, y0 + 12.0, 12.0, ink),
            _ => {}
        }
    }
    let e = e_all;
    if folded {
        return;
    }
    if effects {
        meter(
            p,
            x0 + 192.0 + e,
            y0 + 13.0,
            high - 21.0,
            levels.0,
            levels.1,
            t.armed && t.midi.is_none(),
        );
        return;
    }
    mix_line(p, x0, y0, t.volume_db, (!space).then_some(t.pan));
    let [mo, flip] = tail(e).map(|(x, w)| r(x0 + x, y0 + 25.5, x0 + x + w, y0 + 43.5));
    small_toggle(p, mo, "MO", t.mono);
    {
        let on = t.row.inverted;
        boxed(p, flip, if on { INVERTED } else { SURFACE_3 });
        let ink = if on { Color32::WHITE } else { TEXT_DIM };
        crate::icons::draw(p, "polarity", flip.center().x, flip.center().y, 12.0, ink);
    }
    if let (Some(midi), true) = (&t.midi, full >= crate::rows::ROW_INPUT) {
        let name = crate::midi_lane::instrument_name(midi);
        picker(
            p,
            r(x0 + 14.0, y0 + 48.0, x0 + 164.0 + e, y0 + 66.0),
            "♪",
            &name,
            false,
        );
        let b = r(x0 + 167.0 + e, y0 + 48.0, x0 + 187.0 + e, y0 + 66.0);
        toggle(p, b.min.x, b.min.y, 20.0, 18.0, "", 0, false);
        let ink = if midi.instrument.is_empty() {
            TEXT_FAINT
        } else {
            TEXT_DIM
        };
        p.outline(
            r(b.min.x + 5.0, b.min.y + 4.0, b.max.x - 5.0, b.max.y - 4.0),
            ink,
        );
        p.hline(b.min.y + 6.0, b.min.x + 5.0, b.max.x - 5.0, ink);
    } else if full >= crate::rows::ROW_INPUT {
        let input = if t.row.input.is_empty() {
            default_input(t)
        } else if t.row.input == "none" {
            "None"
        } else {
            &t.row.input
        };
        let b = r(x0 + 14.0, y0 + 48.0, x0 + 187.0 + e, y0 + 66.0);
        picker(p, b, "→", input, true);
    }
    if full >= crate::rows::ROW_OUTPUT {
        // The button for the lanes sits beside it until the row under it shows.
        let short = full < crate::rows::ROW_AUTO;
        let right = if short { 164.0 } else { 187.0 };
        let b = r(x0 + 14.0, y0 + 69.0, x0 + right + e, y0 + 87.0);
        picker(p, b, "←", to, false);
        if short {
            lanes_button(p, x0 + 167.0 + e, y0 + 69.0, t);
        }
    }
    if full >= crate::rows::ROW_AUTO {
        let b = r(x0 + 14.0, y0 + 90.0, x0 + 164.0 + e, y0 + 108.0);
        picker(p, b, "", auto_name(&t.row.auto), false);
        lanes_button(p, x0 + 167.0 + e, y0 + 90.0, t);
    }
    meter(
        p,
        x0 + 192.0 + e,
        y0 + 13.0,
        high - 21.0,
        levels.0,
        levels.1,
        t.armed && t.midi.is_none(),
    );
}

#[allow(clippy::too_many_arguments)]
fn bus_header(
    p: &P,
    x0: f32,
    y0: f32,
    full: f32,
    b: &DemoBus,
    (selected, chained): (bool, bool),
    to: &str,
    levels: ([Level; 2], Manner),
    effects: bool,
) {
    let high = full - crate::rows::GAP;
    let e = wider();
    let rect = r(x0, y0, x0 + 211.0 + wider(), y0 + high);
    crate::skin::as_drawn(p.p, || {
        p.rect(rect, crate::skin::tint(HEAD_ODD, BUS_COLOUR, 0.18));
    });
    strip(p, x0, y0, 8.0, high, b.colour);
    if chained {
        voice_mark(p, rect, false);
    }
    let tag = r(x0 + 14.0, y0 + 7.0, x0 + 34.0, y0 + 17.0);
    p.p.rect_filled(tag, 2.0, SURFACE_3);
    p.strong_center(tag.center().x, tag.center().y, "BUS", 8.0, TEXT_DIM);
    let room = r(x0 + 38.0, y0, x0 + 141.0 + e, y0 + 24.0);
    let named = p.p.with_clip_rect(p.p.clip_rect().intersect(room));
    let named = P { p: &named };
    if selected {
        named.strong(x0 + 38.0, y0 + 11.5, &b.name, FONT_SIZE, TEXT);
    } else {
        named.text(x0 + 38.0, y0 + 11.5, &b.name, FONT_SIZE, TEXT);
    }
    toggle(p, x0 + 144.0 + e, y0 + 3.0, 20.0, 18.0, "M", 0, b.muted);
    toggle(p, x0 + 167.0 + e, y0 + 3.0, 20.0, 18.0, "S", 1, b.solo);
    if !effects {
        mix_line(p, x0, y0, b.volume_db, Some(b.pan));
        let (mode, (x, w)) = bus_tail(e);
        let mo = r(x0 + x, y0 + 25.5, x0 + x + w, y0 + 43.5);
        small_toggle(p, mo, if w > 25.0 { "MONO" } else { "MO" }, b.mono);
        if let Some((x, w)) = mode {
            let b_ = r(x0 + x, y0 + 25.5, x0 + x + w, y0 + 43.5);
            picker(p, b_, "", auto_name(&b.auto), false);
        }
    }
    if !effects && full >= crate::rows::ROW_OUTPUT - 8.0 {
        let b = r(x0 + 14.0, y0 + 48.0, x0 + 187.0 + e, y0 + 66.0);
        picker(p, b, "←", to, false);
    }
    meter(
        p,
        x0 + 192.0 + e,
        y0 + 13.0,
        high - 21.0,
        levels.0,
        levels.1,
        false,
    );
}

/// The lane of a bus: it holds no clips, and says so over faint stripes.
fn bus_lane(p: &P, lane: Rect, b: &DemoBus, selected: bool) {
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(lane));
    let p = P { p: &inside };
    if selected {
        p.rect(lane, c(0x21, 0x27, 0x30));
    }
    let (h, step) = (lane.height(), 20.0 * std::f32::consts::SQRT_2);
    let stripe = crate::skin::tint(SURFACE_0, BUS_COLOUR, 0.07);
    crate::skin::as_drawn(p.p, || {
        let mut x = lane.min.x - h;
        while x < lane.max.x {
            // A stripe leaning to the right, half of each step wide.
            p.p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(x + h, lane.min.y),
                    pos2(x + h + step / 2.0, lane.min.y),
                    pos2(x + step / 2.0, lane.max.y),
                    pos2(x, lane.max.y),
                ],
                stripe,
                Stroke::NONE,
            ));
            x += step;
        }
    });
    let text = format!("Bus {}: no clips. Route tracks here with their output or a send (in the track header when it is tall enough, the track's right-click menu, or the Mixer).", b.name);
    p.text(
        lane.min.x + 12.0,
        lane.center().y,
        &text,
        FONT_SIZE_SMALL,
        TEXT_FAINT,
    );
}

/// Draws the tracks into the lanes area of the Editor panel `rect`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tracks(
    p: &P,
    rect: Rect,
    list: &[DemoTrack],
    buses: &[DemoBus],
    selected_bus: Option<usize>,
    media: &[Option<std::sync::Arc<WaveData>>],
    synthetic: &WaveData,
    playhead_seconds: f32,
    (selected_track, chained): (Option<usize>, Option<usize>),
    selected: &[(usize, usize)],
    markers: &[DemoMarker],
    selection: Option<(f32, f32)>,
    (master_db, master_mono): (f32, bool),
    tl: Timeline,
    board: &crate::meters::Board,
    live: &[(usize, f32, &WaveData)],
    amp: f32,
    look: &crate::midi_lane::Lanes,
    (auto, rate): (&crate::auto_rows::Look, f64),
    (effects, handles, space): (bool, bool, bool),
    pcm: &[(std::sync::Arc<WaveData>, crate::audio::Audio)],
    tempo: &crate::tempo_map::Tempo,
) {
    let (x0, x1) = (rect.min.x, rect.max.x - 14.0);
    let base = rect.min.y + 96.0;
    let top = base + tl.head;
    let bottom = rect.max.y - crate::transport_bar::high(rect.width());
    let lane_x = x0 + header_w();
    let down = scrolled(rect, crate::rows::length(list, buses), tl);
    // The area under the tracks: header column darker, lanes plain.
    p.rect(r(x0, top, lane_x, bottom), BELOW);
    p.rect(r(lane_x, top, x1 + 14.0, bottom), SURFACE_0);
    // Rows scrolled out of the area are clipped away.
    {
        let area =
            p.p.with_clip_rect(p.p.clip_rect().intersect(r(x0, top, x1 + 14.0, bottom)));
        let p = &P { p: &area };
        let first = top - down;
        let soloed = list.iter().any(|t| t.solo) || buses.iter().any(|b| b.solo);
        for place in crate::rows::places(list, buses) {
            let y0 = first + place.top;
            if y0 > bottom || y0 + place.high < top {
                continue;
            }
            let high = place.high - crate::rows::GAP;
            let i = match place.what {
                crate::rows::What::Track(i) => i,
                crate::rows::What::Bus(b) => {
                    let on = selected_bus == Some(b);
                    let bus = &buses[b];
                    bus_header(
                        p,
                        x0,
                        y0,
                        place.high,
                        bus,
                        (on, chained == Some(BUS + b)),
                        &output_name(buses, &bus.output),
                        (
                            board.buses.get(b).copied().unwrap_or_default(),
                            board.manner,
                        ),
                        effects,
                    );
                    p.rect(r(lane_x, y0, x1, y0 + high), SURFACE_0);
                    bus_lane(p, r(lane_x, y0, x1, y0 + high), bus, on);
                    p.rect(r(lane_x, y0 + high, x1, y0 + place.high), BELOW);
                    continue;
                }
                crate::rows::What::Auto(i, k) => {
                    let t = &list[i];
                    let odd = place.nth.is_multiple_of(2);
                    crate::auto_rows::draw_head(p, x0, y0, place.high, t, k, odd);
                    let lane = r(lane_x, y0, x1, y0 + high);
                    crate::auto_rows::draw_lane(
                        p,
                        lane,
                        t,
                        (i, k),
                        auto,
                        tl,
                        rate,
                        playhead_seconds,
                    );
                    p.rect(r(lane_x, y0 + high, x1, y0 + place.high), BELOW);
                    continue;
                }
            };
            let t = &list[i];
            let odd = place.nth.is_multiple_of(2);
            let to = output_name(buses, &t.row.output);
            header(
                p,
                x0,
                y0,
                place.high,
                t,
                odd,
                (selected_track == Some(i), chained == Some(i)),
                &to,
                (
                    board.tracks.get(i).copied().unwrap_or_default(),
                    board.manner,
                ),
                board.kept.get(&i).copied(),
                (effects, space),
            );
            let under = if t.midi.is_some() {
                SURFACE_0
            } else if selected_track == Some(i) {
                LANE_SELECTED
            } else if odd {
                LANE_ODD
            } else {
                LANE_EVEN
            };
            p.rect(r(lane_x, y0, x1, y0 + high), under);
            p.rect(r(lane_x, y0 + high, x1, y0 + place.high), BELOW);
            let inside =
                p.p.with_clip_rect(p.p.clip_rect().intersect(r(lane_x, top, x1, rect.max.y)));
            let lanes = P { p: &inside };
            let lane = r(lane_x, y0, x1, y0 + high);
            crate::midi_lane::draw(&P { p: &inside }, lane, t, i, look, tempo, tl);
            let mut order: Vec<usize> = (0..t.clips.len()).collect();
            // The takes that wait are under the one that plays.
            order.sort_by_key(|j| t.clips[*j].take.as_ref().is_none_or(|t| t.active));
            let layers = crate::layers::of(t);
            for j in order {
                let k = &t.clips[j];
                let file = match k.media {
                    None => Some(synthetic),
                    Some(n) => media.get(n).and_then(|f| f.as_deref()),
                };
                let (down, high) = layers.as_ref().map_or((0.0, high), |l| l.place(j, high));
                let lane = crate::clip_draw::Lane {
                    read: file.map_or(0.0, |f| auto.share_of(f)),
                    left: lane_x,
                    right: x1,
                    top: y0 + down,
                    high,
                    track: t,
                    tl,
                    selected: selected.contains(&(i, j)),
                    silent: t.muted || (soloed && !t.solo),
                    amp,
                    handles,
                    fx: auto.fx_line(k, tl.fx),
                    pcm: file.and_then(|f| {
                        let same = |p: &&(std::sync::Arc<WaveData>, _)| std::ptr::eq(&*p.0, f);
                        pcm.iter().find(same).map(|p| &p.1)
                    }),
                    picked: auto
                        .clip_points
                        .as_ref()
                        .filter(|c| (c.track, c.clip) == (i, j)),
                };
                crate::clip_draw::clip(&lanes, &lane, k, file, under);
            }
            if let Some(l) = &layers {
                for n in 1..l.rows {
                    let y = (y0 + l.place_of(n, high).0).round();
                    p.rect(r(lane_x, y, x1, y + 1.0), Color32::from_white_alpha(31));
                }
            }
            // A take that records grows on its track.
            for (_, start, wave) in live.iter().filter(|l| l.0 == i) {
                let long = wave.length as f32 / wave.rate.max(1) as f32;
                let k = crate::shell::plain_clip("Recording".into(), *start, long, 0);
                let lane = crate::clip_draw::Lane {
                    read: 1.0,
                    left: lane_x,
                    right: x1,
                    top: y0,
                    high,
                    track: t,
                    tl,
                    selected: false,
                    silent: false,
                    amp,
                    handles,
                    fx: None,
                    pcm: None,
                    picked: None,
                };
                crate::clip_draw::clip(&lanes, &lane, &k, Some(wave), under);
            }
        }
        // The Master row.
        let my = first + crate::rows::length(list, buses);
        master_head(p, r(x0, my, x0 + 211.0 + wider(), my + 69.0));
        p.rect(r(x0, my, x0 + 10.0, my + 69.0), ACCENT);
        if chained == Some(MASTER) {
            voice_mark(p, r(x0, my, x0 + 211.0 + wider(), my + 69.0), false);
        }
        let tag = r(x0 + 14.0, my + 7.0, x0 + 35.0, my + 17.0);
        p.p.rect_filled(tag, 2.0, SURFACE_3);
        p.strong_center(tag.center().x, tag.center().y, "OUT", 8.0, TEXT_DIM);
        p.text(x0 + 39.0, my + 11.5, "Master", FONT_SIZE, TEXT);
        let fx = r(
            x0 + 167.0 + wider(),
            my + 3.0,
            x0 + 187.0 + wider(),
            my + 20.0,
        );
        boxed(p, fx, SURFACE_3);
        let words = egui::text::LayoutJob::single_section(
            "fx".into(),
            egui::TextFormat {
                font_id: egui::FontId::new(10.0, semibold()),
                color: TEXT_DIM,
                italics: true,
                ..Default::default()
            },
        );
        let words = p.p.layout_job(words);
        let at = fx.center() - words.size() / 2.0;
        p.p.galley(at, words, TEXT_DIM);
        ramp(p, x0, my);
        knob(
            p,
            x0 + 37.5,
            my + 34.5,
            crate::dials::angle(master_db, -60.0, 12.0),
        );
        p.mono(x0 + 50.0, my + 34.5, &volume_text(master_db), 11.0, VALUE);
        small_toggle(
            p,
            r(x0 + 85.0, my + 25.5, x0 + 116.0, my + 43.5),
            "MONO",
            master_mono,
        );
        let right = x0 + 206.0 + wider();
        if board.speakers.is_empty() {
            let (at, m) = (right - 14.0, board.manner);
            meter(p, at, my + 13.0, 48.0, board.master, m, false);
        } else {
            speaker_meter(p, right, my + 14.0, 47.0, board);
        }
        p.rect(r(lane_x, my, x1, my + 69.0), MASTER_LANE);
        p.p.text(
            pos2(lane_x + 12.0, my + 35.0),
            Align2::LEFT_CENTER,
            crate::lang::tr("Master: the whole mix, after every track and bus. Its fader and Voice Chain apply last."),
            FontId::proportional(FONT_SIZE),
            TEXT_FAINT,
        );
    }
    ruler_ticks(p, r(lane_x, base - 22.0, x1 + 14.0, base), tl);
    // The time selection: a pale band over the lanes with a line at each edge, and over the ruler.
    if let Some((a, b)) = selection {
        let (ax, bx) = (tl.x(lane_x, a).max(lane_x), tl.x(lane_x, b).min(x1 + 14.0));
        if bx > ax {
            let white = |alpha: u8| Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
            p.rect(r(ax, top, bx, bottom), white(26));
            p.rect(r(ax, base - 22.0, bx, base), white(41));
            for x in [ax, bx - 1.0] {
                p.vline(x + 0.5, top, bottom, white(115));
            }
        }
    }
    // Marker lines over the lanes (dashed, a little faded), and their flags on the ruler.
    for k in markers {
        let mx = tl.x(lane_x, k.position).round();
        if mx >= lane_x && mx <= x1 {
            let colour = k.shown_colour().gamma_multiply(0.6);
            crate::skin::as_drawn(p.p, || {
                let mut y = top;
                while y < bottom {
                    p.vline(mx + 0.5, y, (y + 3.0).min(bottom), colour);
                    y += 6.0;
                }
            });
        }
    }
    let ruler = r(lane_x, base - 22.0, x1 + 14.0, base);
    for k in markers {
        let mx = tl.x(lane_x, k.position).round();
        let colour = k.shown_colour();
        if k.duration > 0.0 {
            let ex = tl.x(lane_x, k.position + k.duration);
            let (a, b) = (mx.max(ruler.min.x), ex.min(ruler.max.x));
            if b > a {
                p.rect(
                    r(a, ruler.min.y, b, ruler.min.y + 6.0),
                    colour.gamma_multiply(0.35),
                );
            }
        }
        if mx < ruler.min.x - 60.0 || mx > ruler.max.x + 6.0 {
            continue;
        }
        let top_y = ruler.min.y;
        crate::skin::as_drawn(p.p, || {
            p.p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(mx, top_y),
                    pos2(mx + 6.0, top_y),
                    pos2(mx + 6.0, top_y + 6.0),
                    pos2(mx, top_y + 10.0),
                ],
                colour,
                Stroke::NONE,
            ));
            p.rect(r(mx, top_y, mx + 1.0, ruler.max.y), colour);
        });
        let tw = p.width(&k.name, 10.0);
        p.rect(
            r(mx + 7.0, top_y, mx + 7.0 + tw + 4.0, top_y + 12.0),
            SURFACE_2,
        );
        p.text(mx + 9.0, top_y + 6.5, &k.name, 10.0, TEXT);
    }
    // The playhead over the lanes.
    let px = tl.x(lane_x, playhead_seconds);
    if px >= lane_x - 0.5 && px < x1 {
        p.vline(px, base, bottom, PLAYHEAD);
        p.p.add(egui::Shape::convex_polygon(
            vec![
                pos2(px - 4.5, base - 8.0),
                pos2(px + 5.5, base - 8.0),
                pos2(px + 0.5, base),
            ],
            PLAYHEAD,
            Stroke::NONE,
        ));
    }
}

/// What a click in the Multitrack editor landed on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// A track's header.
    Header(usize),
    /// The button that shows a track's automation lanes, and one of those lanes.
    Lanes(usize),
    Auto(usize, usize),
    /// A clip (track, clip).
    Clip(usize, usize),
    /// Empty lane space of a track.
    Lane(usize),
    /// A header button: the track and 0 for M, 1 for S, 2 for R, 3 for Mono, 4 for Monitor Input,
    /// 5 for Sync Lock, 6 for Invert Polarity and 7 for Unfold Layers.
    Button(usize, usize),
    /// The arrow that folds a track to its name.
    Fold(usize),
    /// The edge under a track that sets its height.
    Edge(usize),
    /// A header's list boxes: 0 for the input, 1 for the output, 2 for the automation mode.
    Pick(usize, usize),
    /// A bus's header or lane, and its buttons (0 for M, 1 for S, 2 for Mono).
    Bus(usize),
    BusButton(usize, usize),
    /// A bus's lists: 0 for the output, 1 for the automation mode.
    BusPick(usize, usize),
    /// The headers' right edge, which makes them wider or narrower.
    Grip,
    Master,
    /// The ruler, at this time in seconds.
    Ruler(f32),
    /// The video bar's row, at this time in seconds.
    VideoBar(f32),
    Nothing,
}

/// What lies under the point `at` in the Editor panel `rect` with `list` open.
pub fn hit(rect: Rect, list: &[DemoTrack], buses: &[DemoBus], tl: Timeline, at: egui::Pos2) -> Hit {
    let lane_x = rect.min.x + header_w();
    let ruler_top = rect.min.y + 74.0;
    let base = rect.min.y + 96.0;
    let top = base + tl.head;
    if !rect.contains(at) {
        return Hit::Nothing;
    }
    if at.y >= base && at.y < top {
        return if at.x >= lane_x && at.y >= base + tl.met + tl.strip {
            Hit::VideoBar(tl.time(lane_x, at.x).max(0.0))
        } else {
            Hit::Nothing
        };
    }
    if at.y >= ruler_top && at.y < base {
        return if at.x >= lane_x {
            Hit::Ruler(tl.time(lane_x, at.x).max(0.0))
        } else {
            Hit::Nothing
        };
    }
    if at.y < top {
        return Hit::Nothing;
    }
    if at.y >= rect.max.y - crate::transport_bar::high(rect.width()) {
        return Hit::Nothing;
    }
    if (lane_x - 6.0..lane_x + 1.0).contains(&at.x) {
        return Hit::Grip;
    }
    let e = wider();
    let end = crate::rows::length(list, buses);
    let from_top = at.y - top + scrolled(rect, end, tl);
    let Some((place, y_in)) = crate::rows::at(list, buses, from_top) else {
        return if (end..end + crate::rows::MASTER_H - 3.0).contains(&from_top) {
            Hit::Master
        } else {
            Hit::Nothing
        };
    };
    let x_in = at.x - rect.min.x;
    let over = |x: f32, w: f32| (x..x + w).contains(&x_in);
    let i = match place.what {
        crate::rows::What::Track(i) => i,
        crate::rows::What::Auto(i, k) => return Hit::Auto(i, k),
        crate::rows::What::Bus(b) => {
            if (3.0..21.0).contains(&y_in) && at.x < lane_x {
                for (k, x) in [144.0, 167.0].into_iter().enumerate() {
                    if over(x + e, 20.0) {
                        return Hit::BusButton(b, k);
                    }
                }
            }
            if (25.0..44.0).contains(&y_in) {
                let (mode, (x, w)) = bus_tail(e);
                if over(x, w) {
                    return Hit::BusButton(b, 2);
                }
                if mode.is_some_and(|(x, w)| over(x, w)) {
                    return Hit::BusPick(b, 1);
                }
            }
            if place.high >= crate::rows::ROW_OUTPUT - 8.0
                && (48.0..66.0).contains(&y_in)
                && over(14.0, 173.0 + e)
            {
                return Hit::BusPick(b, 0);
            }
            return Hit::Bus(b);
        }
    };
    if at.x < lane_x {
        if (3.0..21.0).contains(&y_in) {
            let mut e = e;
            if list[i].row.folded || tl.heads_fx {
                if over(MONO_UP.0 + e, 20.0) {
                    return Hit::Button(i, 3);
                }
                e -= MONO_UP.1;
            }
            if crate::layers::offered(&list[i]) {
                if over(167.0 + e, 20.0) {
                    return Hit::Button(i, 7);
                }
                e -= LAYERS_ROOM;
            }
            for (n, k) in [0, 1, 2, 4, 5].into_iter().enumerate() {
                let there = n != 3 || list[i].midi.is_none();
                if there && over(75.0 + e + (n as f32 + midi_shift(&list[i], n)) * 23.0, 20.0) {
                    return Hit::Button(i, k);
                }
            }
            if over(14.0, 14.0) && y_in < 20.0 {
                return Hit::Fold(i);
            }
        }
        if list[i].row.folded {
            return Hit::Header(i);
        }
        if y_in >= place.high - 9.0 {
            return Hit::Edge(i);
        }
        if (25.0..44.0).contains(&y_in) {
            let [mono, flip] = tail(e).map(|(x, w)| over(x, w));
            if mono || flip {
                return Hit::Button(i, if mono { 3 } else { 6 });
            }
        }
        let lanes = match place.high {
            h if h >= crate::rows::ROW_AUTO => Some(90.0..110.0),
            h if h >= crate::rows::ROW_OUTPUT => Some(69.0..88.0),
            _ => None,
        };
        if lanes.is_some_and(|l| l.contains(&y_in)) && over(167.0 + e, 20.0) {
            return Hit::Lanes(i);
        }
        for (k, (room, y, w)) in [
            (crate::rows::ROW_INPUT, 48.0, 173.0),
            (crate::rows::ROW_OUTPUT, 69.0, 173.0),
            (crate::rows::ROW_AUTO, 90.0, 150.0),
        ]
        .into_iter()
        .enumerate()
        {
            if place.high >= room && (y..y + 18.0).contains(&y_in) && over(14.0, w + e) {
                return Hit::Pick(i, k);
            }
        }
        return Hit::Header(i);
    }
    if y_in >= place.high - crate::rows::GAP {
        return Hit::Nothing;
    }
    let s = tl.time(lane_x, at.x);
    // The one on top: later clips are drawn over earlier ones, and takes that wait under all.
    let there = |k: &DemoClip| s >= k.start && s < k.start + k.length;
    let layers = crate::layers::of(&list[i]);
    let on = |j: usize| layers.as_ref().is_none_or(|l| l.holds(j, y_in, place.high));
    let clips = || {
        list[i]
            .clips
            .iter()
            .enumerate()
            .rev()
            .filter(|(j, _)| on(*j))
    };
    let top = clips()
        .find(|(_, k)| there(k) && !k.waiting())
        .or_else(|| clips().find(|(_, k)| there(k)));
    top.map_or(Hit::Lane(i), |(j, _)| Hit::Clip(i, j))
}

/// The time in seconds at pixel column `x` of the lanes in the Editor panel `rect`.
pub fn time_at(rect: Rect, tl: Timeline, x: f32) -> f32 {
    tl.time(rect.min.x + header_w(), x)
}

/// How far down rows `length` high together can scroll in the Editor panel `rect` (the Master row
/// included, with a little room under it).
pub fn max_down(rect: Rect, length: f32, head: f32) -> f32 {
    (length + 96.0 - (rect.height() - 96.0 - head - crate::transport_bar::high(rect.width())))
        .max(0.0)
}

/// The scroll in effect: never past the last row, so deleting tracks cannot leave an empty view.
pub(crate) fn scrolled(rect: Rect, length: f32, tl: Timeline) -> f32 {
    tl.down.clamp(0.0, max_down(rect, length, tl.head))
}

/// The part of a clip that drags something other than the clip itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone {
    Start,
    End,
    FadeIn,
    FadeOut,
}

/// The edge or fade handle under `at`, with its track and clip. Fade handles sit at the end of
/// their fade; edges are the outer few pixels of a clip.
pub fn zone(
    rect: Rect,
    list: &[DemoTrack],
    buses: &[DemoBus],
    tl: Timeline,
    at: egui::Pos2,
) -> Option<(usize, usize, Zone)> {
    let lane_x = rect.min.x + header_w();
    let top = rect.min.y + 96.0 + tl.head;
    if at.x < lane_x || at.y < top || at.y >= rect.max.y - crate::transport_bar::high(rect.width())
    {
        return None;
    }
    let from_top = at.y - top + scrolled(rect, crate::rows::length(list, buses), tl);
    let (place, y_in) = crate::rows::at(list, buses, from_top)?;
    let crate::rows::What::Track(i) = place.what else {
        return None;
    };
    if y_in >= place.high - crate::rows::GAP {
        return None;
    }
    // Later clips are drawn over earlier ones.
    let layers = crate::layers::of(list.get(i)?);
    for (j, k) in list[i].clips.iter().enumerate().rev() {
        let mut y_in = y_in;
        if let Some(l) = &layers {
            if !l.holds(j, y_in, place.high) {
                continue;
            }
            y_in -= l.place(j, place.high - crate::rows::GAP).0;
        }
        let (a, b) = (tl.x(lane_x, k.start), tl.x(lane_x, k.start + k.length));
        if at.x < a - 4.0 || at.x > b + 4.0 {
            continue;
        }
        if (17.0..32.0).contains(&y_in) {
            let fin = a + k.look.fade_in.length * tl.pps;
            let fout = b - k.look.fade_out.length * tl.pps;
            if (fin + 2.0..=fin + 16.0).contains(&at.x) {
                return Some((i, j, Zone::FadeIn));
            }
            if (fout - 16.0..=fout - 2.0).contains(&at.x) {
                return Some((i, j, Zone::FadeOut));
            }
        }
        if (at.x - a).abs() <= 4.0 {
            return Some((i, j, Zone::Start));
        }
        if (at.x - b).abs() <= 4.0 {
            return Some((i, j, Zone::End));
        }
        return None;
    }
    None
}

/// The track whose row is at height `y`, if any.
pub fn row_at(
    rect: Rect,
    list: &[DemoTrack],
    buses: &[DemoBus],
    tl: Timeline,
    y: f32,
) -> Option<usize> {
    let top = rect.min.y + 96.0 + tl.head;
    if y < top || y >= rect.max.y - crate::transport_bar::high(rect.width()) {
        return None;
    }
    let from_top = y - top + scrolled(rect, crate::rows::length(list, buses), tl);
    match crate::rows::at(list, buses, from_top)?.0.what {
        crate::rows::What::Track(i) => Some(i),
        crate::rows::What::Bus(_) | crate::rows::What::Auto(..) => None,
    }
}

/// The width of the lanes in the Editor panel `rect`.
pub fn lane_width(rect: Rect) -> f32 {
    (rect.width() - 14.0 - header_w()).max(1.0)
}

/// Where the video bar lies across lanes from `lane_x` to `x1`: its left and right pixel columns.
/// An unknown length (0) runs to the right edge. None when it is wholly out of view.
pub fn video_span(
    lane_x: f32,
    x1: f32,
    tl: Timeline,
    offset: f32,
    duration: f32,
) -> Option<(f32, f32)> {
    let start = tl.x(lane_x, offset);
    let end = if duration > 0.0 {
        tl.x(lane_x, offset + duration)
    } else {
        x1
    };
    if end <= lane_x || start >= x1 {
        return None;
    }
    let left = start.max(lane_x);
    Some((left, end.min(x1).max(left + 24.0)))
}

/// The video bar in the row under the ruler.
pub(crate) fn video_bar(p: &P, rect: Rect, tl: Timeline, offset: f32, duration: f32, name: &str) {
    let (x0, x1) = (rect.min.x, rect.max.x - 14.0);
    let lane_x = x0 + header_w();
    let y = rect.min.y + 96.0 + tl.met + tl.strip;
    let high = crate::timeline::VIDEO_ROW;
    p.rect(r(x0, y, x1, y + high), SURFACE_2);
    p.text(x0 + 6.0, y + 9.0, "VIDEO REFERENCE", 10.0, TEXT_FAINT);
    let Some((a, b)) = video_span(lane_x, x1, tl, offset, duration) else {
        return;
    };
    let bar = r(a, y + 1.0, b, y + high - 1.0);
    master_head(p, bar);
    p.outline(bar, ACCENT);
    p.rect(r(a, y + 1.0, a + VIDEO_GRIP, y + high - 1.0), ACCENT);
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(bar));
    P { p: &inside }.text(a + VIDEO_GRIP + 6.0, y + 9.0, name, FONT_SIZE_SMALL, TEXT);
}

/// The ruler's marks for `tl`: pixels from the left edge, and a label for some. Any rate gives the
/// same marks, so the usual one stands for the session's.
fn marks_across(tl: Timeline, width: f32) -> Vec<(f64, Option<String>)> {
    let rate = 48_000.0;
    let spp = rate / f64::from(tl.pps);
    crate::waveform::ruler_ticks(f64::from(tl.start) * rate, spp, f64::from(width), rate)
}

/// The times of the ruler's marks across `width` pixels, for snapping.
pub fn ruler_marks(tl: Timeline, width: f32) -> Vec<f32> {
    marks_across(tl, width)
        .into_iter()
        .map(|(x, _)| (f64::from(tl.start) + x / f64::from(tl.pps)) as f32)
        .collect()
}

/// What a track without an input of its own records from.
pub(crate) fn default_input(t: &DemoTrack) -> &'static str {
    if t.auto.one_side {
        "Default Mono Input"
    } else {
        "Default Stereo Input"
    }
}

/// The ruler over the lanes, with the app's own marks.
fn ruler_ticks(p: &P, ruler: Rect, tl: Timeline) {
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(ruler));
    let p = P { p: &inside };
    p.rect(ruler, SURFACE_2);
    for (x, label) in marks_across(tl, ruler.width()) {
        let x = ruler.min.x + (x as f32).round();
        if let Some(label) = label {
            p.vline(x, ruler.min.y + 8.0, ruler.max.y, BORDER_STRONG);
            p.text(x + 3.5, ruler.min.y + 7.5, &label, 10.0, TEXT_DIM);
        } else {
            p.vline(x, ruler.min.y + 15.0, ruler.max.y, BORDER_STRONG);
        }
    }
    p.hline(ruler.max.y - 1.0, ruler.min.x, ruler.max.x, BORDER);
}
