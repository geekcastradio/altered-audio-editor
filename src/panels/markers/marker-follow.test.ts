// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { followMarkers } from "./marker-follow";
import type { Op, SessionDoc } from "../../stores/session";

const doc = {
  sample_rate: 48000,
  tracks: [{ id: "t", clips: [{ id: "a", start: 1000 }, { id: "b", start: 5000 }] }],
  markers: [
    { id: "m1", position: 1200, clip_id: "a" },
    { id: "m2", position: 5100, clip_id: "b" },
    { id: "m3", position: 1300 },
    { id: "m4", position: 900, clip_id: "gone" },
  ],
} as unknown as SessionDoc;

describe("followMarkers", () => {
  it("moves an attached marker by the clip's shift, in the same step", () => {
    const op: Op = { op: "set_clips", changes: [{ id: "a", start: 3000 }] };
    expect(followMarkers(doc, op)).toEqual({
      op: "batch",
      ops: [op, { op: "set_markers", changes: [{ id: "m1", position: 3200 }] }],
    });
  });
  it("leaves unattached markers and unrelated edits alone", () => {
    const other: Op = { op: "set_clips", changes: [{ id: "a", gain_db: 3 }] };
    expect(followMarkers(doc, other)).toBe(other);
    const none: Op = { op: "remove_markers", ids: ["m3"] };
    expect(followMarkers(doc, none)).toBe(none);
  });
  it("finds moves inside a batch and never moves a marker twice", () => {
    const op: Op = {
      op: "batch",
      ops: [
        { op: "set_clips", changes: [{ id: "a", start: 0 }, { id: "b", start: 6000 }] },
        { op: "set_markers", changes: [{ id: "m2", position: 7000 }] },
      ],
    };
    const r = followMarkers(doc, op);
    expect(r).toEqual({ op: "batch", ops: [...(op as { ops: Op[] }).ops, { op: "set_markers", changes: [{ id: "m1", position: 200 }] }] });
  });
  it("keeps a marker from going before the start", () => {
    const op: Op = { op: "set_clips", changes: [{ id: "a", start: 0 }, { id: "b", start: 0 }] };
    const r = followMarkers({ ...doc, markers: [{ id: "m1", position: 50, clip_id: "a" }] } as unknown as SessionDoc, op);
    expect((r as { ops: Op[] }).ops[1]).toEqual({ op: "set_markers", changes: [{ id: "m1", position: 0 }] });
  });
});
