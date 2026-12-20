// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the Presets menu tree and the fixture the Rust test reads (shared-fixtures/preset-menu.json,
// from src-tauri/src/preset_menu.rs) in step. Write the file again with
// `UPDATE_FIXTURE=1 npx vitest run src/panels/voice-chain/preset-menu-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import type { ContextItem } from "../../app/ContextMenu.svelte";
import { BUILTIN_PRESETS, type ChainPreset } from "./chain";
import { presetMenu } from "./preset-menu";

const FILE = new URL("../../../shared-fixtures/preset-menu.json", import.meta.url);

/** The tree as plain data, with what each row does named instead of run. */
function describeMenu(items: readonly ContextItem[], last: { v: string }): unknown[] {
  return items.map((it) => {
    if (it.kind === "sep") return { kind: "sep" };
    if (it.kind === "sub") return { kind: "sub", label: it.label, items: describeMenu(it.items, last) };
    if (it.kind !== "item") throw new Error("The Presets menu has no search row.");
    it.run();
    return { kind: "item", label: it.label, hint: it.shortcut ?? null, action: last.v };
  });
}

function build() {
  const last = { v: "" };
  const pick = (n: string) => void (last.v = `pick:${n}`);
  const pack = { save: () => void (last.v = "export"), load: () => void (last.v = "import") };
  const onImport = () => void (last.v = "xml");
  const mine = (name: string, group: string): ChainPreset => ({ name, group, chain: { enabled: true, input_gain_db: 0, output_gain_db: 0, mix: 1, slots: [] } as never });
  const user = [mine("My Chain", "Voice chains"), mine("Another", "Cleanup")];
  const star = [BUILTIN_PRESETS[2]!.name, "No Such Preset", user[0]!.name, BUILTIN_PRESETS[0]!.name];
  const cases = [
    { user: [], builtin: BUILTIN_PRESETS, favorites: [], pack: false, xml: false },
    { user, builtin: BUILTIN_PRESETS, favorites: star, pack: true, xml: true },
    { user: [], builtin: BUILTIN_PRESETS, favorites: [], pack: true, xml: false },
    { user: [], builtin: BUILTIN_PRESETS, favorites: [], pack: false, xml: true },
    { user: [], builtin: BUILTIN_PRESETS.filter((p) => p.group !== "Voice chains"), favorites: [], pack: false, xml: false },
    { user: [], builtin: [], favorites: [], pack: false, xml: false },
  ];
  return cases.map((c) => ({
    user: c.user.map((p) => ({ name: p.name, group: p.group })),
    builtin: c.builtin.map((p) => ({ name: p.name, group: p.group })),
    favorites: c.favorites,
    pack: c.pack,
    xml: c.xml,
    out: describeMenu(presetMenu(c.user, c.builtin, pick, c.xml ? onImport : undefined, c.pack ? pack : undefined, c.favorites), last),
  }));
}

describe("Presets menu shared fixture", () => {
  it("matches what the TypeScript builds", () => {
    const now = JSON.parse(JSON.stringify({ cases: build() }));
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
