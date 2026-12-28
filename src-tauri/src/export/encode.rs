// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Writing audio files in the formats people deliver: WAV, FLAC and MP3.
//!
//! One `Writer` takes interleaved float samples at the source rate and
//! channel count, converts channels and sample rate when the output asks
//! for it, and encodes. Mixdowns, Batch Convert and saving in the
//! Waveform editor all go through it, so a format setting means the same
//! thing everywhere.
//!
//! FLAC uses the pure-Rust `flacenc` crate (Apache-2.0). MP3 uses LAME
//! (LGPL) through `mp3lame-encoder`; MP3 is lossy, so the app warns
//! before saving over an original with it. AAC (M4A) uses the encoder
//! built into the operating system; see `aac.rs`. Ogg Vorbis and Opus use the
//! pure-Rust `vorbis-enc` and `opus-pure` crates (BSD-3-Clause); see `ogg.rs`.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use audioadapter_buffers::owned::InterleavedOwned;
use rubato::{Async, FixedAsync, Resampler, SincInterpolationParameters, WindowFunction};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::codecs::map_channels;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatKind {
    #[default]
    Wav,
    Flac,
    Mp3,
    /// AIFF: whole-number PCM at 16 or 24 bits, up to 4 GB.
    Aiff,
    /// CAF: whole-number PCM at 16 or 24 bits, little-endian.
    Caf,
    /// AAC in an M4A file.
    M4a,
    /// Raw AAC (ADTS), a `.aac` file with no container.
    Aac,
    /// Vorbis in an Ogg file.
    Ogg,
    /// Opus in an Ogg file (`.opus`). Always 48 kHz.
    Opus,
}

impl FormatKind {
    pub fn extension(self) -> &'static str {
        match self {
            FormatKind::Wav => "wav",
            FormatKind::Flac => "flac",
            FormatKind::Aiff => "aiff",
            FormatKind::Caf => "caf",
            FormatKind::Mp3 => "mp3",
            FormatKind::M4a => "m4a",
            FormatKind::Aac => "aac",
            FormatKind::Ogg => "ogg",
            FormatKind::Opus => "opus",
        }
    }

    /// The format a file extension saves as, if it is one we write.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "wav" | "wave" => Some(FormatKind::Wav),
            "flac" => Some(FormatKind::Flac),
            "aif" | "aiff" => Some(FormatKind::Aiff),
            "caf" => Some(FormatKind::Caf),
            "mp3" => Some(FormatKind::Mp3),
            "m4a" => Some(FormatKind::M4a),
            "aac" => Some(FormatKind::Aac),
            "ogg" | "oga" => Some(FormatKind::Ogg),
            "opus" => Some(FormatKind::Opus),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mp3Mode {
    /// Constant bit rate: `mp3_bitrate` kbps. What podcast hosts expect.
    #[default]
    Cbr,
    /// Variable bit rate at `mp3_quality` (0 best, 9 smallest).
    Vbr,
}

/// The shape of the random noise dither adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DitherKind {
    /// One uniform random value: the least noise, but it can leave a faint pattern.
    Rectangular,
    /// Two summed: removes the pattern completely. The usual choice.
    #[default]
    Triangular,
    /// Bell-shaped noise, the most natural sounding and the loudest.
    Gaussian,
}

/// Pushes the rounding noise out of the range the ear is most sensitive to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NoiseShaping {
    #[default]
    None,
    /// First order: noise moves up gently.
    Light,
    /// Second order: much quieter in the midrange, louder near the top.
    Strong,
}

/// How carefully a sample rate change filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ResampleQuality {
    /// Short filter. Fast; the top octave rolls off early.
    Draft,
    Good,
    /// What exports used before this setting existed.
    #[default]
    Best,
    /// Longest filter. Slowest, sharpest.
    Highest,
}

/// What to write. Unset fields keep the source's value.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OutputFormat {
    pub kind: FormatKind,
    /// WAV: 16, 24 or 32 (float). FLAC: 16 or 24. Ignored for MP3.
    pub bit_depth: Option<u16>,
    pub sample_rate: Option<u32>,
    /// 1 or 2. MP3 is always 1 or 2; WAV and FLAC keep up to 8.
    pub channels: Option<u16>,
    pub mp3_mode: Mp3Mode,
    /// kbps for constant bit rate.
    pub mp3_bitrate: u16,
    /// 0 (best) to 9 for variable bit rate.
    pub mp3_quality: u8,
    /// AAC bit rate in kbps: 96, 128, 160 or 192.
    pub aac_bitrate: u16,
    /// Ogg Vorbis: 0 (smallest) to 10 (best).
    pub vorbis_quality: u8,
    /// Opus bit rate in kbps, one of [`super::ogg::OPUS_BITRATES`].
    pub opus_bitrate: u16,
    /// FLAC compression level, 0 (fastest, largest) to 8 (slowest, smallest).
    /// Every level is lossless.
    pub flac_level: u8,
    /// Dither when writing fewer bits than the audio has. On unless turned off.
    pub dither: bool,
    pub dither_kind: DitherKind,
    /// Dither size in steps of the target depth: 0.25 to 2. One is the standard.
    pub dither_amount: f32,
    pub noise_shaping: NoiseShaping,
    pub resample_quality: ResampleQuality,
    /// Going from stereo to mono: how much of the left and right goes in,
    /// 0 to 1 each.
    pub mix_left: f32,
    pub mix_right: f32,
}

impl Default for OutputFormat {
    fn default() -> Self {
        Self {
            kind: FormatKind::Wav,
            bit_depth: None,
            sample_rate: None,
            channels: None,
            mp3_mode: Mp3Mode::Cbr,
            mp3_bitrate: 192,
            mp3_quality: 2,
            aac_bitrate: 128,
            vorbis_quality: 5,
            opus_bitrate: 96,
            flac_level: DEFAULT_FLAC_LEVEL,
            dither: true,
            dither_kind: DitherKind::Triangular,
            dither_amount: 1.0,
            noise_shaping: NoiseShaping::None,
            resample_quality: ResampleQuality::Best,
            mix_left: 0.5,
            mix_right: 0.5,
        }
    }
}

/// Highest FLAC compression level.
pub const MAX_FLAC_LEVEL: u8 = 8;
/// The level exports used before the setting existed.
pub const DEFAULT_FLAC_LEVEL: u8 = 5;

/// The encoder settings for a FLAC compression level. Every level writes
/// lossless files; higher levels search more predictor orders, so files get a
/// little smaller and the export takes longer. Level 5 is the encoder's own
/// default, which is what exports used before levels existed.
fn flac_encoder_config(level: u8, block: usize) -> flacenc::config::Encoder {
    let mut cfg = flacenc::config::Encoder::default();
    cfg.block_size = block;
    match level.min(MAX_FLAC_LEVEL) {
        // Fixed predictors only, and no stereo decorrelation search.
        0 => {
            cfg.subframe_coding.use_lpc = false;
            cfg.stereo_coding.use_leftside = false;
            cfg.stereo_coding.use_rightside = false;
            cfg.stereo_coding.use_midside = false;
        }
        // Fixed predictors only.
        1 => cfg.subframe_coding.use_lpc = false,
        2 => cfg.subframe_coding.qlpc.lpc_order = 4,
        3 => cfg.subframe_coding.qlpc.lpc_order = 6,
        4 => cfg.subframe_coding.qlpc.lpc_order = 8,
        // The encoder's default.
        5 => {}
        6 => cfg.subframe_coding.qlpc.lpc_order = 12,
        7 => cfg.subframe_coding.qlpc.lpc_order = 16,
        _ => cfg.subframe_coding.qlpc.lpc_order = 24,
    }
    cfg
}

