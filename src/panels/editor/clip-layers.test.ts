// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import type { ClipDoc, MediaRefDoc } from "../../stores/session";
import fixture from "../../../shared-fixtures/clip-layers.json";
import { hasLayers, layerRows, placeInBands, rowAtY, withStackMove } from "./clip-layers";

const media = new Map<string, MediaRefDoc>([["m", { id: "m", path: "m.wav", sample_rate: 1000, channels: 1, length: 10000 } as unknown as MediaRefDoc]]);
const clip = (id: string, start: number, len: number) => ({ id, name: id, media_id: "m", start, source_in: 0, source_out: len, gain_db: 0, muted: false, locked: false, color: null, fade_in: { length: 0, shape: "linear", curve: 0 }, fade_out: { length: 0, shape: "linear", curve: 0 } }) as unknown as ClipDoc;

describe("layerRows", () => {
  it("puts clips that do not overlap in one band", () => {
    const r = layerRows([clip("a", 0, 100), clip("b", 100, 100), clip("c", 300, 50)], media, 1000);
    expect(r.rows).toBe(1);
    expect([...r.row.values()]).toEqual([0, 0, 0]);
  });
  it("gives an overlapping clip a band of its own", () => {
    const r = layerRows([clip("a", 0, 100), clip("b", 50, 100)], media, 1000);
    expect(r.rows).toBe(2);
    expect(r.row.get("a")).toBe(0);
    expect(r.row.get("b")).toBe(1);
  });
  it("reuses a band once its clip has ended", () => {
    const r = layerRows([clip("a", 0, 100), clip("b", 50, 100), clip("c", 120, 30)], media, 1000);
    expect(r.row.get("c")).toBe(0);
    expect(r.rows).toBe(2);
  });
  it("says whether a track has layers", () => {
    expect(hasLayers([clip("a", 0, 100)], media, 1000)).toBe(false);
    expect(hasLayers([clip("a", 0, 100), clip("b", 10, 100)], media, 1000)).toBe(true);
  });
  it("finds the band under a y position", () => {
    expect(rowAtY(5, 90, 3)).toBe(0);
    expect(rowAtY(45, 90, 3)).toBe(1);
    expect(rowAtY(89, 90, 3)).toBe(2);
    expect(rowAtY(500, 90, 3)).toBe(2);
    expect(rowAtY(5, 90, 1)).toBe(0);
  });
  it("sets the stacking place on a clip's change, or adds one", () => {
    expect(withStackMove([{ id: "a", start: 5 }], "a", 0)).toEqual([{ id: "a", start: 5, layer: 0 }]);
    expect(withStackMove([], "b", 99)).toEqual([{ id: "b", layer: 99 }]);
  });
  it("places clips in bands as the shared fixture says", () => {
    for (const c of fixture.bands) {
      const r = placeInBands(c.clips.map(([id, start, length]) => ({ id: id as string, start: start as number, length: length as number })));
      expect(r.rows, c.name).toBe(c.rows);
      expect(Object.fromEntries(r.row), c.name).toEqual(c.row);
    }
  });
  it("finds the band under a y position as the shared fixture says", () => {
    for (const c of fixture.rowAtY) expect(rowAtY(c.y, c.height, c.rows), JSON.stringify(c)).toBe(c.want);
  });
});
