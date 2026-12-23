// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript marker attach rules against the same fixture the Rust test reads
// (shared-fixtures/marker-attach.json, from src-tauri/src/marker_attach.rs).
import { describe, expect, it } from "vitest";
import fx from "../../../shared-fixtures/marker-attach.json";
import { attachedClip, attachNewMarkers, clipForMarker } from "./marker-attach";
import type { MarkerDoc, Op, SessionDoc } from "../../stores/session";

// The clips come with their ends already worked out, so the doc gives each clip a stored length
// that makes `clipEnd` land on that end: no media, source 0 to (end - start).
function docOf(clips: { id: string; start: number; end: number }[]): SessionDoc {
  return {
    sample_rate: 1000,
    media: [],
    tracks: [{ id: "t", clips: clips.map((c) => ({ id: c.id, start: c.start, source_in: 0, source_out: c.end - c.start, media_id: "none" })) }],
    markers: [],
  } as unknown as SessionDoc;
}

describe("marker attach shared fixture", () => {
  it("agrees with the Rust rules", () => {
    for (const c of fx.cases) {
      const doc = docOf(c.clips);
      const pref = new Set<string>(c.preferred);
      c.positions.forEach((p, i) => expect(clipForMarker(doc, { position: p } as MarkerDoc, pref)).toBe(c.clipFor[i]));
      c.ids.forEach((id, i) => expect(attachedClip(doc, { clip_id: id } as MarkerDoc)).toBe(c.attached[i]));
      const op = { op: "add_markers", markers: c.marks.map((m, i) => ({ id: "m" + i, position: m.position, clip_id: m.clip_id ?? undefined })) } as unknown as Op;
      for (const [key, on] of [["on", true], ["off", false]] as const) {
        const out = attachNewMarkers(doc, op, on, pref) as unknown as { markers: { clip_id?: string }[] };
        expect(out.markers.map((m) => m.clip_id ?? null)).toEqual(c[key]);
      }
    }
  });
});