/// Constant bit rates LAME accepts, in kbps.
pub const MP3_BITRATES: [u16; 16] = [
    8, 16, 24, 32, 40, 48, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
];
/// Rates an MP3 can carry.
const MP3_RATES: [u32; 9] = [
    8_000, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000,
];

/// An `OutputFormat` with every choice made for one source.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub kind: FormatKind,
    pub bits: u16,
    pub rate: u32,
    pub channels: u16,
    pub mp3_mode: Mp3Mode,
    pub mp3_bitrate: u16,
    pub mp3_quality: u8,
    pub aac_bitrate: u16,
    pub vorbis_quality: u8,
    pub opus_bitrate: u16,
    pub flac_level: u8,
    pub dither: bool,
    pub dither_kind: DitherKind,
    pub dither_amount: f32,
    pub noise_shaping: NoiseShaping,
    pub resample_quality: ResampleQuality,
    /// Left and right weights for a stereo-to-mono fold.
    pub mix: [f32; 2],
}

#[derive(Debug, Error)]
pub enum EncodeError {
    #[error("{0}")]
    Settings(String),
    #[error("Could not write the file: {0}")]
    Write(String),
}

fn werr(e: impl std::fmt::Display) -> EncodeError {
    EncodeError::Write(e.to_string())
}

impl OutputFormat {
    /// Fills in the source's rate, channels and depth where unset, and
    /// checks the result can be written.
    pub fn resolve(
        &self,
        src_rate: u32,
        src_channels: u16,
        src_bits: u16,
    ) -> Result<Resolved, EncodeError> {
        let mut rate = self.sample_rate.unwrap_or(src_rate);
        let mut channels = self.channels.unwrap_or(src_channels).max(1);
        let bits = match self.kind {
            FormatKind::Wav => match self.bit_depth {
                // Chosen outright: 4 (ADPCM) and 8 only ever come from here.
                Some(b) => b,
                None => match src_bits {
                    0..=16 => 16,
                    17..=24 => 24,
                    _ => 32,
                },
            },
            FormatKind::Flac | FormatKind::Aiff | FormatKind::Caf => {
                match self.bit_depth.unwrap_or(src_bits) {
                    0..=16 => 16,
                    _ => 24,
                }
            }
            FormatKind::Mp3
            | FormatKind::M4a
            | FormatKind::Aac
            | FormatKind::Ogg
            | FormatKind::Opus => 16,
        };
        if let Some(b) = self.bit_depth {
            let ok = match self.kind {
                FormatKind::Wav => [4, 8, 16, 24, 32].contains(&b),
                FormatKind::Flac | FormatKind::Aiff | FormatKind::Caf => [16, 24].contains(&b),
                FormatKind::Mp3
                | FormatKind::M4a
                | FormatKind::Aac
                | FormatKind::Ogg
                | FormatKind::Opus => true,
            };
            if !ok {
                return Err(EncodeError::Settings(format!(
                    "{} can't be written at {b}-bit.",
                    self.kind.extension().to_uppercase()
                )));
            }
        }
        if self.kind == FormatKind::Mp3 {
            channels = channels.min(2);
            // An MP3 tops out at 48 kHz: higher rates come down to the nearest it carries.
            if !MP3_RATES.contains(&rate) {
                rate = MP3_RATES
                    .iter()
                    .copied()
                    .filter(|r| *r <= rate)
                    .max()
                    .unwrap_or(8_000);
            }
            if self.mp3_mode == Mp3Mode::Cbr && !MP3_BITRATES.contains(&self.mp3_bitrate) {
                return Err(EncodeError::Settings(format!(
                    "{} kbps isn't an MP3 bit rate.",
                    self.mp3_bitrate
                )));
            }
        }
        if matches!(self.kind, FormatKind::M4a | FormatKind::Aac) {
            if !super::aac::AVAILABLE {
                return Err(EncodeError::Settings(super::aac::UNAVAILABLE.into()));
            }
            channels = channels.min(2);
            rate = super::aac::pick_rate(rate);
        }
        if self.kind == FormatKind::Ogg {
            channels = channels.min(2);
            rate = rate.min(super::ogg::VORBIS_MAX_RATE);
        }
        if self.kind == FormatKind::Opus {
            channels = channels.min(2);
            rate = super::ogg::OPUS_RATE;
        }
        if !(1..=8).contains(&channels) {
            return Err(EncodeError::Settings(
                "Channels must be between 1 and 8.".into(),
            ));
        }
        if !(8_000..=384_000).contains(&rate) {
            return Err(EncodeError::Settings(format!(
                "{rate} Hz isn't a sample rate we can write."
            )));
        }
        Ok(Resolved {
            kind: self.kind,
            bits,
            rate,
            channels,
            mp3_mode: self.mp3_mode,
            mp3_bitrate: self.mp3_bitrate,
            mp3_quality: self.mp3_quality.min(9),
            aac_bitrate: super::aac::nearest_bitrate(self.aac_bitrate),
            vorbis_quality: self.vorbis_quality.min(10),
            opus_bitrate: super::ogg::nearest_opus_bitrate(self.opus_bitrate),
            flac_level: self.flac_level.min(MAX_FLAC_LEVEL),
            dither: self.dither,
            dither_kind: self.dither_kind,
            dither_amount: if self.dither_amount.is_finite() {
                self.dither_amount.clamp(0.25, 2.0)
            } else {
                1.0
            },
            noise_shaping: self.noise_shaping,
            resample_quality: self.resample_quality,
            mix: [
                self.mix_left.clamp(0.0, 1.0),
                self.mix_right.clamp(0.0, 1.0),
            ],
        })
    }
}

impl Resolved {
    /// Short description, such as "MP3 192 kbps CBR, 44100 Hz stereo".
    pub fn describe(&self) -> String {
        let ch = match self.channels {
            1 => "mono".to_string(),
            2 => "stereo".to_string(),
            n => format!("{n} ch"),
        };
        match self.kind {
            FormatKind::Mp3 => match self.mp3_mode {
                Mp3Mode::Cbr => format!("MP3 {} kbps CBR, {} Hz {ch}", self.mp3_bitrate, self.rate),
                Mp3Mode::Vbr => format!(
                    "MP3 VBR quality {}, {} Hz {ch}",
                    self.mp3_quality, self.rate
                ),
            },
            FormatKind::Wav if self.bits == 4 => {
                format!("WAV 4-bit IMA ADPCM, {} Hz {ch}", self.rate)
            }
            FormatKind::Wav if self.bits == 32 => {
                format!("WAV 32-bit float, {} Hz {ch}", self.rate)
            }
            FormatKind::Wav => format!("WAV {}-bit, {} Hz {ch}", self.bits, self.rate),
            FormatKind::Flac => format!("FLAC {}-bit, {} Hz {ch}", self.bits, self.rate),
            FormatKind::Aiff => format!("AIFF {}-bit, {} Hz {ch}", self.bits, self.rate),
            FormatKind::Caf => format!("CAF {}-bit, {} Hz {ch}", self.bits, self.rate),
            FormatKind::M4a => format!("AAC {} kbps, {} Hz {ch}", self.aac_bitrate, self.rate),
            FormatKind::Aac => {
                format!("AAC (raw) {} kbps, {} Hz {ch}", self.aac_bitrate, self.rate)
            }
            FormatKind::Ogg => format!(
                "Ogg Vorbis quality {}, {} Hz {ch}",
                self.vorbis_quality, self.rate
            ),
            FormatKind::Opus => {
                format!("Opus {} kbps, {} Hz {ch}", self.opus_bitrate, self.rate)
            }
        }
    }
}

