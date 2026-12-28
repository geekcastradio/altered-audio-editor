// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Opus decoding (`.opus`, Ogg Opus) through the pure-Rust `opus-pure`
//! crate (BSD-3-Clause), wrapped as a Symphonia decoder so Opus
//! files open, play and edit like any other format. The Ogg container is
//! read by Symphonia; this only turns Opus packets into samples.

use std::sync::OnceLock;

use opus_pure::OpusDecoder;
use symphonia::core::audio::{
    AsGenericAudioBufferRef, AudioBuffer, AudioMut, AudioSpec, GenericAudioBufferRef,
};
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::codecs::audio::{
    AudioCodecParameters, AudioDecoder, AudioDecoderOptions, FinalizeResult,
};
use symphonia::core::codecs::registry::{
    CodecRegistry, RegisterableAudioDecoder, SupportedAudioCodec,
};
use symphonia::core::codecs::CodecInfo;
use symphonia::core::errors::{decode_error, unsupported_error, Result};
use symphonia::core::packet::PacketRef;

/// Opus always decodes at 48 kHz.
const OPUS_RATE: u32 = 48_000;
/// The longest Opus packet: 120 ms at 48 kHz.
const MAX_FRAMES: usize = 5_760;

pub struct OpusAdapter {
    params: AudioCodecParameters,
    decoder: OpusDecoder,
    channels: usize,
    scratch: Vec<f32>,
    buf: AudioBuffer<f32>,
}

impl OpusAdapter {
    fn try_new(params: &AudioCodecParameters) -> Result<Self> {
        if params.codec != CODEC_ID_OPUS {
            return unsupported_error("opus: invalid codec");
        }
        let channels =
            params
                .channels
                .clone()
                .ok_or(symphonia::core::errors::Error::Unsupported(
                    "opus: unknown channels",
                ))?;
        let count = channels.count();
        if count == 0 || count > 2 {
            return unsupported_error("opus: only mono and stereo are supported");
        }
        let decoder = OpusDecoder::new(OPUS_RATE as i32, count)
            .map_err(|_| symphonia::core::errors::Error::Unsupported("opus: decoder setup"))?;
        let mut params = params.clone();
        params.with_sample_rate(OPUS_RATE);
        Ok(Self {
            params,
            decoder,
            channels: count,
            scratch: vec![0.0; MAX_FRAMES * count],
            buf: AudioBuffer::new(AudioSpec::new(OPUS_RATE, channels), MAX_FRAMES),
        })
    }
}

impl AudioDecoder for OpusAdapter {
    fn reset(&mut self) {
        // Fails only for settings the decoder was not made with.
        let _ = self.decoder.reset_state();
    }

    fn codec_info(&self) -> &CodecInfo {
        &Self::supported_codecs()[0].info
    }

    fn codec_params(&self) -> &AudioCodecParameters {
        &self.params
    }

    fn decode_ref(&mut self, packet: &PacketRef<'_>) -> Result<GenericAudioBufferRef<'_>> {
        let n = match self
            .decoder
            .decode(packet.data, MAX_FRAMES, &mut self.scratch)
        {
            Ok(n) => n.min(MAX_FRAMES),
            Err(_) => {
                self.buf.clear();
                return decode_error("opus: bad packet");
            }
        };
        self.buf.clear();
        self.buf.render_uninit(Some(n));
        self.buf
            .copy_from_slice_interleaved(&&self.scratch[..n * self.channels]);
        // What the encoder put before and after the sound is not part of it.
        self.buf.trim(
            packet.trim_start.get() as usize,
            packet.trim_end.get() as usize,
        );
        Ok(self.buf.as_generic_audio_buffer_ref())
    }

    fn finalize(&mut self) -> FinalizeResult {
        FinalizeResult::default()
    }

    fn last_decoded(&self) -> GenericAudioBufferRef<'_> {
        self.buf.as_generic_audio_buffer_ref()
    }
}

impl RegisterableAudioDecoder for OpusAdapter {
    fn try_registry_new(
        params: &AudioCodecParameters,
        _opts: &AudioDecoderOptions,
    ) -> Result<Box<dyn AudioDecoder>> {
        Ok(Box::new(OpusAdapter::try_new(params)?))
    }

    fn supported_codecs() -> &'static [SupportedAudioCodec] {
        &[SupportedAudioCodec {
            id: CODEC_ID_OPUS,
            info: CodecInfo {
                short_name: "opus",
                long_name: "Opus",
                profiles: &[],
            },
        }]
    }
}

/// Frames an Opus encoder put in front of the sound, which an Ogg file says to leave out. The
/// container reader knows the number but does not act on it. At 48 kHz.
pub fn lead_frames(
    format: &dyn symphonia::core::formats::FormatReader,
    track: &symphonia::core::formats::Track,
) -> u32 {
    let opus = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .is_some_and(|p| p.codec == CODEC_ID_OPUS);
    if opus && format.format_info().short_name == "ogg" {
        track.delay.unwrap_or(0)
    } else {
        0
    }
}

/// Every decoder the app uses: Symphonia's built-in ones plus Opus.
pub fn codecs() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut r = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut r);
        r.register_audio_decoder::<OpusAdapter>();
        r
    })
}
