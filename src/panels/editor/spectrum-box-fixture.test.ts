// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript spectral box against the same fixture the Rust test reads
// (shared-fixtures/spectrum-box.json, from src-tauri/src/spectrum_box.rs).
import { describe, expect, it } from "vitest";
import fx from "../../../shared-fixtures/spectrum-box.json";
import { adjustBox, bandBox, boxFromValues, boxValues, cursorFor, hitBox, moveBox, rangeText, type BoxHit, type BoxShape } from "./spectrum-box";

const close = (a: number, b: number) => expect(Math.abs(a - b)).toBeLessThan(1e-9);
const maps: Record<string, [(f: number) => number, (v: number) => number]> = {
  id: [(f) => f, (v) => v],
  lin: [(f) => 0.1 + 0.8 * f, (v) => (v - 0.1) / 0.8],
  sq: [(f) => f * f, (v) => Math.sqrt(Math.max(0, v))],
};

describe("spectral box shared fixture", () => {
  it("what the pointer is on", () => {
    for (const c of fx.hit) expect(hitBox(c.r, c.x, c.y, c.grab)).toBe(c.out);
    for (const c of fx.cursor) expect(cursorFor(c.h as BoxHit | null)).toBe(c.out);
  });
  it("dragging a box", () => {
    for (const c of fx.adjust) expect(adjustBox(c.box as BoxShape, c.h as BoxHit, c.ds, c.df, c.total)).toEqual(c.out);
    for (const c of fx.move) {
      const [to, from] = maps[c.m]!;
      expect(moveBox(c.box as BoxShape, c.ds, c.df, c.dv, c.total, to, from)).toEqual(c.out);
    }
  });
  it("typed numbers and bands", () => {
    for (const c of fx.values) {
      const v = boxValues(c.box as BoxShape, c.rate, c.ny);
      close(v.start, c.out.start);
      close(v.low, c.out.low);
      close(v.high, c.out.high);
    }
    for (const c of fx.from) {
      const v = { start: c.v.start ?? NaN, end: c.v.end, low: c.v.low ?? NaN, high: c.v.high };
      expect(boxFromValues(v, c.rate, c.total, c.ny)).toEqual(c.out);
    }
    for (const c of fx.band) expect(bandBox(c.a as number, c.b as number, c.t as never, c.total)).toEqual(c.out);
    for (const c of fx.range) expect(rangeText({ start: 0, end: 0, low: c.low as number, high: c.high as number })).toBe(c.out);
  });
});