/// Dither and noise shaping when writing fewer bits. Off for float.
pub(crate) struct Dither {
    on: bool,
    float: bool,
    kind: DitherKind,
    amount: f32,
    shaping: NoiseShaping,
    state: u32,
    /// Next channel of the interleaved stream, and each channel's last two errors.
    at: usize,
    err: Vec<[f32; 2]>,
}

impl Dither {
    /// Standard triangular dither for one channel; float output never dithers.
    pub(crate) fn with(bits: u16, on: bool) -> Self {
        Self {
            on,
            float: bits >= 32,
            kind: DitherKind::Triangular,
            amount: 1.0,
            shaping: NoiseShaping::None,
            state: 0x1234_5678,
            at: 0,
            err: vec![[0.0; 2]],
        }
    }

    /// The dither this format asks for, for an interleaved stream written at `bits`.
    pub(crate) fn for_format(fmt: &Resolved, bits: u16) -> Self {
        Self {
            kind: fmt.dither_kind,
            amount: fmt.dither_amount,
            shaping: fmt.noise_shaping,
            err: vec![[0.0; 2]; usize::from(fmt.channels.max(1))],
            ..Self::with(bits, fmt.dither)
        }
    }

    fn uniform(&mut self) -> f32 {
        // xorshift32: fast, repeatable, good enough for dither.
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        (x as f32 / u32::MAX as f32) - 0.5
    }

    /// One dither value in steps of the target depth.
    pub(crate) fn next(&mut self) -> f32 {
        if !self.on || self.float {
            return 0.0;
        }
        let v = match self.kind {
            DitherKind::Rectangular => self.uniform(),
            DitherKind::Triangular => self.uniform() + self.uniform(),
            // Four uniforms make a bell; the scale gives it the triangular's loudness.
            DitherKind::Gaussian => {
                (self.uniform() + self.uniform() + self.uniform() + self.uniform())
                    * std::f32::consts::FRAC_1_SQRT_2
            }
        };
        v * self.amount
    }

    /// One float sample as a dithered integer at `bits` (8, 16 or 24). Samples
    /// come interleaved, so the channel is tracked from one call to the next.
    pub(crate) fn int(&mut self, v: f32, bits: u16) -> i32 {
        let max = match bits {
            8 => 127.0,
            16 => 32_767.0,
            _ => 8_388_607.0,
        };
        let ch = self.at;
        self.at = (self.at + 1) % self.err.len();
        let mut x = v * max;
        let [e1, e2] = self.err[ch];
        if !self.float {
            x -= match self.shaping {
                NoiseShaping::None => 0.0,
                NoiseShaping::Light => e1,
                NoiseShaping::Strong => 2.0 * e1 - e2,
            };
        }
        let q = (x + self.next()).round().clamp(-max - 1.0, max);
        // The error is kept small so a clipped peak can't set the loop ringing.
        self.err[ch] = [(q - x).clamp(-4.0, 4.0), e1];
        q as i32
    }
}

/// Streaming sample-rate conversion that keeps the length exact.
struct Resample {
    r: Async<f32>,
    ch: usize,
    pending: Vec<f32>,
    skip: usize,
    ratio: f64,
    frames_in: u64,
    frames_out: u64,
}

const RESAMPLE_CHUNK: usize = 1_024;

impl Resample {
    fn new(from: u32, to: u32, ch: usize, quality: ResampleQuality) -> Result<Self, EncodeError> {
        let ratio = f64::from(to) / f64::from(from);
        let params = match quality {
            ResampleQuality::Draft => SincInterpolationParameters::new(64, WindowFunction::Hann2),
            ResampleQuality::Good => {
                SincInterpolationParameters::new(128, WindowFunction::BlackmanHarris2)
            }
            ResampleQuality::Best => SincInterpolationParameters::default(),
            ResampleQuality::Highest => {
                let mut p = SincInterpolationParameters::new(512, WindowFunction::BlackmanHarris2);
                p.oversampling_factor = 256;
                p
            }
        };
        let r = Async::<f32>::new_sinc(ratio, 1.0, &params, RESAMPLE_CHUNK, ch, FixedAsync::Input)
            .map_err(|e| EncodeError::Settings(e.to_string()))?;
        Ok(Self {
            skip: r.output_delay() * ch,
            r,
            ch,
            pending: Vec::new(),
            ratio,
            frames_in: 0,
            frames_out: 0,
        })
    }

    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<(), EncodeError> {
        self.frames_in += (input.len() / self.ch) as u64;
        self.pending.extend_from_slice(input);
        self.drain(out, u64::MAX)
    }

    fn drain(&mut self, out: &mut Vec<f32>, limit: u64) -> Result<(), EncodeError> {
        loop {
            let need = self.r.input_frames_next() * self.ch;
            if self.pending.len() < need || self.frames_out >= limit {
                return Ok(());
            }
            let chunk: Vec<f32> = self.pending.drain(..need).collect();
            let input = InterleavedOwned::new_from(chunk, self.ch, need / self.ch).map_err(werr)?;
            let data = self.r.process(&input, None).map_err(werr)?.take_data();
            let drop = self.skip.min(data.len());
            self.skip -= drop;
            let room = (limit.saturating_sub(self.frames_out) as usize).saturating_mul(self.ch);
            let take = (data.len() - drop).min(room);
            out.extend_from_slice(&data[drop..drop + take]);
            self.frames_out += (take / self.ch) as u64;
        }
    }

    /// Pushes the tail through and stops at exactly the converted length.
    fn finish(&mut self, out: &mut Vec<f32>) -> Result<(), EncodeError> {
        let target = (self.frames_in as f64 * self.ratio).round() as u64;
        while self.frames_out < target {
            let pad = self.r.input_frames_next() * self.ch;
            self.pending.resize(self.pending.len() + pad, 0.0);
            self.drain(out, target)?;
        }
        Ok(())
    }
}

enum Inner {
    Aac {
        w: super::aac::AacWriter,
        dither: Dither,
        buf: Vec<i16>,
    },
    Adpcm {
        w: super::adpcm::AdpcmWriter,
        dither: Dither,
        buf: Vec<i16>,
    },
    Wav {
        w: crate::codecs::wavlong::WavOut,
        bits: u16,
        dither: Dither,
    },
    Flac(Box<FlacOut>),
    Aiff {
        w: super::aiff::AiffWriter,
        bits: u16,
        dither: Dither,
    },
    Caf {
        w: super::caf::CafWriter,
        bits: u16,
        dither: Dither,
    },
    Vorbis(Box<super::ogg::VorbisWriter>),
    Opus(Box<super::ogg::OpusWriter>),
    Mp3 {
        enc: mp3lame_encoder::Encoder,
        file: BufWriter<File>,
        buf: Vec<u8>,
        mono: bool,
        vbr: bool,
    },
}

struct FlacOut {
    file: BufWriter<File>,
    cfg: flacenc::error::Verified<flacenc::config::Encoder>,
    /// Stores the samples as they are. Used for a block the usual settings would make larger.
    safe: flacenc::error::Verified<flacenc::config::Encoder>,
    info: flacenc::component::StreamInfo,
    ctx: flacenc::source::Context,
    fb: flacenc::source::FrameBuf,
    pending: Vec<i32>,
    frame: usize,
    ch: usize,
    bits: u16,
    dither: Dither,
}

