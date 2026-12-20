// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the TypeScript recording of automation and the fixture the Rust test reads
// (shared-fixtures/auto-take.json, from src-tauri/src/auto_take.rs) in step. Write the file again
// with `UPDATE_FIXTURE=1 npx vitest run src/app/auto-take-fixture`.
import { describe, expect, it, vi } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import type { EffectInfo } from "./core";
import type { Op, SessionDoc } from "../stores/session";
import type { AutoTarget } from "../panels/editor/automation";
import { AutoTake } from "./auto-take";

const FILE = new URL("../../shared-fixtures/auto-take.json", import.meta.url);

const param = (key: string, min: number, max: number, def: number, extra: Record<string, unknown> = {}) => ({ key, name: key, unit: "", min, max, default: def, step: 0.5, log: false, toggle: false, ...extra });
const catalog = [
  { id: "altaudio.dynamics", name: "Dynamics", category: "Dynamics", description: "", params: [param("threshold", -60, 0, -20, { unit: "dB" }), param("freq", 20, 20_000, 1000, { log: true, unit: "Hz" }), param("secret", 0, 1, 0, { hidden: true })] },
] as unknown as EffectInfo[];

const pt = (position: number, value: number) => ({ position, value, curve: "linear" });
const vol = (id: string, points: unknown[], enabled = true) => ({ id, target: { type: "volume" }, enabled, points });
const fx = (id: string, slot: string, p: string, points: unknown[]) => ({ id, target: { type: "effect_param", slot_id: slot, param: p }, enabled: true, points });
const chain = (params: Record<string, number> = {}) => ({ enabled: true, input_gain_db: 0, output_gain_db: 0, mix: 1, slots: [{ id: "s1", effect: "altaudio.dynamics", params, preset: "Custom" }, { id: "s2", effect: "altaudio.dynamics", params: {}, preset: null }] });

const docs: Record<string, unknown> = {
  mixed: {
    sample_rate: 48_000,
    tracks: [
      { id: "t1", name: "Write", volume_db: -6, pan: 10, record_mode: "write", envelopes: [vol("e1", [pt(0, -6), pt(100_000, -6)]), fx("e2", "s1", "threshold", [pt(0, -20), pt(50_000, -10)]), fx("e3", "gone", "threshold", [pt(0, 1)]), vol("e4", [pt(0, 0)], false)], effects: chain({ threshold: -20 }) },
      { id: "t2", name: "Latch", volume_db: 0, pan: 0, record_mode: "latch", envelopes: [], effects: chain() },
      { id: "t3", name: "Plain", volume_db: 0, pan: 0, envelopes: [vol("e5", [pt(0, 0)])] },
    ],
    buses: [{ id: "b1", name: "Touch bus", volume_db: -3, pan: -20, record_mode: "touch", envelopes: [{ id: "e6", target: { type: "pan" }, enabled: true, points: [pt(0, -20), pt(80_000, 40)] }], effects: chain({ freq: 440 }) }],
  },
  empty: { sample_rate: 44_100, tracks: [{ id: "x1", name: "T", volume_db: -1, pan: 0, record_mode: "touch" }], buses: [] },
};

type S = { op: string; pos?: number; owner?: string; target?: AutoTarget; phase?: "grab" | "move" | "release"; value?: number; id?: string };
const T = (type: string, extra: Record<string, unknown> = {}) => ({ type, ...extra }) as unknown as AutoTarget;
const FXT = T("effect_param", { slot_id: "s1", param: "threshold" });
const ctl = (pos: number, owner: string, target: AutoTarget, phase: "grab" | "move" | "release", value: number): S => ({ op: "control", pos, owner, target, phase, value });

