// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import fixture from "../../../shared-fixtures/time-entry.json";
import { parseTime, type TimeFormat } from "./time-entry";

describe("parseTime", () => {
  it("matches the shared fixture", () => {
    for (const c of fixture.cases) {
      expect(parseTime(c.text, fixture.rate, c.format as TimeFormat, fixture.fps), JSON.stringify(c.text)).toBe(c.want);
    }
  });
  it("refuses a bad sample rate", () => {
    expect(parseTime("5", 0, "time", 30)).toBeNull();
  });
});
