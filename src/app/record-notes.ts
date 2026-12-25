// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** What is said while recording when an input goes away, comes back, or never sends sound. */
export class RecordNotes {
  private lost = "";
  private told = new Set<string>();

  /**
   * The next notice, or null. `lost` is what the recorder says about inputs that stopped, `silent`
   * the targets without any sound so far, and `nameOf` a target's track name (empty for the open file).
   */
  next(lost: string | undefined, silent: readonly string[], nameOf: (key: string) => string): string | null {
    const now = lost ?? "";
    const was = this.lost;
    this.lost = now;
    if (now && now !== was) return now;
    if (was && !now) return "The input is back, and the take goes on. What was missed is silence, so the tracks stay in step.";
    // An input that went away is not also called silent.
    if (now) return null;
    const fresh = silent.filter((k) => !this.told.has(k));
    if (!fresh.length) return null;
    fresh.forEach((k) => this.told.add(k));
    const names = fresh.map(nameOf).filter(Boolean);
    return `Nothing is coming in${names.length ? ` on ${names.join(", ")}` : ""} yet. Check the input, its cable and its gain. The recording goes on.`;
  }
}
