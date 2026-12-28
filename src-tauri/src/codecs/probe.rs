// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Identifies an audio file and measures it: format, codec, sample
//! rate, channels and exact length. The first packet is decoded so a
//! file we cannot play is caught at import, not later on the timeline.

use std::path::{Path, PathBuf};

use serde::Serialize;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Duration, TimeBase};
use thiserror::Error;

use super::scan::is_supported;

/// What the Files panel shows about one audio file.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInfo {
    pub path: PathBuf,
    /// File name with extension.
    pub name: String,
    /// Container, for example "WAV" or "M4A".
    pub format: String,
    /// Codec, for example "PCM 24-bit" or "MP3".
    pub codec: String,
    pub sample_rate: u32,
    pub channels: u16,
    /// Length in sample frames at the file's own rate.
    pub length: u64,
    /// Bits per sample for lossless files. None for lossy codecs.
    pub bit_depth: Option<u32>,
    /// Size on disk in bytes.
    pub file_size: u64,
}

impl AudioInfo {
    /// Length in seconds.
    pub fn duration_seconds(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.length as f64 / f64::from(self.sample_rate)
        }
    }
}

/// Why a file could not be imported. Messages are shown to the user.
#[derive(Debug, Error)]
pub enum ProbeError {
    #[error("File not found")]
    NotFound,
    #[error("Not an audio file this app can open")]
    UnsupportedType,
    #[error("Could not recognize the audio format")]
    UnknownFormat,
    #[error("No audio in this file")]
    NoAudio,
    #[error("Codec not supported: {0}")]
    UnsupportedCodec(String),
    #[error("File is damaged or incomplete: {0}")]
    Damaged(String),
    #[error("Could not read file: {0}")]
    Io(#[from] std::io::Error),
}

/// Reads enough of the file to describe it. Runs in time roughly
/// proportional to file size only when the container does not store
/// its length (some MP3 files); otherwise it reads just the header and
/// one packet.
pub fn probe(path: &Path) -> Result<AudioInfo, ProbeError> {
    probe_stream(path, None)
}

/// Like `probe`, but describes the audio stream with this id (see
/// `audio_streams`). None, or an id that is not an audio stream of the file,
/// describes the default stream.
pub fn probe_stream(path: &Path, stream: Option<u32>) -> Result<AudioInfo, ProbeError> {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(ProbeError::NotFound),
        Err(e) => return Err(e.into()),
    };
    // The extension is the quick check; the header decides for files with another or no extension.
    if !meta.is_file() || !(is_supported(path) || super::sniff(path) == Some(super::Sniffed::Audio))
    {
        return Err(ProbeError::UnsupportedType);
    }