const FLAC_BLOCK: usize = 4_096;

/// The most bytes a block needs when its samples are stored as they are: every
/// channel one bit wider than the samples (a stereo side channel needs it), plus headers.
fn raw_frame_cap(channels: usize, samples: usize, bits: u16) -> usize {
    channels * samples * (usize::from(bits) + 1) / 8 + 64 + 16 * channels
}

impl FlacOut {
    fn header(info: &flacenc::component::StreamInfo) -> Result<Vec<u8>, EncodeError> {
        use flacenc::component::BitRepr;
        let stream = flacenc::component::Stream::with_stream_info(info.clone());
        let mut sink = flacenc::bitsink::ByteSink::new();
        stream
            .write(&mut sink)
            .map_err(|e| werr(format!("{e:?}")))?;
        Ok(sink.as_slice().to_vec())
    }

    fn encode_block(&mut self, samples: &[i32]) -> Result<(), EncodeError> {
        use flacenc::source::Fill;
        self.fb
            .fill_interleaved(samples)
            .map_err(|e| werr(format!("{e:?}")))?;
        self.ctx
            .fill_interleaved(samples)
            .map_err(|e| werr(format!("{e:?}")))?;
        let (frame, bytes) = self.frame_with(&self.cfg)?;
        // The predictor choice can go wrong on loud 24-bit audio and write a frame far
        // larger than the samples themselves (one reached 100 MB, which broke players).
        // Past the size of the raw samples, the block is stored raw instead.
        let cap = raw_frame_cap(self.ch, samples.len() / self.ch, self.bits);
        let (frame, bytes) = if bytes.len() > cap {
            self.frame_with(&self.safe)?
        } else {
            (frame, bytes)
        };
        self.info.update_frame_info(&frame);
        self.file.write_all(&bytes).map_err(werr)?;
        self.frame += 1;
        Ok(())
    }

    /// The frame for the block in the buffer under `cfg`, and its bytes.
    fn frame_with(
        &self,
        cfg: &flacenc::error::Verified<flacenc::config::Encoder>,
    ) -> Result<(flacenc::component::Frame, Vec<u8>), EncodeError> {
        use flacenc::component::BitRepr;
        let frame = flacenc::encode_fixed_size_frame(cfg, &self.fb, self.frame, &self.info)
            .map_err(|e| werr(format!("{e:?}")))?;
        let mut sink = flacenc::bitsink::ByteSink::new();
        frame.write(&mut sink).map_err(|e| werr(format!("{e:?}")))?;
        Ok((frame, sink.as_slice().to_vec()))
    }
}

/// The file being written under a temporary name beside its final one. `finish` moves it into place;
/// a writer dropped before that (an error, or a cancelled export) removes it, so a failed export
/// leaves no half file and never replaces a good one.
struct Pending {
    temp: PathBuf,
    dest: PathBuf,
    armed: bool,
}

impl Pending {
    fn new(dest: &Path) -> Self {
        let mut name = dest.file_name().unwrap_or_default().to_os_string();
        name.push(".part");
        let temp = dest.with_file_name(name);
        super::parts::note(&temp);
        Self {
            temp,
            dest: dest.to_path_buf(),
            armed: true,
        }
    }

    /// Moves the finished file over the destination.
    fn commit(&mut self) -> Result<(), EncodeError> {
        std::fs::rename(&self.temp, &self.dest).map_err(werr)?;
        self.armed = false;
        super::parts::forget(&self.temp);
        Ok(())
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.temp);
            super::parts::forget(&self.temp);
        }
    }
}

/// Writes one file. Feed it interleaved floats with `write`, then `finish`.
pub struct Writer {
    pending: Pending,
    inner: Inner,
    in_ch: usize,
    out_ch: usize,
    mix: [f32; 2],
    resample: Option<Resample>,
    mapped: Vec<f32>,
    converted: Vec<f32>,
    frames: u64,
}

