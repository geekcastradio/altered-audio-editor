// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The swap seam: a way to run the Rust copy of an interface rule next to the TypeScript one.
 *
 * The mode comes from Settings (Experimental) or the variable `AAE_TWIN_CHECK` (read by the core):
 *   - unset, or anything else: `off`. Nothing here does anything, and nothing is sent to the core.
 *   - `1` or `shadow`: the TypeScript answer is always the one used. The Rust answer is worked out
 *     as well, in the background, and any difference is written to `twin-parity.log` in the
 *     settings folder (and to the console).
 *   - `swap`: as shadow for the places that cannot wait, and `twinCall` uses the Rust answer,
 *     falling back to the TypeScript one if Rust cannot answer.
 *
 * Which rules the core can answer is listed in `src-tauri/src/twin_check.rs`. A rule that is not
 * listed is logged as one Rust could not answer, and the TypeScript answer stands.
 */

export type TwinMode = "off" | "shadow" | "swap";

let mode: TwinMode | null = null;
let asking: Promise<void> | null = null;

/** True only inside the app window. In unit tests and plain browsers there is no core to ask. */
function inApp(): boolean {
  return typeof globalThis !== "undefined" && "__TAURI_INTERNALS__" in globalThis;
}

async function ask(): Promise<void> {
  try {
    const { twinMode } = await import("./core");
    const m = await twinMode();
    mode = m === "shadow" || m === "swap" ? m : "off";
  } catch {
    mode = "off";
  }
}

/** Resolves once the mode is known. Off outside the app. */
async function ready(): Promise<TwinMode> {
  if (mode !== null) return mode;
  if (!inApp()) return (mode = "off");
  asking ??= ask();
  await asking;
  return mode ?? "off";
}

/** The mode, or null while it is still being asked for. */
export function twinModeNow(): TwinMode | null {
  return mode;
}

async function compareLater(name: string, input: unknown, ts: unknown): Promise<void> {
  try {
    const { twinCompare } = await import("./core");
    const diff = await twinCompare(name, input, ts);
    if (diff) console.warn(`[twin] ${name} differs: ${diff}`);
  } catch (e) {
    console.warn(`[twin] ${name} could not be compared:`, e);
  }
}

/**
 * True when the seam is on, so a caller can skip building a big input when it is off. The first
 * call of a run starts the question and answers false.
 */
export function twinOn(): boolean {
  if (mode === null) {
    if (!inApp()) mode = "off";
    else asking ??= ask();
  }
  return mode === "shadow" || mode === "swap";
}

/**
 * Call right after a rule has worked out `ts` from `input`. Off, it returns at once and the rule is
 * unchanged. In shadow and swap mode it hands both to the core in the background and never changes
 * or delays the answer. The first calls of a run, before the mode is known, are not compared.
 */
export function twinShadow(name: string, input: unknown, ts: unknown): void {
  if (mode === "off") return;
  if (mode === null) {
    if (!inApp()) {
      mode = "off";
      return;
    }
    asking ??= ask();
    return;
  }
  void compareLater(name, input, ts);
}

/**
 * For a caller that can wait: the TypeScript answer, or in swap mode the Rust one (the
 * TypeScript answer stands in when Rust cannot answer). In shadow mode it is also compared.
 */
export async function twinCall<T>(name: string, input: unknown, ts: () => T): Promise<T> {
  const m = await ready();
  if (m !== "swap") {
    const out = ts();
    if (m === "shadow") void compareLater(name, input, out);
    return out;
  }
  try {
    const { twinRun } = await import("./core");
    return (await twinRun(name, input)) as T;
  } catch (e) {
    console.warn(`[twin] ${name} fell back to TypeScript:`, e);
    return ts();
  }
}

/** For tests: forget what was asked. */
export function resetTwinForTests(): void {
  mode = null;
  asking = null;
}
