// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Reading audio files: identify and measure them (`probe`), and stream
//! decoded samples at any rate and channel count (`AudioReader`).

pub mod cue;
#[cfg(feature = "pure-he-aac")]
mod he_aac;
mod longwav;
mod mkv_names;
mod mp4_boxes;
mod mp4_names;
mod opus;
mod probe;
mod reader;
mod scan;
mod sniff;
mod streams;
mod unzip;
pub mod wavlong;

pub use probe::{lead_in, probe, probe_stream, AudioInfo, ProbeError};
pub use reader::{map_channels, unbroken, AudioReader};
pub use scan::{expand_paths, is_supported};
pub use sniff::{sniff, Sniffed};
pub use streams::{audio_streams, AudioStream};
pub use unzip::extract_audio;

/// File extensions the Files panel accepts, lowercase, without the dot.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "wav", "wave", "aif", "aiff", "aifc", "mp3", "flac", "m4a", "mp4", "aac", "ogg", "oga", "opus",
    "mkv", "mka", "webm", "w64", "rf64", "bwf", "mov", "m4v", "caf", "mp2",
];
