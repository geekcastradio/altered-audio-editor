// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { themeTick } from "../../app/theme";

/**
 * Colors the drawing code takes from the theme's CSS variables. Asking the browser for a variable
 * on every redraw makes it work out styles each time, so the answers are kept for a moment and
 * dropped when the theme changes.
 */
const KEEP_MS = 1000;
const cache = new Map<string, { value: string; at: number }>();

themeTick.subscribe(() => cache.clear());

/** The value of a CSS variable on the page, kept for a moment. `now` is for tests. */
export function themeVar(name: string, read: (name: string) => string = readVar, now: number = performance.now()): string {
  const hit = cache.get(name);
  if (hit && now - hit.at < KEEP_MS) return hit.value;
  const value = read(name);
  cache.set(name, { value, at: now });
  return value;
}

function readVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

/** Forgets every kept value. */
export function clearThemeVars(): void {
  cache.clear();
}
