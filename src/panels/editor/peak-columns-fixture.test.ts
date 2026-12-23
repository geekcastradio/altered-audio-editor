// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the TypeScript peak column rules (smoothPeakRange, exactSampleLimit, deviceColumn) and the
// fixture the Rust test reads (shared-fixtures/peak-columns.json, from
// src-tauri/src/peak_columns.rs) in step.
// Write the file again with `UPDATE_FIXTURE=1 npx vitest run src/panels/editor/peak-columns-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { exactSampleLimit, smoothPeakRange } from "./timeline";
import { deviceColumn } from "./canvas-size";

const FILE = new URL("../../../shared-fixtures/peak-columns.json", import.meta.url);

/** A little level: min and max per channel per block, made by a fixed formula. */
function level(blocks: number, channels: number, seed: number): number[] {
  const out: number[] = [];
  for (let b = 0; b < blocks; b++) {
    for (let c = 0; c < channels; c++) {
      const a = Math.round(((Math.sin(b * 1.3 + c + seed) * 0.5 + 0.5) * 0.8 + 0.1) * 32767);
      const j = Math.round(((Math.sin(b * 0.7 + seed) * 0.5 + 0.5) * 0.3 + 0.7) * a);
      out.push(-j, a);
    }
  }
  return out;
}

function build() {
  const smooth: unknown[] = [];
  for (const [blocks, channels, block] of [[12, 1, 256], [12, 2, 4096], [1, 2, 64], [0, 1, 256]] as const) {
    const data = level(blocks, channels, blocks);
    for (const from of [-100, 0, 10, 100, 255, 256, 1000, 3000, block * blocks - 10, block * blocks, block * blocks + 500]) {
      for (const width of [0, 1, 40, 200, block - 1, block, block + 1, block * 3.5]) {
        for (let ch = 0; ch < channels; ch++) {
          const [lo, hi] = smoothPeakRange({ block, data: Int16Array.from(data) }, channels, ch, from, from + width);
          smooth.push({ block, channels, ch, from, to: from + width, data, out: [lo, hi] });
        }
      }
    }
  }
  const limits = [[], [256], [32, 256, 4096], [64, 256], [4], [8], [9], [100], [64, 4096, 65536], [256, 32]].map((blocks) => ({
    blocks,
    out: exactSampleLimit(blocks.map((block) => ({ block, data: new Int16Array(0) }))),
  }));
  const columns: unknown[] = [];
  for (const dpr of [1, 2, 3, 1.1, 1.25, 1.5, 1.75, 2.5, 0.8, 0.5, 0, -1, 1.3333]) {
    for (const px of [0, 1, 2, 3, 4, 5, 17, 99, 1000, 4097]) columns.push({ px, dpr, out: deviceColumn(px, dpr) });
  }
  return JSON.parse(JSON.stringify({ smooth, limits, columns }));
}

describe("peak columns shared fixture", () => {
  it("matches what the TypeScript does", () => {
    const now = build();
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
