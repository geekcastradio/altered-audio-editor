// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native window's sound device, through cpal (the crate the app's own engine uses). The audio
//! thread only copies and adds: it never allocates, locks or does I/O. Commands arrive over a
//! lock-free queue, and sources it is done with go back over another so they are freed on the
//! window's thread.

use crate::sound::{mix_into, Devices, Sink, Source};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

enum Cmd {
    Play(Vec<Source>, u64),
    Stop,
}

pub struct Output {
    _stream: cpal::Stream,
    rate: u32,
    commands: Producer<Cmd>,
    freed: std::cell::RefCell<Consumer<Vec<Source>>>,
    frame: Arc<AtomicU64>,
    playing: Arc<AtomicBool>,
    peaks: Arc<[AtomicU32; 2]>,
    /// Bit 0: folded to mono; 1 and 2: the left or right side muted.
    listen: Arc<AtomicU8>,
}

/// Frames mixed per pass of the audio callback.
const CHUNK: usize = 4096;

impl Output {
    /// Opens the output named in Settings > Audio Devices, or the system's default when none is
    /// named or that one is not connected.
    pub fn open(name: Option<&str>) -> Result<Self, String> {
        let host = cpal::default_host();
        let named = name.and_then(|name| {
            host.output_devices()
                .ok()?
                .find(|d| d.description().ok().is_some_and(|x| x.name() == name))
        });
        let device = named
            .or_else(|| host.default_output_device())
            .ok_or("no sound output device")?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.config();
        let rate = config.sample_rate;
        let (commands, rx) = RingBuffer::<Cmd>::new(16);
        let (back, freed) = RingBuffer::<Vec<Source>>::new(16);
        let frame = Arc::new(AtomicU64::new(0));
        let playing = Arc::new(AtomicBool::new(false));
        let peaks = Arc::new([AtomicU32::new(0), AtomicU32::new(0)]);
        let listen = Arc::new(AtomicU8::new(0));
        let state = State {
            rx,
            back,
            sources: Vec::new(),
            at: 0,
            playing: false,
            scratch: vec![0.0; CHUNK * 2],
            read: vec![0.0; CHUNK * 2],
            frame: frame.clone(),
            flag: playing.clone(),
            peaks: peaks.clone(),
            listen: listen.clone(),
        };
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, state),
            SampleFormat::I16 => build::<i16>(&device, config, state),
            SampleFormat::I32 => build::<i32>(&device, config, state),
            SampleFormat::U16 => build::<u16>(&device, config, state),
            SampleFormat::F64 => build::<f64>(&device, config, state),
            other => Err(format!("sound format {other:?} is not supported yet")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            _stream: stream,
            rate,
            commands,
            freed: freed.into(),
            frame,
            playing,
            peaks,
            listen,
        })
    }
}

struct State {
    rx: Consumer<Cmd>,
    back: Producer<Vec<Source>>,
    sources: Vec<Source>,
    at: u64,
    playing: bool,
    scratch: Vec<f32>,
    /// What a source reads into, sized once so the sound thread never allocates.
    read: Vec<f32>,
    frame: Arc<AtomicU64>,
    flag: Arc<AtomicBool>,
    peaks: Arc<[AtomicU32; 2]>,
    listen: Arc<AtomicU8>,
}

