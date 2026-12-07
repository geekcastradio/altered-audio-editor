// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import fixture from "../../shared-fixtures/window-bounds.json";
import { onAScreen, planRestore, sanitizeBounds } from "./window-bounds";

const main = { x: 0, y: 0, width: 1920, height: 1080 };
const right = { x: 1920, y: 0, width: 1920, height: 1080 };
const good = { x: 100, y: 80, width: 1400, height: 900, maximized: false };

describe("window bounds", () => {
  it("reads a good value and rounds it", () => {
    expect(sanitizeBounds({ x: 100.4, y: 80, width: 1400, height: 900.2, maximized: true })).toEqual({ ...good, maximized: true });
  });

  it("drops anything that is not a whole, sensible window", () => {
    for (const bad of [null, "x", 4, [], {}, { ...good, x: "1" }, { ...good, width: 300 }, { ...good, height: 100 }, { ...good, width: 99999 }, { ...good, y: NaN }, { ...good, x: 1e9 }]) {
      expect(sanitizeBounds(bad)).toBeNull();
    }
  });

  it("treats only a true maximized flag as maximized", () => {
    expect(sanitizeBounds({ ...good, maximized: "yes" })?.maximized).toBe(false);
  });

  it("keeps a position that is on a connected screen", () => {
    expect(onAScreen(good, [main])).toBe(true);
    expect(onAScreen({ ...good, x: 2200 }, [main, right])).toBe(true);
  });

  it("drops a position when its screen is gone", () => {
    expect(onAScreen({ ...good, x: 2200 }, [main])).toBe(false);
    expect(onAScreen({ ...good, y: 1500 }, [main])).toBe(false);
    expect(onAScreen({ ...good, x: 1900, width: 1100 }, [main])).toBe(false);
  });

  it("plans a restore, with or without the position", () => {
    expect(planRestore(null, [main])).toBeNull();
    expect(planRestore(good, [main])).toEqual({ size: [1400, 900], position: [100, 80], maximized: false });
    expect(planRestore({ ...good, x: 2200, maximized: true }, [main])).toEqual({ size: [1400, 900], position: null, maximized: true });
  });
});

describe("window bounds shared fixture", () => {
  it("gives the answers the Rust copy is tested against", () => {
    expect(fixture.cases.length).toBeGreaterThan(100);
    for (const c of fixture.cases) {
      const b = sanitizeBounds(c.raw);
      // JSON has no negative zero, so compare what the file can hold.
      expect(JSON.parse(JSON.stringify(b))).toEqual(c.bounds);
      expect(b ? onAScreen(b, c.screens) : null).toEqual(c.onScreen);
      expect(JSON.parse(JSON.stringify(planRestore(b, c.screens)))).toEqual(c.plan);
    }
  });
});
