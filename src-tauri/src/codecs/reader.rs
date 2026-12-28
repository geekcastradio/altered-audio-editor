// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Streams decoded audio as interleaved f32, optionally converted to a
//! different channel count and sample rate. Used by preview playback
//! now and by the peak cache and engine later.
//!
//! Never call this from the real-time audio thread: it reads files and
//! allocates. Run it on a worker thread and hand samples over through a
//! lock-free queue.

use std::path::Path;

use audioadapter_buffers::owned::InterleavedOwned;
use rubato::{Async, FixedAsync, Resampler, SincInterpolationParameters};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;

use super::probe::ProbeError;

/// Frames fed to the resampler per call.
const RESAMPLE_CHUNK: usize = 1024;

/// A decoder that starts in the middle needs a little sound before it to come out right.
const LEAD_IN: f64 = 0.1;
/// Packets that begin more than this before the time asked for are not decoded.
const PASS_OVER: f64 = 0.3;

pub struct AudioReader {
    /// The file, to open it once more: a reader that got to the end of an
    /// MP4 or MKV file cannot seek any longer.
    path: std::path::PathBuf,
    /// Where the stream's first sound sits on the file's clock, in seconds. Times here count from it.
    first: f64,
    /// After a seek: the source frame the next sound handed over has to be.
    landing: Option<u64>,
    /// The stream's first packet, read when the file was opened to see its time.
    ahead: Option<symphonia::core::packet::Packet>,
    time_base: Option<symphonia::core::units::TimeBase>,
    check_core: bool,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    src_rate: u32,
    src_channels: usize,
    out_channels: usize,
    out_rate: u32,
    resampler: Option<Async<f32>>,
    /// Leading resampler output still to drop, in samples. The
    /// resampler delays its output a little; dropping that keeps
    /// resampled files lined up with files played at their own rate.
    skip: usize,
    /// Decoded source frames to drop after a seek, so playback starts at
    /// exactly the requested time rather than the start of a packet.
    skip_src: usize,
    /// Decoded, channel-mapped samples waiting for the resampler.
    pending: Vec<f32>,
    scratch: Vec<f32>,
    /// Source Channels: `[left, right]` per source channel, mixing to stereo
    /// instead of the plain channel mapping.
    mix: Option<Vec<[f32; 2]>>,
    ended: bool,
    flushed: bool,
    /// The track's AudioSpecificConfig, for the HE-AAC decoder.
    #[cfg(feature = "pure-he-aac")]
    config: Option<Box<[u8]>>,
    /// Set for an HE-AAC file: decodes the core and the high band, in place of `decoder`.
    #[cfg(feature = "pure-he-aac")]
    he: Option<super::he_aac::HeAac>,
}

/// How long the sound of a file is, in its own frames, when its packets follow each other without
/// a gap on a clock that counts frames. Only then is the sound at a time the same whether the file
/// is played up to it or opened there. Reads the packets, decodes nothing.
pub fn unbroken(path: &Path, stream: Option<u32>) -> Option<u64> {
    let mut reader = AudioReader::open_stream(path, 2, None, stream).ok()?;
    let tb = reader.time_base?;
    if tb.numer.get() != 1 || tb.denom.get() != reader.src_rate {
        return None;
    }
    reader.reopen().ok()?;
    // Where the packet after this one may begin: some files count the encoder's delay in the first
    // packet's length, and some do not.
    let mut after: Option<[Option<i64>; 2]> = None;
    let mut end = 0i64;
    while let Ok(Some(p)) = reader.format.next_packet() {
        if p.track_id != reader.track_id {
            continue;
        }
        let pts = p.pts.get();
        if after.is_some_and(|a| !a.contains(&Some(pts))) {
            return None;
        }
        let ends = |long: u64| pts.checked_add(i64::try_from(long).ok()?);
        after = Some([ends(p.block_dur().get()), ends(p.dur.get())]);
        // What the decoder cuts off at the end is not sound.
        end = ends(p.trim_start.get() + p.dur.get())
            .filter(|_| p.trim_start.get() == 0)
            .unwrap_or(end);
    }
    let first = (reader.first * f64::from(reader.src_rate)).round() as i64;
    let frames = u64::try_from(end - first).ok().filter(|f| *f > 0)?;
    Some(frames)
}

