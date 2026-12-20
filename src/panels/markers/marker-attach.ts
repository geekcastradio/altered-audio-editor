// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** Finding the clip a marker attaches to, and whether it is still there. */

import { clipEnd, mediaOf } from "../editor/clip-edit";
import type { MarkerDoc, Op, SessionDoc } from "../../stores/session";
import { twinOn, twinShadow } from "../../app/twin";

/** The clip a marker can attach to: the one under its position, a selected clip first. */
export function clipForMarker(doc: SessionDoc, m: MarkerDoc, preferred: ReadonlySet<string> = new Set()): string | null {
  const out = clipForMarkerTs(doc, m, preferred);
  if (twinOn()) {
    const media = mediaOf(doc);
    const clips = doc.tracks.flatMap((t) => t.clips.map((c) => ({ id: c.id, start: c.start, end: clipEnd(c, media, doc.sample_rate) })));
    twinShadow("marker.attach", { clips, position: m.position, preferred: [...preferred] }, out);
  }
  return out;
}

function clipForMarkerTs(doc: SessionDoc, m: MarkerDoc, preferred: ReadonlySet<string>): string | null {
  const media = mediaOf(doc);
  let found: string | null = null;
  for (const t of doc.tracks) {
    for (const c of t.clips) {
      if (m.position < c.start || m.position > clipEnd(c, media, doc.sample_rate)) continue;
      if (preferred.has(c.id)) return c.id;
      found ??= c.id;
    }
  }
  return found;
}

/** Whether the marker's clip is still in the session. */
export function attachedClip(doc: SessionDoc, m: MarkerDoc): boolean {
  return !!m.clip_id && doc.tracks.some((t) => t.clips.some((c) => c.id === m.clip_id));
}

/**
 * With "attach new markers to clips" on, a marker added over a clip joins it.
 * Markers that already carry a clip, or sit over no clip, are left as they are.
 * Off, or for any other op, the op comes back unchanged.
 */
export function attachNewMarkers(doc: SessionDoc | null, op: Op, on: boolean, preferred: ReadonlySet<string> = new Set()): Op {
  if (!on || !doc) return op;
  if (op.op === "batch") {
    const ops = op.ops.map((o) => attachNewMarkers(doc, o, on, preferred));
    return ops.some((o, i) => o !== op.ops[i]) ? { ...op, ops } : op;
  }
  if (op.op !== "add_markers") return op;
  let changed = false;
  const markers = op.markers.map((m) => {
    if (m.clip_id) return m;
    const id = clipForMarker(doc, m, preferred);
    if (!id) return m;
    changed = true;
    return { ...m, clip_id: id };
  });
  return changed ? { ...op, markers } : op;
}
