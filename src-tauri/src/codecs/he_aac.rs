// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! HE-AAC with its high band. The system decoder here reads only the AAC core of an HE-AAC file,
//! at half the rate. This wraps ArtCraft's pure-Rust AAC decoder, which also rebuilds the high
//! band from the spectral band replication data (HE-AAC v1; parametric stereo is not decoded).
//! Built only with the `pure-he-aac` feature.

use craft_audio::aac::Decoder;

/// An HE-AAC decoder for one track: raw access units in, interleaved samples out.
pub struct HeAac {
    decoder: Decoder,
    channels: usize,
    rate: u32,
}

impl HeAac {
    /// Builds a decoder from the track's AudioSpecificConfig bytes. None when the bytes are
    /// missing or describe something the decoder cannot read (it only reads AAC-LC cores).
    pub fn new(config: Option<&[u8]>) -> Option<Self> {
        let mut decoder = Decoder::new(config?).ok()?;
        decoder.set_sbr(true);
        let channels = decoder.channels();
        let rate = decoder.sample_rate();
        (channels > 0 && rate > 0).then_some(Self {
            decoder,
            channels,
            rate,
        })
    }

    /// The sample rate of the output: twice the core rate.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Clears the filter history, after a seek.
    pub fn reset(&mut self) {
        self.decoder.reset();
    }

    /// Decodes one access unit and appends its samples to `out`, interleaved. Returns the
    /// number of frames added, or None when the access unit could not be decoded.
    pub fn decode_into(&mut self, access_unit: &[u8], out: &mut Vec<f32>) -> Option<usize> {
        let planar = self.decoder.decode(access_unit).ok()?;
        interleave(&planar, out)
    }
}

/// Interleaves planar channels onto the end of `out`. Returns the frames added.
fn interleave(planar: &[Vec<f32>], out: &mut Vec<f32>) -> Option<usize> {
    let frames = planar.first()?.len();
    if frames == 0 || planar.iter().any(|c| c.len() != frames) {
        return None;
    }
    out.reserve(frames * planar.len());
    for i in 0..frames {
        for c in planar {
            out.push(c[i]);
        }
    }
    Some(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleaves_planar_channels() {
        let mut out = vec![9.0];
        let n = interleave(&[vec![1.0, 2.0], vec![3.0, 4.0]], &mut out);
        assert_eq!(n, Some(2));
        assert_eq!(out, vec![9.0, 1.0, 3.0, 2.0, 4.0]);
    }

    #[test]
    fn refuses_uneven_or_empty_channels() {
        let mut out = Vec::new();
        assert_eq!(interleave(&[vec![1.0], vec![1.0, 2.0]], &mut out), None);
        assert_eq!(interleave(&[], &mut out), None);
        assert_eq!(interleave(&[vec![]], &mut out), None);
        assert!(out.is_empty());
    }

    #[test]
    fn no_config_means_no_decoder() {
        assert!(HeAac::new(None).is_none());
        assert!(HeAac::new(Some(&[])).is_none());
    }
}
