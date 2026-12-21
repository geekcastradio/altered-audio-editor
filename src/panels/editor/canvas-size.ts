// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * A canvas ready to draw on at the screen's pixel density: sized, cleared, and scaled so drawing is in
 * CSS pixels. The size is set only when it changed. Setting a canvas's width or height throws away its
 * drawing surface and makes a new one, and doing that on every frame while the view scrolls shows as
 * flicker on some systems (seen on Linux with Follow Smooth).
 */
export function prepareCanvas(c: HTMLCanvasElement, cssW: number, cssH: number, styled = true): CanvasRenderingContext2D | null {
  const dpr = window.devicePixelRatio || 1;
  const pw = Math.round(cssW * dpr);
  const ph = Math.round(cssH * dpr);
  if (c.width !== pw) c.width = pw;
  if (c.height !== ph) c.height = ph;
  if (styled) {
    const sw = `${cssW}px`;
    const sh = `${cssH}px`;
    if (c.style.width !== sw) c.style.width = sw;
    if (c.style.height !== sh) c.style.height = sh;
  }
  const g = c.getContext("2d");
  if (!g) return null;
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.clearRect(0, 0, c.width, c.height);
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  return g;
}

/**
 * Copies a finished off-screen picture onto the canvas people see, in one step. The picture is drawn
 * on the off-screen canvas, so the visible one never holds a half-drawn or cleared frame while the
 * view scrolls. `copy` replaces what was there, with no clear in between.
 */
export function presentCanvas(visible: HTMLCanvasElement, back: HTMLCanvasElement, cssW: number, cssH: number): void {
  const dpr = window.devicePixelRatio || 1;
  const pw = Math.round(cssW * dpr);
  const ph = Math.round(cssH * dpr);
  if (visible.width !== pw) visible.width = pw;
  if (visible.height !== ph) visible.height = ph;
  const sw = `${cssW}px`;
  const sh = `${cssH}px`;
  if (visible.style.width !== sw) visible.style.width = sw;
  if (visible.style.height !== sh) visible.style.height = sh;
  // A collapsed pane has no size, and drawing a canvas with no size throws.
  if (back.width === 0 || back.height === 0) return;
  const g = visible.getContext("2d");
  if (!g) return;
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.globalCompositeOperation = "copy";
  g.drawImage(back, 0, 0);
  g.globalCompositeOperation = "source-over";
}

/**
 * Where to draw the one-pixel column `px` so it lies on whole device pixels. On a screen scaled to a
 * fraction (110%, 125%, 150%) a column one CSS pixel wide is 1.25 device pixels wide and starts between
 * two of them; the canvas blends the two edges, and next to each other the blended edges do not add up
 * to a solid fill. A waveform drawn from such columns then shows thin gaps between them, like a comb.
 * Columns on whole device pixels share their edges exactly, so they join. Returns the left edge and
 * the width in CSS pixels. At a whole-number scale it is `[px, 1]`.
 */
export function deviceColumn(px: number, dpr: number): [number, number] {
  if (!(dpr > 0) || Number.isInteger(dpr)) return [px, 1];
  const a = Math.round(px * dpr);
  const b = Math.round((px + 1) * dpr);
  return [a / dpr, Math.max(1, b - a) / dpr];
}
