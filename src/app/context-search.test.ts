// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { searchRows } from "./context-search";
import type { ContextItem } from "./ContextMenu.svelte";

const item = (label: string): ContextItem => ({ kind: "item", label, run: () => {} });
const search: ContextItem = { kind: "search", placeholder: "Search", find: (q) => (q === "gain" ? [item("Gain")] : []) };
const labels = (rows: readonly ContextItem[]) => rows.map((r) => (r.kind === "item" ? r.label : r.kind));

describe("menu search", () => {
  it("leaves the menu alone with nothing typed", () => {
    const items = [item("Edit Effect"), { kind: "sep" } as ContextItem, search, item("Favorites")];
    expect(searchRows(items, "  ")).toBe(items);
  });
  it("works when the search row is first", () => {
    expect(labels(searchRows([search, item("Favorites")], "gain"))).toEqual(["search", "Gain"]);
  });
  it("works when rows come before the search row, and keeps them", () => {
    const items = [item("Edit Effect"), item("Remove Effect"), { kind: "sep" } as ContextItem, search, item("Favorites")];
    expect(labels(searchRows(items, "gain"))).toEqual(["Edit Effect", "Remove Effect", "sep", "search", "Gain"]);
  });
  it("says so when nothing matches", () => {
    expect(labels(searchRows([item("Edit Effect"), search], "zzz"))).toEqual(["Edit Effect", "search", "No matches"]);
  });
  it("does nothing for a menu with no search row", () => {
    const items = [item("A"), item("B")];
    expect(searchRows(items, "a")).toBe(items);
  });
});
