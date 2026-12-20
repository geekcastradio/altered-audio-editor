// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Properties panel's stretch and pitch settings as the panel shows them. The Rust copy of
//! `settingsOf` and `varispeedSemitones` in
//! `src/panels/properties/clip-props.ts`, tested against `shared-fixtures/stretch-settings.json`.
//! Turning the settings into a clip change stays with the stretch length rules.

use crate::js_compat::js_round;

pub const PITCH_MIN: f64 = -24.0;
pub const PITCH_MAX: f64 = 24.0;
pub const STRETCH_MIN: f64 = 0.25;
pub const STRETCH_MAX: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StretchMode {
    Off,
    Live,
    Rendered,
}

impl StretchMode {
    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Live => "live",
            Self::Rendered => "rendered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StretchType {
    Mono,
    Poly,
    Varispeed,
}

impl StretchType {
    pub fn id(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Poly => "poly",
            Self::Varispeed => "varispeed",
        }
    }
}

/// The advanced settings, every one filled in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Advanced {
    pub window_ms: f64,
    pub transient_sensitivity: f64,
    pub preserve_formants: bool,
    pub high_precision: bool,
}

pub const DEFAULT_ADVANCED: Advanced = Advanced {
    window_ms: 30.0,
    transient_sensitivity: 40.0,
    preserve_formants: true,
    high_precision: true,
};

/// The advanced settings as a file may hold them: any may be missing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AdvancedIn {
    pub window_ms: Option<f64>,
    pub transient_sensitivity: Option<f64>,
    pub preserve_formants: Option<bool>,
    pub high_precision: Option<bool>,
}

/// A clip's stretch as stored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchIn {
    pub ratio: f64,
    pub keep_pitch: bool,
    pub pitch: Option<f64>,
    pub polyphonic: Option<bool>,
    pub rendered: Option<bool>,
    pub advanced: Option<AdvancedIn>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchSettings {
    pub mode: StretchMode,
    pub kind: StretchType,
    /// Percent of the natural length.
    pub percent: f64,
    /// Semitones. Ignored for varispeed.
    pub pitch: f64,
    pub advanced: Advanced,
}

/// The settings a clip has now. A looped clip shows as not stretched.
pub fn settings_of(looped: bool, stretch: Option<&StretchIn>) -> StretchSettings {
    let Some(s) = stretch.filter(|_| !looped) else {
        return StretchSettings {
            mode: StretchMode::Off,
            kind: StretchType::Mono,
            percent: 100.0,
            pitch: 0.0,
            advanced: DEFAULT_ADVANCED,
        };
    };
    let a = s.advanced.unwrap_or_default();
    StretchSettings {
        mode: if s.rendered == Some(true) {
            StretchMode::Rendered
        } else {
            StretchMode::Live
        },
        kind: if !s.keep_pitch {
            StretchType::Varispeed
        } else if s.polyphonic == Some(true) {
            StretchType::Poly
        } else {
            StretchType::Mono
        },
        percent: js_round(s.ratio * 10_000.0) / 100.0,
        pitch: if s.keep_pitch {
            s.pitch.unwrap_or(0.0)
        } else {
            0.0
        },
        advanced: Advanced {
            window_ms: a.window_ms.unwrap_or(DEFAULT_ADVANCED.window_ms),
            transient_sensitivity: a
                .transient_sensitivity
                .unwrap_or(DEFAULT_ADVANCED.transient_sensitivity),
            preserve_formants: a
                .preserve_formants
                .unwrap_or(DEFAULT_ADVANCED.preserve_formants),
            high_precision: a.high_precision.unwrap_or(DEFAULT_ADVANCED.high_precision),
        },
    }
}

/// Pitch change of varispeed at a ratio, in semitones (slower is lower).
pub fn varispeed_semitones(ratio: f64) -> f64 {
    -12.0 * ratio.log2()
}