    // RF64, BW64 and Wave64 are shown to the decoder as plain WAV.
    let opened = super::longwav::open_source(path)?;
    let long = opened.long;
    let mss = MediaSourceStream::new(opened.source, Default::default());
    let mut hint = Hint::new();
    if long.is_some() {
        hint.with_extension("wav");
    } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| match e {
            SymError::IoError(io) if io.kind() == std::io::ErrorKind::UnexpectedEof => {
                ProbeError::Damaged("the file ends too early".into())
            }
            SymError::IoError(io) => ProbeError::Io(io),
            _ => ProbeError::UnknownFormat,
        })?;

    let container = match long {
        Some((_, name)) => name.to_string(),
        None => container_label(format.format_info().short_name, path),
    };

    let chosen = stream.and_then(|id| {
        format
            .tracks()
            .iter()
            .find(|t| t.id == id && t.codec_params.as_ref().and_then(|p| p.audio()).is_some())
    });
    let track = match chosen {
        Some(t) => t,
        None => format
            .default_track(TrackType::Audio)
            .ok_or(ProbeError::NoAudio)?,
    }
    .clone();
    let opus_lead = super::opus::lead_frames(format.as_ref(), &track);
    let params: AudioCodecParameters = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .cloned()
        .ok_or(ProbeError::NoAudio)?;

    let registered = super::opus::codecs()
        .get_audio_decoder(params.codec)
        .ok_or_else(|| ProbeError::UnsupportedCodec(params.codec.to_string()))?;
    let codec_name = registered.codec.info.short_name;

    let mut decoder = super::opus::codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|e| ProbeError::UnsupportedCodec(format!("{codec_name} ({e})")))?;

    // Decode the first audio packet. This proves the codec variant is
    // supported and fills in rate and channels when the header lacks them.
    let mut sample_rate = params.sample_rate;
    let mut channels = params.channels.as_ref().map(|c| c.count());
    let mut scanned: u64 = 0;
    let mut first_pts: Option<i64> = None;
    let mut he_core = false;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => return Err(ProbeError::Damaged("no audio data".into())),
            Err(e) => return Err(damaged(e)),
        };
        if packet.track_id != track.id {
            continue;
        }
        scanned += packet.dur.get();
        first_pts.get_or_insert(packet.pts.get());
        match decoder.decode(&packet) {
            Ok(buf) => {
                let spec = buf.spec();
                sample_rate = sample_rate.or(Some(spec.rate()));
                if codec_name.eq_ignore_ascii_case("aac") {
                    if let Some(rate) = sample_rate {
                        he_core =
                            is_core_only(buf.frames(), packet.dur.get(), track.time_base, rate);
                    }
                }
                channels = channels.or(Some(spec.channels().count()));
                break;
            }
            // A bad first packet is common in streams cut mid-frame.
            Err(SymError::DecodeError(_)) => continue,
            Err(SymError::Unsupported(what)) => {
                return Err(ProbeError::UnsupportedCodec(format!(
                    "{codec_name}, {what}"
                )))
            }
            Err(e) => return Err(damaged(e)),
        }
    }

    let mut sample_rate = sample_rate.filter(|r| *r > 0).ok_or(ProbeError::NoAudio)?;
    // With the high band decoder built in, an HE-AAC file keeps its real rate and length.
    #[cfg(feature = "pure-he-aac")]
    let high_band = if he_core {
        super::he_aac::HeAac::new(params.extra_data.as_deref()).map(|h| h.rate())
    } else {
        None
    };
    #[cfg(not(feature = "pure-he-aac"))]
    let high_band: Option<u32> = None;
    if let Some(rate) = high_band {
        sample_rate = rate;
    } else if he_core {
        sample_rate /= 2;
    }
    let half = he_core && high_band.is_none();
    let channels = channels.filter(|c| *c > 0).ok_or(ProbeError::NoAudio)?;
    let time_base = track.time_base;

    let length = match (long.map(|l| l.0).or(track.num_frames), track.duration) {
        (Some(n), _) if half => n / 2,
        (Some(n), _) => n,
        (None, Some(d)) => to_frames(d.get(), time_base, sample_rate),
        (None, None) => {
            let ticks = count_remaining(format.as_mut(), track.id, scanned, first_pts)?;
            to_frames(ticks, time_base, sample_rate)
        }
    };
    // The encoder's own silence at the start is not part of the sound.
    let lead = if codec_name.eq_ignore_ascii_case("aac") {
        lead_frames(path, track.id, sample_rate)
    } else {
        u64::from(opus_lead)
    };
    let length = length.saturating_sub(lead);

    Ok(AudioInfo {
        path: path.to_path_buf(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        format: container,
        codec: if high_band.is_some() {
            "AAC (HE)".into()
        } else if he_core {
            "AAC (HE, without high band)".into()
        } else {
            codec_label(codec_name, params.bits_per_sample)
        },
        sample_rate,
        channels: u16::try_from(channels).unwrap_or(u16::MAX),
        length,
        bit_depth: if is_lossless(codec_name) {
            params.bits_per_sample
        } else {
            None
        },
        file_size: meta.len(),
    })
}

fn lead_frames(path: &Path, track: u32, rate: u32) -> u64 {
    (super::mp4_names::encoder_delay(path, track) * f64::from(rate)).round() as u64
}

/// The encoder's delay that is left out at the start of an AAC file, in frames at `rate`. Files
/// were read with it until 0.75.30, so sessions from before count from there.
pub fn lead_in(path: &Path, stream: Option<u32>, rate: u32) -> u64 {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let family = ["m4a", "mp4", "m4v", "mov", "m4b", "3gp"];
    if !family.iter().any(|e| ext.eq_ignore_ascii_case(e)) {
        return 0;
    }
    let mut hint = Hint::new();
    hint.with_extension(ext);
    let Ok(file) = std::fs::File::open(path) else {
        return 0;
    };
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let Ok(format) = symphonia::default::get_probe().probe(
        &hint,
        source,
        FormatOptions::default(),
        MetadataOptions::default(),
    ) else {
        return 0;
    };
    let sound = |t: &&symphonia::core::formats::Track| {
        t.codec_params.as_ref().and_then(|p| p.audio()).is_some()
    };
    let track = stream
        .and_then(|id| format.tracks().iter().filter(sound).find(|t| t.id == id))
        .or_else(|| format.default_track(TrackType::Audio));
    let aac = symphonia::core::codecs::audio::well_known::CODEC_ID_AAC;
    match track {
        Some(t)
            if t.codec_params
                .as_ref()
                .and_then(|p| p.audio())
                .is_some_and(|p| p.codec == aac) =>
        {
            lead_frames(path, t.id, rate)
        }
        _ => 0,
    }
}

