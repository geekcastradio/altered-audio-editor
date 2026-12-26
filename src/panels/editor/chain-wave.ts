// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { isPluginEffect } from "../../app/plugin-sync";
import type { EffectChainDoc } from "../../stores/session";

/**
 * Whether the waveform shows what a Voice Chain makes of the audio. Only for chains of built-in effects: drawing it
 * runs the audio through the whole chain after every change, and a heavy plug-in can take many seconds for that.
 */
export function chainCanBeDrawn(chain: EffectChainDoc, wanted: boolean): boolean {
  const on = chain.slots.filter((s) => s.enabled);
  return wanted && on.length > 0 && !on.some((s) => isPluginEffect(s.effect));
}