const scenarios: { name: string; doc: string; thin: number; steps: S[] }[] = [
  { name: "no take", doc: "mixed", thin: 0, steps: [ctl(0, "t1", T("volume"), "move", -3), { op: "mode", id: "t1" }, { op: "mode", id: "t3" }, { op: "mode", id: "b1" }, { op: "mode", id: "zz" }, { op: "stop", pos: 10 }] },
  { name: "write mode", doc: "mixed", thin: 0, steps: [{ op: "start", pos: 1000 }, ctl(2000, "t1", T("volume"), "move", -4), ctl(3000, "t1", T("volume"), "move", -2), ctl(4000, "t1", FXT, "move", -15), ctl(5000, "t3", T("volume"), "move", 1), ctl(6000, "t1", T("pan"), "move", 33.6), { op: "stop", pos: 90_000 }] },
  { name: "latch mode", doc: "mixed", thin: 0, steps: [{ op: "start", pos: 0 }, ctl(100, "t2", T("volume"), "grab", 0), ctl(200, "t2", T("volume"), "move", -9), ctl(300, "t2", T("volume"), "release", -9), ctl(400, "t2", T("volume"), "move", -12), ctl(500, "t2", FXT, "grab", -20), ctl(600, "t2", FXT, "move", -30), { op: "stop", pos: 70_000 }] },
  { name: "touch mode", doc: "mixed", thin: 0.02, steps: [{ op: "start", pos: 0 }, ctl(10_000, "b1", T("pan"), "move", 5), ctl(10_100, "b1", T("pan"), "move", 6.4), ctl(10_200, "b1", T("pan"), "move", 7), ctl(20_000, "b1", T("pan"), "release", 7), ctl(30_000, "b1", T("pan"), "grab", 7), ctl(30_100, "b1", T("volume"), "grab", -3), ctl(30_200, "b1", T("volume"), "move", -1), ctl(30_300, "b1", T("volume"), "release", -1), ctl(40_000, "b1", T("pan"), "release", 8), { op: "stop", pos: 90_000 }, { op: "stop", pos: 90_001 }] },
  { name: "two owners make a batch", doc: "mixed", thin: 0, steps: [{ op: "start", pos: 0 }, ctl(100, "t2", T("volume"), "move", -9), ctl(200, "b1", T("volume"), "grab", -3), ctl(300, "b1", T("volume"), "move", -6), ctl(400, "t2", T("pan"), "move", 20), { op: "stop", pos: 5000 }] },
  { name: "nothing written", doc: "mixed", thin: 0, steps: [{ op: "start", pos: 0 }, ctl(100, "t2", T("volume"), "release", 0), { op: "stop", pos: 5000 }] },
  { name: "restart", doc: "mixed", thin: 0, steps: [{ op: "start", pos: 0 }, ctl(100, "t1", T("volume"), "move", -2), { op: "start", pos: 2000 }, ctl(2100, "t1", T("volume"), "move", -3), { op: "stop", pos: 3000 }] },
  { name: "owner with no lanes", doc: "empty", thin: 0, steps: [{ op: "start", pos: 500 }, ctl(600, "x1", T("pan"), "grab", 0), ctl(700, "x1", T("pan"), "move", 15.5), ctl(800, "x1", T("pan"), "release", 15.5), ctl(900, "x1", T("volume"), "grab", -1), ctl(1000, "x1", T("volume"), "move", -2), { op: "stop", pos: 2000 }] },
];

async function run() {
  const out: unknown[] = [];
  for (const sc of scenarios) {
    let n = 0;
    vi.stubGlobal("crypto", { randomUUID: () => `lane-${++n}` });
    const doc = docs[sc.doc] as SessionDoc;
    let pos = 0;
    const calls: unknown[][] = [];
    const take = new AutoTake({
      doc: () => doc,
      position: () => pos,
      thin: () => sc.thin,
      applyDirect: async (op: Op) => void calls.push(["direct", op]),
      commit: async (label: string, op: Op) => void calls.push(["commit", label, op]),
      live: (owner: string, target: AutoTarget, value: number | null) => void calls.push(["live", owner, target, value]),
      clearLive: () => void calls.push(["clearLive"]),
      catalog: () => catalog,
    });
    const results: unknown[] = [];
    for (const s of sc.steps) {
      calls.length = 0;
      pos = s.pos ?? pos;
      let res: unknown = null;
      if (s.op === "start") take.start();
      else if (s.op === "control") res = take.control(s.owner!, s.target!, s.phase!, s.value!);
      else if (s.op === "mode") res = take.modeOf(s.id!);
      else await take.stop();
      results.push({ res, active: take.active, calls: JSON.parse(JSON.stringify(calls)) });
    }
    out.push({ name: sc.name, doc: sc.doc, thin: sc.thin, steps: sc.steps, results });
  }
  vi.unstubAllGlobals();
  return out;
}

describe("auto take shared fixture", () => {
  it("matches what the TypeScript does", async () => {
    const now = JSON.parse(JSON.stringify({ docs, catalog, scenarios: await run() }));
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
