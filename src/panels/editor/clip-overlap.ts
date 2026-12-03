// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { clipLength, type ClipDoc, type MediaRefDoc } from "../../stores/session";

/**
 * Where clips on one track lie on top of each other, so the lane can mark it.
 * Returns, per clip id, the timeline spans (start, end in session samples)
 * that another clip covers. An overlap both clips fade through is a
 * crossfade, done on purpose, and is not reported.
 */
export function overlapSpans(clips: readonly ClipDoc[], media: ReadonlyMap<string, MediaRefDoc>, rate: number): Map<string, [number, number][]> {
  const out = new Map<string, [number, number][]>();
  const ends = new Map(clips.map((c) => [c.id, c.start + clipLength(c, media.get(c.media_id), rate)]));
  // In start order, a clip only needs comparing with the ones that start before it ends.
  const sorted = [...clips].sort((x, y) => x.start - y.start);
  for (let i = 0; i < sorted.length; i++) {
    const a = sorted[i]!;
    for (let j = i + 1; j < sorted.length; j++) {
      const b = sorted[j]!;
      if (b.start >= ends.get(a.id)!) break;
      const from = Math.max(a.start, b.start);
      const to = Math.min(ends.get(a.id)!, ends.get(b.id)!);
      if (to - from <= 0) continue;
      const len = to - from;
      // Whichever starts first fades out into the one that starts later.
      const [first, later] = [a, b];
      if (first.fade_out.length >= len && later.fade_in.length >= len) continue;
      for (const id of [a.id, b.id]) {
        const list = out.get(id) ?? [];
        list.push([from, to]);
        out.set(id, list);
      }
    }
  }
  return out;
}
