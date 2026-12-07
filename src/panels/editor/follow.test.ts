// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import fixture from "../../../shared-fixtures/follow.json";
import { contentOffset, contentPlan, wholeDevicePixels, followEffect, maxScroll, smoothScroll } from "./follow";

const now = { spp: 512, scroll: 10_000 };

describe("followEffect", () => {
  it("lets a move of the playhead bring the following back", () => {
    expect(followEffect(now, { playhead: 5 })).toBe("release");
  });

  it("does not count a zoom, even when the zoom moves the scroll with it", () => {
    expect(followEffect(now, { spp: 1024 })).toBe("none");
    expect(followEffect(now, { spp: 1024, scroll: 4_000 })).toBe("none");
  });

  it("holds the following when the view is scrolled by hand", () => {
    expect(followEffect(now, { scroll: 20_000 })).toBe("hold");
  });

  it("ignores a change that leaves the view as it was", () => {
    expect(followEffect(now, { spp: 512, scroll: 10_000 })).toBe("none");
    expect(followEffect(now, {})).toBe("none");
  });
});

describe("maxScroll", () => {
  const base = { width: 1000, spp: 100, following: false };

  it("stops where the end of the file fills the view", () => {
    expect(maxScroll({ ...base, total: 500_000, liveEnd: null })).toBe(400_000);
  });

  it("never goes below zero for a file shorter than the view", () => {
    expect(maxScroll({ ...base, total: 10_000, liveEnd: null })).toBe(0);
  });

  it("lets following reach the end of a recording that is past the file's end", () => {
    // Recording into an empty file: the old limit was 0, so the view never moved.
    expect(maxScroll({ ...base, total: 0, liveEnd: 300_000, following: true })).toBe(298_000);
    expect(maxScroll({ ...base, total: 100_000, liveEnd: 300_000, following: true })).toBe(298_000);
  });

  it("lets a scroll by hand reach the end of the recording but not past it", () => {
    expect(maxScroll({ ...base, total: 100_000, liveEnd: 300_000 })).toBe(200_000);
  });

  it("keeps the file's end when the recording is shorter than the file", () => {
    expect(maxScroll({ ...base, total: 500_000, liveEnd: 100_000 })).toBe(400_000);
  });

  it("is the old limit when nothing is recording, even when following playback", () => {
    expect(maxScroll({ ...base, total: 500_000, liveEnd: null, following: true })).toBe(400_000);
  });
});

describe("smoothScroll", () => {
  const o = { spp: 100, width: 1000, max: 500_000 };
  it("leaves the view alone while the playhead is in the first half", () => {
    expect(smoothScroll({ ...o, position: 10_000, scroll: 0 })).toBe(0);
    expect(smoothScroll({ ...o, position: 59_000, scroll: 10_000 })).toBe(10_000);
  });
  it("keeps the playhead in the middle once it gets there", () => {
    expect(smoothScroll({ ...o, position: 50_000, scroll: 0 })).toBe(0);
    expect(smoothScroll({ ...o, position: 50_001, scroll: 0 })).toBe(1);
    expect(smoothScroll({ ...o, position: 200_000, scroll: 149_000 })).toBe(150_000);
  });
  it("brings a playhead that is out of view to the middle at once", () => {
    expect(smoothScroll({ ...o, position: 300_000, scroll: 0 })).toBe(250_000);
    expect(smoothScroll({ ...o, position: 20_000, scroll: 150_000 })).toBe(0);
  });
  it("stays between the start and the farthest the view may go", () => {
    expect(smoothScroll({ ...o, position: 10_000_000, scroll: 0 })).toBe(500_000);
    expect(smoothScroll({ ...o, position: 100, scroll: 0 })).toBe(0);
  });
  it("does nothing without a usable view", () => {
    expect(smoothScroll({ ...o, spp: 0, position: 5000, scroll: 7 })).toBe(7);
    expect(smoothScroll({ ...o, width: 0, position: 5000, scroll: 7 })).toBe(7);
  });
});

