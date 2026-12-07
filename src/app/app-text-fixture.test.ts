// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript small text rules against the same fixture the Rust test reads
// (shared-fixtures/app-text.json, from src-tauri/src/app_text.rs).
import { describe, expect, it } from "vitest";
import fx from "../../shared-fixtures/app-text.json";
import { offerSaveAll } from "./close-prompt";
import { effectHelp } from "../panels/voice-chain/effect-help";
import { parseChanges } from "./update";
import { detectPlatform, fileManagerName, pathsIgnoreCase, revealLabel, type Platform } from "../lib/platform";
import { themeFromText, themeToText } from "./settings/theme-file";
import { ampSummary } from "../panels/voice-chain/amp";
import type { AppColors } from "../stores/settings";

describe("small text rules shared fixture", () => {
  it("close question and effect help", () => {
    for (const c of fx.save) expect(offerSaveAll(c.n)).toBe(c.out);
    for (const c of fx.help) expect(effectHelp(c.e, c.d)).toBe(c.out);
  });
  it("release note changes", () => {
    for (const c of fx.changes) expect(parseChanges(c.md)).toEqual(c.out);
  });
  it("platform names", () => {
    for (const c of fx.plat) expect(detectPlatform(c.ua)).toBe(c.out);
    for (const c of fx.names) {
      const p = c.p as Platform;
      expect(fileManagerName(p)).toBe(c.fm);
      expect(revealLabel(p)).toBe(c.rv);
      expect(pathsIgnoreCase(p)).toBe(c.ic);
    }
  });
  it("theme files", () => {
    for (const c of fx.toText) expect(themeToText(c.base as "dark", c.colors as AppColors)).toBe(c.out);
    for (const c of fx.theme) expect(themeFromText(c.text)).toEqual(c.out);
  });
  it("amp summaries", () => {
    for (const c of fx.amp) expect(ampSummary(c.data)).toEqual(c.out);
  });
});
