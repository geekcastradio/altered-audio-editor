// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The master's Mono button: hear the whole mix folded to mono, to check
 * how it holds up. Listening only, so it is not saved and never changes
 * an export (Export's own Mono choice writes a mono file).
 */

import { writable, type Readable } from "svelte/store";
import { setListenMute, setMonoCheck } from "../app/core";

const state = writable(false);
let on = false;

export const monoCheck: Readable<boolean> & { toggle(): Promise<void> } = {
  subscribe: state.subscribe,
  async toggle() {
    const next = !on;
    await setMonoCheck(next);
    on = next;
    state.set(next);
  },
};

/** Which sides are muted while listening. Not saved, and exports never see it. */
export interface ListenMute {
  left: boolean;
  right: boolean;
}

const muteState = writable<ListenMute>({ left: false, right: false });
let muted: ListenMute = { left: false, right: false };

/** Which side is the only one heard, or null when both are. The L and R buttons show this. */
export function soloSide(m: ListenMute): "left" | "right" | null {
  if (m.right && !m.left) return "left";
  if (m.left && !m.right) return "right";
  return null;
}

export const listenMute: Readable<ListenMute> & { toggle(side: "left" | "right"): Promise<void>; solo(side: "left" | "right"): Promise<void> } = {
  subscribe: muteState.subscribe,
  /** Hear one side only. Picking the side that is already the only one heard brings both back. */
  async solo(side) {
    const next: ListenMute = soloSide(muted) === side ? { left: false, right: false } : { left: side === "right", right: side === "left" };
    await setListenMute(next.left, next.right);
    muted = next;
    muteState.set(next);
  },
  async toggle(side) {
    const next = { ...muted, [side]: !muted[side] };
    await setListenMute(next.left, next.right);
    muted = next;
    muteState.set(next);
  },
};
