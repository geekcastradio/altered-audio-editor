// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import fixture from "../../shared-fixtures/small-rules.json";
import { levelsOrientation, type LevelsOrientation } from "../panels/levels/orientation";
import { meterPos, meterTicks, rangeLabel } from "../panels/levels/scale";
import { sessionDuration } from "../panels/files/session-row";
import { orderRecent, recentBreakAfter } from "./recent-order";
import { sideBySideTargets, tracksWithRoom } from "./place-track";
import { backupSize, restoreWarning } from "./session-backups";

// The Rust copy in src-tauri/src/small_rules.rs is tested against the same file.
describe("small rules shared fixture", () => {
  it("meter scales", () => {
    for (const c of fixture.meter) {
      expect(meterTicks(c.range)).toEqual(c.ticks);
      expect(meterPos(c.db, c.range)).toBe(c.pos);
      expect(rangeLabel(c.range)).toBe(c.label);
    }
  });
  it("meter direction", () => {
    for (const c of fixture.orient) expect(levelsOrientation(c.w, c.h, c.prev as LevelsOrientation)).toBe(c.out);
  });
  it("Open Recent order", () => {
    for (const c of fixture.recent) {
      const o = orderRecent(c.paths);
      expect(o).toEqual(c.ordered);
      expect(recentBreakAfter(o)).toBe(c.brk);
    }
  });
  it("text", () => {
    for (const c of fixture.secs) expect(sessionDuration(c.s)).toBe(c.text);
    for (const c of fixture.sizes) expect(backupSize(c.b)).toBe(c.text);
    for (const c of fixture.warns) expect(restoreWarning(c.name, c.unsaved)).toBe(c.text);
  });
  it("where imported audio lands", () => {
    expect(fixture.place.length).toBeGreaterThan(100);
    for (const c of fixture.place) {
      expect(tracksWithRoom(c.doc as never, c.start, c.length)).toEqual(c.room);
      expect(sideBySideTargets(c.doc as never, c.first, c.start, c.lengths)).toEqual(c.side);
    }
  });
});
