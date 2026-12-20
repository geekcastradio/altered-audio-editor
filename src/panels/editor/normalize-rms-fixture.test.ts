// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript Normalize and RMS rules against the same fixtures the Rust tests read
// (shared-fixtures/normalize.json and rms.json, from src-tauri/src/normalize.rs and rms_overview.rs).
import { describe, expect, it } from "vitest";
import norm from "../../../shared-fixtures/normalize.json";
import rmsFx from "../../../shared-fixtures/rms.json";
import { levelOf, normalizeLabel, planNormalize, show, type ChannelLevels, type NormalizeKind, type Side } from "./normalize";
import { rmsOver } from "./rms";

describe("Normalize shared fixture", () => {
  it("plans", () => {
    for (const c of norm.plans) expect(planNormalize(c.l as ChannelLevels, c.kind as NormalizeKind, c.target, c.pc)).toEqual(c.out);
  });
  it("levels, shows and labels", () => {
    for (const c of norm.levels) expect(levelOf(c.l as ChannelLevels, c.kind as NormalizeKind, c.side as Side)).toBe(c.out);
    for (const c of norm.shows) expect(show(c.v)).toBe(c.out);
    for (const c of norm.labels) expect(normalizeLabel(c.kind as NormalizeKind, c.t, c.pc)).toBe(c.out);
  });
});

describe("RMS shared fixture", () => {
  it("combines steps", () => {
    for (const s of rmsFx.rms) {
      const o = { channels: s.channels, bucket: s.bucket, data: new Float32Array(s.data) };
      for (const q of s.q) expect(rmsOver(o, q.ch, q.from, q.to)).toBe(q.out);
    }
  });
});
