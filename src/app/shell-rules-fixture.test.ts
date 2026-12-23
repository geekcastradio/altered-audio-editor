// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the TypeScript theme, listening-mute and ASIO name rules and the fixture the Rust
// test reads (shared-fixtures/shell-rules.json, from src-tauri/src/shell_rules.rs) in step.
// Write the file again with `UPDATE_FIXTURE=1 npx vitest run src/app/shell-rules-fixture`.
import { describe, expect, it, vi } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { get } from "svelte/store";
import { asioInputName, inputChannelLabel, rememberAsioInputs } from "./asio-names";
import { effectiveTheme, THEME_CHOICES, type AppTheme } from "./theme";
import { clampBox } from "../panels/voice-chain/effect-window";
import { FRESH_MS, isFresh } from "../panels/properties/focus";

vi.mock("./core", () => ({ setListenMute: vi.fn(async () => undefined), setMonoCheck: vi.fn(async () => undefined) }));
const { listenMute, soloSide } = await import("../stores/mono-check");

const FILE = new URL("../../shared-fixtures/shell-rules.json", import.meta.url);

async function build() {
  const themes = (["light", "system", "dark", "classic"] as AppTheme[]).flatMap((choice) => [true, false].map((light) => ({ choice, light, out: effectiveTheme(choice, light) })));
  const steps = [
    ["solo", "left"], ["solo", "left"], ["solo", "right"], ["solo", "left"], ["toggle", "left"], ["toggle", "right"], ["toggle", "right"],
    ["solo", "right"], ["toggle", "left"], ["solo", "right"], ["solo", "left"], ["toggle", "left"],
  ] as const;
  const listen: unknown[] = [];
  for (const [op, side] of steps) {
    await (op === "solo" ? listenMute.solo(side) : listenMute.toggle(side));
    const m = get(listenMute);
    listen.push({ op, side, out: { ...m }, solo: soloSide(m) });
  }
  rememberAsioInputs("Driver A", ["Mic 1", "Mic 2", ""]);
  rememberAsioInputs("Driver B", []);
  const asio = [["Driver A", 1], ["Driver A", 2], ["Driver A", 3], ["Driver A", 4], ["Driver A", 0], ["Driver B", 1], ["Nobody", 1], ["Driver A", -1]].map(([d, c]) => ({
    driver: d,
    c,
    name: asioInputName(d as string, c as number),
    label: inputChannelLabel(d as string, c as number),
  }));
  const fresh = [null, { section: "stretch", at: 1000 }].flatMap((r) => [-5, 0, 1, 1999, 2000, 2001, 5000].map((dt) => ({ at: r ? r.at : null, now: (r ? r.at : 1000) + dt, out: isFresh(r as never, (r ? r.at : 1000) + dt) })));
  const boxes = [[-10, -10], [0, 0], [50.4, 60.6], [5000, 5000], [900, 700], [1200.5, 10], [10, 5000], [-1, 3000]].flatMap(([x, y]) => [[300, 200, 1280, 720], [2000, 900, 1280, 720], [300, 200, 100, 40], [300, 200, 0, 0]].map(([w, h, vw, vh]) => ({ x, y, w, h, vw, vh, out: clampBox({ x: x!, y: y! }, w!, h!, vw!, vh!) })));
  return JSON.parse(JSON.stringify({ freshMs: FRESH_MS, fresh, boxes, choices: THEME_CHOICES, themes, listen, asioNames: { "Driver A": ["Mic 1", "Mic 2", ""], "Driver B": [] }, asio }));
}

describe("shell rules shared fixture", () => {
  it("matches what the TypeScript does", async () => {
    const now = await build();
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
