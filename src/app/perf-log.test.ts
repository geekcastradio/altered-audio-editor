// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { beforeEach, describe, expect, it } from "vitest";
import { perfEvents, perfLines, recordDraw, recordMenuOpen, recordPicture, recordPictureSize, resetPerf, setPerfActive, setPerfClock } from "./perf-log";

let now = 0;

beforeEach(() => {
  setPerfActive(false);
  now = 1_000_000;
  setPerfClock(() => now);
  resetPerf();
});

describe("perf log", () => {
  it("measures nothing until playing starts", () => {
    recordPicture(500, 40);
    recordDraw("waveform", 90);
    expect(perfEvents()).toHaveLength(0);
    expect(perfLines().join("\n")).toContain("Nothing to show yet");
  });

  it("counts video pictures and notes slow ones", () => {
    setPerfActive(true);
    recordPicture(20, 40);
    recordPicture(60, 40);
    recordPicture(200, 40);
    now += 5000;
    const text = perfLines().join("\n");
    expect(text).toContain("Video pictures: 3, average 93 ms, worst 200 ms, over one frame: 2.");
    expect(perfEvents().some((e) => e.text.includes("200 ms (one frame is 40 ms)"))).toBe(true);
    setPerfActive(false);
  });

  it("notes the same kind of slowness once in a while, not every time", () => {
    setPerfActive(true);
    for (let i = 0; i < 20; i++) {
      recordPicture(300, 40);
      now += 50;
    }
    expect(perfEvents().filter((e) => e.text.startsWith("A video picture"))).toHaveLength(1);
    setPerfActive(false);
  });

  it("keeps a line per kind of drawing", () => {
    setPerfActive(true);
    recordDraw("waveform", 5);
    recordDraw("waveform", 25);
    recordDraw("spectrogram", 8);
    now += 3000;
    const text = perfLines().join("\n");
    expect(text).toContain("Drawing the waveform: 2 times, average 15.0 ms, worst 25 ms, over 16 ms: 1.");
    expect(text).toContain("Drawing the spectrogram: 1 times");
    setPerfActive(false);
  });

  it("says how big the video pictures were", () => {
    setPerfActive(true);
    now += 2000;
    recordPictureSize(1920, 1080);
    recordPictureSize(960, 540);
    const line = perfLines().find((l) => l.startsWith("Video picture size"));
    expect(line).toContain("960 x 540");
    expect(line).toContain("largest 8.3 MB");
  });

  it("starts over on reset", () => {
    setPerfActive(true);
    recordPicture(300, 40);
    resetPerf();
    now += 2000;
    expect(perfEvents()).toHaveLength(0);
    expect(perfLines().join("\n")).not.toContain("Video pictures");
    setPerfActive(false);
  });
});

describe("drawsInside", () => {
  it("lists the timed drawings that ran inside a slow task", async () => {
    const { drawsInside } = await import("./perf-log");
    const list = [
      { name: "lane", end: 1050, ms: 20 },
      { name: "lane", end: 1100, ms: 20 },
      { name: "ruler", end: 3000, ms: 5 },
    ];
    expect(drawsInside(1000, 150, list)).toBe("Drawing inside it: lane x2 (40 ms).");
    expect(drawsInside(2000, 100, list)).toContain("No drawing we time ran inside it");
  });
});

describe("slow menus", () => {
  it("notes a slow menu even when nothing is playing, and ignores quick ones", () => {
    recordMenuOpen("Effects", 40);
    expect(perfEvents()).toHaveLength(0);
    recordMenuOpen("Amplitude", 4800);
    expect(perfEvents()).toHaveLength(1);
    expect(perfEvents()[0]!.text).toBe("The Amplitude menu took 4800 ms to appear.");
  });
});