/// Where a packet's sound begins on the file's clock, in seconds. The packet's own time is that of
/// everything in it; what the encoder put before the sound (its delay) is cut off by the decoder.
fn begins(
    tb: symphonia::core::units::TimeBase,
    p: &symphonia::core::packet::Packet,
) -> Option<f64> {
    let at = tb.calc_time(p.pts.checked_add(p.trim_start)?)?;
    Some(at.as_secs_f64())
}

fn open_format(path: &Path) -> Result<Box<dyn FormatReader>, ProbeError> {
    let opened = super::longwav::open_source(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ProbeError::NotFound,
        _ => ProbeError::Io(e),
    })?;
    let mut hint = Hint::new();
    // RF64, BW64 and Wave64 are shown to the decoder as plain WAV.
    if opened.long.is_some() {
        hint.with_extension("wav");
    } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mss = MediaSourceStream::new(opened.source, Default::default());
    symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| ProbeError::UnknownFormat)
}

impl AudioReader {
    /// Mixes the file's channels to stereo by these amounts (one
    /// `[left, right]` per source channel). Only for a reader opened for
    /// two channels; call before reading.
    pub fn set_mix(&mut self, gains: Vec<[f32; 2]>) {
        self.mix = Some(gains);
        // A format that only revealed its channels by decoding has one
        // packet mapped the plain way already: read it again.
        if !self.pending.is_empty() {
            let _ = self.seek(0.0);
        }
    }

    /// Opens a file. `out_rate` of None keeps the file's own rate.
    pub fn open(
        path: &Path,
        out_channels: usize,
        out_rate: Option<u32>,
    ) -> Result<Self, ProbeError> {
        Self::open_stream(path, out_channels, out_rate, None)
    }

    /// Like `open`, but reads the audio stream with this id (see
    /// `audio_streams`). None, or an id that is not an audio stream of the
    /// file, reads the file's default audio stream.
    pub fn open_stream(
        path: &Path,
        out_channels: usize,
        out_rate: Option<u32>,
        stream: Option<u32>,
    ) -> Result<Self, ProbeError> {
        let mut format = open_format(path)?;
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
        };
        let track_id = track.id;
        let opus_lead = super::opus::lead_frames(format.as_ref(), track);
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .cloned()
            .ok_or(ProbeError::NoAudio)?;
        let decoder = super::opus::codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .map_err(|e| ProbeError::UnsupportedCodec(e.to_string()))?;

