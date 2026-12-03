// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { offerSaveAll } from "./close-prompt";

describe("offerSaveAll", () => {
  it("is off for no file or one file with edits", () => {
    expect(offerSaveAll(0)).toBe(false);
    expect(offerSaveAll(1)).toBe(false);
  });
  it("is on once several files have edits", () => {
    expect(offerSaveAll(2)).toBe(true);
    expect(offerSaveAll(5)).toBe(true);
  });
});
