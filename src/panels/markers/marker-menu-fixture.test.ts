// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the marker menu and the fixture the Rust test reads (shared-fixtures/marker-menu.json,
// from src-tauri/src/marker_menu.rs) in step. Write the file again with
// `UPDATE_FIXTURE=1 npx vitest run src/panels/markers/marker-menu-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import type { ContextItem } from "../../app/ContextMenu.svelte";
import type { MarkerChange, MarkerDoc } from "../../stores/session";
import { markerMenuItems, type MarkerMenuDeps } from "./marker-menu";

const FILE = new URL("../../../shared-fixtures/marker-menu.json", import.meta.url);

type Spec = { rate: number; selection: { start: number; end: number } | null | undefined; playlist: string[] | undefined; showInPanel: boolean; hasPlaylist: boolean; clip: { id: string | null; attached: boolean } | undefined };

function describeMenu(items: readonly ContextItem[], last: { v: unknown }): unknown[] {
  return items.map((it) => {
    if (it.kind === "sep") return { kind: "sep" };
    if (it.kind === "sub") return { kind: "sub", label: it.label, items: describeMenu(it.items, last) };
    if (it.kind !== "item") throw new Error("The marker menu has no search row.");
    last.v = null;
    it.run();
    return { kind: "item", label: it.label, disabled: !!it.disabled, reason: it.reason ?? null, checked: it.checked ?? null, action: last.v };
  });
}

function build() {
  const markers = [
    { id: "p1", kind: "cue", position: 48_000, duration: 0, contracted_duration: null },
    { id: "r1", kind: "chapter", position: 96_000, duration: 24_000, contracted_duration: null },
    { id: "ad", kind: "ad_slot", position: 10_000, duration: 0, contracted_duration: 1_440_000 },
    { id: "ad2", kind: "ad_slot", position: 10_000, duration: 5000, contracted_duration: null },
    { id: "cd", kind: "cd_track", position: 0, duration: 0, contracted_duration: 5 },
  ];
  const specs: Spec[] = [
    { rate: 48_000, selection: null, playlist: undefined, showInPanel: false, hasPlaylist: true, clip: undefined },
    { rate: 48_000, selection: { start: 0, end: 200_000 }, playlist: ["r1", "zz"], showInPanel: true, hasPlaylist: true, clip: { id: "c1", attached: false } },
    { rate: 44_100, selection: { start: 0, end: 10 }, playlist: [], showInPanel: true, hasPlaylist: false, clip: { id: null, attached: false } },
    { rate: 48_000, selection: undefined, playlist: ["p1", "ad"], showInPanel: false, hasPlaylist: true, clip: { id: "c9", attached: true } },
  ];
  const cases: unknown[] = [];
  for (const m of markers) {
    for (const s of specs) {
      const last = { v: null as unknown };
      const d: MarkerMenuDeps = {
        rate: s.rate,
        selection: s.selection,
        playlist: s.playlist,
        ...(s.showInPanel ? { showInPanel: () => void (last.v = "show") } : {}),
        goTo: () => void (last.v = "goto"),
        rename: () => void (last.v = "rename"),
        change: (label: string, _m: MarkerDoc, change: Omit<MarkerChange, "id">) => void (last.v = { label, change }),
        ...(s.hasPlaylist ? { setPlaylist: (ids: string[]) => void (last.v = { playlist: ids }) } : {}),
        remove: () => void (last.v = "delete"),
        ...(s.clip ? { clip: s.clip } : {}),
      };
      cases.push({ marker: m, deps: s, out: describeMenu(markerMenuItems(m as unknown as MarkerDoc, d), last) });
    }
  }
  return cases;
}

describe("marker menu shared fixture", () => {
  it("matches what the TypeScript builds", () => {
    const now = JSON.parse(JSON.stringify({ cases: build() }));
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
