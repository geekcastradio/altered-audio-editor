// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { pickLevel, smoothPeakRange, type PeakLevel } from "./timeline";

/**
 * Answers both the interface's column math and the Rust drawing crate (`src-tauri/os-draw`) must give.
 * `UPDATE_FIXTURE=1 npx vitest run columns-fixture` rewrites the file from this code.
 */
const FILE = "src-tauri/os-draw/tests/fixtures/columns.json";

function build() {
  let seed = 12345;
  const rnd = () => {
    seed = (seed * 1103515245 + 12345) & 0x7fffffff;
    return seed / 0x7fffffff;
  };
  const channels = 2;
  const mk = (block: number, blocks: number): PeakLevel => {
    const data = new Int16Array(blocks * channels * 2);
    for (let i = 0; i < data.length; i += 2) {
      const a = Math.round((rnd() * 2 - 1) * 30000);
      const b = Math.round((rnd() * 2 - 1) * 30000);
      data[i] = Math.min(a, b);
      data[i + 1] = Math.max(a, b);
    }
    return { block, data };
  };
  const levels = [mk(64, 300), mk(512, 40), mk(4096, 6)];
  const cases = [] as { fpp: number; first: number; count: number; ch: number; level: number; lo: number[]; hi: number[] }[];
  for (const [fpp, first] of [
    [10, 0],
    [64, 1000.5],
    [300, 0],
    [700, 2500],
    [5000, 100],
    [20000, 0],
    [3, 12345],
  ] as const) {
    const lv = pickLevel(levels, fpp)!;
    const level = levels[lv === levels[0] ? 0 : levels.indexOf(lv)]!;
    for (const ch of [0, 1]) {
      const lo: number[] = [];
      const hi: number[] = [];
      const count = 12;
      for (let px = 0; px < count; px++) {
        const s0 = first + px * fpp;
        const [a, b] = smoothPeakRange(level, channels, ch, s0, Math.max(s0 + 1, s0 + fpp));
        lo.push(a);
        hi.push(b);
      }
      cases.push({ fpp, first, count, ch, level: levels.indexOf(level), lo, hi });
    }
  }
  return { channels, levels: levels.map((l) => ({ block: l.block, data: Array.from(l.data) })), cases };
}

describe("column fixture shared with the Rust drawing crate", () => {
  it("matches the file", () => {
    const now = build();
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    const saved = JSON.parse(readFileSync(FILE, "utf8"));
    expect(saved.cases.length).toBe(now.cases.length);
    for (let i = 0; i < now.cases.length; i++) {
      expect(saved.cases[i].level).toBe(now.cases[i]!.level);
      for (let j = 0; j < now.cases[i]!.lo.length; j++) {
        expect(saved.cases[i].lo[j]).toBeCloseTo(now.cases[i]!.lo[j]!, 6);
        expect(saved.cases[i].hi[j]).toBeCloseTo(now.cases[i]!.hi[j]!, 6);
      }
    }
  });
});
