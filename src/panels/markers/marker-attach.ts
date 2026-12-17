// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** Finding the clip a marker attaches to, and whether it is still there. */

import { clipEnd, mediaOf } from "../editor/clip-edit";
import type { MarkerDoc, SessionDoc } from "../../stores/session";

/** The clip a marker can attach to: the one under its position, a selected clip first. */
export function clipForMarker(doc: SessionDoc, m: MarkerDoc, preferred: ReadonlySet<string> = new Set()): string | null {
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
