// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { boxKey, coveredBySomething, modsOf, nativeEligible, parseColor, type NativeCase } from "./native-wave";
import type { ClipDoc } from "../../stores/session";

const clip = { start: 0, source_in: 0, gain_db: 0, muted: false, fade_in: { length: 0 }, fade_out: { length: 0 } } as unknown as ClipDoc;
const base: NativeCase = {
  enabled: true,
  clips: [clip],
  mediaCount: 1,
  rate: 48000,
  fileRate: 48000,
  framesPerPx: 512,
  exactLimit: 32,
  peaksReady: true,
  hasMarkers: false,
  hasPreview: false,
  showRms: false,
  splitView: false,
  recording: false,
  levelDrag: false,
  allChannelsOn: true,
  customSelectionLook: false,
};

describe("native waveform eligibility", () => {
  it("accepts one plain clip shown as peaks", () => {
    expect(nativeEligible(base)).toBe(true);
  });
  it("needs the setting and ready peaks", () => {
    expect(nativeEligible({ ...base, enabled: false })).toBe(false);
    expect(nativeEligible({ ...base, peaksReady: false })).toBe(false);
  });
  it("turns down edited, moved or muted clips", () => {
    for (const patch of [{ start: 10 }, { source_in: 5 }, { muted: true }, { looped: { phase: 0 } }]) {
      expect(nativeEligible({ ...base, clips: [{ ...clip, ...patch } as unknown as ClipDoc] })).toBe(false);
    }
    expect(nativeEligible({ ...base, clips: [clip, clip] })).toBe(false);
  });
  it("accepts a clip with gain", () => {
    expect(nativeEligible({ ...base, clips: [{ ...clip, gain_db: 6 } as unknown as ClipDoc] })).toBe(true);
  });
  it("turns down fades and a volume envelope", () => {
    expect(nativeEligible({ ...base, clips: [{ ...clip, fade_in: { length: 100 } } as unknown as ClipDoc] })).toBe(false);
    const env = { ...clip, envelopes: [{ id: "e", target: { type: "volume" }, enabled: true, points: [{ t: 0, v: 1 }] }] } as unknown as ClipDoc;
    expect(nativeEligible({ ...base, clips: [env] })).toBe(false);
  });
  it("turns down a different rate and the exact-sample zoom", () => {
    expect(nativeEligible({ ...base, fileRate: 44100 })).toBe(false);
    expect(nativeEligible({ ...base, framesPerPx: 16 })).toBe(false);
    expect(nativeEligible({ ...base, framesPerPx: 32 })).toBe(false);
  });
  it("turns down what only the page can draw", () => {
    for (const k of ["hasMarkers", "hasPreview", "showRms", "splitView", "recording", "levelDrag", "customSelectionLook"] as const) {
      expect(nativeEligible({ ...base, [k]: true })).toBe(false);
    }
    expect(nativeEligible({ ...base, allChannelsOn: false })).toBe(false);
  });
});

describe("colors and boxes", () => {
  const fb: [number, number, number, number] = [1, 0, 1, 1];
  it("reads hex and rgb", () => {
    expect(parseColor("#fff", fb)).toEqual([1, 1, 1, 1]);
    expect(parseColor("#ff0000", fb)).toEqual([1, 0, 0, 1]);
    expect(parseColor("rgb(0, 255, 0)", fb)).toEqual([0, 1, 0, 1]);
    expect(parseColor("rgba(255, 255, 255, 0.14)", fb)[3]).toBeCloseTo(0.14);
    expect(parseColor("hsl(1 2% 3%)", fb)).toEqual(fb);
  });
  it("keys a box with its scale", () => {
    expect(boxKey({ x: 1, y: 2, w: 3, h: 4 }, 1.25)).toBe("1.00,2.00,3.00,4.00,1.250");
  });
  it("reads modifier bits", () => {
    expect(modsOf(5)).toEqual({ shiftKey: true, ctrlKey: false, altKey: true, metaKey: false });
  });
});

describe("overlap check", () => {
  it("is true when a sample point lands outside the lanes", () => {
    const inside = { contains: (e: unknown) => e === "in" } as unknown as Element;
    const box = { x: 0, y: 0, w: 400, h: 200 };
    expect(coveredBySomething(box, () => "in" as unknown as Element, inside)).toBe(false);
    expect(coveredBySomething(box, (x) => ((x > 300 ? "menu" : "in") as unknown as Element), inside)).toBe(true);
    expect(coveredBySomething(box, () => null, inside)).toBe(false);
  });
});
