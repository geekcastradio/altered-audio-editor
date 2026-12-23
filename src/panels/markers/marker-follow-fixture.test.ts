// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript marker follow rule against the same fixture the Rust test reads
// (shared-fixtures/marker-follow.json, from src-tauri/src/marker_follow.rs).
import { describe, expect, it } from "vitest";
import fx from "../../../shared-fixtures/marker-follow.json";
import { followMarkers } from "./marker-follow";
import type { Op, SessionDoc } from "../../stores/session";

describe("marker follow shared fixture", () => {
  it("moves the same markers by the same amounts", () => {
    for (const c of fx.cases) {
      const doc = { tracks: [{ clips: c.clips.map(([id, start]) => ({ id, start })) }], markers: c.markers } as unknown as SessionDoc;
      const op = c.op as unknown as Op;
      const out = followMarkers(doc, op) as unknown as { ops: { changes: unknown }[] };
      const moves = out === (op as unknown) ? null : out.ops[out.ops.length - 1]!.changes;
      expect(moves).toEqual(c.out);
    }
  });
});
