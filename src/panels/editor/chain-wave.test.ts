// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import type { EffectChainDoc } from "../../stores/session";
import { chainCanBeDrawn } from "./chain-wave";

const chain = (...slots: [string, boolean][]) => ({ enabled: true, slots: slots.map(([effect, enabled], i) => ({ id: String(i), effect, enabled, params: {}, preset: null })) }) as unknown as EffectChainDoc;

describe("the Voice Chain over the waveform", () => {
  it("shows built-in effects, and nothing when it is switched off", () => {
    expect(chainCanBeDrawn(chain(["altaudio.limiter", true]), true)).toBe(true);
    expect(chainCanBeDrawn(chain(["altaudio.limiter", true]), false)).toBe(false);
    expect(chainCanBeDrawn(chain(["altaudio.limiter", false]), true)).toBe(false);
  });
  it("never runs a plug-in for it, unless the plug-in is switched off", () => {
    expect(chainCanBeDrawn(chain(["altaudio.limiter", true], ["vst3:abc", true]), true)).toBe(false);
    expect(chainCanBeDrawn(chain(["altaudio.limiter", true], ["vst3:abc", false]), true)).toBe(true);
  });
});