impl Writer {
    /// Creates `path` for samples arriving at `in_rate` with `in_ch` channels.
    pub fn create(
        path: &Path,
        fmt: &Resolved,
        in_rate: u32,
        in_ch: u16,
    ) -> Result<Self, EncodeError> {
        let pending = Pending::new(path);
        // From here on the encoders write to the temporary name.
        let path = pending.temp.as_path();
        let out_ch = usize::from(fmt.channels);
        let inner = match fmt.kind {
            FormatKind::M4a | FormatKind::Aac => Inner::Aac {
                w: if fmt.kind == FormatKind::Aac {
                    super::aac::AacWriter::create_adts(
                        path,
                        fmt.rate,
                        fmt.channels,
                        fmt.aac_bitrate,
                    )
                } else {
                    super::aac::AacWriter::create(path, fmt.rate, fmt.channels, fmt.aac_bitrate)
                }
                .map_err(EncodeError::Write)?,
                dither: Dither::for_format(fmt, 16),
                buf: Vec::new(),
            },
            FormatKind::Wav if fmt.bits == 4 => Inner::Adpcm {
                w: super::adpcm::AdpcmWriter::create(path, fmt.rate, fmt.channels).map_err(werr)?,
                dither: Dither::for_format(fmt, 16),
                buf: Vec::new(),
            },
            FormatKind::Wav => {
                // Plain WAV while it fits in 4 GB, RF64 beyond.
                Inner::Wav {
                    w: crate::codecs::wavlong::WavOut::create(
                        path,
                        fmt.channels,
                        fmt.rate,
                        fmt.bits,
                        fmt.bits == 32,
                    )
                    .map_err(werr)?,
                    bits: fmt.bits,
                    dither: Dither::for_format(fmt, fmt.bits),
                }
            }
            FormatKind::Caf => Inner::Caf {
                w: super::caf::CafWriter::create(path, fmt.channels, fmt.rate, fmt.bits)
                    .map_err(werr)?,
                bits: fmt.bits,
                dither: Dither::for_format(fmt, fmt.bits),
            },
            FormatKind::Aiff => Inner::Aiff {
                w: super::aiff::AiffWriter::create(path, fmt.channels, fmt.rate, fmt.bits)
                    .map_err(werr)?,
                bits: fmt.bits,
                dither: Dither::for_format(fmt, fmt.bits),
            },
            FormatKind::Flac => {
                use flacenc::error::Verify;
                let cfg = flac_encoder_config(fmt.flac_level, FLAC_BLOCK);
                let cfg = cfg
                    .into_verified()
                    .map_err(|e| EncodeError::Settings(format!("{e:?}")))?;
                // Raw storage, for a block the usual settings would make larger.
                let mut safe = flacenc::config::Encoder::default();
                safe.block_size = FLAC_BLOCK;
                safe.subframe_coding.use_constant = false;
                safe.subframe_coding.use_fixed = false;
                safe.subframe_coding.use_lpc = false;
                let safe = safe
                    .into_verified()
                    .map_err(|e| EncodeError::Settings(format!("{e:?}")))?;
                let info = flacenc::component::StreamInfo::new(
                    fmt.rate as usize,
                    out_ch,
                    usize::from(fmt.bits),
                )
                .map_err(|e| EncodeError::Settings(format!("{e:?}")))?;
                let mut file = BufWriter::new(File::create(path).map_err(werr)?);
                // The header is written again at the end, once the length and checksum are known.
                file.write_all(&FlacOut::header(&info)?).map_err(werr)?;
                Inner::Flac(Box::new(FlacOut {
                    file,
                    cfg,
                    safe,
                    info,
                    ctx: flacenc::source::Context::new(usize::from(fmt.bits), out_ch),
                    fb: flacenc::source::FrameBuf::with_size(out_ch, FLAC_BLOCK)
                        .map_err(|e| werr(format!("{e:?}")))?,
                    pending: Vec::new(),
                    frame: 0,
                    ch: out_ch,
                    bits: fmt.bits,
                    dither: Dither::for_format(fmt, fmt.bits),
                }))
            }
            FormatKind::Ogg => Inner::Vorbis(Box::new(
                super::ogg::VorbisWriter::create(path, fmt.rate, fmt.channels, fmt.vorbis_quality)
                    .map_err(werr)?,
            )),
            FormatKind::Opus => Inner::Opus(Box::new(
                super::ogg::OpusWriter::create(path, fmt.channels, fmt.opus_bitrate)
                    .map_err(werr)?,
            )),
            FormatKind::Mp3 => {
                use mp3lame_encoder::{Bitrate, Builder, Mode, Quality};
                let mut b = Builder::new().ok_or_else(|| {
                    EncodeError::Settings("The MP3 encoder could not start.".into())
                })?;
                let s = |e: mp3lame_encoder::BuildError| {
                    EncodeError::Settings(format!("MP3 settings: {e:?}"))
                };
                b.set_num_channels(fmt.channels as u8).map_err(s)?;
                b.set_sample_rate(fmt.rate).map_err(s)?;
                b.set_output_sample_rate(NonZeroU32::new(fmt.rate))
                    .map_err(s)?;
                b.set_mode(if fmt.channels == 1 {
                    Mode::Mono
                } else {
                    Mode::JointStereo
                })
                .map_err(s)?;
                b.set_quality(Quality::NearBest).map_err(s)?;
                let q = |n: u8| match n {
                    0 => Quality::Best,
                    1 => Quality::SecondBest,
                    2 => Quality::NearBest,
                    3 => Quality::VeryNice,
                    4 => Quality::Nice,
                    5 => Quality::Good,
                    6 => Quality::Decent,
                    7 => Quality::Ok,
                    8 => Quality::SecondWorst,
                    _ => Quality::Worst,
                };
                let vbr = fmt.mp3_mode == Mp3Mode::Vbr;
                if vbr {
                    b.set_vbr_mode(mp3lame_encoder::VbrMode::Mtrh).map_err(s)?;
                    b.set_vbr_quality(q(fmt.mp3_quality)).map_err(s)?;
                    b.set_to_write_vbr_tag(true).map_err(s)?;
                } else {
                    let rate = match fmt.mp3_bitrate {
                        8 => Bitrate::Kbps8,
                        16 => Bitrate::Kbps16,
                        24 => Bitrate::Kbps24,
                        32 => Bitrate::Kbps32,
                        40 => Bitrate::Kbps40,
                        48 => Bitrate::Kbps48,
                        64 => Bitrate::Kbps64,
                        80 => Bitrate::Kbps80,
                        96 => Bitrate::Kbps96,
                        112 => Bitrate::Kbps112,
                        128 => Bitrate::Kbps128,
                        160 => Bitrate::Kbps160,
                        224 => Bitrate::Kbps224,
                        256 => Bitrate::Kbps256,
                        320 => Bitrate::Kbps320,
                        _ => Bitrate::Kbps192,
                    };
                    b.set_vbr_mode(mp3lame_encoder::VbrMode::Off).map_err(s)?;
                    b.set_brate(rate).map_err(s)?;
                    b.set_to_write_vbr_tag(false).map_err(s)?;
                }
                Inner::Mp3 {
                    enc: b.build().map_err(s)?,
                    file: BufWriter::new(File::create(path).map_err(werr)?),
                    buf: Vec::new(),
                    mono: fmt.channels == 1,
                    vbr,
                }
            }
        };
        let resample = if in_rate != fmt.rate {
            Some(Resample::new(
                in_rate,
                fmt.rate,
                out_ch,
                fmt.resample_quality,
            )?)
        } else {
            None
        };
        Ok(Self {
            pending,
            inner,
            in_ch: usize::from(in_ch.max(1)),
            out_ch,
            mix: fmt.mix,
            resample,
            mapped: Vec::new(),
            converted: Vec::new(),
            frames: 0,
        })
    }

    /// Adds interleaved samples at the source rate and channel count.
    pub fn write(&mut self, interleaved: &[f32]) -> Result<(), EncodeError> {
        self.mapped.clear();
        let mapped: &[f32] = if self.in_ch == self.out_ch {
            interleaved
        } else if self.out_ch == 1 && self.in_ch >= 2 {
            // Stereo to mono with the chosen left and right amounts.
            let [l, r] = self.mix;
            self.mapped.extend(
                interleaved
                    .chunks_exact(self.in_ch)
                    .map(|f| f[0] * l + f[1] * r),
            );
            &self.mapped
        } else {
            map_channels(interleaved, self.in_ch, self.out_ch, &mut self.mapped);
            &self.mapped
        };
        match self.resample.as_mut() {
            None => {
                let block = mapped.to_vec();
                self.encode(&block)
            }
            Some(r) => {
                self.converted.clear();
                let mut out = std::mem::take(&mut self.converted);
                r.push(mapped, &mut out)?;
                let res = self.encode(&out);
                self.converted = out;
                res
            }
        }
    }

    fn encode(&mut self, data: &[f32]) -> Result<(), EncodeError> {
        if data.is_empty() {
            return Ok(());
        }
        self.frames += (data.len() / self.out_ch) as u64;
        match &mut self.inner {
            Inner::Aac { w, dither, buf } => {
                buf.clear();
                buf.extend(data.iter().map(|v| dither.int(*v, 16) as i16));
                w.write(buf).map_err(EncodeError::Write)?;
            }
            Inner::Adpcm { w, dither, buf } => {
                buf.clear();
                buf.extend(data.iter().map(|v| dither.int(*v, 16) as i16));
                w.write(buf).map_err(werr)?;
            }
            Inner::Wav { w, bits, dither } => {
                if *bits == 32 {
                    for v in data {
                        w.put_f32(*v).map_err(werr)?;
                    }
                } else {
                    for v in data {
                        let x = dither.int(*v, *bits);
                        if *bits == 8 {
                            w.put_i8(x as i8).map_err(werr)?;
                        } else if *bits == 16 {
                            w.put_i16(x as i16).map_err(werr)?;
                        } else {
                            w.put_i24(x).map_err(werr)?;
                        }
                    }
                }
            }
            Inner::Caf { w, bits, dither } => {
                for v in data {
                    let x = dither.int(*v, *bits);
                    if *bits == 16 {
                        w.put_i16(x as i16).map_err(werr)?;
                    } else {
                        w.put_i24(x).map_err(werr)?;
                    }
                }
            }
            Inner::Aiff { w, bits, dither } => {
                for v in data {
                    let x = dither.int(*v, *bits);
                    if *bits == 16 {
                        w.put_i16(x as i16).map_err(werr)?;
                    } else {
                        w.put_i24(x).map_err(werr)?;
                    }
                }
            }
            Inner::Flac(f) => {
                for v in data {
                    let x = f.dither.int(*v, f.bits);
                    f.pending.push(x);
                }
                let block = FLAC_BLOCK * f.ch;
                let mut at = 0;
                while f.pending.len() - at >= block {
                    let chunk: Vec<i32> = f.pending[at..at + block].to_vec();
                    f.encode_block(&chunk)?;
                    at += block;
                }
                f.pending.drain(..at);
            }
            Inner::Vorbis(w) => w.write(data).map_err(werr)?,
            Inner::Opus(w) => w.write(data).map_err(werr)?,
            Inner::Mp3 {
                enc,
                file,
                buf,
                mono,
                ..
            } => {
                buf.clear();
                let frames = data.len() / if *mono { 1 } else { 2 };
                buf.reserve(frames * 5 / 4 + 7_200);
                let r = if *mono {
                    enc.encode_to_vec(mp3lame_encoder::MonoPcm(data), buf)
                } else {
                    enc.encode_to_vec(mp3lame_encoder::InterleavedPcm(data), buf)
                };
                r.map_err(|e| werr(format!("{e:?}")))?;
                file.write_all(buf).map_err(werr)?;
            }
        }
        Ok(())
    }

