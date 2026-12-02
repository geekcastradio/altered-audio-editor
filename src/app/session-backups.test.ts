// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { backupLabel, backupSize, restoreWarning } from "./session-backups";

const b = (kind: string, when: string, version: number | null = null) => ({ path: "x", kind, version, when, size: 1 }) as never;

describe("session backups wording", () => {
  it("labels the three kinds", () => {
    expect(backupLabel(b("save", "2026-10-19 09:30:00"), "en-US")).toBe("Saved Oct 19, 2026, 9:30 AM");
    expect(backupLabel(b("upgrade", "2026-10-19 09:30:00", 1), "en-US")).toBe("Before the upgrade from version 1, Oct 19, 2026, 9:30 AM");
    expect(backupLabel(b("restore", "2026-10-19 21:05:00"), "en-US")).toBe("Replaced by an earlier restore, Oct 19, 2026, 9:05 PM");
  });
  it("shows an odd stamp as it is", () => {
    expect(backupLabel(b("save", "soon"))).toBe("Saved soon");
  });
  it("sizes", () => {
    expect(backupSize(10)).toBe("1 KB");
    expect(backupSize(2048)).toBe("2 KB");
    expect(backupSize(5.5 * 1024 * 1024)).toBe("5.5 MB");
  });
  it("warns about unsaved changes only when there are some", () => {
    expect(restoreWarning("Show", false)).not.toMatch(/not saved/);
    expect(restoreWarning("Show", true)).toMatch(/not saved .* will be lost/);
  });
});
