// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { beforeEach, describe, expect, it, vi } from "vitest";
import { notifyThemeChanged } from "../../app/theme";
import { clearThemeVars, themeVar } from "./css-cache";

beforeEach(() => clearThemeVars());

describe("themeVar", () => {
  it("asks the page once for a moment, then answers from memory", () => {
    const read = vi.fn((n: string) => `v:${n}`);
    expect(themeVar("--wave", read, 0)).toBe("v:--wave");
    expect(themeVar("--wave", read, 500)).toBe("v:--wave");
    expect(read).toHaveBeenCalledTimes(1);
  });

  it("asks again after a second", () => {
    const read = vi.fn(() => "x");
    themeVar("--wave", read, 0);
    themeVar("--wave", read, 1500);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("asks again when the theme changes", () => {
    const read = vi.fn(() => "x");
    themeVar("--wave", read, 0);
    notifyThemeChanged();
    themeVar("--wave", read, 10);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("keeps each variable apart", () => {
    const read = vi.fn((n: string) => n);
    expect(themeVar("--a", read, 0)).toBe("--a");
    expect(themeVar("--b", read, 0)).toBe("--b");
  });
});