    /// Finishes the file. Returns the frames written.
    pub fn finish(mut self) -> Result<u64, EncodeError> {
        if let Some(mut r) = self.resample.take() {
            let mut out = Vec::new();
            r.finish(&mut out)?;
            self.encode(&out)?;
        }
        match self.inner {
            Inner::Aac { w, .. } => w.finish().map_err(EncodeError::Write)?,
            Inner::Adpcm { w, .. } => w.finish().map_err(werr)?,
            Inner::Wav { w, .. } => {
                w.finish().map_err(werr)?;
            }
            Inner::Aiff { w, .. } => {
                w.finish().map_err(werr)?;
            }
            Inner::Caf { w, .. } => {
                w.finish().map_err(werr)?;
            }
            Inner::Flac(mut f) => {
                if !f.pending.is_empty() {
                    let rest = std::mem::take(&mut f.pending);
                    f.encode_block(&rest)?;
                }
                // Fixed block size: the shorter last block doesn't count, as with the reference encoder.
                // Readers take differing sizes to mean a variable-size stream.
                f.info
                    .set_block_sizes(FLAC_BLOCK, FLAC_BLOCK)
                    .map_err(|e| werr(format!("{e:?}")))?;
                f.info.set_md5_digest(&f.ctx.md5_digest());
                let header = FlacOut::header(&f.info)?;
                f.file.seek(SeekFrom::Start(0)).map_err(werr)?;
                f.file.write_all(&header).map_err(werr)?;
                f.file.flush().map_err(werr)?;
            }
            Inner::Vorbis(w) => w.finish().map_err(werr)?,
            Inner::Opus(w) => w.finish().map_err(werr)?,
            Inner::Mp3 {
                mut enc,
                mut file,
                mut buf,
                vbr,
                ..
            } => {
                buf.clear();
                buf.reserve(7_200);
                enc.flush_to_vec::<mp3lame_encoder::FlushGap>(&mut buf)
                    .map_err(|e| werr(format!("{e:?}")))?;
                file.write_all(&buf).map_err(werr)?;
                if vbr {
                    // The first frame holds the length table players use to seek a VBR file.
                    let mut tag = Vec::with_capacity(enc.lame_tag_size().max(1));
                    if enc.lame_tag_encode_to_vec(&mut tag).is_some() {
                        file.seek(SeekFrom::Start(enc.id3v2_tag_size() as u64))
                            .map_err(werr)?;
                        file.write_all(&tag).map_err(werr)?;
                    }
                }
                file.flush().map_err(werr)?;
            }
        }
        self.pending.commit()?;
        Ok(self.frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codecs::{probe, AudioReader};

    fn sine(rate: u32, ch: usize, secs: f32) -> Vec<f32> {
        let n = (rate as f32 * secs) as usize;
        let mut v = Vec::with_capacity(n * ch);
        for i in 0..n {
            let x = (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5;
            for _ in 0..ch {
                v.push(x);
            }
        }
        v
    }

    fn write(path: &Path, fmt: OutputFormat, rate: u32, ch: u16, data: &[f32]) -> u64 {
        let r = fmt.resolve(rate, ch, 24).unwrap();
        let mut w = Writer::create(path, &r, rate, ch).unwrap();
        for block in data.chunks(10_000 * usize::from(ch)) {
            w.write(block).unwrap();
        }
        w.finish().unwrap()
    }

    fn read_all(path: &Path) -> (u32, usize, Vec<f32>) {
        let ch = usize::from(probe(path).unwrap().channels);
        let mut r = AudioReader::open(path, ch, None).unwrap();
        let mut out = Vec::new();
        while r.read_into(&mut out).unwrap() {}
        (r.out_rate(), r.out_channels(), out)
    }

    #[test]
    fn a_finished_file_replaces_the_old_one_and_leaves_no_part_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.wav");
        std::fs::write(&p, b"old").unwrap();
        let data = sine(48_000, 2, 0.2);
        let fmt = OutputFormat {
            kind: FormatKind::Wav,
            bit_depth: Some(16),
            ..Default::default()
        };
        write(&p, fmt, 48_000, 2, &data);
        assert!(probe(&p).is_ok(), "the new file is in place");
        assert!(!dir.path().join("a.wav.part").exists());
    }

    #[test]
    fn a_writer_dropped_before_finish_keeps_the_old_file_and_removes_its_part() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.wav");
        std::fs::write(&p, b"old").unwrap();
        let fmt = OutputFormat {
            kind: FormatKind::Wav,
            bit_depth: Some(16),
            ..Default::default()
        };
        let r = fmt.resolve(48_000, 2, 16).unwrap();
        let mut w = Writer::create(&p, &r, 48_000, 2).unwrap();
        w.write(&sine(48_000, 2, 0.1)).unwrap();
        assert!(
            dir.path().join("a.wav.part").exists(),
            "written under a temporary name"
        );
        drop(w);
        assert_eq!(std::fs::read(&p).unwrap(), b"old");
        assert!(!dir.path().join("a.wav.part").exists());
    }

    #[test]
    fn flac_round_trips_exactly_enough() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.flac");
        let data = sine(48_000, 2, 1.3);
        let fmt = OutputFormat {
            kind: FormatKind::Flac,
            bit_depth: Some(24),
            ..Default::default()
        };
        assert_eq!(write(&p, fmt, 48_000, 2, &data), (data.len() / 2) as u64);
        let info = probe(&p).unwrap();
        assert_eq!(info.sample_rate, 48_000);
        let (rate, ch, back) = read_all(&p);
        assert_eq!((rate, ch, back.len()), (48_000, 2, data.len()));
        let err = data
            .iter()
            .zip(&back)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(err < 1e-5, "max error {err}");
    }

    #[test]
    fn aiff_round_trips_at_16_and_24_bits() {
        for bits in [16u16, 24] {
            let dir = tempfile::tempdir().unwrap();
            let p = dir.path().join("a.aiff");
            let data = sine(44_100, 2, 0.7);
            let fmt = OutputFormat {
                kind: FormatKind::Aiff,
                bit_depth: Some(bits),
                ..Default::default()
            };
            assert_eq!(write(&p, fmt, 44_100, 2, &data), (data.len() / 2) as u64);
            let (rate, ch, back) = read_all(&p);
            assert_eq!((rate, ch, back.len()), (44_100, 2, data.len()));
            let tol = if bits == 16 { 1e-3 } else { 1e-5 };
            let err = data
                .iter()
                .zip(&back)
                .map(|(a, b)| (a - b).abs())
                .fold(0f32, f32::max);
            assert!(err < tol, "{bits}-bit max error {err}");
        }
    }

