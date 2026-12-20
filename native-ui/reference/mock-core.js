// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// A pretend core for the web interface, so it can be drawn with data in a plain browser and
// photographed as a reference for the native interface. It answers only what the Waveform editor
// needs to show one synthetic stereo file; everything else answers null. It lives outside the app
// and is injected by `web-reference.cjs`; the app never loads it.
(() => {
  const RATE = 48000;
  const SECONDS = 12;
  const LENGTH = RATE * SECONDS;
  const BLOCKS = [256, 1024, 4096, 16384];
  const PATH = "C:\\Reference\\synthetic.wav";

  // A speech-like envelope: bursts of voice with quiet gaps, slightly different per channel.
  const amp = (frame, ch) => {
    const t = frame / LENGTH;
    const burst = Math.pow(Math.sin(t * 17 + ch * 0.4) * 0.5 + 0.5, 1.5);
    const detail = (Math.sin(frame * 0.0031 + ch * 2) * 0.5 + 0.5) * 0.35 + 0.65;
    return Math.min(1, burst * detail * 0.85);
  };

  const levelBytes = (block) => {
    const count = Math.ceil(LENGTH / block);
    const out = new Int16Array(count * 2 * 2);
    for (let b = 0; b < count; b++) {
      for (let c = 0; c < 2; c++) {
        const a = amp(b * block + block / 2, c);
        const jitter = 0.9 + 0.1 * Math.sin(b * 1.7 + c);
        out[(b * 2 + c) * 2] = Math.round(-a * 0.9 * jitter * 32767);
        out[(b * 2 + c) * 2 + 1] = Math.round(a * jitter * 32767);
      }
    }
    return out.buffer;
  };

  const session = {
    format: "altaudio.session",
    schema_version: 1,
    id: "00000000-0000-4000-8000-000000000001",
    name: "synthetic.wav",
    sample_rate: RATE,
    bit_depth: 32,
    media: [{ id: "m1", path: PATH, relative_path: null, sample_rate: RATE, channels: 2, length: LENGTH }],
    tracks: [
      {
        id: "t1", name: "synthetic.wav", channels: "stereo", role: "normal", color: null, height: 100,
        volume_db: 0, pan: 0, muted: false, solo: false, record_armed: false,
        output: { kind: "master" }, sends: [], effects: { enabled: true, input_gain_db: 0, output_gain_db: 0, mix: 1, slots: [] },
        clips: [
          { id: "c1", name: "synthetic.wav", media_id: "m1", start: 0, source_in: 0, source_out: LENGTH, gain_db: 0, muted: false, locked: false, color: null, fade_in: { length: 0, shape: "linear", curve: 0 }, fade_out: { length: 0, shape: "linear", curve: 0 } },
        ],
        envelopes: [],
      },
    ],
    buses: [],
    markers: [],
    playlist: [],
    view: { samples_per_pixel: 512, scroll: 0, scroll_y: 0, playhead: 0, selection: null },
    libraries: [],
    master: { volume_db: 0, channels: "stereo", height: 60 },
  };

  const answers = {
    app_info: () => ({ version: "0.75.12", sessionSchemaVersion: 1 }),
    preferences_load: () => ({}),
    effects_catalog: () => [],
    plugins_registry: () => ({ folders: [], plugins: [], failed: [], shared: [] }),
    session_get: () => null,
    keymap_load: () => ({}),
    workspace_list: () => [],
    workspace_get: () => null,
    wave_new: () => ({ session, path: PATH, format: "WAV", bit_depth: 32, untitled: true }),
    wave_open: () => ({ session, path: PATH, format: "WAV", bit_depth: 32, untitled: false }),
    peaks_ensure: () => ({ sampleRate: RATE, channels: 2, length: LENGTH, levels: BLOCKS.map((block) => ({ block, count: Math.ceil(LENGTH / block) })) }),
    peaks_level: (a) => levelBytes(BLOCKS[a.level] ?? BLOCKS[0]),
    wave_set_view: () => null,
  };

  let cb = 1;
  window.__TAURI_INTERNALS__ = {
    transformCallback: () => cb++,
    unregisterCallback: () => {},
    convertFileSrc: (p) => p,
    invoke: async (cmd, args) => (answers[cmd] ? answers[cmd](args || {}) : null),
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
  };
})();
