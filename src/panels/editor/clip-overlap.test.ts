// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { overlapSpans } from "./clip-overlap";
import type { ClipDoc, MediaRefDoc } from "../../stores/session";

const media = new Map<string, MediaRefDoc>([["m", { id: "m", path: "a.wav", sample_rate: 48_000, channels: 1, length: 100_000 } as MediaRefDoc]]);
const none = { length: 0, shape: "linear", curve: 0 };
const clip = (id: string, start: number, len: number, fade = 0): ClipDoc =>
  ({ id, name: id, media_id: "m", start, source_in: 0, source_out: len, gain_db: 0, muted: false, locked: false, color: null, fade_in: { ...none, length: fade }, fade_out: { ...none, length: fade } }) as ClipDoc;

describe("overlapSpans", () => {
  it("reports nothing for clips that only touch", () => {
    expect(overlapSpans([clip("a", 0, 1000), clip("b", 1000, 1000)], media, 48_000).size).toBe(0);
  });

  it("marks the covered span on both clips", () => {
    const r = overlapSpans([clip("a", 0, 1000), clip("b", 600, 1000)], media, 48_000);
    expect(r.get("a")).toEqual([[600, 1000]]);
    expect(r.get("b")).toEqual([[600, 1000]]);
  });

  it("leaves a crossfade alone", () => {
    expect(overlapSpans([clip("a", 0, 1000, 400), clip("b", 600, 1000, 400)], media, 48_000).size).toBe(0);
  });

  it("still marks an overlap that the fades do not cover", () => {
    expect(overlapSpans([clip("a", 0, 1000, 100), clip("b", 600, 1000, 100)], media, 48_000).size).toBe(2);
  });
});
