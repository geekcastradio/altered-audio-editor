// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript scrubber and stretch settings against the same fixtures the Rust tests
// read (shared-fixtures/scrubber.json and stretch-settings.json, from src-tauri/src/scrubber.rs
// and stretch_settings.rs).
import { describe, expect, it } from "vitest";
import scrub from "../../../shared-fixtures/scrubber.json";
import stretch from "../../../shared-fixtures/stretch-settings.json";
import { Scrubber } from "./scrubber";
import { settingsOf, varispeedSemitones } from "../properties/clip-props";
import type { ClipDoc } from "../../stores/session";

describe("scrubber shared fixture", () => {
  it("plays, waits and stops the same way", async () => {
    for (const sc of scrub.scenarios) {
      let t = 0;
      const log: unknown[][] = [];
      const tr = {
        current: { playing: sc.playing },
        play: async (p?: number) => void log.push(["play", p]),
        pause: async () => void log.push(["pause"]),
        seek: async (p: number) => void log.push(["seek", p]),
      };
      const s = new Scrubber(tr, sc.enabled, () => t, sc.gap ?? undefined);
      expect(s.active).toBe(sc.active);
      for (const [i, st] of (sc.steps as { now: number; move?: number; end?: number }[]).entries()) {
        log.length = 0;
        t = st.now;
        if (st.move !== undefined) s.move(st.move);
        else await s.end(st.end ?? 0);
        expect(log.map((x) => [...x])).toEqual(sc.out[i]);
      }
    }
  });
});

describe("stretch settings shared fixture", () => {
  it("reads the settings a clip has", () => {
    for (const c of stretch.settings) expect(settingsOf({ looped: c.looped ? {} : undefined, stretch: c.stretch } as unknown as ClipDoc)).toEqual(c.out);
  });
  it("varispeed semitones", () => {
    for (const c of stretch.vs) expect(Math.abs(varispeedSemitones(c.r) - c.out)).toBeLessThan(1e-12);
  });
});
