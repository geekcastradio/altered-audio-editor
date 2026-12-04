// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { PAGES } from "./pages";
import { searchSettings, snippetAround, visibleText } from "./search";
import { SETTINGS_INDEX } from "./search-index";

describe("settings search", () => {
  it("reads only what a page shows", () => {
    const t = visibleText(`<label class="row" title="Hover help here"><input type="checkbox" bind:checked={d.app.x} /> Keep older copies {n ? "a" : "b"} when saving</label>`);
    expect(t).toContain("Keep older copies");
    expect(t).toContain("when saving");
    expect(t).toContain("Hover help here");
    expect(t).not.toContain("bind:checked");
    expect(t).not.toContain("d.app");
  });

  it("has text for every page", () => {
    expect(SETTINGS_INDEX.map((p) => p.page)).toEqual([...PAGES]);
    for (const p of SETTINGS_INDEX) expect(p.text.length, `${p.page} has no text`).toBeGreaterThan(20);
  });

  it("finds a setting on its own page", () => {
    const pages = (q: string) => searchSettings(SETTINGS_INDEX, q).map((h) => h.page);
    expect(pages("recovery copy")).toContain("Autosave");
    expect(pages("encodes an MP3 again")).toEqual(["Autosave"]);
    expect(pages("tell me when a new version")).toContain("Privacy");
    expect(pages("wheel")).toContain("General");
  });

  it("needs every word, ignores case, and finds nothing for nonsense", () => {
    expect(searchSettings(SETTINGS_INDEX, "RECOVERY   Copy").map((h) => h.page)).toContain("Autosave");
    expect(searchSettings(SETTINGS_INDEX, "recovery zzzzqqq")).toEqual([]);
    expect(searchSettings(SETTINGS_INDEX, "   ")).toEqual([]);
  });

  it("matches a page by its name", () => {
    expect(searchSettings(SETTINGS_INDEX, "loudness").map((h) => h.page)).toContain("Loudness");
  });

  it("shows a short snippet around the match", () => {
    const s = snippetAround("a ".repeat(60) + "Ask before Save encodes an MP3 again each time " + "b ".repeat(60), ["mp3"]);
    expect(s).toContain("MP3");
    expect(s.startsWith("…")).toBe(true);
    expect(s.length).toBeLessThan(140);
  });
});
