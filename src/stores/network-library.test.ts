// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import type { Library, LibraryItem } from "../app/core";
import { networkUpdateCounts, networkUpdateNotice, networkUpdates, pullChoices, pullItems } from "./network-library";

function item(id: string, origin?: LibraryItem["origin"]): LibraryItem {
  return {
    id,
    name: id,
    kind: "audio",
    file: `${id}.wav`,
    copied: true,
    original_path: null,
    sample_rate: 48000,
    channels: 2,
    length: 1,
    tags: [],
    notes: "",
    color: null,
    added: "2026-12-15T00:00:00Z",
    ...(origin ? { origin } : {}),
  };
}

function lib(id: string, items: LibraryItem[]): Library {
  return { format: "altaudio.library", schema_version: 1, id, name: id, scope: "show", created: "2026-12-15T00:00:00Z", items, collections: [] };
}

const o = (item: string, version: number, hash: string, library = "net") => ({ library, item, version, hash });

describe("networkUpdates", () => {
  const net = lib("net", [item("n1", o("n1", 2, "bb")), item("n2", o("n2", 1, "cc")), item("n3", o("n3", 1, "dd"))]);

  it("finds copies whose original has a newer version or different audio", () => {
    const mine = lib("show", [item("a", o("n1", 1, "aa")), item("b", o("n2", 1, "cc")), item("c", o("n3", 1, "xx"))]);
    expect(networkUpdates(mine, net).map((u) => u.item.id)).toEqual(["a", "c"]);
    expect(networkUpdates(mine, net)[0]!.latest.id).toBe("n1");
  });

  it("ignores items with no origin, from another network library, or gone from the shared folder", () => {
    const mine = lib("show", [item("plain"), item("other", o("n1", 1, "aa", "elsewhere")), item("gone", o("missing", 1, "aa"))]);
    expect(networkUpdates(mine, net)).toEqual([]);
  });

  it("counts per library and words one notice, or none", () => {
    const a = lib("A", [item("a", o("n1", 1, "aa")), item("b", o("n3", 1, "xx"))]);
    const b = lib("B", [item("c", o("n2", 1, "cc"))]);
    const counts = networkUpdateCounts([a, b], net);
    expect(counts).toEqual([{ name: "A", count: 2 }]);
    expect(networkUpdateNotice(counts)).toMatch(/^2 items in A have a newer version/);
    expect(networkUpdateNotice(networkUpdateCounts([b], net))).toBeNull();
  });
});

describe("pullChoices and pullItems", () => {
  const net: Library = {
    ...lib("net", [item("n1", o("n1", 2, "bb")), item("n2", o("n2", 1, "cc")), item("n3", o("n3", 1, "dd"))]),
    collections: [
      { id: "bump", name: "Bumpers", items: ["n1", "n2"] },
      { id: "promo", name: "Promos", items: ["n2", "n3"] },
      { id: "empty", name: "Empty", items: [] },
    ],
  };

  it("counts only items the library has no copy of, whatever version the copy is", () => {
    const mine = lib("show", [item("a", o("n1", 1, "aa"))]);
    const c = pullChoices(mine, net);
    expect(c.map((x) => [x.collection.id, x.total, x.fresh.map((i) => i.id)])).toEqual([
      ["bump", 2, ["n2"]],
      ["promo", 2, ["n2", "n3"]],
      ["empty", 0, []],
    ]);
  });

  it("ignores copies that came from another network library", () => {
    const mine = lib("show", [item("a", o("n1", 1, "aa", "other"))]);
    expect(pullChoices(mine, net)[0]!.fresh.map((i) => i.id)).toEqual(["n1", "n2"]);
  });

  it("copies each ticked item once even when it sits in two bins", () => {
    const c = pullChoices(lib("show", []), net);
    expect(pullItems(c, new Set(["bump", "promo"])).map((i) => i.id)).toEqual(["n1", "n2", "n3"]);
    expect(pullItems(c, new Set())).toEqual([]);
  });
});
