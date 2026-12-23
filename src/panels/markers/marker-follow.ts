// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Markers that follow their clip. A marker with a `clip_id` moves by the
 * same amount as that clip whenever an edit changes the clip's start, so
 * the two stay in sync through drags, nudges, ripple deletes and pastes.
 */

import type { MarkerChange, Op, SessionDoc } from "../../stores/session";
import { twinOn, twinShadow } from "../../app/twin";

/** Every clip start in the session, by clip id. */
function starts(doc: SessionDoc): Map<string, number> {
  const out = new Map<string, number>();
  for (const t of doc.tracks) for (const c of t.clips) out.set(c.id, c.start);
  return out;
}

/** The clip changes an op carries, looking inside batches. */
function clipMoves(op: Op, into: Map<string, number>): void {
  if (op.op === "set_clips") {
    for (const ch of op.changes) if (ch.start !== undefined) into.set(ch.id, ch.start);
  } else if (op.op === "batch") {
    for (const o of op.ops) clipMoves(o, into);
  }
}

/** Marker ids an op already moves itself (so a marker is never moved twice). */
function movedBy(op: Op, into: Set<string>): void {
  if (op.op === "set_markers") {
    for (const ch of op.changes) if (ch.position !== undefined) into.add(ch.id);
  } else if (op.op === "batch") {
    for (const o of op.ops) movedBy(o, into);
  }
}

/**
 * Adds the marker moves an edit calls for. An op that moves no clip that
 * has a marker attached comes back unchanged, so the common case costs
 * one pass over the markers.
 */
export function followMarkers(doc: SessionDoc | null, op: Op): Op {
  const out = followMarkersTs(doc, op);
  if (doc && twinOn()) {
    const moves = out === op ? null : (out as { ops: { changes?: unknown }[] }).ops[(out as { ops: unknown[] }).ops.length - 1]!.changes;
    twinShadow("marker.follow", { starts: [...starts(doc)], markers: doc.markers.map((m) => ({ id: m.id, clip_id: m.clip_id ?? null, position: m.position })), op }, moves);
  }
  return out;
}

function followMarkersTs(doc: SessionDoc | null, op: Op): Op {
  if (!doc || !doc.markers.some((m) => m.clip_id)) return op;
  const moves = new Map<string, number>();
  clipMoves(op, moves);
  if (moves.size === 0) return op;
  const before = starts(doc);
  const already = new Set<string>();
  movedBy(op, already);
  const changes: MarkerChange[] = [];
  for (const m of doc.markers) {
    if (!m.clip_id || already.has(m.id)) continue;
    const to = moves.get(m.clip_id);
    const from = before.get(m.clip_id);
    if (to === undefined || from === undefined || to === from) continue;
    changes.push({ id: m.id, position: Math.max(0, m.position + (to - from)) });
  }
  if (changes.length === 0) return op;
  const extra: Op = { op: "set_markers", changes };
  return op.op === "batch" ? { op: "batch", ops: [...op.ops, extra] } : { op: "batch", ops: [op, extra] };
}