fn build<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut st: State,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels).max(1);
    device
        .build_output_stream(
            config,
            move |out: &mut [T], _| fill(out, channels, &mut st),
            |e| eprintln!("sound error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

/// Audio thread body.
fn fill<T>(out: &mut [T], channels: usize, st: &mut State)
where
    T: SizedSample + FromSample<f32>,
{
    while let Ok(cmd) = st.rx.pop() {
        match cmd {
            Cmd::Play(sources, from) => {
                let old = std::mem::replace(&mut st.sources, sources);
                // A full queue only delays freeing it; the old list is dropped here then.
                let _ = st.back.push(old);
                st.at = from;
                st.playing = true;
            }
            Cmd::Stop => {
                st.playing = false;
                // Handed back, so a closed file's audio does not stay in memory for the device.
                let _ = st.back.push(std::mem::take(&mut st.sources));
            }
        }
    }
    st.flag.store(st.playing, Ordering::Relaxed);
    for chunk in out.chunks_mut(CHUNK * channels) {
        let frames = chunk.len() / channels;
        let buf = &mut st.scratch[..frames * 2];
        buf.fill(0.0);
        if st.playing {
            mix_into(&st.sources, st.at, buf, &mut st.read, true);
            st.at += frames as u64;
            let how = st.listen.load(Ordering::Relaxed);
            if how != 0 {
                for f in buf.chunks_mut(2) {
                    crate::sound::listen_to(f, how & 1 != 0, [how & 2 != 0, how & 4 != 0]);
                }
            }
            #[cfg(not(test))]
            for f in buf.as_chunks::<2>().0 {
                crate::engine::scope::push(f[0], f[1]);
            }
            for (c, kept) in st.peaks.iter().enumerate() {
                let side = buf.iter().skip(c).step_by(2);
                let top = side.fold(0.0f32, |m, v| m.max(v.abs()));
                // The bits of positive numbers are in the numbers' own order.
                kept.fetch_max(top.to_bits(), Ordering::Relaxed);
            }
        }
        for (f, frame) in chunk.chunks_mut(channels).enumerate() {
            for (c, s) in frame.iter_mut().enumerate() {
                let v = if c < 2 {
                    buf[f * 2 + c].clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                *s = T::from_sample(v);
            }
        }
    }
    st.frame.store(st.at, Ordering::Relaxed);
}

impl Output {
    /// Lets go of what the sound thread is done with.
    fn free(&self) {
        while self.freed.borrow_mut().pop().is_ok() {}
    }
}

impl Sink for Output {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn play(&mut self, sources: Vec<Source>, from: u64) {
        self.free();
        self.frame.store(from, Ordering::Relaxed);
        self.playing.store(true, Ordering::Relaxed);
        let _ = self.commands.push(Cmd::Play(sources, from));
    }

    fn stop(&mut self) {
        self.free();
        self.playing.store(false, Ordering::Relaxed);
        let _ = self.commands.push(Cmd::Stop);
    }

    fn listen(&mut self, mono: bool, mute: [bool; 2]) {
        let how = u8::from(mono) | u8::from(mute[0]) << 1 | u8::from(mute[1]) << 2;
        self.listen.store(how, Ordering::Relaxed);
    }

    fn peaks(&self) -> [f32; 2] {
        self.free();
        [0, 1].map(|c| f32::from_bits(self.peaks[c].swap(0, Ordering::Relaxed)))
    }

    fn position(&self) -> Option<u64> {
        self.playing
            .load(Ordering::Relaxed)
            .then(|| self.frame.load(Ordering::Relaxed))
    }
}

/// The machine's inputs and outputs by name.
pub fn list() -> Devices {
    // The driver chosen in Settings, as the app's engine uses it.
    #[cfg(not(test))]
    let host = crate::engine::host::host();
    #[cfg(test)]
    let host = cpal::default_host();
    let name = |d: &cpal::Device| d.description().ok().map(|x| x.name().to_string());
    let mut found = Devices {
        outputs: host
            .output_devices()
            .map(|all| all.filter_map(|d| name(&d)).collect())
            .unwrap_or_default(),
        inputs: host
            .input_devices()
            .map(|all| {
                all.filter_map(|d| Some((name(&d)?, d.default_input_config().ok()?.channels())))
                    .collect()
            })
            .unwrap_or_default(),
    };
    found.inputs.retain(|d| d.1 > 0);
    // Windows can record what an output plays, such as a call app.
    #[cfg(all(windows, not(test)))]
    if let Ok(all) = host.output_devices() {
        let prefix = crate::engine::record::SYSTEM_AUDIO_PREFIX;
        found.inputs.extend(all.filter_map(|d| {
            let channels = d.default_output_config().ok()?.channels();
            Some((format!("{prefix}{}", name(&d)?), channels))
        }));
    }
    found
}

/// How the Audio Devices page asks this computer.
#[cfg(all(feature = "media", not(test)))]
pub const ASK: crate::audio_page::Ask = crate::audio_page::Ask {
    found: found_for,
    details: |name| {
        let d = altered_os_asio::details(name)?;
        Ok(crate::audio_page::Details {
            driver: name.into(),
            name: d.name,
            inputs: d.inputs,
            outputs: d.outputs,
            rates: d.rates,
            rate: d.rate,
            buffer: d.buffer,
            latency: d.latency,
        })
    },
    set_rate: altered_os_asio::set_sample_rate,
    panel: altered_os_asio::open_control_panel,
    channels: crate::engine::output::output_channels,
};

/// The devices of the system driver or of ASIO. An ASIO driver may only be letting go of an earlier
/// run, so one that lists nothing is asked a few times.
#[cfg(all(feature = "media", not(test)))]
fn found_for(asio: bool) -> crate::audio_page::Found {
    use crate::engine::host;
    let host = host::host_for(asio);
    let name = |d: &cpal::Device| d.description().ok().map(|x| x.name().to_string());
    let look = || {
        let outputs: Vec<String> = host
            .output_devices()
            .map(|all| {
                all.filter(|d| d.default_output_config().is_ok())
                    .filter_map(|d| name(&d))
                    .collect()
            })
            .unwrap_or_default();
        let inputs: Vec<(String, u16)> = host
            .input_devices()
            .map(|all| {
                all.filter_map(|d| Some((name(&d)?, d.default_input_config().ok()?.channels())))
                    .filter(|d| d.1 > 0)
                    .collect()
            })
            .unwrap_or_default();
        (outputs, inputs)
    };
    let drivers = host::asio_drivers();
    let mut seen = look();
    if asio && host::ASIO_BUILT && !drivers.is_empty() {
        for _ in 0..4 {
            if !seen.0.is_empty() || !seen.1.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
            seen = look();
        }
    }
    let usual = |d: Option<cpal::Device>| d.and_then(|d| name(&d));
    let (out_usual, in_usual) = (
        usual(host.default_output_device()),
        usual(host.default_input_device()),
    );
    // The default one first, then by name, each name once.
    let (mut outputs, mut inputs) = seen;
    outputs.sort_by_key(|n| (Some(n) != out_usual.as_ref(), n.to_lowercase()));
    outputs.dedup();
    inputs.sort_by_key(|d| (Some(&d.0) != in_usual.as_ref(), d.0.to_lowercase()));
    inputs.dedup_by(|a, b| a.0 == b.0);
    // Windows can record what an output plays, such as a call app.
    #[cfg(windows)]
    if !asio {
        let prefix = crate::engine::record::SYSTEM_AUDIO_PREFIX;
        let mut heard: Vec<(String, u16)> = Vec::new();
        for d in host.output_devices().into_iter().flatten() {
            let channels = d.default_output_config().map(|c| c.channels());
            if let (Some(n), Ok(c)) = (name(&d), channels) {
                heard.push((format!("{prefix}{n}"), c));
            }
        }
        heard.sort_by_key(|d| d.0.to_lowercase());
        heard.dedup_by(|a, b| a.0 == b.0);
        inputs.extend(heard);
    }
    crate::audio_page::Found {
        asio,
        outputs,
        default_output: out_usual,
        inputs,
        asio_built: host::ASIO_BUILT,
        drivers,
    }
}
