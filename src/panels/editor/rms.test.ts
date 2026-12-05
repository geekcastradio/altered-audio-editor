// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { rmsOver, type RmsOverview } from "./rms";

const overview = (values: number[][]): RmsOverview => ({ channels: values[0]!.length, bucket: 100, data: Float32Array.from(values.flat()) });

describe("rmsOver", () => {
  it("reads the step a pixel lies in", () => {
    const o = overview([[0.2, 0.4], [0.6, 0.8]]);
    expect(rmsOver(o, 0, 0, 50)).toBeCloseTo(0.2, 6);
    expect(rmsOver(o, 1, 120, 150)).toBeCloseTo(0.8, 6);
  });

  it("combines steps by power, not by simple average", () => {
    const o = overview([[0.0], [1.0]]);
    // Half the power is in the second step: sqrt(0.5).
    expect(rmsOver(o, 0, 0, 200)).toBeCloseTo(Math.SQRT1_2, 6);
  });

  it("is zero past the end of the file and never reads out of range", () => {
    const o = overview([[0.5]]);
    expect(rmsOver(o, 0, 1_000, 2_000)).toBe(0);
    expect(rmsOver(o, 5, 0, 10)).toBeCloseTo(0.5, 6);
  });

  it("samples a very wide pixel evenly", () => {
    const o = overview(Array.from({ length: 10_000 }, () => [0.3]));
    expect(rmsOver(o, 0, 0, 1_000_000)).toBeCloseTo(0.3, 5);
  });
});
