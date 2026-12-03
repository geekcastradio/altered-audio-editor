// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import fixture from "../../../shared-fixtures/preset-picker.json";
import { columnsFor, filterGroups, flatNames, keepHighlight, moveHighlight, type PickerGroup } from "./preset-picker";

const groups: PickerGroup[] = [
  { label: "Built in", names: ["Clicks, Light", "Clicks, Medium", "Vinyl Crackle, Light", "Vinyl Crackle, Heavy"] },
  { label: "Yours", names: ["My Vinyl Fix"] },
];

describe("preset picker search", () => {
  it("keeps everything for an empty search and drops empty groups", () => {
    expect(filterGroups(groups, "  ")).toEqual(groups);
    expect(filterGroups([{ label: "None", names: [] }, ...groups], "")).toEqual(groups);
  });
  it("matches every word, in any order, ignoring case", () => {
    expect(flatNames(filterGroups(groups, "vinyl"))).toEqual(["Vinyl Crackle, Light", "Vinyl Crackle, Heavy", "My Vinyl Fix"]);
    expect(flatNames(filterGroups(groups, "HEAVY vinyl"))).toEqual(["Vinyl Crackle, Heavy"]);
    expect(flatNames(filterGroups(groups, "light, clicks"))).toEqual(["Clicks, Light"]);
  });
  it("leaves out groups with no match and finds nothing for nonsense", () => {
    expect(filterGroups(groups, "my").map((g) => g.label)).toEqual(["Yours"]);
    expect(filterGroups(groups, "zzz")).toEqual([]);
  });
});

describe("preset picker layout and keys", () => {
  it("uses more columns as the list grows", () => {
    expect([0, 1, 8].map(columnsFor)).toEqual([1, 1, 1]);
    expect([9, 18].map(columnsFor)).toEqual([2, 2]);
    expect([19, 60].map(columnsFor)).toEqual([3, 3]);
  });
  it("wraps the highlight at both ends and starts from either end", () => {
    expect(moveHighlight(0, -1, 4)).toBe(3);
    expect(moveHighlight(3, 1, 4)).toBe(0);
    expect(moveHighlight(1, 1, 4)).toBe(2);
    expect(moveHighlight(-1, 1, 4)).toBe(0);
    expect(moveHighlight(-1, -1, 4)).toBe(3);
    expect(moveHighlight(0, 1, 0)).toBe(-1);
  });
  it("keeps the same preset highlighted while the list narrows", () => {
    expect(keepHighlight("B", ["A", "B", "C"])).toBe(1);
    expect(keepHighlight("Z", ["A", "B"])).toBe(0);
    expect(keepHighlight(null, ["A", "B"])).toBe(0);
    expect(keepHighlight("A", [])).toBe(-1);
  });
});

describe("shared preset picker fixture", () => {
  it("matches the Rust copy's cases", () => {
    for (const c of fixture.filter) expect(filterGroups(fixture.groups, c.query), JSON.stringify(c.query)).toEqual(c.want);
    for (const [n, want] of fixture.columns as [number, number][]) expect(columnsFor(n), String(n)).toBe(want);
    for (const [cur, d, n, want] of fixture.move as [number, number, number, number][]) expect(moveHighlight(cur, d, n), `${cur} ${d} ${n}`).toBe(want);
    for (const [prev, names, want] of fixture.keep as [string | null, string[], number][]) expect(keepHighlight(prev, names), String(prev)).toBe(want);
    expect(flatNames(fixture.groups)).toEqual(fixture.groups.flatMap((g) => g.names));
  });
});