    #[test]
    fn caf_round_trips_at_16_and_24_bits() {
        for bits in [16u16, 24] {
            let dir = tempfile::tempdir().unwrap();
            let p = dir.path().join("a.caf");
            let data = sine(44_100, 2, 0.7);
            let fmt = OutputFormat {
                kind: FormatKind::Caf,
                bit_depth: Some(bits),
                ..Default::default()
            };
            assert_eq!(write(&p, fmt, 44_100, 2, &data), (data.len() / 2) as u64);
            let (rate, ch, back) = read_all(&p);
            assert_eq!((rate, ch, back.len()), (44_100, 2, data.len()));
            let tol = if bits == 16 { 1e-3 } else { 1e-5 };
            let err = data
                .iter()
                .zip(&back)
                .map(|(a, b)| (a - b).abs())
                .fold(0f32, f32::max);
            assert!(err < tol, "{bits}-bit max error {err}");
        }
    }

    #[test]
    fn aiff_is_picked_by_extension_and_refuses_odd_depths() {
        assert_eq!(FormatKind::from_extension("AIF"), Some(FormatKind::Aiff));
        assert_eq!(FormatKind::from_extension("aiff"), Some(FormatKind::Aiff));
        assert_eq!(FormatKind::Aiff.extension(), "aiff");
        let fmt = OutputFormat {
            kind: FormatKind::Aiff,
            bit_depth: Some(32),
            ..Default::default()
        };
        assert!(fmt.resolve(44_100, 2, 24).is_err());
    }

    /// Loud, noisy 24-bit audio once made the FLAC encoder write one frame of 100 MB.
    /// No file may end up larger than its samples stored as they are, and it must still
    /// read back the same.
    #[test]
    fn flac_never_grows_past_raw_samples() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("loud.flac");
        let rate = 48_000u32;
        let n = rate as usize * 6;
        let mut data = Vec::with_capacity(n * 2);
        for i in 0..n {
            let t = i as f64 / f64::from(rate);
            let mut z = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            let noise = (z >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
            let env = 0.15 + 0.8 * (t * 0.3).sin().abs();
            let tone = (t * 220.0 * std::f64::consts::TAU).sin() * 0.5
                + (t * 1730.0 * std::f64::consts::TAU).sin() * 0.2;
            let v = env * (tone + noise * 0.3);
            data.push(v as f32);
            data.push((v * 0.95) as f32);
        }
        let fmt = OutputFormat {
            kind: FormatKind::Flac,
            bit_depth: Some(24),
            ..Default::default()
        };
        write(&p, fmt, rate, 2, &data);
        let raw = data.len() as u64 * 3;
        let size = std::fs::metadata(&p).unwrap().len();
        assert!(
            size < raw + raw / 100 + 4_096,
            "{size} bytes for {raw} bytes of samples"
        );
        let (_, _, back) = read_all(&p);
        assert_eq!(back.len(), data.len());
        let err = data
            .iter()
            .zip(&back)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(err < 1e-5, "max error {err}");
    }

    /// Every level is lossless: the samples read back identical at all of them, no
    /// file outgrows its raw samples, and the top level is no larger than the bottom.
    #[test]
    fn every_flac_level_decodes_to_the_same_samples() {
        let dir = tempfile::tempdir().unwrap();
        let rate = 44_100u32;
        let n = rate as usize * 2;
        let mut loud = Vec::with_capacity(n * 2);
        for i in 0..n {
            let t = i as f64 / f64::from(rate);
            let mut z = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            let noise = (z >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
            let tone = (t * 220.0 * std::f64::consts::TAU).sin() * 0.5;
            let v = tone + noise * 0.3;
            loud.push(v as f32);
            loud.push((v * 0.9) as f32);
        }
        let tone = sine(rate, 1, 2.0);
        for (name, data, ch, bits) in [("loud", &loud, 2u16, 24u16), ("tone", &tone, 1, 16)] {
            let mut sizes = Vec::new();
            let mut first: Option<Vec<f32>> = None;
            for level in 0..=MAX_FLAC_LEVEL {
                let p = dir.path().join(format!("{name}{level}.flac"));
                let fmt = OutputFormat {
                    kind: FormatKind::Flac,
                    bit_depth: Some(bits),
                    flac_level: level,
                    ..Default::default()
                };
                write(&p, fmt, rate, ch, data);
                let size = std::fs::metadata(&p).unwrap().len();
                let raw = data.len() as u64 * u64::from(bits / 8);
                assert!(
                    size < raw + raw / 100 + 4_096,
                    "{name} level {level}: {size} > {raw}"
                );
                let (_, _, back) = read_all(&p);
                match &first {
                    None => first = Some(back),
                    Some(f) => assert!(*f == back, "{name} level {level} decodes differently"),
                }
                sizes.push(size);
            }
            assert!(
                sizes[usize::from(MAX_FLAC_LEVEL)] <= sizes[0],
                "{name}: level 8 is larger than level 0: {sizes:?}"
            );
        }
    }

    #[test]
    fn flac_level_defaults_to_five_and_is_clamped() {
        assert_eq!(OutputFormat::default().flac_level, 5);
        let old: OutputFormat = serde_json::from_str(r#"{"kind":"flac"}"#).unwrap();
        assert_eq!(old.flac_level, 5);
        let high = OutputFormat {
            kind: FormatKind::Flac,
            flac_level: 99,
            ..Default::default()
        };
        assert_eq!(high.resolve(48_000, 2, 24).unwrap().flac_level, 8);
    }

    #[test]
    fn mp3_writes_a_playable_file_of_the_right_length() {
        let dir = tempfile::tempdir().unwrap();
        for mode in [Mp3Mode::Cbr, Mp3Mode::Vbr] {
            let p = dir.path().join(format!("{mode:?}.mp3"));
            let data = sine(44_100, 1, 2.0);
            let fmt = OutputFormat {
                kind: FormatKind::Mp3,
                mp3_mode: mode,
                channels: Some(2),
                ..Default::default()
            };
            write(&p, fmt, 44_100, 1, &data);
            let (rate, ch, back) = read_all(&p);
            assert_eq!((rate, ch), (44_100, 2));
            let frames = back.len() / 2;
            // MP3 adds a little padding at each end.
            assert!(
                (88_200..88_200 + 4_000).contains(&frames),
                "{mode:?}: {frames} frames"
            );
            let peak = back.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!((0.4..0.6).contains(&peak), "{mode:?}: peak {peak}");
        }
    }

    #[test]
    fn converts_rate_and_channels_with_exact_length() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("b.wav");
        let data = sine(48_000, 2, 1.0);
        let fmt = OutputFormat {
            kind: FormatKind::Wav,
            sample_rate: Some(44_100),
            channels: Some(1),
            bit_depth: Some(16),
            ..Default::default()
        };
        assert_eq!(write(&p, fmt, 48_000, 2, &data), 44_100);
        let r = hound::WavReader::open(&p).unwrap();
        assert_eq!(
            (
                r.spec().sample_rate,
                r.spec().channels,
                r.spec().bits_per_sample,
                r.len()
            ),
            (44_100, 1, 16, 44_100)
        );
    }

    #[test]
    fn resolves_settings() {
        let mp3 = OutputFormat {
            kind: FormatKind::Mp3,
            ..Default::default()
        }
        .resolve(96_000, 6, 24)
        .unwrap();
        assert_eq!((mp3.rate, mp3.channels), (48_000, 2));
        assert_eq!(mp3.describe(), "MP3 192 kbps CBR, 48000 Hz stereo");
        assert!(OutputFormat {
            kind: FormatKind::Flac,
            bit_depth: Some(32),
            ..Default::default()
        }
        .resolve(48_000, 2, 24)
        .is_err());
        assert!(OutputFormat {
            kind: FormatKind::Mp3,
            mp3_bitrate: 100,
            ..Default::default()
        }
        .resolve(48_000, 2, 24)
        .is_err());
        let w = OutputFormat::default().resolve(44_100, 1, 32).unwrap();
        assert_eq!(w.describe(), "WAV 32-bit float, 44100 Hz mono");
    }

    #[test]
    fn eight_bit_and_adpcm_wav_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let data = sine(44_100, 2, 1.0);
        for bits in [8u16, 4] {
            let path = dir.path().join(format!("t{bits}.wav"));
            let fmt = OutputFormat {
                kind: FormatKind::Wav,
                bit_depth: Some(bits),
                ..Default::default()
            };
            let frames = write(&path, fmt, 44_100, 2, &data);
            assert_eq!(frames, 44_100);
            let (rate, ch, back) = read_all(&path);
            assert_eq!((rate, ch), (44_100, 2));
            // ADPCM pads its last block; the decoder may return the padding.
            let n = back.len() / 2;
            assert!(
                (44_100..44_100 + 2_100).contains(&n),
                "{bits}-bit: {n} frames"
            );
            let err = data
                .iter()
                .zip(&back)
                .skip(2_000)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            assert!(err < 0.05, "{bits}-bit: worst error {err}");
        }
    }

