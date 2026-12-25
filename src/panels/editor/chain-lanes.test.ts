// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { autoFormat, autoRange, type AutoTarget } from "./automation";
import { CHAIN_SLOT, chainValue, stepPoints } from "./chain-lanes";
import { fxParam } from "./envelope";

const chain = { enabled: false, input_gain_db: 3, output_gain_db: -2, mix: 0.4, slots: [] };
const pt = (position: number, value: number) => ({ position, value, curve: "linear" as const });

describe("lines of a whole Voice Chain", () => {
  it("rest where the chain is set", () => {
    expect(["input_gain", "output_gain", "mix", "power"].map((k) => chainValue(chain as never, k))).toEqual([3, -2, 40, 0]);
    expect(chainValue(undefined, "power")).toBe(1);
  });
  it("show on a clip with no effects", () => {
    const clip = { id: "c", envelopes: [] } as never;
    expect(fxParam(clip, { slot: CHAIN_SLOT, param: "mix" })?.value).toBe(100);
    expect(fxParam(clip, { slot: CHAIN_SLOT, param: "nope" })).toBeNull();
  });
  it("say On and Off, and hold until the next point", () => {
    const t: AutoTarget = { type: "effect_param", slot_id: CHAIN_SLOT, param: "power" };
    const r = autoRange({ volume_db: 0, pan: 0 }, [], t);
    expect([autoFormat(t, 1, r), autoFormat(t, 0, r)]).toEqual(["On", "Off"]);
    expect(stepPoints([pt(0, 1), pt(100, 0), pt(200, 0)])).toEqual([pt(0, 1), pt(99, 1), pt(100, 0), pt(200, 0)]);
  });
});
