// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { attachNewMarkers } from "./marker-attach";
import type { MarkerDoc, Op, SessionDoc } from "../../stores/session";

const doc = {
  sample_rate: 1000,
  media: [],
  tracks: [{ id: "t", clips: [{ id: "a", start: 1000, source_in: 0, source_out: 2000, media_id: "x" }] }],
  markers: [],
} as unknown as SessionDoc;

const over = { id: "m1", position: 1500 } as unknown as MarkerDoc;
const off = { id: "m2", position: 9000 } as unknown as MarkerDoc;

describe("attachNewMarkers", () => {
  it("leaves the op alone when the setting is off", () => {
    const op: Op = { op: "add_markers", markers: [over] };
    expect(attachNewMarkers(doc, op, false)).toBe(op);
  });
  it("attaches a marker placed over a clip and skips one placed over none", () => {
    const op: Op = { op: "add_markers", markers: [over, off] };
    const out = attachNewMarkers(doc, op, true);
    expect(out).toEqual({ op: "add_markers", markers: [{ ...over, clip_id: "a" }, off] });
  });
  it("keeps a marker that already has a clip, and looks inside batches", () => {
    const kept = { ...over, clip_id: "z" } as MarkerDoc;
    const op: Op = { op: "batch", ops: [{ op: "add_markers", markers: [kept] }] };
    expect(attachNewMarkers(doc, op, true)).toBe(op);
  });
});
