// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { writable } from "svelte/store";
import { twinShadow } from "./twin";

/** Counts theme changes. Canvases read it in their draw effects so they repaint in the same frame as a switch. */
export const themeTick = writable(0);

/** Tell every canvas the theme colors changed. Call after the theme attribute is set. */
export function notifyThemeChanged(): void {
  themeTick.update((n) => n + 1);
}

/** The theme choices, in the order the tool strip shows them, with their hover text. */
export type ThemeChoice = "light" | "system" | "dark";

export const THEME_CHOICES: readonly { id: ThemeChoice; label: string; help: string }[] = [
  { id: "light", label: "Light Mode", help: "Light panels, for bright rooms." },
  { id: "system", label: "Sync with System", help: "Follow your computer's light or dark setting, and change when it does." },
  { id: "dark", label: "Dark Mode", help: "Dark panels, easier on the eyes for long sessions." },
];

/** Every theme the app has. Classic is chosen in Settings only; the tool strip and View > Theme show the three above. */
export type AppTheme = ThemeChoice | "classic";

/** The theme to draw: light, dark or classic. `systemLight` is whether the computer is set to light. */
export function effectiveTheme(choice: AppTheme, systemLight: boolean): "light" | "dark" | "classic" {
  const out = choice === "system" ? (systemLight ? "light" : "dark") : choice;
  twinShadow("theme.effective", { choice, light: systemLight }, out);
  return out;
}

/** Whether the computer is set to a light theme. Read locally; nothing is sent anywhere. */
export function systemIsLight(): boolean {
  try {
    return typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia("(prefers-color-scheme: light)").matches;
  } catch {
    return false;
  }
}

/** Calls `fn` when the computer's light or dark setting changes. Returns a way to stop. */
export function watchSystemTheme(fn: () => void): () => void {
  try {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return () => {};
    const q = window.matchMedia("(prefers-color-scheme: light)");
    q.addEventListener("change", fn);
    return () => q.removeEventListener("change", fn);
  } catch {
    return () => {};
  }
}
