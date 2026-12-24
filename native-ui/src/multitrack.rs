// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Multitrack editor with a small demo session: track headers (name, M, S, R, volume, pan,
//! input and a level meter), lanes with stereo clips drawn from the same synthetic file the
//! Waveform editor shows, the Master row and the playhead. It draws over the empty editor frame
//! (`shell::editor_frame`). Geometry and colours are measured from the web page's picture of the
//! same session (`reference/mock-core.js` with `__AAE_MULTITRACK__`, picture `multitrack-*.png`).

use crate::shell::{r, P};
use crate::theme::*;
use crate::waveform::{columns, WaveData};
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
    /// The session as the last edit made by the app's own operations left it (see `doc`). None
    /// until there is one: the file that was opened is then what the window's edits are put in.
    pub base: crate::doc::Base,
    /// The media entry's id for each of the window's media numbers, once `base` is set.
    pub media_ids: Vec<(usize, String)>,
    /// The reference video the session is scored against.
    pub video: Option<SessionVideo>,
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
#[derive(Clone, Debug, PartialEq)]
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

/// The levels around a Voice Chain: gain into it, gain out of it (both in dB) and how much of what
/// comes out is the effect (1 is all effect, 0 all dry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub input_db: f32,
    pub output_db: f32,
    pub mix: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            input_db: 0.0,
            output_db: 0.0,
            mix: 1.0,
        }
    }
}

/// One effect in a track's Voice Chain: which effect, whether it is on, and its settings by key.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub effect: String,
    pub enabled: bool,
    pub params: std::collections::BTreeMap<String, f64>,
    /// The preset or panel that made it, as the session file names it.
    pub preset: Option<String>,
}

