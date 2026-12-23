// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { askWidth, coastSeconds, isSmallStepBack, decodePicture, needsFrame, PictureScale, playerRate, samePath, timecode, videoTime, videoWaiting } from "./video";

function bytes(w: number, h: number, time: number, rgba: number[]): ArrayBuffer {
  const b = new ArrayBuffer(16 + rgba.length);
  const v = new DataView(b);
  v.setUint32(0, w, true);
  v.setUint32(4, h, true);
  v.setFloat64(8, time, true);
  new Uint8Array(b, 16).set(rgba);
  return b;
}

describe("decodePicture", () => {
  it("reads the header and the pixels", () => {
    const p = decodePicture(bytes(2, 1, 1.25, [1, 2, 3, 255, 4, 5, 6, 255]));
    expect(p).not.toBeNull();
    expect(p?.width).toBe(2);
    expect(p?.height).toBe(1);
    expect(p?.time).toBe(1.25);
    expect(Array.from(p?.rgba ?? [])).toEqual([1, 2, 3, 255, 4, 5, 6, 255]);
  });
  it("refuses a short or inconsistent buffer", () => {
    expect(decodePicture(new ArrayBuffer(8))).toBeNull();
    expect(decodePicture(bytes(2, 2, 0, [0, 0, 0, 255]))).toBeNull();
    expect(decodePicture(bytes(0, 1, 0, []))).toBeNull();
  });
});

describe("videoTime", () => {
  it("is null before the video starts and after it ends", () => {
    expect(videoTime(1, 2, 10)).toBeNull();
    expect(videoTime(13, 2, 10)).toBeNull();
    expect(videoTime(5, 2, 10)).toBe(3);
  });
  it("handles a negative offset and an unknown length", () => {
    expect(videoTime(0, -4, 10)).toBe(4);
    expect(videoTime(500, 0, 0)).toBe(500);
    expect(videoTime(Number.NaN, 0, 10)).toBeNull();
  });
});

describe("timecode", () => {
  it("counts frames inside the second", () => {
    expect(timecode(0, 25)).toBe("00:00:00:00");
    expect(timecode(1.04, 25)).toBe("00:00:01:01");
    expect(timecode(3661.5, 30)).toBe("01:01:01:15");
  });
  it("falls back to 25 fps and never goes negative", () => {
    expect(timecode(-3, 0)).toBe("00:00:00:00");
    expect(timecode(2, 0)).toBe("00:00:02:00");
  });
});

describe("needsFrame", () => {
  it("fetches on the first picture, on a frame step, and on leaving the video", () => {
    expect(needsFrame(null, 1, 25)).toBe(true);
    expect(needsFrame(1, 1.001, 25)).toBe(false);
    expect(needsFrame(1, 1.04, 25)).toBe(true);
    expect(needsFrame(1, null, 25)).toBe(true);
    expect(needsFrame(null, null, 25)).toBe(false);
  });
});

describe("askWidth", () => {
  it("scales to the panel but stays in range", () => {
    expect(askWidth(400, 2, 3840)).toBe(800);
    expect(askWidth(50, 1, 3840)).toBe(160);
    expect(askWidth(4000, 2, 3840)).toBe(1280);
    expect(askWidth(400, 2, 320)).toBe(320);
  });
});

describe("videoWaiting", () => {
  it("is null while the picture shows", () => {
    expect(videoWaiting(6, 5, 60)).toBeNull();
    expect(videoWaiting(0, 0, 60)).toBeNull();
  });

  it("says the video has not started when the playhead is before it", () => {
    const m = videoWaiting(0, 5, 60)!;
    expect(m).toContain("starts 5 s into the session");
    expect(m).toContain("playhead is at 0 s");
  });

  it("says the video is over when the playhead is past its end", () => {
    expect(videoWaiting(100, 5, 60)).toContain("past the end");
  });
});

