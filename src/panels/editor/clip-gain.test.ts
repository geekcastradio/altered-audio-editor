// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { dragGain, gainBox, gainText, resetHandle } from "./clip-gain";
import type { ClipDoc } from "../../stores/session";

describe("clip level handle", () => {
  it("raises the level dragging up or right and lowers it down or left", () => {
    expect(dragGain(0, 30, 0, false)).toBe(3);
    expect(dragGain(0, 0, -30, false)).toBe(3);
    expect(dragGain(0, -20, 40, false)).toBe(-6);
    expect(dragGain(0, 50, 0, true)).toBe(1);
    expect(dragGain(20, 200, 0, false)).toBe(24);
  });

  it("sits in the bottom-left corner of clips big enough to hold it", () => {
    expect(gainBox(100, 300, 90, 20)).toEqual({ x: 104, y: 74, w: 14, h: 12 });
    expect(gainBox(100, 120, 90, 20)).toBeNull();
    expect(gainText(0)).toBe("");
    expect(gainText(-3)).toBe("-3.0 dB");
  });
});

describe("double-click on a handle", () => {
  const base = { id: "c", name: "c", media_id: "m", start: 0, source_in: 0, source_out: 100, gain_db: 0, muted: false, locked: false, color: null, fade_in: { length: 0, shape: "linear", curve: 0 }, fade_out: { length: 0, shape: "linear", curve: 0 } } as ClipDoc;

  it("puts the level back to 0 dB, and does nothing when it is there already", () => {
    expect(resetHandle({ ...base, gain_db: -6 }, "gain")).toEqual({ id: "c", gain_db: 0 });
    expect(resetHandle(base, "gain")).toBeNull();
  });

  it("removes a fade and its curve, keeping its shape", () => {
    const c = { ...base, fade_in: { length: 4800, shape: "cosine", curve: 0.4 }, fade_out: { length: 0, shape: "linear", curve: 0.3 } } as ClipDoc;
    expect(resetHandle(c, "fade-in")).toEqual({ id: "c", fade_in: { length: 0, shape: "cosine", curve: 0 } });
    expect(resetHandle(c, "fade-out")).toEqual({ id: "c", fade_out: { length: 0, shape: "linear", curve: 0 } });
    expect(resetHandle(base, "fade-in")).toBeNull();
  });
});
