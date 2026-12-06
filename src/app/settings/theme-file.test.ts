// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS } from "../../stores/settings";
import { themeFromText, themeToText } from "./theme-file";

describe("theme file", () => {
  it("round-trips the colors and the base theme", () => {
    const colors = { ...DEFAULT_SETTINGS.colors, wave: "#112233", accent: "#ABCDEF", spectrumScheme: "aae" };
    const back = themeFromText(themeToText("classic", colors));
    expect(back?.base).toBe("classic");
    expect(back?.colors.wave).toBe("#112233");
    expect(back?.colors.accent).toBe("#abcdef");
    expect(back?.colors.spectrumScheme).toBe("aae");
  });
  it("rejects files that are not themes", () => {
    expect(themeFromText("nope")).toBeNull();
    expect(themeFromText("[]")).toBeNull();
    expect(themeFromText('{"format":"other"}')).toBeNull();
  });
  it("keeps only plain hex colors", () => {
    const t = themeFromText('{"format":"altaudio.theme","base":"x","colors":{"wave":"red","playhead":"#12345","accent":"url(x)","laneSelected":"#00FF00","spectrumScheme":"zzz"}}');
    expect(t?.base).toBe("dark");
    expect(t?.colors.wave).toBe("");
    expect(t?.colors.playhead).toBe("");
    expect(t?.colors.accent).toBe("");
    expect(t?.colors.laneSelected).toBe("#00ff00");
    expect(t?.colors.spectrumScheme).toBe("");
  });
});
