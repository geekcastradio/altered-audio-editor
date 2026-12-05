// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { levelOf, normalizeLabel, planNormalize, show, type ChannelLevels } from "./normalize";

const levels = (over: Partial<ChannelLevels> = {}): ChannelLevels => ({
  peak: [-6, -12],
  rms: [-20, -26],
  lufs: [-18, -24],
  peakBoth: -6,
  rmsBoth: -22,
  lufsBoth: -20,
  seconds: 10,
  cancelled: false,
  ...over,
});

describe("planNormalize", () => {
  it("raises both sides by the same gain from the combined level", () => {
    const r = planNormalize(levels(), "lufs", -16, false);
    expect(r).toEqual({ ok: true, plan: { gains: [4, 4], perChannel: false, peakAfter: -2 } });
  });

  it("brings each side to the target on its own", () => {
    const r = planNormalize(levels(), "rms", -20, true);
    expect(r.ok && r.plan.gains).toEqual([0, 6]);
    // The right side ends at -12 + 6 = -6, the left stays at -6.
    expect(r.ok && r.plan.peakAfter).toBe(-6);
  });

  it("leaves a silent side alone", () => {
    const r = planNormalize(levels({ peak: [-6, null], rms: [-20, null], lufs: [-18, null] }), "peak", -1, true);
    expect(r.ok && r.plan.gains).toEqual([5, 0]);
  });

  it("says so when everything is silent", () => {
    const silent = levels({ peak: [null, null], rms: [null, null], lufs: [null, null], peakBoth: null, rmsBoth: null, lufsBoth: null });
    expect(planNormalize(silent, "peak", -1, false)).toEqual({ ok: false, reason: "The selection is silent, so there is nothing to normalize." });
    expect(planNormalize(silent, "lufs", -16, true).ok).toBe(false);
  });

  it("does nothing when the level is already there", () => {
    const r = planNormalize(levels(), "lufs", -20, false);
    expect(r).toEqual({ ok: false, reason: "Already at -20.0 LUFS." });
  });

  it("refuses targets out of range or not numbers", () => {
    expect(planNormalize(levels(), "peak", 3, false).ok).toBe(false);
    expect(planNormalize(levels(), "lufs", Number.NaN, false).ok).toBe(false);
  });

  it("refuses a gain one change cannot make", () => {
    const r = planNormalize(levels({ lufsBoth: -50 }), "lufs", -16, false);
    expect(r.ok).toBe(false);
  });

  it("reports where the peak ends up, so clipping can be warned about", () => {
    const r = planNormalize(levels(), "lufs", -10, false);
    expect(r.ok && r.plan.peakAfter).toBe(4);
  });
});

describe("helpers", () => {
  it("picks the right level for a side", () => {
    expect(levelOf(levels(), "rms", 1)).toBe(-26);
    expect(levelOf(levels(), "lufs", "both")).toBe(-20);
  });
  it("writes levels and labels plainly", () => {
    expect(show(null)).toBe("silent");
    expect(show(-12.34)).toBe("-12.3");
    expect(normalizeLabel("rms", -20, true)).toBe("Normalize each side to -20.0 dB RMS");
    expect(normalizeLabel("peak", -1, false)).toBe("Normalize to -1.0 dB");
  });
});
