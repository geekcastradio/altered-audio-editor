// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Lists the audio streams inside one file. A video can carry several, for example
//! one per language. Only the headers are read, so this is quick even for a large file.

use std::path::Path;

use serde::Serialize;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackFlags};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use super::probe::ProbeError;
use super::scan::is_supported;

/// One audio stream in a file.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioStream {
    /// The container's own id for the stream. This is what a later load asks for.
    pub id: u32,
    /// Position among the audio streams, counting from 1.
    pub number: usize,
    /// Codec, for example "aac".
    pub codec: String,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    /// Language code as the container stores it, for example "eng".
    pub language: Option<String>,
    /// The stream's own title, when the file has one, for example "Deutsch".
    pub name: Option<String>,
    /// The container marks this as the stream a player starts with.
    pub is_default: bool,
    /// The container marks this as a commentary stream.
    pub is_commentary: bool,
}

impl AudioStream {
    /// A name to show: the file's own title, or "Audio 2 (deu)" when it gives none.
    pub fn label(&self) -> String {
        if let Some(name) = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
        {
            return name.to_string();
        }
        match self
            .language
            .as_deref()
            .map(str::trim)
            .filter(|l| !l.is_empty())
        {
            Some(lang) => format!("Audio {} ({lang})", self.number),
            None => format!("Audio {}", self.number),
        }
    }
}

/// All audio streams in the file, in container order. An unsupported file is an error;
/// a file with no audio gives an empty list.
pub fn audio_streams(path: &Path) -> Result<Vec<AudioStream>, ProbeError> {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(ProbeError::NotFound),
        Err(e) => return Err(e.into()),
    };
    if !meta.is_file() || !is_supported(path) {
        return Err(ProbeError::UnsupportedType);
    }
    let opened = super::longwav::open_source(path)?;
    let mss = MediaSourceStream::new(opened.source, Default::default());
    let mut hint = Hint::new();
    if opened.long.is_some() {
        hint.with_extension("wav");
    } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| ProbeError::UnknownFormat)?;

    // The decoder does not pass on the language or title of MP4 family or Matroska tracks.
    let mut names = super::mp4_names::read_track_names(path);
    if names.is_empty() {
        names = super::mkv_names::read_track_names(path);
    }
    let mut out = Vec::new();
    for track in format.tracks() {
        let Some(params) = track.codec_params.as_ref().and_then(|p| p.audio()) else {
            continue;
        };
        let codec = super::opus::codecs()
            .get_audio_decoder(params.codec)
            .map_or_else(
                || params.codec.to_string(),
                |r| r.codec.info.short_name.to_string(),
            );
        let header = names.get(&track.id);
        out.push(AudioStream {
            id: track.id,
            number: out.len() + 1,
            codec,
            sample_rate: params.sample_rate,
            channels: params.channels.as_ref().map(|c| c.count() as u16),
            language: track
                .language
                .clone()
                .or_else(|| header.and_then(|h| h.language.clone())),
            name: header.and_then(|h| h.name.clone()),
            is_default: track.flags.contains(TrackFlags::DEFAULT),
            is_commentary: track.flags.contains(TrackFlags::COMMENTARY),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(name)
    }

    #[test]
    fn reads_mp4_track_titles_written_by_ffmpeg() {
        let streams = audio_streams(&fixture("titled-audio.mp4")).unwrap();
        assert_eq!(streams.len(), 2, "{streams:?}");
        assert_eq!(streams[0].name.as_deref(), Some("Host mic"));
        assert_eq!(streams[0].language.as_deref(), Some("eng"));
        assert_eq!(streams[1].name.as_deref(), Some("Guest"));
    }

    #[test]
    fn reads_matroska_track_titles() {
        let streams = audio_streams(&fixture("two-audio.mkv")).unwrap();
        assert_eq!(streams.len(), 2, "{streams:?}");
        assert_eq!(streams[0].name.as_deref(), Some("Host mic"));
        assert_eq!(streams[0].language.as_deref(), Some("eng"));
        assert_eq!(streams[1].name.as_deref(), Some("Guest"));
    }

    #[test]
    fn lists_both_audio_streams_of_a_video() {
        let streams = audio_streams(&fixture("two-audio.mp4")).unwrap();
        assert_eq!(streams.len(), 2, "{streams:?}");
        assert_eq!(streams[0].number, 1);
        assert_eq!(streams[1].number, 2);
        assert_ne!(streams[0].id, streams[1].id);
        assert_eq!(streams[0].sample_rate, Some(48_000));
        assert_eq!(streams[0].channels, Some(2));
        assert_eq!(streams[1].sample_rate, Some(44_100));
        assert_eq!(streams[1].channels, Some(1));
        assert_eq!(streams[0].language.as_deref(), Some("eng"));
        assert_eq!(streams[1].language.as_deref(), Some("deu"));
        assert_eq!(streams[0].name.as_deref(), Some("English"));
        assert_eq!(streams[1].name.as_deref(), Some("Deutsch"));
        assert_eq!(streams[1].label(), "Deutsch");
        assert!(streams.iter().all(|s| s.codec.eq_ignore_ascii_case("aac")));
    }

    #[test]
    fn a_plain_audio_file_has_one_stream() {
        let streams = audio_streams(&fixture("he-aac-48k.m4a")).unwrap();
        assert_eq!(streams.len(), 1);
        assert_eq!(streams[0].number, 1);
    }

    #[test]
    fn a_missing_file_is_not_found() {
        assert!(matches!(
            audio_streams(&fixture("nope.mp4")),
            Err(ProbeError::NotFound)
        ));
    }

    #[test]
    fn labels_use_the_number_and_the_language() {
        let mut s = AudioStream {
            id: 3,
            number: 2,
            codec: "aac".into(),
            sample_rate: None,
            channels: None,
            language: Some("deu".into()),
            name: None,
            is_default: false,
            is_commentary: false,
        };
        assert_eq!(s.label(), "Audio 2 (deu)");
        s.name = Some("Kommentar".into());
        assert_eq!(s.label(), "Kommentar");
        s.name = None;
        s.language = Some("  ".into());
        assert_eq!(s.label(), "Audio 2");
        s.language = None;
        assert_eq!(s.label(), "Audio 2");
    }
}
