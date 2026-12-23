// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript settings search against the same fixture the Rust test reads
// (shared-fixtures/settings-search.json, from src-tauri/src/settings_search.rs).
import { describe, expect, it } from "vitest";
import fx from "../../../shared-fixtures/settings-search.json";
import { searchSettings, snippetAround, words, type PageText } from "./search";

const index = fx.index as unknown as PageText[];

describe("settings search shared fixture", () => {
  it("splits and searches the same way", () => {
    for (const c of fx.search) {
      expect(words(c.q)).toEqual(c.words);
      expect(searchSettings(index, c.q)).toEqual(c.out);
    }
  });
  it("cuts the same snippets", () => {
    for (const c of fx.snips) {
      const text = index.find((p) => p.page === c.page)!.text;
      expect(snippetAround(text, c.ws)).toBe(c.out);
    }
  });
});
