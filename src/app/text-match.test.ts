// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { matchesWords } from "./text-match";

const name = "Depeche Mode - Enjoy The Silence (Remastered Music Video).mp4";

describe("matchesWords", () => {
  it("matches one word", () => {
    expect(matchesWords("silence", name)).toBe(true);
  });
  it("needs every word, in any order", () => {
    expect(matchesWords("depeche silence", name)).toBe(true);
    expect(matchesWords("silence depeche", name)).toBe(true);
    expect(matchesWords("depeche cure", name)).toBe(false);
  });
  it("ignores case and extra spaces", () => {
    expect(matchesWords("  DEPECHE   mode ", name)).toBe(true);
  });
  it("matches words across fields", () => {
    expect(matchesWords("reverb steinberg", "Reverb", "Steinberg")).toBe(true);
  });
  it("matches everything when empty", () => {
    expect(matchesWords("   ", name)).toBe(true);
  });
});
