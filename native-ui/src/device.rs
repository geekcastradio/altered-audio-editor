// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native window's sound device, through cpal (the crate the app's own engine uses). The audio
//! thread only copies and adds: it never allocates, locks or does I/O. Commands arrive over a
//! lock-free queue, and sources it is done with go back over another so they are freed on the
//! window's thread.

use crate::sound::{
    mix_into, parse_input, pick_channels, Devices, Recorder, Recording, Sink, Source,
};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

enum Cmd {
    Play(Vec<Source>, u64),
    Stop,
}

pub struct Output {
    _stream: cpal::Stream,
    rate: u32,
    commands: Producer<Cmd>,
    freed: Consumer<Vec<Source>>,
    frame: Arc<AtomicU64>,
    playing: Arc<AtomicBool>,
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
            freed,
            frame,
            playing,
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
            Cmd::Stop => st.playing = false,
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

impl Sink for Output {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn play(&mut self, sources: Vec<Source>, from: u64) {
        while self.freed.pop().is_ok() {}
        self.frame.store(from, Ordering::Relaxed);
        self.playing.store(true, Ordering::Relaxed);
        let _ = self.commands.push(Cmd::Play(sources, from));
    }

    fn stop(&mut self) {
        while self.freed.pop().is_ok() {}
        self.playing.store(false, Ordering::Relaxed);
        let _ = self.commands.push(Cmd::Stop);
    }

    fn position(&self) -> Option<u64> {
        self.playing
            .load(Ordering::Relaxed)
            .then(|| self.frame.load(Ordering::Relaxed))
    }
}

/// The system's default input: captures while a recording runs.
pub struct Input {
    stream: Option<cpal::Stream>,
    consumer: Option<Consumer<f32>>,
    rate: u32,
    channels: usize,
    samples: Vec<f32>,
    /// The input saved in Settings, and the channels of it this take keeps.
    choice: Option<String>,
    pick: Option<(usize, usize)>,
}

/// The machine's inputs and outputs by name.
pub fn list() -> Devices {
    // The driver chosen in Settings, as the app's engine uses it.
    #[cfg(not(test))]
    let host = crate::engine::host::host();
    #[cfg(test)]
    let host = cpal::default_host();
    let name = |d: &cpal::Device| d.description().ok().map(|x| x.name().to_string());
    Devices {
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
    }
}

impl Input {
    /// Opens nothing yet; the device is opened by `start`.
    pub fn new() -> Self {
        Self {
            stream: None,
            consumer: None,
            rate: 48_000,
            channels: 1,
            samples: Vec::new(),
            choice: None,
            pick: None,
        }
    }

    /// Moves what the audio thread has captured so far into `samples`.
    pub fn drain(&mut self) {
        if let Some(c) = self.consumer.as_mut() {
            while let Ok(v) = c.pop() {
                self.samples.push(v);
            }
        }
    }
}

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}

fn build_in<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut producer: Producer<f32>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                // Audio thread: copy only.
                for &s in data {
                    if producer.push(s.to_sample()).is_err() {
                        break;
                    }
                }
            },
            |e| eprintln!("recording error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}

impl Recorder for Input {
    fn start(&mut self) -> Result<(), String> {
        // The chosen input, or the system's default when it is not connected.
        let host = cpal::default_host();
        let chosen = self.choice.as_deref().and_then(parse_input);
        let named = chosen.and_then(|(name, first, count)| {
            let found = host
                .input_devices()
                .ok()?
                .find(|d| d.description().ok().is_some_and(|x| x.name() == name))?;
            Some((found, (first, count)))
        });
        self.pick = named.as_ref().map(|n| n.1);
        let device = named
            .map(|n| n.0)
            .or_else(|| host.default_input_device())
            .ok_or("no sound input device")?;
        let supported = device.default_input_config().map_err(|e| e.to_string())?;
        let config: StreamConfig = supported.config();
        self.rate = config.sample_rate;
        self.channels = usize::from(config.channels).max(1);
        // Twenty seconds of room between the audio thread and this one, emptied every frame.
        let (producer, consumer) = RingBuffer::<f32>::new(self.rate as usize * self.channels * 20);
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build_in::<f32>(&device, config, producer),
            SampleFormat::I16 => build_in::<i16>(&device, config, producer),
            SampleFormat::I32 => build_in::<i32>(&device, config, producer),
            SampleFormat::U16 => build_in::<u16>(&device, config, producer),
            SampleFormat::F64 => build_in::<f64>(&device, config, producer),
            other => Err(format!("sound format {other:?} is not supported yet")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        self.samples.clear();
        self.consumer = Some(consumer);
        self.stream = Some(stream);
        Ok(())
    }

    fn poll(&mut self) {
        self.drain();
    }

    fn stop(&mut self) -> Option<Recording> {
        drop(self.stream.take()?);
        self.drain();
        self.consumer = None;
        let all = Recording {
            rate: self.rate,
            channels: self.channels,
            samples: std::mem::take(&mut self.samples),
        };
        Some(match self.pick {
            Some((first, count)) => pick_channels(all, first, count),
            None => all,
        })
    }

    fn choose(&mut self, input: Option<&str>) {
        self.choice = input.map(str::to_string);
    }
}
