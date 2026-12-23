// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// A pretend core for the web interface, so it can be drawn with data in a plain browser and
// photographed as a reference for the native interface. It answers only what the Waveform editor
// needs to show one synthetic stereo file; everything else answers null. It lives outside the app
// and is injected by `web-reference.cjs`; the app never loads it.
(() => {
  // `window.__AAE_LONG__` pretends the file is a 22 minute, 44.1 kHz recording with the real core's
  // peak levels, to look at the zoomed out waveform.
  const LONG = !!window.__AAE_LONG__;
  // `window.__AAE_PEAKS__` carries the real peak levels of a real file ({ rate, length, levels: [{ block, b64 }] }),
  // made by the core's own peak builder, so the waveform can be drawn from real data.
  const REAL = window.__AAE_PEAKS__ || null;
  const RATE = REAL ? REAL.rate : LONG ? 44100 : 48000;
  const SECONDS = REAL ? REAL.length / REAL.rate : LONG ? 1320 : 12;
  const LENGTH = REAL ? REAL.length : RATE * SECONDS;
  const BLOCKS = REAL ? REAL.levels.map((l) => l.block) : LONG ? [256, 4096, 65536] : [256, 1024, 4096, 16384];
  const PATH = "C:\\Reference\\synthetic.wav";

  // A speech-like envelope: bursts of voice with quiet gaps, slightly different per channel.
  const amp = (frame, ch) => {
    const t = frame / LENGTH;
    const burst = LONG
      ? Math.min(1, Math.pow(Math.abs(Math.sin(t * 61 + ch * 0.4) * Math.sin(t * 337 + 1) + 0.5 * Math.sin(t * 1531 + ch)), 1.2))
      : Math.pow(Math.sin(t * 17 + ch * 0.4) * 0.5 + 0.5, 1.5);
    const detail = (Math.sin(frame * 0.0031 + ch * 2) * 0.5 + 0.5) * 0.35 + 0.65;
    return Math.min(1, burst * detail * 0.85);
  };

  const levelBytes = (block) => {
    if (REAL) {
      const bin = atob(REAL.levels.find((l) => l.block === block).b64);
      const u = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
      return u.buffer;
    }
    const count = Math.ceil(LENGTH / block);
    const out = new Int16Array(count * 2 * 2);
    for (let b = 0; b < count; b++) {
      for (let c = 0; c < 2; c++) {
        const a = amp(b * block + block / 2, c);
        // The long file gets block to block variation like real speech peaks.
        const hash = (Math.sin(b * 12.9898 + c * 78.233 + block) * 43758.5453) % 1;
        const jitter = LONG ? 0.55 + 0.45 * Math.abs(hash) : 0.9 + 0.1 * Math.sin(b * 1.7 + c);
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
    // With `window.__AAE_MARKERS__` set the session holds a few markers (for the dialogs that need
    // them); without it there are none, so every other picture is as it was.
    markers: window.__AAE_MARKERS__
      ? [
          { id: "k1", name: "Intro", kind: "chapter", position: 0, duration: 0, description: "", chapter: { url: null, image: null }, contracted_duration: null },
          { id: "k2", name: "Interview", kind: "chapter", position: 6 * RATE, duration: 0, description: "", chapter: { url: null, image: null }, contracted_duration: null },
          { id: "k3", name: "Marker 3", kind: "cue", position: 9 * RATE, duration: 0, description: "", chapter: null, contracted_duration: null },
        ]
      : [],
    playlist: [],
    view: { samples_per_pixel: (window.__AAE_VIEW__ || {}).spp || 512, scroll: (window.__AAE_VIEW__ || {}).scroll || 0, scroll_y: 0, playhead: 0, selection: (window.__AAE_VIEW__ || {}).selection || null },
    libraries: [],
    master: { volume_db: 0, channels: "stereo", height: 60 },
  };


  // With `window.__AAE_MULTITRACK__` set, the session in front is a small three-track one (the
  // native interface's demo session), so the Multitrack editor can be photographed with data.
  const sec = (n) => Math.round(n * RATE);
  const clip = (id, name, start, seconds, offset) => ({
    id, name, media_id: "m1", start: sec(start), source_in: sec(offset), source_out: sec(offset + seconds),
    gain_db: 0, muted: false, locked: false, color: null,
    fade_in: { length: 0, shape: "linear", curve: 0 }, fade_out: { length: 0, shape: "linear", curve: 0 },
  });
  const track = (id, name, color, clips) => ({
    ...session.tracks[0], id, name, color, height: 96, clips,
  });
  const multi = {
    ...session,
    name: "Untitled Session",
    view: { ...session.view, samples_per_pixel: 1024, playhead: sec(3.2) },
    tracks: [
      track("t1", "Host", "#3d8f6a", [clip("c1", "host-intro", 0.5, 6, 0), clip("c2", "host-main", 8, 7.5, 2)]),
      track("t2", "Guest", "#4a7fc4", [clip("c3", "guest-answer", 5, 9, 1)]),
      track("t3", "Music", "#b07a3a", [clip("c4", "theme-bed", 0, 12, 0)]),
    ],
  };
  // `window.__AAE_STATES__`: the first track muted, the second soloed, the third armed, with other levels.
  if (window.__AAE_STATES__) {
    multi.tracks[0].muted = true;
    multi.tracks[1].solo = true;
    multi.tracks[2].record_armed = true;
    multi.tracks[0].volume_db = -6;
    multi.tracks[1].pan = -0.5;
    multi.tracks[2].volume_db = 3.5;
  }

  const answers = {
    app_info: () => ({ version: "0.75.12", sessionSchemaVersion: 1 }),
    preferences_load: () => ({}),
    effects_catalog: () => [],
    plugins_registry: () => ({ folders: [], plugins: [], failed: [], shared: [] }),
    session_get: () => (window.__AAE_MULTITRACK__ ? { session: multi, path: null } : null),
    keymap_load: () => ({}),
    workspace_list: () => [],
    workspace_get: () => null,
    wave_new: () => ({ session, path: PATH, format: "WAV", bit_depth: 32, untitled: true }),
    wave_open: () => ({ session, path: PATH, format: "WAV", bit_depth: 32, untitled: false }),
    peaks_ensure: () => ({ sampleRate: RATE, channels: 2, length: LENGTH, levels: BLOCKS.map((block) => ({ block, count: Math.ceil(LENGTH / block) })) }),
    peaks_level: (a) => levelBytes(BLOCKS[a.level] ?? BLOCKS[0]),
    wave_set_view: () => null,
    // Measuring a long file takes a while; the pretend core waits like the real one does.
    wave_levels: async () => {
      await new Promise((r) => setTimeout(r, LONG ? 2500 : 0));
      return { peak: [-1.2, -1.4], rms: [-19, -19.5], lufs: [-17, -17.4], peakBoth: -1.2, rmsBoth: -19.2, lufsBoth: -17.2, seconds: 1320, cancelled: false };
    },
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
