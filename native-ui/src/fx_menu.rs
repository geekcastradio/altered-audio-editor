// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The Effects menu in the Multitrack editor: each entry adds that effect to the Voice Chain of
//! the selected track (or clip) and opens its settings.

use crate::shell::{Scene, View};

/// The menu's label and the effect it adds.
pub const EFFECTS: &[(&str, &str)] = &[
    ("Gain (in the Voice Chain)", "altaudio.gain"),
    ("Channel Mixer", "altaudio.channel-mixer"),
    ("Vox Strip (vocal chain)", "altaudio.vox_strip"),
    ("Delay and Echo", "altaudio.echo"),
    ("Convolution Reverb", "altaudio.convolution_reverb"),
    ("Room Reverb", "altaudio.room-reverb"),
    ("Tape Delay", "altaudio.tape-delay"),
    ("Chorus", "altaudio.chorus"),
    ("Flanger", "altaudio.flanger"),
    ("Phaser", "altaudio.phaser"),
    ("Distortion", "altaudio.distortion"),
    ("Dynamics", "altaudio.dynamics"),
    ("Dynamics Curve", "altaudio.dynamics_curve"),
    (
        "Dynamics (Gate, Compressor, Expander, Limiter)",
        "altaudio.dynamics_suite",
    ),
    ("Limiter", "altaudio.limiter"),
    ("Breath Gate", "altaudio.breath_gate"),
    ("De-Esser", "altaudio.deesser"),
    ("Plosive Tamer", "altaudio.plosive"),
    ("Speech Leveler", "altaudio.speech_leveler"),
    ("Multiband Compressor", "altaudio.multiband"),
    ("Expander / Gate", "altaudio.expander"),
    ("Parametric EQ", "altaudio.parametric_eq"),
    ("Band EQ (10 bands)", "altaudio.band_eq_10"),
    ("Band EQ (20 bands)", "altaudio.band_eq_20"),
    ("Band EQ (30 bands)", "altaudio.band_eq_30"),
    ("Curve EQ", "altaudio.curve_eq"),
    ("Precision Filter", "altaudio.precision_filter"),
    ("Notch Filter", "altaudio.notch"),
    ("Hum Cut", "altaudio.hum_cut"),
    ("Noise Reducer", "altaudio.noise_reducer"),
    ("Noise Print Reducer", "altaudio.noise_print"),
    ("Hiss Reducer", "altaudio.hiss_reducer"),
    ("Room Reducer", "altaudio.room_reducer"),
    ("Click Repair", "altaudio.click_repair"),
    ("Clip Repair", "altaudio.clip_repair"),
    ("DC Offset Fix", "altaudio.dc_offset"),
    ("Sound Eraser", "altaudio.sound_eraser"),
    ("Pitch Shift", "altaudio.pitch_shift"),
    ("Center Remover (remove vocals)", "altaudio.center_remover"),
    (
        "Center Channel Extractor (keep or remove the middle)",
        "altaudio.center_extract",
    ),
    ("Phase Rotate", "altaudio.phase_rotate"),
    ("Stereo Expander", "altaudio.stereo-expander"),
];

fn id_of(label: &str) -> Option<&'static str> {
    EFFECTS.iter().find(|e| e.0 == label).map(|e| e.1)
}

impl View {
    /// Whether the Effects menu adds to a Voice Chain here. In the Waveform editor that is the
    /// chain the open file is heard through, until it is applied.
    fn takes_effects(&self) -> bool {
        matches!(self.scene, Scene::Multitrack | Scene::Waveform)
    }

    /// Whether this Effects row adds to a Voice Chain now. None when it is not one of them.
    pub(crate) fn fx_row(&self, label: &str) -> Option<bool> {
        if !self.takes_effects() {
            return None;
        }
        id_of(label)?;
        Some(self.chain_target().is_some())
    }

    /// Adds the effect of this Effects menu path. False when it is not one, or not here.
    pub(crate) fn fx_command(&mut self, path: &str) -> bool {
        if !self.takes_effects() || !path.starts_with("Effects > ") {
            return false;
        }
        let Some(id) = path.rsplit(" > ").next().and_then(id_of) else {
            return false;
        };
        if self.chain_target().is_none() {
            self.chosen = Some("Select a track or one clip first.".into());
        } else {
            self.aim_effect();
            self.add_effect(id);
        }
        true
    }

    /// An effect from the menu bar goes to the one chosen clip, else to the chosen track, and the
    /// Voice Chain panel shows that one.
    pub(crate) fn aim_effect(&mut self) {
        let clip = self.chosen_clips().len() == 1;
        if self.scene == Scene::Multitrack && self.clip_scope != clip {
            self.chain_tab(clip);
        }
    }
}
