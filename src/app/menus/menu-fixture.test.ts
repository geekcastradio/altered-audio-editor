// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps `shared-fixtures/menus.json` equal to the menus in `model.ts`, which the Rust menu
// model (src-tauri/src/menu_model.rs) reads. A change to the menus fails this test until the
// file is written again with `UPDATE_FIXTURE=1 npx vitest run src/app/menus/menu-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { commandList, MENUS, MENUS_WITH_SETTINGS, menuActionIds } from "./model";

const FILE = new URL("../../../shared-fixtures/menus.json", import.meta.url);

const now = () => JSON.parse(JSON.stringify({ menus: MENUS, menusWithSettings: MENUS_WITH_SETTINGS, actionIds: menuActionIds(MENUS), commands: commandList(MENUS) }));

describe("menus shared fixture", () => {
  it("matches the menus in model.ts", () => {
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now()));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now());
  });
});
