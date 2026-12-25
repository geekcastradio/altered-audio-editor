// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Lines that move a whole Voice Chain over time: its input and output gain, its mix and its power.
 * They are effect lines with no slot (a nil id), so everything that edits, splits and saves effect
 * lines works on them too. The core plays them in `dsp/effects/mod.rs` (CHAIN_LANES).
 */

import type { EffectInfo, EffectParamInfo } from "../../app/core";
import type { EffectChainDoc, EnvelopePointDoc } from "../../stores/session";

/** The slot of a line that belongs to the whole chain. */
export const CHAIN_SLOT = "00000000-0000-0000-0000-000000000000";

const gain = (key: string, name: string): EffectParamInfo => ({ key, name, unit: "dB", min: -24, max: 24, default: 0, step: 0.1, log: false, toggle: false });

/** The chain described the way an effect is, so names, ranges and values come from one place. */
export const CHAIN_INFO: EffectInfo = {
  id: "chain",
  name: "Chain",
  category: "",
  description: "",
  params: [
    gain("input_gain", "Input Gain"),
    gain("output_gain", "Output Gain"),
    { key: "mix", name: "Mix", unit: "%", min: 0, max: 100, default: 100, step: 1, log: false, toggle: false },
    { key: "power", name: "Power", unit: "", min: 0, max: 1, default: 1, step: 1, log: false, toggle: true },
  ],
};

/** A setting of the chain as its line shows it. */
export function chainValue(chain: EffectChainDoc | undefined, key: string): number {
  if (key === "input_gain") return chain?.input_gain_db ?? 0;
  if (key === "output_gain") return chain?.output_gain_db ?? 0;
  if (key === "mix") return (chain?.mix ?? 1) * 100;
  return (chain?.enabled ?? true) ? 1 : 0;
}

/** True for a line that holds each value until the next point, as an on and off line does. */
export const holds = (slot: string, param: string): boolean => slot === CHAIN_SLOT && param === "power";

/** The points to draw for a line that holds: a step just before each new value. */
export function stepPoints(points: readonly EnvelopePointDoc[]): EnvelopePointDoc[] {
  return points.flatMap((p, i) => {
    const was = points[i - 1];
    return was && was.value !== p.value && p.position - 1 > was.position ? [{ ...p, position: p.position - 1, value: was.value }, p] : [p];
  });
}
