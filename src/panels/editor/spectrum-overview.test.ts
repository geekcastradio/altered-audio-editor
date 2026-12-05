// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { buildOrder, CHUNK_COLUMNS, chunksFor, covers, MIN_SAMPLES_PER_COLUMN, OverviewCache, planOverview, type Chunk, type Overview } from "./spectrum-overview";

const MB = 1024 * 1024;

function overview(file: string, key: string, total: number, filled: number[], budget = 320 * MB): Overview {
  const plan = planOverview(total, budget);
  const chunks: (Chunk | null)[] = Array.from({ length: plan.chunkCount }, (_, i) =>
    filled.includes(i) ? { start: i * plan.chunkSamples, end: Math.min(total, (i + 1) * plan.chunkSamples), columns: CHUNK_COLUMNS, rows: 256, data: new Uint8Array(CHUNK_COLUMNS * 256) } : null,
  );
  return { file, key, plan, total, rows: 256, chunks, version: 0, lastUsed: 0, building: false };
}

describe("planOverview", () => {
  it("uses the finest columns for an ordinary episode", () => {
    const p = planOverview(48_000 * 3600, 320 * MB);
    expect(p.spc).toBe(MIN_SAMPLES_PER_COLUMN);
    expect(p.bytes).toBeLessThan(0.4 * 320 * MB);
    expect(p.chunkCount).toBe(Math.ceil((48_000 * 3600) / (MIN_SAMPLES_PER_COLUMN * CHUNK_COLUMNS)));
  });

  it("goes coarser for a very long file so it stays under its share of the budget", () => {
    const total = 48_000 * 3600 * 6;
    const p = planOverview(total, 320 * MB);
    expect(p.spc).toBeGreaterThan(MIN_SAMPLES_PER_COLUMN);
    expect(p.bytes).toBeLessThanOrEqual(0.4 * 320 * MB + CHUNK_COLUMNS * 256);
  });

  it("makes one chunk for a short file", () => {
    expect(planOverview(1000, 320 * MB).chunkCount).toBe(1);
  });
});

describe("chunks", () => {
  const plan = planOverview(48_000 * 600, 320 * MB);
  it("finds the chunks a range touches", () => {
    expect(chunksFor(plan, 48_000 * 600, 0, 10)).toEqual([0]);
    const cs = plan.chunkSamples;
    expect(chunksFor(plan, 48_000 * 600, cs - 5, cs + 5)).toEqual([0, 1]);
  });

  it("builds the ones nearest the view first", () => {
    const ov = overview("f", "f|1", 48_000 * 600, []);
    const order = buildOrder(ov, ov.plan.chunkSamples * 3.5);
    expect(order[0]).toBe(3);
    expect(order.length).toBe(ov.plan.chunkCount);
  });

  it("knows when the view is covered", () => {
    const ov = overview("f", "f|1", 48_000 * 600, [0, 1]);
    expect(covers(ov, 0, ov.plan.chunkSamples + 10)).toBe(true);
    expect(covers(ov, 0, ov.plan.chunkSamples * 2 + 10)).toBe(false);
  });
});

describe("OverviewCache", () => {
  it("drops older versions of the same file when a new one is added", () => {
    const c = new OverviewCache(320 * MB, 600_000);
    c.put(overview("a", "a|1", 48_000 * 60, [0]), 0);
    c.put(overview("a", "a|2", 48_000 * 60, [0]), 1);
    expect(c.size()).toBe(1);
    expect(c.get("a|1", 2)).toBeUndefined();
  });

  it("drops what has gone unused, but never the one in use", () => {
    const c = new OverviewCache(320 * MB, 1000);
    c.put(overview("a", "a|1", 48_000 * 60, [0]), 0);
    c.put(overview("b", "b|1", 48_000 * 60, [0]), 0);
    const dropped = c.sweep(5000, "a|1");
    expect(dropped).toEqual(["b|1"]);
    expect(c.get("a|1", 5000)).toBeDefined();
  });

  it("drops the one looked at longest ago when over the budget", () => {
    const one = CHUNK_COLUMNS * 256;
    const c = new OverviewCache(one * 2 + 10, 1e12);
    c.put(overview("a", "a|1", 1000, [0]), 1);
    c.put(overview("b", "b|1", 1000, [0]), 2);
    c.put(overview("c", "c|1", 1000, [0]), 3);
    const dropped = c.sweep(4, "c|1");
    expect(dropped).toEqual(["a|1"]);
    expect(c.bytes()).toBeLessThanOrEqual(one * 2 + 10);
  });

  it("keeps what was touched recently", () => {
    const c = new OverviewCache(320 * MB, 1000);
    c.put(overview("a", "a|1", 1000, [0]), 0);
    c.get("a|1", 900);
    expect(c.sweep(1500, null)).toEqual([]);
  });
});

describe("buildOrder with an opening stretch", () => {
  it("builds the start first, then the rest nearest the view", () => {
    const plan = { spc: 512, chunkSamples: 1000, chunkCount: 6, bytes: 0 };
    const chunks = [null, null, null, null, null, null];
    expect(buildOrder({ chunks, plan }, 5500, 2500)).toEqual([0, 1, 2, 5, 4, 3]);
    expect(buildOrder({ chunks, plan }, 5500)).toEqual([5, 4, 3, 2, 1, 0]);
  });
});