        let is_aac = params.codec == symphonia::core::codecs::audio::well_known::CODEC_ID_AAC;
        let time_base = track.time_base;
        // The first packet can stand a little before zero, where the encoder's own delay is.
        let mut ahead = None;
        while let Ok(Some(p)) = format.next_packet() {
            if p.track_id == track_id {
                ahead = Some(p);
                break;
            }
        }
        let first = time_base
            .zip(ahead.as_ref())
            .and_then(|(tb, p)| begins(tb, p))
            .map_or(0.0, |at| {
                // The encoder's delay can be longer than one packet; then the sound begins at zero.
                let all_delay = ahead.as_ref().is_some_and(|p| p.dur.get() == 0);
                if at < 0.0 && all_delay {
                    0.0
                } else {
                    at
                }
            });
        // The silence an AAC or Opus encoder put in front, which the file says to leave out.
        let lead = if is_aac {
            super::mp4_names::encoder_delay(path, track_id)
        } else {
            f64::from(opus_lead) / 48_000.0
        };
        let first = first + lead;
        let mut reader = Self {
            path: path.to_path_buf(),
            first,
            landing: (lead > 0.0).then_some(0),
            ahead,
            time_base,
            check_core: is_aac,
            format,
            decoder,
            track_id,
            src_rate: params.sample_rate.unwrap_or(0),
            src_channels: params.channels.as_ref().map(|c| c.count()).unwrap_or(0),
            out_channels: out_channels.max(1),
            out_rate: 0,
            resampler: None,
            pending: Vec::new(),
            scratch: Vec::new(),
            mix: None,
            ended: false,
            flushed: false,
            skip: 0,
            skip_src: 0,
            #[cfg(feature = "pure-he-aac")]
            config: params.extra_data.clone(),
            #[cfg(feature = "pure-he-aac")]
            he: None,
        };
        // Some formats only reveal rate and channels after the first decode.
        // AAC is decoded once up front to spot an HE-AAC core (see
        // `is_core_only`).
        if reader.src_rate == 0 || reader.src_channels == 0 || is_aac {
            reader.decode_next()?;
        }
        if reader.src_rate == 0 || reader.src_channels == 0 {
            return Err(ProbeError::NoAudio);
        }
        reader.out_rate = out_rate.unwrap_or(reader.src_rate);
        if reader.out_rate != reader.src_rate {
            let ratio = f64::from(reader.out_rate) / f64::from(reader.src_rate);
            let resampler = Async::<f32>::new_sinc(
                ratio,
                1.0,
                &SincInterpolationParameters::default(),
                RESAMPLE_CHUNK,
                reader.out_channels,
                FixedAsync::Input,
            )
            .map_err(|e| ProbeError::Damaged(e.to_string()))?;
            reader.skip = resampler.output_delay() * reader.out_channels;
            reader.resampler = Some(resampler);
        }
        Ok(reader)
    }

    pub fn source_rate(&self) -> u32 {
        self.src_rate
    }

    pub fn source_channels(&self) -> usize {
        self.src_channels
    }

    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }

    pub fn out_channels(&self) -> usize {
        self.out_channels
    }

    /// Moves to a time in seconds. The next sound read is exactly the sound at that time.
    ///
    /// The file's own index only says roughly where to begin. In an MKV it can put the reader
    /// seconds after the time asked for, so the search starts further back until it lands before it
    /// (issue 493: the sound was up to 5 seconds ahead of the picture after a jump), and
    /// `decode_next` then goes by the time each packet carries.
    pub fn seek(&mut self, seconds: f64) -> Result<f64, ProbeError> {
        let seconds = seconds.max(0.0);
        let mut fresh = self.ended;
        if fresh {
            self.reopen()?;
        }
        self.ahead = None;
        let want = seconds + self.first;
        for back in [0.0, 1.0, 3.0, 8.0, 20.0, 60.0, f64::INFINITY] {
            let from = want - LEAD_IN - back;
            if from <= 0.0 {
                // From the start, reading on.
                self.reopen()?;
                break;
            }
            let landed = match self.seek_format(from) {
                Err(_) if !fresh => {
                    // A reader that got lost in the file is opened again, once.
                    fresh = true;
                    self.reopen()?;
                    self.seek_format(from)
                }
                other => other,
            };
            if landed.is_ok_and(|at| at <= want + 0.0005) {
                break;
            }
        }
        self.decoder.reset();
        #[cfg(feature = "pure-he-aac")]
        if let Some(he) = self.he.as_mut() {
            he.reset();
        }
        if let Some(r) = self.resampler.as_mut() {
            r.reset();
            self.skip = r.output_delay() * self.out_channels;
        }
        self.pending.clear();
        self.skip_src = 0;
        self.ended = false;
        self.flushed = false;
        let rate = f64::from(self.src_rate);
        let frame = (seconds * rate).round();
        self.landing = Some(frame as u64);
        Ok(frame / rate.max(1.0))
    }

    /// Opens the file again, at its start.
    fn reopen(&mut self) -> Result<(), ProbeError> {
        self.format = open_format(&self.path)?;
        self.ahead = None;
        self.ended = false;
        Ok(())
    }

    /// Asks the file's own index for a time on its clock: where it put the reader.
    fn seek_format(&mut self, seconds: f64) -> Result<f64, ProbeError> {
        let time = Time::try_from_secs_f64(seconds).unwrap_or(Time::from_nanos(0));
        let to = SeekTo::Time {
            time,
            track_id: Some(self.track_id),
        };
        let seeked = self
            .format
            .seek(SeekMode::Accurate, to)
            .map_err(|e| ProbeError::Damaged(e.to_string()))?;
        Ok(self.clock(seeked.actual_ts).unwrap_or(seconds))
    }

    /// A packet's time in seconds.
    fn clock(&self, ts: symphonia::core::units::Timestamp) -> Option<f64> {
        let time = self.time_base?.calc_time(ts)?;
        Some(time.as_secs_f64())
    }

    /// How many frames of the file a packet's length is.
    fn frames_in(&self, dur: symphonia::core::units::Duration) -> usize {
        let Some(tb) = self.time_base else { return 0 };
        let seconds = dur.get() as f64 * f64::from(tb.numer.get()) / f64::from(tb.denom.get());
        // A packet of a real codec is a fraction of a second.
        (seconds.min(1.0) * f64::from(self.src_rate)).round() as usize
    }

    /// Appends the next block of interleaved samples to `out`. Returns
    /// false once the file is finished and nothing was added.
    pub fn read_into(&mut self, out: &mut Vec<f32>) -> Result<bool, ProbeError> {
        loop {
            let Some(resampler) = self.resampler.as_mut() else {
                // No rate change: hand over decoded samples directly.
                if !self.pending.is_empty() {
                    out.append(&mut self.pending);
                    return Ok(true);
                }
                if self.ended {
                    return Ok(false);
                }
                self.decode_next()?;
                continue;
            };

            let need = resampler.input_frames_next() * self.out_channels;
            if self.pending.len() >= need {
                let chunk: Vec<f32> = self.pending.drain(..need).collect();
                let frames = need / self.out_channels;
                let input = InterleavedOwned::new_from(chunk, self.out_channels, frames)
                    .map_err(|e| ProbeError::Damaged(e.to_string()))?;
                let result = resampler
                    .process(&input, None)
                    .map_err(|e| ProbeError::Damaged(e.to_string()))?;
                let data = result.take_data();
                let drop = self.skip.min(data.len());
                self.skip -= drop;
                if drop == data.len() {
                    continue;
                }
                out.extend_from_slice(&data[drop..]);
                return Ok(true);
            }
            if self.ended {
                if self.flushed {
                    return Ok(false);
                }
                // Pad the tail with silence so the last real samples
                // make it through the resampler's delay line.
                let have = self.pending.len() / self.out_channels;
                let pad = (need / self.out_channels).saturating_sub(have) + 2 * RESAMPLE_CHUNK;
                self.pending
                    .resize(self.pending.len() + pad * self.out_channels, 0.0);
                self.flushed = true;
                continue;
            }
            self.decode_next()?;
        }
    }

    /// Decodes one packet into `pending`, mapped to the output channels.
    fn decode_next(&mut self) -> Result<(), ProbeError> {
        loop {
            let next = match self.ahead.take() {
                Some(p) => Ok(Some(p)),
                None => self.format.next_packet(),
            };
            let packet = match next {
                Ok(Some(p)) => p,
                Ok(None) => {
                    self.ended = true;
                    return Ok(());
                }
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    self.ended = true;
                    return Ok(());
                }
                Err(SymError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(e) => return Err(ProbeError::Damaged(e.to_string())),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            // After a seek: what ends well before the time asked for is passed over undecoded.
            let at = self.time_base.and_then(|tb| begins(tb, &packet));
            if let (Some(frame), Some(at)) = (self.landing, at) {
                let want = frame as f64 / f64::from(self.src_rate.max(1)) + self.first;
                if at + PASS_OVER < want {
                    continue;
                }
            }
            // An HE-AAC file with its high band: every packet goes through that decoder.
            #[cfg(feature = "pure-he-aac")]
            if let Some(he) = self.he.as_mut() {
                self.scratch.clear();
                if he.decode_into(&packet.data, &mut self.scratch).is_none() {
                    continue;
                }
                let channels = he.channels();
                self.land(at);
                if self.finish_block(channels) {
                    return Ok(());
                }
                continue;
            }
            let buf = match self.decoder.decode(&packet) {
                Ok(b) => b,
                Err(SymError::DecodeError(_)) => {
                    // A damaged packet is silent for as long as it lasts, so what comes after it
                    // stays in its place. The first ones after a jump only lack what was before.
                    let quiet = self.frames_in(packet.dur);
                    if self.landing.is_none() && quiet > 0 && self.src_channels > 0 {
                        self.scratch.clear();
                        self.scratch.resize(quiet * self.src_channels, 0.0);
                        if self.finish_block(self.src_channels) {
                            return Ok(());
                        }
                    }
                    continue;
                }
                Err(e) => return Err(ProbeError::Damaged(e.to_string())),
            };
            let spec = buf.spec();
            if self.src_rate == 0 {
                self.src_rate = spec.rate();
            }
            #[cfg_attr(not(feature = "pure-he-aac"), allow(unused_mut))]
            let mut channels = spec.channels().count();
            #[cfg_attr(not(feature = "pure-he-aac"), allow(unused_mut))]
            let mut with_high_band = false;
            if self.check_core {
                self.check_core = false;
                if super::probe::is_core_only(
                    buf.frames(),
                    packet.dur.get(),
                    self.time_base,
                    self.src_rate,
                ) {
                    // An HE-AAC core: with the high band decoder, redo this packet with it
                    // and keep the file's real rate. Otherwise read the core at half the rate.
                    #[cfg(feature = "pure-he-aac")]
                    if let Some(mut he) = super::he_aac::HeAac::new(self.config.as_deref()) {
                        self.scratch.clear();
                        if he.decode_into(&packet.data, &mut self.scratch).is_some() {
                            self.src_rate = he.rate();
                            channels = he.channels();
                            self.he = Some(he);
                            with_high_band = true;
                        }
                    }
                    if !with_high_band {
                        self.src_rate /= 2;
                    }
                }
            }
            if self.src_channels == 0 {
                self.src_channels = channels;
            }
            if !with_high_band {
                buf.copy_to_vec_interleaved(&mut self.scratch);
            }
            // Some decoders give nothing for the first packet after a jump: the sound starts with
            // the next one.
            if self.scratch.is_empty() {
                continue;
            }
            self.land(at);
            if self.finish_block(channels) {
                return Ok(());
            }
        }
    }

    /// The first sound after a seek, which starts at `at` on the file's clock: what is before the
    /// time asked for is dropped, and a stream that has nothing there yet is silent until it does.
    fn land(&mut self, at: Option<f64>) {
        let Some(want) = self.landing.take() else {
            return;
        };
        let rate = f64::from(self.src_rate);
        let here = at.map_or(want as f64, |t| ((t - self.first) * rate).round());
        let early = want as f64 - here;
        self.skip_src = early.max(0.0) as usize;
        let quiet = (-early).clamp(0.0, rate * 60.0) as usize;
        self.pending
            .resize(self.pending.len() + quiet * self.out_channels, 0.0);
    }

    /// Drops the frames a seek asked to skip, then maps the decoded block in `scratch` onto the
    /// output channels. False when the whole block was skipped and the next one is needed.
    fn finish_block(&mut self, channels: usize) -> bool {
        if self.skip_src > 0 && channels > 0 {
            let frames = self.scratch.len() / channels;
            let drop = self.skip_src.min(frames);
            self.skip_src -= drop;
            self.scratch.drain(..drop * channels);
            if self.scratch.is_empty() {
                return false;
            }
        }
        match self.mix.as_deref() {
            Some(g) if self.out_channels == 2 => {
                crate::dsp::channels::mix_into(&self.scratch, channels, g, &mut self.pending);
            }
            _ => map_channels(
                &self.scratch,
                channels,
                self.out_channels,
                &mut self.pending,
            ),
        }
        true
    }
}

