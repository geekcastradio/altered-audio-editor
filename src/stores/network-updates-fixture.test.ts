// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript Network Library update rules against the same fixture the Rust test
// reads (shared-fixtures/network-updates.json, from src-tauri/src/network_updates.rs).
import { describe, expect, it } from "vitest";
import fx from "../../shared-fixtures/network-updates.json";
import { networkUpdateCounts, networkUpdateNotice, networkUpdates } from "./network-library";
import type { Library } from "../app/core";

const lib = (v: unknown) => v as Library;

describe("Network Library updates shared fixture", () => {
  it("finds changed copies", () => {
    for (const c of fx.updates) {
      const got = networkUpdates(lib(c.lib), lib(fx.net)).map((u) => ({ item: u.item.id, latest: u.latest.id }));
      expect(got).toEqual(c.out);
    }
  });
  it("counts per library", () => {
    for (const c of fx.countSets) expect(networkUpdateCounts(c.libs.map(lib), lib(fx.net))).toEqual(c.out);
  });
  it("words the notice", () => {
    for (const c of fx.notices) expect(networkUpdateNotice(c.counts)).toBe(c.out);
  });
});