/// A short stamp of a chain's settings (the slots that are on), to tell whether audio processed by
/// it is still current.
pub fn signature(slots: &[Slot]) -> String {
    let on: Vec<(&String, Vec<(&String, &f64)>)> = slots
        .iter()
        .filter(|s| s.enabled)
        .map(|s| (&s.effect, s.params.iter().collect()))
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
    /// The header's colour bar.
    pub bar: Color32,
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
            bar: c(0x38, 0x6b, 0x56),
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
            clips: vec![
                DemoClip {
                    muted: false,
                    locked: false,
                    inverted: false,
                    kind: Default::default(),
                    stretch: None,
                    looped: None,
                    take: None,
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
            bar: c(0x40, 0x61, 0x8e),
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
            clips: vec![DemoClip {
                muted: false,
                locked: false,
                inverted: false,
                kind: Default::default(),
                stretch: None,
                looped: None,
                take: None,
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
            bar: c(0x7f, 0x5e, 0x38),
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
            clips: vec![DemoClip {
                muted: false,
                locked: false,
                inverted: false,
                kind: Default::default(),
                stretch: None,
                looped: None,
                take: None,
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

pub(crate) const HEADER_W: f32 = 214.0;
const HEAD_INNER: f32 = 211.0;
pub(crate) const TRACK_H: f32 = 93.0;
pub(crate) const PITCH: f32 = 96.0;
pub const PX_PER_SECOND: f32 = crate::timeline::DEFAULT_PPS;
const HEAD_ODD: Color32 = c(0x30, 0x30, 0x36);
const HEAD_EVEN: Color32 = c(0x37, 0x37, 0x3e);
const LANE_ODD: Color32 = c(0x23, 0x23, 0x28);
const LANE_EVEN: Color32 = c(0x2b, 0x2b, 0x31);
const BELOW: Color32 = c(0x14, 0x14, 0x17);
const LEVEL_LINE: Color32 = c(0xf5, 0xd2, 0x6e);
const MASTER_HEAD: Color32 = c(0x33, 0x48, 0x5c);
const MASTER_LANE: Color32 = c(0x20, 0x26, 0x2d);

/// The Mono buttons, whose words are smaller than the other buttons'.
fn small_toggle(p: &P, b: Rect, label: &str, on: bool) {
    p.rect(b, if on { ACCENT_DIM } else { SURFACE_3 });
    p.outline(b, BORDER_STRONG);
    let ink = if on { Color32::WHITE } else { TEXT_DIM };
    p.text_center(b.center().x, b.center().y, label, 9.0, ink);
}

/// The knob; its pointer turns `deg` degrees from straight up, with an arc from there to it.
fn knob(p: &P, cx: f32, cy: f32, deg: f32) {
    p.p.circle_filled(pos2(cx, cy), 7.2, SURFACE_0);
    p.p.circle_stroke(pos2(cx, cy), 6.5, Stroke::new(1.4, c(0x55, 0x55, 0x5a)));
    if deg.abs() >= 0.5 {
        let n = (deg.abs() / 9.0).ceil().max(1.0) as usize;
        let arc = (0..=n)
            .map(|i| {
                let a = (deg * i as f32 / n as f32).to_radians();
                pos2(cx + 6.5 * a.sin(), cy - 6.5 * a.cos())
            })
            .collect();
        p.p.add(egui::Shape::line(arc, Stroke::new(1.6, VALUE)));
    }
    let a = deg.to_radians();
    p.p.line_segment(
        [pos2(cx, cy), pos2(cx + 4.5 * a.sin(), cy - 4.5 * a.cos())],
        Stroke::new(1.5, TEXT),
    );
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
    p.rect(b, fill);
    p.outline(b, BORDER_STRONG);
    let ink = match (on, kind) {
        (false, _) => TEXT_DIM,
        (true, 1) => c(0x1a, 0x1a, 0x1e),
        (true, _) => Color32::WHITE,
    };
    p.text_center(x + w / 2.0, y + h / 2.0, label, FONT_SIZE_SMALL, ink);
}

fn meter(p: &P, x: f32, y: f32, h: f32) {
    p.rect(r(x, y, x + 14.0, y + h), c(0x1f, 0x1f, 0x23));
    p.outline(r(x, y, x + 14.0, y + h), BORDER_STRONG);
    p.outline(r(x - 1.0, y - 9.0, x + 6.0, y - 3.0), BORDER_STRONG);
    p.outline(r(x + 7.0, y - 9.0, x + 14.0, y - 3.0), BORDER_STRONG);
}

fn header(p: &P, x0: f32, y0: f32, t: &DemoTrack, odd: bool, selected: bool) {
    let rect = r(x0, y0, x0 + HEAD_INNER, y0 + TRACK_H);
    p.rect(rect, if odd { HEAD_ODD } else { HEAD_EVEN });
    // The colour bar is ribbed: every fourth line a little darker.
    p.rect(r(x0, y0, x0 + 8.0, y0 + TRACK_H), t.bar);
    let mut y = y0 + 3.0;
    while y < y0 + TRACK_H {
        p.hline(y, x0, x0 + 8.0, Color32::from_black_alpha(46));
        y += 4.0;
    }
    if !t.chain.is_empty() {
        p.rect(r(x0, y0 + 77.0, x0 + 9.0, y0 + 90.0), ACCENT);
        p.text_center(x0 + 4.5, y0 + 83.0, "fx", 8.0, Color32::WHITE);
    }
    if selected {
        p.outline(rect, ACCENT);
    }
    crate::icons::draw(p, "ep10", x0 + 24.0, y0 + 12.0, 10.0, TEXT_DIM);
    if selected {
        p.strong(x0 + 31.0, y0 + 11.5, &t.name, FONT_SIZE, TEXT);
    } else {
        p.text(x0 + 31.0, y0 + 11.5, &t.name, FONT_SIZE, TEXT);
    }
    for (k, label) in ["M", "S", "R", "", ""].iter().enumerate() {
        let bx = x0 + 75.0 + k as f32 * 23.5;
        let on = [t.muted, t.solo, t.armed, false, false][k];
        toggle(p, bx, y0 + 4.0, 20.0, 17.0, label, k, on);
        match k {
            3 => crate::icons::draw(p, "ep11", bx + 10.0, y0 + 12.5, 13.0, TEXT_DIM),
            4 => crate::icons::draw(p, "ep17", bx + 10.0, y0 + 12.5, 13.0, TEXT_DIM),
            _ => {}
        }
    }
    // A little ramp for the volume and a double arrow for the pan.
    for i in 0..5 {
        let (bx, bh) = (x0 + 15.0 + i as f32 * 2.0, 2.0 + i as f32 * 1.6);
        p.rect(r(bx, y0 + 40.0 - bh, bx + 1.0, y0 + 40.0), TEXT_FAINT);
    }
    p.hline(y0 + 35.0, x0 + 92.0, x0 + 101.0, TEXT_FAINT);
    for (ax, dir) in [(x0 + 91.5, 1.0), (x0 + 101.5, -1.0)] {
        for dy in [-2.0, 2.0] {
            p.p.line_segment(
                [pos2(ax, y0 + 35.5), pos2(ax + 2.0 * dir, y0 + 35.5 + dy)],
                Stroke::new(1.0, TEXT_FAINT),
            );
        }
    }
    knob(
        p,
        x0 + 37.0,
        y0 + 35.0,
        crate::dials::angle(t.volume_db, -60.0, 12.0),
    );
    p.mono(x0 + 50.0, y0 + 35.0, &volume_text(t.volume_db), 12.0, VALUE);
    knob(
        p,
        x0 + 113.0,
        y0 + 35.0,
        crate::dials::angle(t.pan, -100.0, 100.0),
    );
    p.mono(
        x0 + 126.0,
        y0 + 35.0,
        &crate::dials::pan_text(t.pan),
        12.0,
        VALUE,
    );
    small_toggle(
        p,
        r(x0 + 166.0, y0 + 27.0, x0 + 185.0, y0 + 42.0),
        "MO",
        t.mono,
    );
    let sel = r(x0 + 14.0, y0 + 49.0, x0 + 186.0, y0 + 65.0);
    p.rect(sel, c(0x29, 0x29, 0x2e));
    p.outline(sel, BORDER_STRONG);
    p.text(
        x0 + 35.0,
        y0 + 57.0,
        "Default Stereo Input",
        FONT_SIZE_SMALL,
        TEXT,
    );
    p.text_center(x0 + 180.0, y0 + 56.5, "›", FONT_SIZE, TEXT_DIM);
    p.text(x0 + 20.0, y0 + 57.0, "→", FONT_SIZE_SMALL, TEXT_DIM);
    meter(p, x0 + 192.0, y0 + 14.0, 71.0 - 3.0);
    if t.armed {
        p.outline(
            r(x0 + 192.0, y0 + 14.0, x0 + 206.0, y0 + 82.0),
            c(0xad, 0x55, 0x54),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn clip(
    p: &P,
    lane_x: f32,
    x1: f32,
    y0: f32,
    t: &DemoTrack,
    k: &DemoClip,
    file: &WaveData,
    selected: bool,
    tl: Timeline,
) {
    let cx0 = tl.x(lane_x, k.start);
    let end = tl.x(lane_x, k.start + k.length);
    let cx1 = end.min(x1);
    if cx0 >= x1 || end <= lane_x {
        return;
    }
    let top = y0 + 1.0;
    let body = r(cx0, top, cx1, y0 + TRACK_H - 1.0);
    p.rect(body, t.fill);
    // Two channels, each centred at 28 and 72 px under the clip's top edge.
    // Only the columns in view are read, so a long clip zoomed close costs no more.
    let skip = (lane_x - cx0).max(0.0).floor();
    let width = (cx1 - cx0 - skip).max(0.0).floor() as usize;
    let frames_per_px = f64::from(file.rate) / f64::from(tl.pps) / f64::from(k.ratio());
    let scroll = f64::from(k.offset) * f64::from(file.rate) + f64::from(skip) * frames_per_px;
    for (ch, centre) in [28.0_f32, 72.0].iter().enumerate() {
        let ch = ch.min(file.channels.saturating_sub(1));
        let cols = match k.looped.filter(|l| l.1 > 0.0) {
            None => columns(file, ch, scroll, frames_per_px, width),
            // Each round of the loop is read from its place in the file.
            Some((from, long)) => {
                let (from, long) = (
                    f64::from(from) * f64::from(file.rate),
                    f64::from(long) * f64::from(file.rate),
                );
                let mut cols = Vec::with_capacity(width);
                let mut at = (scroll - from).rem_euclid(long);
                while cols.len() < width {
                    let n = (((long - at) / frames_per_px).ceil().max(1.0) as usize)
                        .min(width - cols.len());
                    cols.extend(columns(file, ch, from + at, frames_per_px, n));
                    at = (at + n as f64 * frames_per_px).rem_euclid(long);
                }
                cols
            }
        };
        let mid = top + centre;
        for (i, (lo, hi)) in cols.iter().enumerate() {
            let x = cx0 + skip + i as f32 + 0.5;
            let a = mid - hi * 20.0;
            let b = mid - lo * 20.0;
            // Whole pixels, and never less than one: quiet sound is still a line.
            let (a, b) = (a.floor(), b.ceil().max(a.floor() + 1.0));
            p.rect(r(x - 0.5, a, x + 0.5, b), t.wave);
        }
    }
    if tl.volume {
        p.hline(top + 28.5, cx0, cx1, LEVEL_LINE);
    }
    p.outline(body, if selected { ACCENT } else { t.colour });
    // Name, fade handles and the lane tag.
    let mut title = k.name.clone();
    if k.muted {
        title.push_str(" (muted)");
    }
    if k.locked {
        title.push_str(" (locked)");
    }
    if let Some(t) = &k.take {
        title.push_str(&format!(
            " (take {}{})",
            t.number,
            if t.active { "" } else { ", not playing" }
        ));
    }
    p.text(
        cx0.max(lane_x) + 7.0,
        top + 7.0,
        &title,
        11.0,
        if k.muted || k.waiting() {
            TEXT_DIM
        } else {
            TEXT
        },
    );
    let handle = c(0xa9, 0xaf, 0xb5);
    let fin = cx0 + k.look.fade_in.length * tl.pps;
    let fout = end - k.look.fade_out.length * tl.pps;
    if k.look.fade_in.length > 0.0 {
        p.p.line_segment(
            [pos2(cx0, y0 + TRACK_H - 2.0), pos2(fin, top + 15.0)],
            Stroke::new(1.5, handle),
        );
    }
    if k.look.fade_out.length > 0.0 {
        p.p.line_segment(
            [pos2(fout, top + 15.0), pos2(end, y0 + TRACK_H - 2.0)],
            Stroke::new(1.5, handle),
        );
    }
    // Each handle is a small box, its light half on the side the sound is.
    for (left, rising) in [(fin + 2.0, true), (fout - 15.0, false)] {
        let b = r(left, top + 17.0, left + 13.0, top + 30.0);
        if b.max.x < lane_x || b.min.x > x1 || cx1 - cx0 < 34.0 {
            continue;
        }
        p.rect(b, Color32::from_black_alpha(150));
        p.p.add(egui::Shape::convex_polygon(
            if rising {
                vec![b.right_top(), b.right_bottom(), b.left_bottom()]
            } else {
                vec![b.left_top(), b.right_bottom(), b.left_bottom()]
            },
            handle,
            Stroke::NONE,
        ));
        p.outline(b, c(0xd8, 0xd8, 0xde));
    }
    if cx1 - cx0 > 100.0 && cx1 >= end - 0.5 {
        let tag = r(cx1 - 69.0, top, cx1 - 14.0, top + 12.0);
        p.p.rect_filled(tag, 3.0, Color32::from_black_alpha(120));
        p.text(tag.min.x + 5.0, top + 6.0, "Volume ▾", 11.0, TEXT);
    }
}

/// Draws the tracks into the lanes area of the Editor panel `rect`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tracks(
    p: &P,
    rect: Rect,
    list: &[DemoTrack],
    media: &[Option<std::sync::Arc<WaveData>>],
    synthetic: &WaveData,
    playhead_seconds: f32,
    selected_track: Option<usize>,
    selected: &[(usize, usize)],
    markers: &[DemoMarker],
    selection: Option<(f32, f32)>,
    master_db: f32,
    tl: Timeline,
) {
    let (x0, x1) = (rect.min.x, rect.max.x - 14.0);
    let base = rect.min.y + 96.0;
    let top = base + tl.head;
    let bottom = rect.max.y - 32.0;
    let lane_x = x0 + HEADER_W;
    let down = scrolled(rect, list.len(), tl);
    // The area under the tracks: header column darker, lanes plain.
    p.rect(r(x0, top, lane_x, bottom), BELOW);
    p.rect(r(lane_x, top, x1 + 14.0, bottom), SURFACE_0);
    // Rows scrolled out of the area are clipped away.
    {
        let area =
            p.p.with_clip_rect(p.p.clip_rect().intersect(r(x0, top, x1 + 14.0, bottom)));
        let p = &P { p: &area };
        let first = top - down;
        for (i, t) in list.iter().enumerate() {
            let y0 = first + i as f32 * PITCH;
            let odd = i % 2 == 0;
            header(p, x0, y0, t, odd, selected_track == Some(i));
            p.rect(
                r(lane_x, y0, x1, y0 + TRACK_H),
                if odd { LANE_ODD } else { LANE_EVEN },
            );
            for (j, k) in t.clips.iter().enumerate() {
                let file = k
                    .media
                    .and_then(|n| media.get(n))
                    .and_then(|f| f.as_deref())
                    .unwrap_or(synthetic);
                let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(r(
                    lane_x,
                    top,
                    x1 + 14.0,
                    rect.max.y,
                )));
                let lanes = P { p: &inside };
                clip(
                    &lanes,
                    lane_x,
                    x1,
                    y0,
                    t,
                    k,
                    file,
                    selected.contains(&(i, j)),
                    tl,
                );
            }
        }
        // The Master row.
        let my = first + list.len() as f32 * PITCH;
        p.rect(r(x0, my, x0 + HEAD_INNER, my + 69.0), MASTER_HEAD);
        p.rect(r(x0, my, x0 + 10.0, my + 69.0), ACCENT);
        p.text(x0 + 17.0, my + 12.0, "OUT", 10.0, TEXT_DIM);
        p.text(x0 + 39.0, my + 11.5, "Master", FONT_SIZE, TEXT);
        let fx = r(x0 + 167.0, my + 3.0, x0 + 187.0, my + 20.0);
        p.outline_round(fx, BORDER_STRONG, 3.0);
        p.text_center(fx.center().x, fx.center().y, "fx", 11.0, TEXT_DIM);
        knob(
            p,
            x0 + 37.0,
            my + 35.0,
            crate::dials::angle(master_db, -60.0, 12.0),
        );
        p.mono(x0 + 50.0, my + 35.0, &volume_text(master_db), 12.0, VALUE);
        small_toggle(
            p,
            r(x0 + 90.0, my + 27.0, x0 + 120.0, my + 42.0),
            "MONO",
            false,
        );
        meter(p, x0 + 192.0, my + 24.0, 51.0);
        p.rect(r(lane_x, my, x1, my + 69.0), MASTER_LANE);
        p.p.text(
            pos2(lane_x + 12.0, my + 35.0),
            Align2::LEFT_CENTER,
            "Master: the whole mix, after every track and bus. Its fader and Voice Chain apply last.",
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
            let mut y = top;
            while y < bottom {
                p.vline(mx + 0.5, y, (y + 3.0).min(bottom), colour);
                y += 6.0;
            }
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
        let tw = p.width(&k.name, FONT_SIZE_SMALL);
        p.rect(
            r(mx + 7.0, top_y, mx + 7.0 + tw + 4.0, top_y + 12.0),
            SURFACE_2,
        );
        p.text(mx + 9.0, top_y + 6.0, &k.name, FONT_SIZE_SMALL, TEXT);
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
    /// A clip (track, clip).
    Clip(usize, usize),
    /// Empty lane space of a track.
    Lane(usize),
    /// A header button: the track and 0 for M, 1 for S, 2 for R.
    Button(usize, usize),
    /// The ruler, at this time in seconds.
    Ruler(f32),
    /// The video bar's row, at this time in seconds.
    VideoBar(f32),
    Nothing,
}

/// What lies under the point `at` in the Editor panel `rect` with `list` open.
pub fn hit(rect: Rect, list: &[DemoTrack], tl: Timeline, at: egui::Pos2) -> Hit {
    let lane_x = rect.min.x + HEADER_W;
    let ruler_top = rect.min.y + 74.0;
    let base = rect.min.y + 96.0;
    let top = base + tl.head;
    if !rect.contains(at) {
        return Hit::Nothing;
    }
    if at.y >= base && at.y < top {
        return if at.x >= lane_x {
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
    if at.y >= rect.max.y - 32.0 {
        return Hit::Nothing;
    }
    let from_top = at.y - top + scrolled(rect, list.len(), tl);
    let i = (from_top / PITCH).floor() as usize;
    let y_in = from_top - i as f32 * PITCH;
    if i >= list.len() || y_in >= TRACK_H {
        return Hit::Nothing;
    }
    if at.x < lane_x {
        let bx = rect.min.x + 75.0;
        if (4.0..21.0).contains(&y_in) {
            for k in 0..3 {
                let x = bx + k as f32 * 23.5;
                if (x..x + 20.0).contains(&at.x) {
                    return Hit::Button(i, k);
                }
            }
        }
        if (26.0..43.0).contains(&y_in) && (166.0..186.0).contains(&(at.x - rect.min.x)) {
            return Hit::Button(i, 3);
        }
        return Hit::Header(i);
    }
    let s = tl.time(lane_x, at.x);
    for (j, k) in list[i].clips.iter().enumerate() {
        if s >= k.start && s < k.start + k.length {
            return Hit::Clip(i, j);
        }
    }
    Hit::Lane(i)
}

/// The time in seconds at pixel column `x` of the lanes in the Editor panel `rect`.
pub fn time_at(rect: Rect, tl: Timeline, x: f32) -> f32 {
    tl.time(rect.min.x + HEADER_W, x)
}

/// How far down `count` tracks can scroll in the Editor panel `rect` (the Master row included).
pub fn max_down(rect: Rect, count: usize, head: f32) -> f32 {
    ((count as f32 + 1.0) * PITCH - (rect.height() - 96.0 - head - 32.0)).max(0.0)
}

/// The scroll in effect: never past the last row, so deleting tracks cannot leave an empty view.
pub(crate) fn scrolled(rect: Rect, count: usize, tl: Timeline) -> f32 {
    tl.down.clamp(0.0, max_down(rect, count, tl.head))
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
    tl: Timeline,
    at: egui::Pos2,
) -> Option<(usize, usize, Zone)> {
    let lane_x = rect.min.x + HEADER_W;
    let top = rect.min.y + 96.0 + tl.head;
    if at.x < lane_x || at.y < top || at.y >= rect.max.y - 32.0 {
        return None;
    }
    let from_top = at.y - top + scrolled(rect, list.len(), tl);
    let i = (from_top / PITCH).floor() as usize;
    let y_in = from_top - i as f32 * PITCH;
    if y_in >= TRACK_H {
        return None;
    }
    // Later clips are drawn over earlier ones.
    for (j, k) in list.get(i)?.clips.iter().enumerate().rev() {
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
pub fn row_at(rect: Rect, count: usize, tl: Timeline, y: f32) -> Option<usize> {
    let top = rect.min.y + 96.0 + tl.head;
    if y < top || y >= rect.max.y - 32.0 {
        return None;
    }
    let i = ((y - top + scrolled(rect, count, tl)) / PITCH).floor() as usize;
    (i < count).then_some(i)
}

/// The width of the lanes in the Editor panel `rect`.
pub fn lane_width(rect: Rect) -> f32 {
    (rect.width() - 14.0 - HEADER_W).max(1.0)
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
    let lane_x = x0 + HEADER_W;
    let y = rect.min.y + 96.0;
    p.rect(r(x0, y, x1, y + tl.head), SURFACE_2);
    p.text(x0 + 17.0, y + 9.0, "Video", FONT_SIZE_SMALL, TEXT_DIM);
    let Some((a, b)) = video_span(lane_x, x1, tl, offset, duration) else {
        return;
    };
    let bar = r(a, y + 1.0, b, y + tl.head - 1.0);
    p.rect(bar, MASTER_HEAD);
    p.outline(bar, ACCENT);
    p.rect(r(a, y + 1.0, a + VIDEO_GRIP, y + tl.head - 1.0), ACCENT);
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(bar));
    P { p: &inside }.text(a + VIDEO_GRIP + 6.0, y + 9.0, name, FONT_SIZE_SMALL, TEXT);
}

/// The times of the ruler's marks across `width` pixels, for snapping.
pub fn ruler_marks(tl: Timeline, width: f32) -> Vec<f32> {
    let minor = ruler_step(tl) / 4.0;
    let mut n = (f64::from(tl.start) / minor).ceil();
    let end = f64::from(tl.start + width / tl.pps);
    let mut out = Vec::new();
    while n * minor <= end {
        out.push((n * minor) as f32);
        n += 1.0;
    }
    out
}

fn ruler_step(tl: Timeline) -> f64 {
    crate::waveform::RULER_STEPS
        .iter()
        .copied()
        .find(|s| *s * f64::from(tl.pps) >= 80.0)
        .unwrap_or(3600.0)
}

/// The ruler over the lanes: labelled steps at least 80 pixels apart, with quarter ticks.
fn ruler_ticks(p: &P, ruler: Rect, tl: Timeline) {
    let inside = p.p.with_clip_rect(p.p.clip_rect().intersect(ruler));
    let p = P { p: &inside };
    p.rect(ruler, SURFACE_2);
    let major = ruler_step(tl);
    let minor = major / 4.0;
    let start = f64::from(tl.start);
    let mut tick = (start / minor).floor() * minor;
    loop {
        let x = ruler.min.x + ((tick - start) * f64::from(tl.pps)) as f32;
        if x > ruler.max.x {
            break;
        }
        if ((tick / minor).round() as i64) % 4 == 0 {
            p.vline(x, ruler.min.y + 8.0, ruler.max.y, BORDER_STRONG);
            p.text(
                x + 3.0,
                ruler.min.y + 8.0,
                &crate::waveform::ruler_label(tick),
                11.0,
                TEXT_DIM,
            );
        } else {
            p.vline(x, ruler.min.y + 15.0, ruler.max.y, BORDER);
        }
        tick += minor;
    }
    p.hline(ruler.max.y - 1.0, ruler.min.x, ruler.max.x, BORDER);
}
