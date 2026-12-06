// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { orderRecent, recentBreakAfter } from "./recent-order";

describe("Open Recent order", () => {
  const mixed = ["C:\\a\\one.wav", "C:\\a\\show.sesx", "C:\\a\\two.WAV", "C:\\a\\mix.altaudio"];
  it("puts sessions first and keeps each group's order", () => {
    expect(orderRecent(mixed)).toEqual(["C:\\a\\show.sesx", "C:\\a\\mix.altaudio", "C:\\a\\one.wav", "C:\\a\\two.WAV"]);
  });
  it("breaks after the last session when files follow", () => {
    expect(recentBreakAfter(orderRecent(mixed))).toBe(2);
  });
  it("has no break with only sessions or only files", () => {
    expect(recentBreakAfter(["a.sesx", "b.altaudio"])).toBe(0);
    expect(recentBreakAfter(["a.wav", "b.mp3"])).toBe(0);
    expect(recentBreakAfter([])).toBe(0);
  });
});
