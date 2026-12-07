// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// A custom theme as a small file: the colors a person picked on the Appearance page, and the base
// theme they sit on. Import checks every value, so a bad or hand-edited file can only ever give
// plain colors.

import type { AppColors } from "../../stores/settings";

export const THEME_FILE_FORMAT = "altaudio.theme";

export interface ThemeFile {
  /** The built-in theme the colors sit on. */
  base: "dark" | "light" | "classic";
  colors: AppColors;
}

const HEX = /^#[0-9a-fA-F]{6}$/;
const COLOR_KEYS = ["wave", "playhead", "accent", "laneSelected", "editorBg", "selectionBg", "selectionWave", "spectrumLow", "spectrumHigh", "phaseLow", "phaseHigh"] as const;
const SCHEMES = ["", "aae", "classic"];

/** The text of a theme file. */
export function themeToText(base: ThemeFile["base"], colors: AppColors): string {
  return JSON.stringify({ format: THEME_FILE_FORMAT, schema_version: 1, base, colors }, null, 2);
}

/** Reads a theme file's text. Returns null when it is not a theme file. */
export function themeFromText(text: string): ThemeFile | null {
  let o: unknown;
  try {
    o = JSON.parse(text);
  } catch {
    return null;
  }
  if (typeof o !== "object" || o === null) return null;
  const r = o as Record<string, unknown>;
  if (r.format !== THEME_FILE_FORMAT) return null;
  const base = r.base === "light" ? "light" : r.base === "classic" ? "classic" : "dark";
  const c = typeof r.colors === "object" && r.colors !== null ? (r.colors as Record<string, unknown>) : {};
  const colors = { spectrumScheme: SCHEMES.includes(c.spectrumScheme as string) ? (c.spectrumScheme as string) : "" } as AppColors;
  for (const k of COLOR_KEYS) colors[k] = typeof c[k] === "string" && HEX.test(c[k] as string) ? (c[k] as string).toLowerCase() : "";
  return { base, colors };
}
