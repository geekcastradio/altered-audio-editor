// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// The TypeScript overlap rule and the double-click reset rule must agree with
// shared-fixtures/clip-overlap.json and clip-gain.json, the same files the Rust
// tests read (src-tauri/tests/clip_overlap_fixture.rs, clip_gain_fixture.rs).

import { describe, expect, it } from "vitest";
import gain from "../../shared-fixtures/clip-gain.json";
import overlap from "../../shared-fixtures/clip-overlap.json";
import { resetHandle } from "../panels/editor/clip-gain";
import { overlapSpans } from "../panels/editor/clip-overlap";
import type { ClipDoc, MediaRefDoc } from "../stores/session";

const media = new Map<string, MediaRefDoc>([["m", { id: "m", path: "a.wav", sample_rate: 48_000, channels: 1, length: 1_000_000 } as MediaRefDoc]]);

describe("shared clip overlap fixture", () => {
  it.each(overlap.overlap)("overlapSpans: $name", (c) => {
    const clips = c.clips.map(
      (k) =>
        ({
          id: k.id, name: k.id, media_id: "m", start: k.start, source_in: 0, source_out: k.length, gain_db: 0, muted: false, locked: false, color: null,
          fade_in: { length: k.fade_in, shape: "linear", curve: 0 }, fade_out: { length: k.fade_out, shape: "linear", curve: 0 },
        }) as ClipDoc,
    );
    expect(Object.fromEntries(overlapSpans(clips, media, 48_000))).toEqual(c.want);
  });

  it.each(gain.handleAtRest)("resetHandle at rest: $handle $gain_db $fade_length $fade_curve", (c) => {
    const fade = { length: c.fade_length, shape: "linear", curve: c.fade_curve };
    const clip = { id: "c", gain_db: c.gain_db, fade_in: fade, fade_out: fade } as unknown as ClipDoc;
    expect(resetHandle(clip, c.handle as "gain" | "fade-in" | "fade-out") === null).toBe(c.want);
  });
});
