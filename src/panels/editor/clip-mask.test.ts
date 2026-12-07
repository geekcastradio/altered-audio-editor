// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import fixture from "../../../shared-fixtures/clip-mask.json";
import { describeBox, fieldsOf, maskBox } from "./clip-mask";

const RATE = 48_000;
const LEN = 10 * RATE;

describe("clip mask box", () => {
  it("turns typed seconds and Hz into samples and a band", () => {
    const b = maskBox({ startSeconds: 1, endSeconds: 2.5, lowHz: 0, highHz: 180 }, LEN, RATE);
    expect(b).toEqual({ start: 48_000, end: 120_000, low_hz: 0, high_hz: 180 });
  });

  it("puts the ends and the band in order", () => {
    const b = maskBox({ startSeconds: 4, endSeconds: 2, lowHz: 900, highHz: 100 }, LEN, RATE);
    expect(b.start).toBe(2 * RATE);
    expect(b.end).toBe(4 * RATE);
    expect([b.low_hz, b.high_hz]).toEqual([100, 900]);
  });

  it("holds the box inside the clip and below half the rate", () => {
    const b = maskBox({ startSeconds: -3, endSeconds: 99, lowHz: -5, highHz: 90_000 }, LEN, RATE);
    expect(b.start).toBe(0);
    expect(b.end).toBe(LEN);
    expect(b.low_hz).toBe(0);
    expect(b.high_hz).toBe(24_000);
  });

  it("never gives an empty box", () => {
    const same = maskBox({ startSeconds: 3, endSeconds: 3, lowHz: 500, highHz: 500 }, LEN, RATE);
    expect(same.end).toBeGreaterThan(same.start);
    expect(same.high_hz).toBeGreaterThan(same.low_hz);
    const atEnd = maskBox({ startSeconds: 10, endSeconds: 10, lowHz: 24_000, highHz: 24_000 }, LEN, RATE);
    expect(atEnd.start).toBe(LEN - 1);
    expect(atEnd.end).toBe(LEN);
    expect(atEnd.low_hz).toBe(23_999);
  });

  it("survives text that is not a number", () => {
    const b = maskBox({ startSeconds: Number.NaN, endSeconds: Number.NaN, lowHz: Number.NaN, highHz: 200 }, LEN, RATE);
    expect(b.start).toBe(0);
    expect(b.low_hz).toBe(0);
    expect(b.high_hz).toBe(200);
  });

  it("round-trips through the fields and reads as one line", () => {
    const b = maskBox({ startSeconds: 1, endSeconds: 2, lowHz: 0, highHz: 1500 }, LEN, RATE);
    expect(maskBox(fieldsOf(b, RATE), LEN, RATE)).toEqual(b);
    expect(describeBox(b, RATE)).toBe("1.00 to 2.00 s, 0 Hz to 1.5 kHz");
  });
});

describe("clip mask fixture (shared with the Rust copy)", () => {
  it("gives the same box, fields and text", () => {
    for (const c of fixture.cases) {
      const box = maskBox(c.f, c.len, c.rate);
      expect(box).toEqual(c.box);
      expect(fieldsOf(box, c.rate)).toEqual(c.fields);
      expect(describeBox(box, c.rate)).toBe(c.text);
    }
  });
});
