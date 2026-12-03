// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import type { ClipChange } from "../../stores/session";
import { clipLength, type ClipDoc, type MediaRefDoc } from "../../stores/session";

/**
 * Unfold Layers: a track whose clips overlap can show each layer in a band of its own. A clip
 * goes in the lowest band where it does not overlap an earlier-placed clip, so clips that never
 * overlap share the first band. Clips are placed in stacking order (first is the bottom), which
 * keeps the bottom clip in the top band and each higher layer further down.
 */
export interface LayerRows {
  /** Band number (0 is the top band) per clip id. */
  row: Map<string, number>;
  /** How many bands the track needs. */
  rows: number;
}

export function layerRows(clips: readonly ClipDoc[], media: ReadonlyMap<string, MediaRefDoc>, rate: number): LayerRows {
  return placeInBands(clips.map((c) => ({ id: c.id, start: c.start, length: clipLength(c, media.get(c.media_id), rate) })));
}

/** The band rule on its own, from each clip's start and length on the timeline (session samples), in stacking order. */
export function placeInBands(items: readonly { id: string; start: number; length: number }[]): LayerRows {
  const row = new Map<string, number>();
  /** The end of the last clip placed in each band. */
  const ends: number[] = [];
  for (const c of items) {
    const end = c.start + c.length;
    let r = ends.findIndex((e) => e <= c.start);
    if (r < 0) {
      r = ends.length;
      ends.push(end);
    } else {
      ends[r] = end;
    }
    row.set(c.id, r);
  }
  return { row, rows: Math.max(1, ends.length) };
}

/** True when the track has any clips lying over each other, so Unfold Layers has something to show. */
export function hasLayers(clips: readonly ClipDoc[], media: ReadonlyMap<string, MediaRefDoc>, rate: number): boolean {
  return layerRows(clips, media, rate).rows > 1;
}

/** The band a y position (pixels from the lane top) falls in, for `rows` bands in `height` pixels. */
export function rowAtY(y: number, height: number, rows: number): number {
  if (rows <= 1 || height <= 0) return 0;
  return Math.min(rows - 1, Math.max(0, Math.floor((y / height) * rows)));
}

/** `changes` with the clip's stacking place set to `layer` (a clip change `layer`), added if the clip had no change. */
export function withStackMove(changes: readonly ClipChange[], id: string, layer: number): ClipChange[] {
  const has = changes.some((c) => c.id === id);
  const out = changes.map((c) => (c.id === id ? { ...c, layer } : c));
  return has ? out : [...out, { id, layer }];
}