describe("PictureScale", () => {
  it("steps the picture size down when pictures arrive slower than a frame", () => {
    const p = new PictureScale();
    for (let i = 0; i < 6; i++) p.record(120, 40);
    expect(p.scale).toBeLessThan(0.7);
    for (let i = 0; i < 40; i++) p.record(120, 40);
    expect(p.scale).toBe(PictureScale.MIN_SCALE);
  });

  it("keeps a size chosen in Settings, whatever the timing", () => {
    const p = new PictureScale();
    p.setMode("full");
    for (let i = 0; i < 20; i++) p.record(300, 40);
    expect(p.scale).toBe(1);
    p.setMode("half");
    p.record(5, 40);
    expect(p.scale).toBe(0.5);
    p.reset();
    expect(p.scale).toBe(1);
    p.setMode("auto");
    for (let i = 0; i < 40; i++) p.record(300, 40);
    expect(p.scale).toBe(PictureScale.MIN_SCALE);
  });

  it("stays at full size when pictures come with time to spare", () => {
    const p = new PictureScale();
    for (let i = 0; i < 50; i++) p.record(12, 40);
    expect(p.scale).toBe(1);
  });

  it("grows back slowly once pictures are quick again, and resets to full", () => {
    const p = new PictureScale();
    for (let i = 0; i < 10; i++) p.record(150, 40);
    const low = p.scale;
    expect(low).toBeLessThan(1);
    for (let i = 0; i < 20; i++) p.record(8, 40);
    expect(p.scale).toBeGreaterThan(low);
    p.reset();
    expect(p.scale).toBe(1);
  });
});

describe("samePath", () => {
  it("matches the same file however it is written", () => {
    expect(samePath("D:\\Videos\\A.mp4", "d:/videos/a.mp4")).toBe(true);
    expect(samePath("D:\\Videos\\A.mp4", "D:\\Videos\\B.mp4")).toBe(false);
    expect(samePath(null, "a")).toBe(false);
  });
});

describe("playerRate", () => {
  it("plays at normal speed when in step", () => {
    expect(playerRate(0)).toBe(1);
    expect(playerRate(0.01)).toBe(1);
  });
  it("slows down when ahead and speeds up when behind, by at most 5%", () => {
    expect(playerRate(0.04)).toBeLessThan(1);
    expect(playerRate(-0.04)).toBeGreaterThan(1);
    expect(playerRate(2)).toBe(0.95);
    expect(playerRate(-2)).toBe(1.05);
  });
});

describe("coastSeconds", () => {
  it("carries the last position forward by the time since it arrived, plus the lead", () => {
    expect(coastSeconds(10, 1000, 1020, 30, 150)).toBeCloseTo(10.05, 5);
  });
  it("stops carrying it forward after the cap, so a stalled transport does not run away", () => {
    expect(coastSeconds(10, 1000, 2000, 0, 150)).toBeCloseTo(10.15, 5);
  });
  it("never goes backwards when the clock is earlier than the arrival or the lead is negative", () => {
    expect(coastSeconds(10, 1000, 900, -20, 150)).toBe(10);
  });
});

describe("isSmallStepBack", () => {
  it("is true for a step back shorter than the limit", () => {
    expect(isSmallStepBack(10, 9.92, 0.5)).toBe(true);
  });
  it("is false for forward steps, the same time, and real jumps back", () => {
    expect(isSmallStepBack(10, 10.04, 0.5)).toBe(false);
    expect(isSmallStepBack(10, 10, 0.5)).toBe(false);
    expect(isSmallStepBack(10, 9.5, 0.5)).toBe(false);
    expect(isSmallStepBack(10, 2, 0.5)).toBe(false);
  });
  it("is false when nothing was asked yet or there is no picture to ask for", () => {
    expect(isSmallStepBack(null, 9, 0.5)).toBe(false);
    expect(isSmallStepBack(10, null, 0.5)).toBe(false);
  });
});