describe("contentOffset", () => {
  it("is the distance the view has moved into the picture, in CSS pixels", () => {
    expect(contentOffset(15_000, 10_000, 500, 1)).toBe(10);
  });
  it("lands on a whole device pixel", () => {
    const o = contentOffset(10_123, 10_000, 512, 2);
    expect(Math.round(o * 2)).toBe(o * 2);
  });
  it("is zero for a bad zoom or density", () => {
    expect(contentOffset(5, 0, 0, 1)).toBe(0);
    expect(contentOffset(5, 0, 1, 0)).toBe(0);
  });
});

describe("contentPlan", () => {
  it("is three views wide and keeps the view inside it", () => {
    const p = contentPlan({ scroll: 100_000, spp: 10, width: 1000, dir: 0, dpr: 1 });
    expect(p.width).toBe(3000);
    expect(p.start).toBeLessThan(100_000);
    expect(p.start + p.width * 10).toBeGreaterThan(100_000 + 1000 * 10);
  });
  it("puts most of the room ahead when moving forward and behind when moving back", () => {
    const fwd = contentPlan({ scroll: 100_000, spp: 10, width: 1000, dir: 1, dpr: 1 });
    const back = contentPlan({ scroll: 100_000, spp: 10, width: 1000, dir: -1, dpr: 1 });
    expect(100_000 - fwd.start).toBe(0.25 * 2000 * 10);
    expect(100_000 - back.start).toBe(0.75 * 2000 * 10);
  });
  it("always starts on a whole pixel column of the file, so a redraw cuts the audio in the same places", () => {
    for (const spp of [1, 7, 10, 441.5, 2205.25]) {
      for (const scroll of [0, 12_345, 100_003, 7_654_321.5]) {
        for (const dir of [-1, 0, 1]) {
          const { start } = contentPlan({ scroll, spp, width: 1000, dir, dpr: 1 });
          const k = start / spp;
          expect(Math.abs(k - Math.round(k))).toBeLessThan(1e-6);
        }
      }
    }
  });
  it("moves in whole device pixels on a scaled display", () => {
    expect([1, 1.25, 1.5, 2, 1.1, 1.75].map(wholeDevicePixels)).toEqual([1, 4, 2, 1, 10, 4]);
    for (const dpr of [1.1, 1.25, 1.5, 1.75]) {
      const spp = 441.5;
      const { start } = contentPlan({ scroll: 7_654_321.5, spp, width: 1000, dir: 1, dpr });
      const px = (start / spp) * dpr;
      expect(Math.abs(px - Math.round(px))).toBeLessThan(1e-5);
    }
  });
  it("is a whole number of device pixels wide, so the canvas is never stretched", () => {
    for (const dpr of [1.1, 1.25, 1.5, 1.75]) {
      for (const width of [640, 999, 1013.6, 1500.3]) {
        const { width: bw } = contentPlan({ scroll: 5000, spp: 12, width, dir: 1, dpr });
        expect(Math.abs(bw * dpr - Math.round(bw * dpr))).toBeLessThan(1e-6);
        expect(bw).toBeGreaterThanOrEqual(width);
      }
    }
  });
  it("stays within what a canvas can hold", () => {
    const p = contentPlan({ scroll: 0, spp: 1, width: 4000, dir: 1, dpr: 2 });
    expect(p.width * 2).toBeLessThanOrEqual(8192);
    expect(p.width).toBeGreaterThanOrEqual(4000);
  });
});

describe("shared fixture (the Rust copy reads the same file)", () => {
  it("followEffect", () => {
    for (const c of fixture.followEffect) expect(followEffect(c.now, c.change)).toBe(c.want);
  });
  it("maxScroll", () => {
    for (const c of fixture.maxScroll) expect(maxScroll(c)).toBe(c.want);
  });
  it("smoothScroll", () => {
    for (const c of fixture.smoothScroll) expect(smoothScroll(c)).toBe(c.want);
  });
  it("contentOffset", () => {
    for (const c of fixture.contentOffset) expect(Math.abs(contentOffset(c.scroll, c.contentStart, c.spp, c.dpr) - c.want)).toBeLessThan(1e-9);
  });
  it("contentPlan", () => {
    for (const c of fixture.contentPlan) expect(contentPlan(c)).toEqual(c.want);
  });
});
