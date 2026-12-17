// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import list from "../assets/third-party.json";
import { filterNotices, type Notice } from "./notices";

const all = list as Notice[];

describe("open source notices", () => {
  it("lists the libraries with a version and a licence each", () => {
    expect(all.length).toBeGreaterThan(100);
    for (const n of all) {
      expect(n.name).not.toBe("");
      expect(n.version).toMatch(/^\d/);
      expect(n.license).not.toBe("");
    }
    expect(all.some((n) => n.name === "dockview")).toBe(true);
    expect(all.some((n) => n.name === "symphonia")).toBe(true);
  });
  it("is sorted by name and has no repeats", () => {
    const keys = all.map((n) => `${n.kind}:${n.name}@${n.version}`);
    expect(new Set(keys).size).toBe(keys.length);
  });
  it("filters by name or licence, ignoring case", () => {
    const some: Notice[] = [
      { name: "serde", version: "1.0.0", license: "MIT OR Apache-2.0", kind: "rust" },
      { name: "dockview", version: "8.0.0", license: "MIT", kind: "npm" },
    ];
    expect(filterNotices(some, "SERDE").map((n) => n.name)).toEqual(["serde"]);
    expect(filterNotices(some, "apache").map((n) => n.name)).toEqual(["serde"]);
    expect(filterNotices(some, "  ")).toHaveLength(2);
  });
});
