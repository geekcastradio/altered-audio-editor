// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { NATIVE_UI_KEY, nativeUiOn } from "./experimental";

describe("the experimental native interface switch", () => {
  const prefs = (v: unknown) => ({ raw: (k: string) => (k === NATIVE_UI_KEY ? v : undefined) });
  it("is on until somebody turns it off", () => {
    expect(nativeUiOn(prefs(undefined))).toBe(true);
    expect(nativeUiOn(prefs("true"))).toBe(true);
    expect(nativeUiOn(prefs(1))).toBe(true);
    expect(nativeUiOn(prefs(true))).toBe(true);
    expect(nativeUiOn(prefs(false))).toBe(false);
  });
  it("uses the key the start-up switch reads", () => {
    expect(NATIVE_UI_KEY).toBe("experimental.native-ui");
  });
});
