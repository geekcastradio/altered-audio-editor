// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native window's sound device, through cpal (the crate the app's own engine uses). The audio
//! thread only copies and adds: it never allocates, locks or does I/O. Commands arrive over a
//! lock-free queue, and sources it is done with go back over another so they are freed on the
//! window's thread.

use crate::sound::{mix_into, Sink, Source};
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
    /// Opens the system's default output.
    pub fn open() -> Result<Self, String> {
        let device = cpal::default_host()
            .default_output_device()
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
            frame: frame.clone(),
            flag: playing.clone(),
        };
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, state),
            SampleFormat::I16 => build::<i16>(&device, config, state),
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
            mix_into(&st.sources, st.at, buf);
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
