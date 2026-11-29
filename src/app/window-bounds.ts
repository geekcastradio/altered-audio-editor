// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Where the window was when the app closed, so it reopens in the same place. Sizes and
 * positions are physical pixels. A saved position is used only when part of the window
 * would still be on a screen that is connected now, so a removed monitor cannot leave the
 * window out of reach.
 */

export interface WindowBounds {
  x: number;
  y: number;
  width: number;
  height: number;
  maximized: boolean;
}

export interface Screen {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const MIN_WIDTH = 1024;
export const MIN_HEIGHT = 640;
/** How much of the title bar must be on a screen, in pixels, for a saved position to count. */
const VISIBLE = 120;

const int = (v: unknown): number | null => (typeof v === "number" && Number.isFinite(v) ? Math.round(v) : null);

/** Reads a saved value. Anything that is not a whole, sensible window is dropped (null). */
export function sanitizeBounds(raw: unknown): WindowBounds | null {
  if (raw === null || typeof raw !== "object") return null;
  const o = raw as Record<string, unknown>;
  const x = int(o.x);
  const y = int(o.y);
  const w = int(o.width);
  const h = int(o.height);
  if (x === null || y === null || w === null || h === null) return null;
  if (w < MIN_WIDTH || h < MIN_HEIGHT || w > 20000 || h > 20000) return null;
  if (Math.abs(x) > 40000 || Math.abs(y) > 40000) return null;
  return { x, y, width: w, height: h, maximized: o.maximized === true };
}

/** Whether the window's title bar has at least `VISIBLE` pixels across and some height on one screen. */
export function onAScreen(b: WindowBounds, screens: readonly Screen[]): boolean {
  return screens.some((s) => {
    const across = Math.min(b.x + b.width, s.x + s.width) - Math.max(b.x, s.x);
    const down = b.y >= s.y - 20 && b.y <= s.y + s.height - 40;
    return across >= VISIBLE && down;
  });
}

/**
 * What to do at start: null leaves the window as the app made it. Otherwise the size and
 * (when it is still on a screen) the position to set, and whether to maximize.
 */
export function planRestore(saved: WindowBounds | null, screens: readonly Screen[]): { size: [number, number]; position: [number, number] | null; maximized: boolean } | null {
  if (!saved) return null;
  return { size: [saved.width, saved.height], position: onAScreen(saved, screens) ? [saved.x, saved.y] : null, maximized: saved.maximized };
}
