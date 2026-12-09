// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Helpers for the native waveform surface (experimental, Windows). The surface draws only
 * the plain case; anything else keeps the usual drawing in the page.
 */

import { stretchOf, type ClipDoc } from "../../stores/session";
import { pointsOf } from "./envelope";

export type Rgba = [number, number, number, number];

/** What decides whether the native surface may draw the Waveform editor right now. */
export interface NativeCase {
  /** The setting is on and this build has a surface. */
  enabled: boolean;
  clips: readonly ClipDoc[];
  mediaCount: number;
  /** Session rate and the file's own rate. */
  rate: number;
  fileRate: number;
  /** Source frames under one pixel, and the most a pixel may cover before exact samples are drawn. */
  framesPerPx: number;
  exactLimit: number;
  peaksReady: boolean;
  hasMarkers: boolean;
  /** Anything drawn over the waveform that only the page can draw. */
  hasPreview: boolean;
  showRms: boolean;
  /** The Spectrum or Pitch view is showing under the waveform. */
  splitView: boolean;
  recording: boolean;
  levelDrag: boolean;
  allChannelsOn: boolean;
  customSelectionLook: boolean;
}

/** True when the audio is one plain clip from the start of one file, shown as peaks. */
export function nativeEligible(c: NativeCase): boolean {
  if (!c.enabled || !c.peaksReady || c.mediaCount !== 1 || c.clips.length !== 1) return false;
  const k = c.clips[0];
  if (!k) return false;
  const plain =
    k.start === 0 &&
    k.source_in === 0 &&
    !k.looped &&
    !k.muted &&
    k.gain_db === 0 &&
    (k.stretch == null || stretchOf(k) === 1) &&
    k.fade_in.length === 0 &&
    k.fade_out.length === 0 &&
    pointsOf(k, "volume").length === 0;
  if (!plain) return false;
  if (c.fileRate !== c.rate || c.fileRate <= 0) return false;
  if (c.framesPerPx <= Math.max(8, c.exactLimit)) return false;
  return !(c.hasMarkers || c.hasPreview || c.showRms || c.splitView || c.recording || c.levelDrag || !c.allChannelsOn || c.customSelectionLook);
}

/** Reads #rgb, #rrggbb, rgb() and rgba() as 0..1 floats; the fallback when it is something else. */
export function parseColor(text: string, fallback: Rgba): Rgba {
  const t = text.trim().toLowerCase();
  let m = /^#([0-9a-f]{3})$/.exec(t);
  if (m?.[1]) {
    const [r, g, b] = [...m[1]].map((h) => parseInt(h + h, 16) / 255);
    return [r ?? 0, g ?? 0, b ?? 0, 1];
  }
  m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/.exec(t);
  if (m?.[1]) {
    const n = parseInt(m[1], 16);
    const a = m[2] ? parseInt(m[2], 16) / 255 : 1;
    return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255, a];
  }
  m = /^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:[,\s/]+([\d.]+%?))?\s*\)$/.exec(t);
  if (m) {
    const a = m[4] === undefined ? 1 : m[4].endsWith("%") ? parseFloat(m[4]) / 100 : parseFloat(m[4]);
    return [Number(m[1]) / 255, Number(m[2]) / 255, Number(m[3]) / 255, Math.max(0, Math.min(1, a))];
  }
  return fallback;
}

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** One string for a box and the page scale, to tell whether it moved. */
export function boxKey(b: Box, dpr: number): string {
  return `${b.x.toFixed(2)},${b.y.toFixed(2)},${b.w.toFixed(2)},${b.h.toFixed(2)},${dpr.toFixed(3)}`;
}

/**
 * Whether something other than the lanes is drawn over them. `topAt` gives the topmost page
 * element at a point; the surface hides when it is outside `inside`. Samples a grid of points.
 */
export function coveredBySomething(b: Box, topAt: (x: number, y: number) => Element | null, inside: Element): boolean {
  const cols = Math.max(2, Math.min(12, Math.round(b.w / 90)));
  const rows = Math.max(2, Math.min(8, Math.round(b.h / 50)));
  for (let i = 0; i < cols; i++) {
    for (let j = 0; j < rows; j++) {
      const x = b.x + 2 + ((b.w - 4) * i) / (cols - 1);
      const y = b.y + 2 + ((b.h - 4) * j) / (rows - 1);
      const el = topAt(x, y);
      if (el && !inside.contains(el)) return true;
    }
  }
  return false;
}

/** The modifier bits the surface sends: shift 1, ctrl 2, alt 4, meta 8. */
export function modsOf(m: number): { shiftKey: boolean; ctrlKey: boolean; altKey: boolean; metaKey: boolean } {
  return { shiftKey: (m & 1) !== 0, ctrlKey: (m & 2) !== 0, altKey: (m & 4) !== 0, metaKey: (m & 8) !== 0 };
}
