// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the TypeScript performance log and the fixture the Rust test reads
// (shared-fixtures/perf-log.json, from src-tauri/src/perf_log.rs) in step. The window's own frames
// and long tasks are not covered: they come from the browser and are not reachable from a test.
// Write the file again with `UPDATE_FIXTURE=1 npx vitest run src/app/perf-log-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { drawsInside, perfEvents, perfLines, recordDraw, recordMenuOpen, recordPicture, recordPictureSize, resetPerf, setPerfActive, setPerfClock } from "./perf-log";

const FILE = new URL("../../shared-fixtures/perf-log.json", import.meta.url);

type Step =
  | { op: "active"; on: boolean; at: number }
  | { op: "picture"; ms: number; budget: number; at: number }
  | { op: "size"; w: number; h: number }
  | { op: "draw"; name: string; ms: number; at: number }
  | { op: "menu"; name: string; ms: number; at: number }
  | { op: "reset"; at: number }
  | { op: "lines"; at: number };

const T0 = 1_766_000_000_000;
const SCENARIOS: Step[][] = [
  // Nothing measured until playing starts.
  [{ op: "picture", ms: 500, budget: 40, at: T0 }, { op: "draw", name: "waveform", ms: 90, at: T0 }, { op: "menu", name: "Effects", ms: 40, at: T0 }, { op: "lines", at: T0 }],
  // Pictures, sizes and notes, with the note limit of one per 1.5 s.
  [
    { op: "active", on: true, at: T0 },
    { op: "picture", ms: 20, budget: 40, at: T0 + 100 },
    { op: "picture", ms: 60, budget: 40, at: T0 + 200 },
    { op: "picture", ms: 200, budget: 40, at: T0 + 300 },
    { op: "picture", ms: 250, budget: 40, at: T0 + 800 },
    { op: "picture", ms: 250.5, budget: 40, at: T0 + 2000 },
    { op: "size", w: 1920, h: 1080 },
    { op: "size", w: 640, h: 360 },
    { op: "lines", at: T0 + 5000 },
    { op: "active", on: false, at: T0 + 5000 },
    { op: "lines", at: T0 + 9000 },
  ],
  // Drawings: stats per name in first-seen order, and the draw notes.
  [
    { op: "active", on: true, at: T0 },
    { op: "draw", name: "waveform", ms: 12, at: T0 + 10 },
    { op: "draw", name: "waveform", ms: 18, at: T0 + 20 },
    { op: "draw", name: "spectrogram", ms: 55.4, at: T0 + 30 },
    { op: "draw", name: "waveform", ms: 41, at: T0 + 40 },
    { op: "draw", name: "spectrogram", ms: 70, at: T0 + 2000 },
    { op: "draw", name: "meter", ms: 0.4, at: T0 + 2010 },
    { op: "lines", at: T0 + 3000 },
    { op: "lines", at: T0 + 2500 },
  ],
  // Slow menus are noted at any time, quick ones are not, and a repeat within 1.5 s is dropped.
  [
    { op: "menu", name: "Effects", ms: 149, at: T0 },
    { op: "menu", name: "Effects", ms: 150, at: T0 + 1 },
    { op: "menu", name: "Amplitude", ms: 4800, at: T0 + 2 },
    { op: "menu", name: "Effects", ms: 900.6, at: T0 + 1000 },
    { op: "menu", name: "Effects", ms: 900.6, at: T0 + 1501 },
    { op: "lines", at: T0 + 2000 },
  ],
  // Reset while measuring, then more.
  [
    { op: "active", on: true, at: T0 },
    { op: "picture", ms: 100, budget: 40, at: T0 + 100 },
    { op: "menu", name: "File", ms: 300, at: T0 + 200 },
    { op: "reset", at: T0 + 3000 },
    { op: "lines", at: T0 + 3500 },
    { op: "lines", at: T0 + 6000 },
    { op: "draw", name: "waveform", ms: 50, at: T0 + 6100 },
    { op: "lines", at: T0 + 6200 },
  ],
  // More than 200 notes keep the newest 200.
  [{ op: "active", on: true, at: T0 }, ...Array.from({ length: 230 }, (_, i): Step => ({ op: "menu", name: `Menu ${i}`, ms: 200 + i, at: T0 + i * 10 })), { op: "lines", at: T0 + 9999 }],
];

function run(steps: Step[]) {
  setPerfActive(false);
  setPerfClock(() => T0);
  resetPerf();
  const lines: string[][] = [];
  for (const s of steps) {
    setPerfClock(() => ("at" in s ? s.at : T0));
    if (s.op === "active") setPerfActive(s.on);
    else if (s.op === "picture") recordPicture(s.ms, s.budget);
    else if (s.op === "size") recordPictureSize(s.w, s.h);
    else if (s.op === "draw") recordDraw(s.name, s.ms);
    else if (s.op === "menu") recordMenuOpen(s.name, s.ms);
    else if (s.op === "reset") resetPerf();
    else lines.push(perfLines());
  }
  return { steps, lines, events: perfEvents().map((e) => ({ ...e })) };
}

function build() {
  const scenarios = SCENARIOS.map(run);
  setPerfActive(false);
  const list = [
    { name: "waveform", end: 1000, ms: 10 },
    { name: "waveform", end: 1010, ms: 8 },
    { name: "spectrogram", end: 1020, ms: 15.4 },
    { name: "late", end: 5000, ms: 2 },
    { name: "early", end: 100, ms: 2 },
    { name: "edge", end: 1200.5, ms: 3 },
    { name: "edge2", end: 1001, ms: 1 },
  ];
  const inside = [[990, 100], [1000, 10], [1010, 20], [0, 50], [6000, 10], [995, 5], [1195, 1]].map(([start, duration]) => ({ start, duration, list, out: drawsInside(start!, duration!, list) }));
  return JSON.parse(JSON.stringify({ scenarios, inside }));
}

describe("perf log shared fixture", () => {
  it("matches what the TypeScript does", () => {
    const now = build();
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
