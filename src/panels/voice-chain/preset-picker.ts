// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** A named group of preset names, in the order they are shown. */
export interface PickerGroup {
  label: string;
  names: readonly string[];
}

/**
 * The groups with only the names that match `query`. Every word typed has to appear somewhere in
 * the name, in any order, ignoring case, so "vinyl heavy" finds "Vinyl Crackle, Heavy". A group
 * with no match is left out. An empty query keeps everything.
 */
export function filterGroups(groups: readonly PickerGroup[], query: string): PickerGroup[] {
  const words = query.toLowerCase().split(/[\s,]+/).filter(Boolean);
  if (words.length === 0) return groups.filter((g) => g.names.length > 0).map((g) => ({ label: g.label, names: [...g.names] }));
  const out: PickerGroup[] = [];
  for (const g of groups) {
    const names = g.names.filter((n) => {
      const lower = n.toLowerCase();
      return words.every((w) => lower.includes(w));
    });
    if (names.length > 0) out.push({ label: g.label, names });
  }
  return out;
}

/** Every name in `groups`, top to bottom, as the keyboard walks them. */
export function flatNames(groups: readonly PickerGroup[]): string[] {
  return groups.flatMap((g) => [...g.names]);
}

/** How many columns a list of `count` presets is laid out in: one short column up to eight, then two, then three. */
export function columnsFor(count: number): 1 | 2 | 3 {
  if (count <= 8) return 1;
  if (count <= 18) return 2;
  return 3;
}

/** The highlighted row after moving `delta` rows, wrapping at both ends. -1 (nothing) moves to the first or last row. */
export function moveHighlight(current: number, delta: number, count: number): number {
  if (count <= 0) return -1;
  if (current < 0) return delta >= 0 ? 0 : count - 1;
  return (((current + delta) % count) + count) % count;
}

/** The highlight to keep when the list changes: the same name if it is still there, else the first row. */
export function keepHighlight(previous: string | null, names: readonly string[]): number {
  if (names.length === 0) return -1;
  const i = previous === null ? -1 : names.indexOf(previous);
  return i >= 0 ? i : 0;
}