    fn noise_power(kind: DitherKind, amount: f32) -> f32 {
        let mut d = Dither::with(16, true);
        d.kind = kind;
        d.amount = amount;
        let n = 200_000;
        (0..n).map(|_| d.next().powi(2)).sum::<f32>() / n as f32
    }

    #[test]
    fn dither_kinds_differ_in_loudness_and_amount_scales_them() {
        let rect = noise_power(DitherKind::Rectangular, 1.0);
        let tri = noise_power(DitherKind::Triangular, 1.0);
        let gauss = noise_power(DitherKind::Gaussian, 1.0);
        // Mean squares: 1/12, 1/6 and 1/6.
        assert!((rect - 1.0 / 12.0).abs() < 0.005, "rectangular {rect}");
        assert!((tri - 1.0 / 6.0).abs() < 0.008, "triangular {tri}");
        assert!((gauss - 1.0 / 6.0).abs() < 0.01, "gaussian {gauss}");
        let double = noise_power(DitherKind::Triangular, 2.0);
        assert!((double / tri - 4.0).abs() < 0.3, "amount 2 gave {double}");
    }

    /// Error of a quiet slow sine at 8 bits, with its highs averaged away so what is left
    /// is the part the ear hears most.
    fn low_error(shaping: NoiseShaping) -> f32 {
        let mut d = Dither::with(8, true);
        d.shaping = shaping;
        let n = 48_000;
        let err: Vec<f32> = (0..n)
            .map(|i| {
                let v = (i as f32 * 200.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.3;
                d.int(v, 8) as f32 / 127.0 - v
            })
            .collect();
        let blocks: Vec<f32> = (0..err.len() / 32)
            .map(|b| err[b * 32..(b + 1) * 32].iter().sum::<f32>() / 32.0)
            .collect();
        blocks.iter().map(|b| b * b).sum::<f32>() / blocks.len() as f32
    }

    #[test]
    fn noise_shaping_moves_rounding_noise_out_of_the_low_range() {
        let flat = low_error(NoiseShaping::None);
        let light = low_error(NoiseShaping::Light);
        let strong = low_error(NoiseShaping::Strong);
        assert!(light < flat * 0.6, "light {light} vs flat {flat}");
        assert!(strong < flat * 0.2, "strong {strong} vs flat {flat}");
    }

    #[test]
    fn shaping_keeps_each_channel_apart_and_stays_in_range() {
        let mut d = Dither::for_format(
            &OutputFormat {
                channels: Some(2),
                noise_shaping: NoiseShaping::Strong,
                ..Default::default()
            }
            .resolve(48_000, 2, 16)
            .unwrap(),
            16,
        );
        for i in 0..20_000 {
            // Left is full scale and clips; right is silent and must stay silent-ish.
            let l = d.int(1.5, 16);
            let r = d.int(0.0, 16);
            assert_eq!(l, 32_767);
            assert!(r.abs() <= 6, "right wandered to {r} at {i}");
        }
    }

    #[test]
    fn every_resample_quality_keeps_the_length_and_the_level() {
        for q in [
            ResampleQuality::Draft,
            ResampleQuality::Good,
            ResampleQuality::Best,
            ResampleQuality::Highest,
        ] {
            let dir = tempfile::tempdir().unwrap();
            let p = dir.path().join("q.wav");
            let fmt = OutputFormat {
                bit_depth: Some(24),
                sample_rate: Some(48_000),
                resample_quality: q,
                ..Default::default()
            };
            let data = sine(44_100, 1, 1.0);
            assert_eq!(write(&p, fmt, 44_100, 1, &data), 48_000, "{q:?}");
            let (_, _, back) = read_all(&p);
            let mid = &back[10_000..38_000];
            let rms = (mid.iter().map(|v| v * v).sum::<f32>() / mid.len() as f32).sqrt();
            assert!((rms - 0.3536).abs() < 0.02, "{q:?}: level {rms}");
        }
    }
}

#[cfg(test)]
mod aac_tests {
    use super::*;

    #[test]
    fn aac_settings_resolve_to_what_the_encoder_takes() {
        let fmt = OutputFormat {
            kind: FormatKind::M4a,
            aac_bitrate: 256,
            ..Default::default()
        };
        let r = fmt.resolve(96_000, 6, 24);
        if super::super::aac::AVAILABLE {
            let r = r.unwrap();
            assert_eq!((r.rate, r.channels, r.aac_bitrate), (48_000, 2, 192));
            assert_eq!(r.describe(), "AAC 192 kbps, 48000 Hz stereo");
        } else {
            assert!(r.is_err(), "says plainly that AAC is not available here");
        }
        assert_eq!(FormatKind::from_extension("M4A"), Some(FormatKind::M4a));
        assert_eq!(FormatKind::from_extension("aac"), Some(FormatKind::Aac));
        assert_eq!(FormatKind::Aac.extension(), "aac");
    }

    /// Raw AAC is a stream of ADTS frames: each starts with a 12-bit sync
    /// word, and there is no MP4 box header at the front.
    #[test]
    fn raw_aac_is_an_adts_stream() {
        // The Windows encoder has crashed the test process before, so (as in
        // the mixdown test) it runs there only when asked: AAE_TEST_AAC=1.
        if !super::super::aac::AVAILABLE
            || (cfg!(windows) && std::env::var_os("AAE_TEST_AAC").is_none())
        {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.aac");
        let fmt = OutputFormat {
            kind: FormatKind::Aac,
            ..Default::default()
        };
        let resolved = fmt.resolve(48_000, 2, 16).unwrap();
        let mut w = Writer::create(&path, &resolved, 48_000, 2).unwrap();
        let data: Vec<f32> = (0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
        w.write(&data).unwrap();
        w.finish().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() > 1000);
        assert_eq!(bytes[0], 0xFF, "an ADTS sync word starts the file");
        assert_eq!(bytes[1] & 0xF0, 0xF0);
        assert_ne!(&bytes[4..8], b"ftyp");
    }
}
