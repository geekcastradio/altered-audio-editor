// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript Spectrum overview rules against the same fixture the Rust test reads
// (shared-fixtures/spectrum-overview.json, from src-tauri/src/spectrum_overview.rs).
import { describe, expect, it } from "vitest";
import fx from "../../../shared-fixtures/spectrum-overview.json";
import { buildOrder, chunksFor, covers, OverviewCache, planOverview, type Overview, type Plan } from "./spectrum-overview";

const MB = 1024 * 1024;

function overview(file: string, key: string, total: number, filled: number[]): Overview {
  const plan = planOverview(total, 320 * MB);
  const chunks = Array.from({ length: plan.chunkCount }, (_, i) =>
    filled.includes(i) ? { start: 0, end: 0, columns: 0, rows: 0, data: new Uint8Array(1000 * (i + 1)) } : null,
  );
  return { file, key, plan, total, rows: 256, chunks, version: 0, lastUsed: 0, building: false };
}

interface Step {
  op: string;
  file?: string;
  key?: string;
  total?: number;
  filled?: number[];
  now?: number;
  active?: string | null;
}

describe("Spectrum overview shared fixture", () => {
  it("plans", () => {
    for (const c of fx.plan) expect(planOverview(c.total, c.budget, c.rows, c.share)).toEqual(c.out);
  });
  it("chunk ranges", () => {
    for (const c of fx.chunks) expect(chunksFor(c.plan as Plan, c.total, c.start, c.end)).toEqual(c.out);
  });
  it("build order", () => {
    for (const c of fx.order) {
      const ov = { plan: c.plan as Plan, chunks: c.built.map((b) => (b ? ({} as never) : null)) };
      expect(buildOrder(ov, c.centre, c.head)).toEqual(c.out);
    }
  });
  it("coverage", () => {
    for (const c of fx.cover) expect(covers(overview("f", "f1", c.total, c.filled), c.start, c.end)).toBe(c.out);
  });
  it("cache scenarios", () => {
    for (const sc of fx.scenarios) {
      const cache = new OverviewCache(sc.budget, sc.idle);
      const outs = [...sc.out] as unknown[];
      for (const st of sc.steps as unknown as Step[]) {
        if (st.op === "put") cache.put(overview(st.file ?? "", st.key ?? "", st.total ?? 0, st.filled ?? []), st.now ?? 0);
        else if (st.op === "get") expect(cache.get(st.key ?? "", st.now ?? 0) ? "hit" : "miss").toBe(outs.shift());
        else if (st.op === "sweep") expect(cache.sweep(st.now ?? 0, st.active ?? null)).toEqual(outs.shift());
        else cache.clear();
        expect({ bytes: cache.bytes(), size: cache.size() }).toEqual(outs.shift());
      }
    }
  });
});