/// Converts interleaved samples between channel counts. Mono feeds both
/// sides of a stereo output; stereo folds to mono by averaging; extra
/// source channels are dropped; extra output channels stay silent.
pub fn map_channels(input: &[f32], in_ch: usize, out_ch: usize, out: &mut Vec<f32>) {
    if in_ch == 0 {
        return;
    }
    let frames = input.len() / in_ch;
    out.reserve(frames * out_ch);
    for f in input.chunks_exact(in_ch) {
        match (in_ch, out_ch) {
            (a, b) if a == b => out.extend_from_slice(f),
            (1, _) => {
                for c in 0..out_ch {
                    out.push(if c < 2 { f[0] } else { 0.0 });
                }
            }
            (_, 1) => out.push((f[0] + f[1]) * 0.5),
            _ => {
                for c in 0..out_ch {
                    out.push(f.get(c).copied().unwrap_or(0.0));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_audio() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/two-audio.mp4")
    }

    #[test]
    fn opens_the_chosen_audio_stream() {
        let streams = crate::codecs::audio_streams(&two_audio()).unwrap();
        let (first, second) = (streams[0].id, streams[1].id);
        let a = AudioReader::open_stream(&two_audio(), 2, None, Some(first)).unwrap();
        let b = AudioReader::open_stream(&two_audio(), 2, None, Some(second)).unwrap();
        assert_eq!((a.source_rate(), a.source_channels()), (48000, 2));
        assert_eq!((b.source_rate(), b.source_channels()), (44100, 1));
    }

    #[test]
    fn no_stream_or_a_wrong_one_reads_the_default() {
        let streams = crate::codecs::audio_streams(&two_audio()).unwrap();
        let default = AudioReader::open(&two_audio(), 2, None).unwrap();
        let none = AudioReader::open_stream(&two_audio(), 2, None, None).unwrap();
        let wrong = AudioReader::open_stream(&two_audio(), 2, None, Some(999)).unwrap();
        let first = streams[0].sample_rate.unwrap();
        for r in [&default, &none, &wrong] {
            assert_eq!(r.source_rate(), first);
        }
    }

    fn fixture(name: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    /// Reads a whole file at its own rate and returns the samples and the peak level.
    fn read_all(path: &std::path::Path) -> (AudioReader, Vec<f32>) {
        let mut r = AudioReader::open(path, 1, None).unwrap();
        let mut all = Vec::new();
        let mut block = Vec::new();
        while r.read_into(&mut block).unwrap() {
            all.extend_from_slice(&block);
            block.clear();
        }
        (r, all)
    }

    #[test]
    fn opens_a_caf_file() {
        let (r, all) = read_all(&fixture("tone.caf"));
        assert_eq!((r.source_rate(), r.source_channels()), (8000, 1));
        // A quarter of a second of a 440 Hz tone.
        assert!(
            (all.len() as i64 - 2000).abs() <= 64,
            "{} samples",
            all.len()
        );
        let peak = all.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.1, "peak {peak}");
    }

    #[test]
    fn opens_an_mp2_file() {
        let (r, all) = read_all(&fixture("tone.mp2"));
        assert_eq!((r.source_rate(), r.source_channels()), (24000, 1));
        // The encoder pads the end, so allow a few frames of slack.
        assert!(
            all.len() >= 5_800 && all.len() <= 7_600,
            "{} samples",
            all.len()
        );
        let peak = all.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.1, "peak {peak}");
    }

    #[test]
    fn maps_channels() {
        let mut out = Vec::new();
        map_channels(&[0.5, -0.5], 1, 2, &mut out);
        assert_eq!(out, [0.5, 0.5, -0.5, -0.5]);

        out.clear();
        map_channels(&[1.0, 0.0, 0.2, 0.4], 2, 1, &mut out);
        assert_eq!(out, [0.5, 0.3]);

        out.clear();
        map_channels(&[1.0, 2.0, 3.0], 3, 2, &mut out);
        assert_eq!(out, [1.0, 2.0]);

        out.clear();
        map_channels(&[1.0, 2.0], 2, 4, &mut out);
        assert_eq!(out, [1.0, 2.0, 0.0, 0.0]);

        out.clear();
        map_channels(&[0.7], 1, 4, &mut out);
        assert_eq!(out, [0.7, 0.7, 0.0, 0.0]);
    }

    #[test]
    fn mixes_a_surround_file_to_stereo() {
        // Six channels, each holding its own steady value.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("surround.wav");
        let spec = hound::WavSpec {
            channels: 6,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for _ in 0..4_800 {
            for c in 0..6 {
                w.write_sample(0.1 * (c + 1) as f32).unwrap();
            }
        }
        w.finalize().unwrap();
        let mut r = AudioReader::open(&path, 2, None).unwrap();
        // Ls only, to both sides at half.
        let mut g = vec![[0.0f32; 2]; 6];
        g[4] = [0.5, 0.5];
        r.set_mix(g);
        let mut out = Vec::new();
        assert!(r.read_into(&mut out).unwrap());
        assert!((out[0] - 0.25).abs() < 1e-5 && (out[1] - 0.25).abs() < 1e-5);
    }

    /// Clicks at 0.25 and 0.75 seconds, with the 1024 samples of delay its encoder put in front.
    #[test]
    fn an_m4a_file_starts_with_its_sound() {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/clicks-48k.m4a");
        assert_eq!(crate::codecs::lead_in(&p, None, 48_000), 1024);
        let info = crate::codecs::probe(&p).unwrap();
        for rate in [48_000u32, 44_100] {
            let mut r = AudioReader::open(&p, 1, Some(rate)).unwrap();
            let loudest = |r: &mut AudioReader| {
                let mut all = Vec::new();
                while r.read_into(&mut all).unwrap() {}
                let half = all.len().min(rate as usize / 2);
                let top = all[..half]
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
                (top.unwrap().0 as i64, all.len() as u64)
            };
            let quarter = i64::from(rate / 4);
            let (at, long) = loudest(&mut r);
            assert!((at - quarter).abs() <= 1, "{at} of {quarter}");
            if rate == 48_000 {
                // The last packet is filled up; the header says where the sound ends.
                assert_eq!(info.length, 48_000);
                assert!((info.length..info.length + 1024).contains(&long), "{long}");
            }
            r.seek(0.5).unwrap();
            let (at, _) = loudest(&mut r);
            assert!((at - quarter).abs() <= 1, "{at} after a jump");
            r.seek(0.0).unwrap();
            let (at, _) = loudest(&mut r);
            assert!((at - quarter).abs() <= 1, "{at} back at the start");
        }
    }
}