/// Sums packet durations to the end of the stream, without decoding.
///
/// Matroska and WebM do not store a duration for each packet of most codecs,
/// so the sum comes out as zero. Then the length is estimated from the packet
/// timestamps: the span from the first packet to the last, plus one average
/// packet for the last packet's own length.
fn count_remaining(
    format: &mut dyn FormatReader,
    track_id: u32,
    mut ticks: u64,
    first_pts: Option<i64>,
) -> Result<u64, ProbeError> {
    let mut last_pts = first_pts;
    let mut packets: u64 = u64::from(first_pts.is_some());
    loop {
        match format.next_packet() {
            Ok(Some(p)) if p.track_id == track_id => {
                ticks += p.dur.get();
                last_pts = Some(p.pts.get());
                packets += 1;
            }
            Ok(Some(_)) => {}
            Ok(None) => break,
            // A truncated tail still has a usable length.
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(damaged(e)),
        }
    }
    if ticks == 0 {
        if let (Some(first), Some(last)) = (first_pts, last_pts) {
            if packets > 1 && last > first {
                let span = (last - first) as u64;
                ticks = span + span / (packets - 1);
            }
        }
    }
    Ok(ticks)
}

/// True when an AAC packet decodes to half the samples its timestamps
/// promise. That is HE-AAC: the file stores a half-rate core plus a
/// spectral band replication layer that this decoder does not apply.
/// Reading the core at the file's stated rate would play it at double speed,
/// so the caller halves the rate instead and the highs are missing.
pub(crate) fn is_core_only(
    decoded_frames: usize,
    packet_ticks: u64,
    time_base: Option<TimeBase>,
    rate: u32,
) -> bool {
    if decoded_frames == 0 {
        return false;
    }
    let expected = to_frames(packet_ticks, time_base, rate);
    let ratio = expected * 10 / decoded_frames as u64;
    (19..=21).contains(&ratio)
}

fn to_frames(ticks: u64, time_base: Option<TimeBase>, sample_rate: u32) -> u64 {
    match time_base.and_then(|tb| tb.calc_duration(Duration::new(ticks))) {
        Some(t) => (t.as_secs_f64() * f64::from(sample_rate)).round() as u64,
        None => ticks,
    }
}

fn damaged(e: SymError) -> ProbeError {
    match e {
        SymError::IoError(io) if io.kind() == std::io::ErrorKind::UnexpectedEof => {
            ProbeError::Damaged("the file ends too early".into())
        }
        SymError::IoError(io) => ProbeError::Io(io),
        other => ProbeError::Damaged(other.to_string()),
    }
}

fn container_label(short_name: &str, path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_uppercase();
    match short_name {
        "wave" => "WAV".into(),
        "aiff" => "AIFF".into(),
        "flac" => "FLAC".into(),
        "ogg" => "OGG".into(),
        "mp1" | "mp2" | "mp3" => "MP3".into(),
        "isomp4" if ext == "MP4" => "MP4".into(),
        "isomp4" => "M4A".into(),
        "adts" | "aac" => "AAC".into(),
        _ if !ext.is_empty() => ext,
        other => other.to_ascii_uppercase(),
    }
}

fn is_lossless(codec: &str) -> bool {
    let c = codec.to_ascii_lowercase();
    c.starts_with("pcm") || c == "flac" || c == "alac"
}

fn codec_label(short_name: &str, bits: Option<u32>) -> String {
    let lower = short_name.to_ascii_lowercase();
    if lower.starts_with("pcm") {
        let float = lower.starts_with("pcm_f");
        return match (bits, float) {
            (Some(b), true) => format!("PCM {b}-bit float"),
            (Some(b), false) => format!("PCM {b}-bit"),
            (None, _) => "PCM".into(),
        };
    }
    match lower.as_str() {
        "mp3" | "mp2" | "mp1" | "flac" | "aac" | "alac" => short_name.to_ascii_uppercase(),
        "vorbis" => "Vorbis".into(),
        "opus" => "Opus".into(),
        _ => short_name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_containers() {
        assert_eq!(container_label("wave", Path::new("a.wav")), "WAV");
        assert_eq!(container_label("isomp4", Path::new("a.m4a")), "M4A");
        assert_eq!(container_label("isomp4", Path::new("a.mp4")), "MP4");
        assert_eq!(container_label("mystery", Path::new("a.xyz")), "XYZ");
    }

    #[test]
    fn labels_codecs() {
        assert_eq!(codec_label("pcm_s24le", Some(24)), "PCM 24-bit");
        assert_eq!(codec_label("pcm_f32le", Some(32)), "PCM 32-bit float");
        assert_eq!(codec_label("vorbis", None), "Vorbis");
        assert_eq!(codec_label("opus", None), "Opus");
        assert_eq!(codec_label("vorbis", None), "Vorbis");
    }

    #[test]
    fn refuses_missing_and_unsupported_files() {
        assert!(matches!(
            probe(Path::new("definitely/not/here.wav")),
            Err(ProbeError::NotFound)
        ));
        let dir = tempfile::tempdir().unwrap();
        let txt = dir.path().join("notes.txt");
        std::fs::write(&txt, b"hello").unwrap();
        assert!(matches!(probe(&txt), Err(ProbeError::UnsupportedType)));
        let fake = dir.path().join("fake.wav");
        std::fs::write(&fake, b"this is not audio at all").unwrap();
        assert!(matches!(probe(&fake), Err(ProbeError::UnknownFormat)));
    }
}
