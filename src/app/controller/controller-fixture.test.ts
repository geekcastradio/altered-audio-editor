// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the TypeScript hardware controller and the fixture the Rust test reads
// (shared-fixtures/controller.json, from src-tauri/src/controller_engine.rs) in step. Write the
// file again with `UPDATE_FIXTURE=1 npx vitest run src/app/controller/controller-fixture`.
import { describe, expect, it, vi } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import type { Op, SessionDoc } from "../../stores/session";

const flags = vi.hoisted(() => ({ exclusive: false }));
vi.mock("../../stores/settings", () => ({ settings: { get current() { return { soloExclusive: flags.exclusive }; } } }));

import { Controller } from "./controller";
import { mackiePreset, type Binding, type Message, type Source } from "./map";
import type { AutoTake } from "../auto-take";

const FILE = new URL("../../../shared-fixtures/controller.json", import.meta.url);

const strip = (id: string, extra: Record<string, unknown> = {}) => ({ id, name: id, volume_db: -6, pan: 0, muted: false, solo: false, record_armed: false, ...extra });
const docs: Record<string, unknown> = {
  nine: {
    sample_rate: 48_000,
    master: { volume_db: -2 },
    tracks: [strip("a", { volume_db: 0, pan: 10 }), strip("h", { hidden: true }), strip("b", { solo: true, muted: true }), strip("c", { record_armed: true }), strip("d"), strip("e"), strip("f"), strip("g")],
    buses: [strip("bus1", { solo: true }), strip("bus2", { volume_db: -20, pan: -50 })],
  },
  small: { sample_rate: 48_000, tracks: [strip("only")], buses: [] },
  none: null,
};

const b = (kind: string, channel: number, number: number, target: Record<string, unknown>, relative = false): Binding => ({ source: { kind, channel, number }, target, ...(relative ? { relative } : {}) }) as unknown as Binding;
const custom: Binding[] = [
  b("cc", 1, 7, { type: "volume", track: 0 }),
  b("cc", 1, 8, { type: "volume", track: 1 }, true),
  b("cc", 1, 9, { type: "pan", track: 0 }),
  b("cc", 1, 10, { type: "pan", track: 2 }, true),
  b("cc", 1, 11, { type: "master" }),
  b("cc", 1, 12, { type: "master" }, true),
  b("note", 1, 1, { type: "mute", track: 8 }),
  b("note", 1, 2, { type: "solo", track: 8 }),
  b("note", 1, 3, { type: "arm", track: 8 }),
  b("note", 1, 4, { type: "action", action: "multitrack.stop" }),
  b("note", 1, 5, { type: "bank", by: 2 }),
  b("note", 1, 6, { type: "bank", by: -100 }),
  b("cc", 1, 7, { type: "pan", track: 3 }),
];

type S = Record<string, unknown> & { op: string };
const msg = (kind: string, channel: number, number: number, value: number): S => ({ op: "msg", m: { port: "dev", kind, channel, number, value } });

const scenarios: { name: string; doc: string; steps: S[] }[] = [
  { name: "faders and touch", doc: "nine", steps: [{ op: "bindings", value: mackiePreset() }, msg("bend", 0, 0, 8000), msg("bend", 0, 0, 9000), { op: "fire", n: 2 }, msg("note", 0, 104, 127), msg("bend", 0, 0, 12000), msg("note", 0, 104, 0), msg("bend", 2, 0, 16383), { op: "flags", take: true }, msg("bend", 1, 0, 100), { op: "fire", n: 3 }, msg("bend", 7, 0, 5)] },
  { name: "knobs buttons and master", doc: "nine", steps: [{ op: "bindings", value: mackiePreset() }, msg("cc", 0, 16, 3), msg("cc", 0, 16, 70), msg("cc", 0, 16, 0), msg("cc", 0, 16, 64), msg("note", 0, 0, 127), msg("note", 0, 0, 0), msg("note", 0, 8, 127), msg("note", 0, 16, 127), msg("note", 0, 17, 127), msg("bend", 8, 0, 9000), msg("note", 0, 93, 127), msg("note", 0, 93, 0), msg("note", 0, 5, 127)] },
  { name: "solo is exclusive", doc: "nine", steps: [{ op: "flags", exclusive: true }, { op: "bindings", value: mackiePreset() }, msg("note", 0, 9, 127), msg("note", 0, 8, 127), msg("note", 0, 10, 127), msg("note", 0, 18, 127)] },
  { name: "custom bindings", doc: "nine", steps: [{ op: "bindings", value: custom }, msg("cc", 1, 7, 100), msg("cc", 1, 8, 2), msg("cc", 1, 9, 64), msg("cc", 1, 10, 66), msg("cc", 1, 11, 127), msg("cc", 1, 12, 5), msg("cc", 1, 12, 100), msg("note", 1, 1, 127), msg("note", 1, 2, 127), msg("note", 1, 3, 127), msg("note", 1, 4, 127), msg("note", 1, 4, 0), msg("note", 1, 5, 127), msg("note", 1, 5, 127), msg("note", 1, 6, 127), msg("note", 1, 99, 127)] },
  { name: "banks", doc: "nine", steps: [{ op: "flags", feedback: true }, { op: "bindings", value: mackiePreset() }, msg("note", 0, 47, 127), msg("note", 0, 49, 127), msg("note", 0, 48, 127), msg("note", 0, 46, 127), msg("note", 0, 47, 127), msg("note", 0, 47, 127), msg("note", 0, 46, 127)] },
  { name: "feedback", doc: "nine", steps: [{ op: "flags", feedback: true }, { op: "bindings", value: mackiePreset() }, { op: "sync", force: false }, { op: "sync", force: false }, { op: "sync", force: true }, msg("note", 0, 104, 127), { op: "sync", force: false }, msg("note", 0, 104, 0), msg("bend", 1, 0, 5000), { op: "fire", n: 1 }, { op: "flags", feedback: false }, { op: "sync", force: true }, { op: "flags", feedback: true, canSend: false }, { op: "sync", force: true }, { op: "flags", canSend: true, ports: [] }, { op: "sync", force: true }, { op: "flags", ports: ["dev", "dev2"] }, { op: "sync", force: true }, { op: "doc", name: "small" }, { op: "sync", force: false }, { op: "doc", name: "none" }, { op: "sync", force: true }] },
  { name: "learning", doc: "nine", steps: [{ op: "bindings", value: mackiePreset() }, { op: "learn" }, msg("note", 0, 5, 0), msg("note", 0, 5, 127), msg("note", 0, 5, 127), { op: "learn" }, { op: "learn" }, { op: "cancel", n: 0 }, msg("bend", 3, 0, 1), msg("bend", 3, 0, 2), { op: "learn" }, { op: "cancel", n: 2 }, msg("cc", 0, 16, 5)] },
  { name: "no session and missing strips", doc: "none", steps: [{ op: "bindings", value: mackiePreset() }, msg("bend", 0, 0, 9000), msg("note", 0, 104, 127), msg("note", 0, 16, 127), msg("bend", 8, 0, 9000), msg("cc", 0, 16, 5), { op: "doc", name: "small" }, msg("bend", 1, 0, 9000), msg("note", 0, 17, 127), msg("cc", 0, 17, 5), msg("note", 0, 104, 127), msg("note", 0, 105, 127)] },
];

async function run() {
  const out: unknown[] = [];
  for (const sc of scenarios) {
    flags.exclusive = false;
    let doc = docs[sc.doc] as SessionDoc | null;
    const f = { feedback: false, take: false, canSend: true, ports: ["dev"] };
    const calls: unknown[][] = [];
    const timers: (() => void)[] = [];
    const stops: (() => void)[] = [];
    const autoTake = { control: (owner: string, target: unknown, phase: string, value: number) => (calls.push(["auto", owner, target, phase, value]), f.take) } as unknown as AutoTake;
    const c = new Controller({
      doc: () => doc,
      edit: async (label: string, op: Op) => void calls.push(["edit", label, op]),
      autoTake,
      runAction: (id: string) => void calls.push(["action", id]),
      onBank: (n: number) => void calls.push(["bank", n]),
      ...(f.canSend ? {} : {}),
      send: (port: string, messages: number[][]) => void calls.push(["send", port, messages]),
      feedback: () => f.feedback,
      ports: () => f.ports,
      setTimer: (fn: () => void, ms: number) => {
        timers.push(fn);
        calls.push(["setTimer", ms, timers.length]);
        return timers.length;
      },
      clearTimer: (h: unknown) => void calls.push(["clearTimer", h]),
    });
    // `canSend` false needs a controller with no `send`: rebuild the dependency object on demand.
    const withSend = (can: boolean) => ((c as unknown as { deps: Record<string, unknown> }).deps.send = can ? (port: string, messages: number[][]) => void calls.push(["send", port, messages]) : undefined);
    const results: unknown[] = [];
    for (const s of sc.steps) {
      calls.length = 0;
      let res: unknown = null;
      if (s.op === "bindings") c.setBindings(s.value as Binding[]);
      else if (s.op === "msg") res = c.handle(s.m as Message);
      else if (s.op === "fire") timers[(s.n as number) - 1]?.();
      else if (s.op === "sync") c.sync(s.force as boolean);
      else if (s.op === "doc") doc = docs[s.name as string] as SessionDoc | null;
      else if (s.op === "flags") {
        if (s.feedback !== undefined) f.feedback = s.feedback as boolean;
        if (s.take !== undefined) f.take = s.take as boolean;
        if (s.exclusive !== undefined) flags.exclusive = s.exclusive as boolean;
        if (s.ports !== undefined) f.ports = s.ports as string[];
        if (s.canSend !== undefined) withSend(s.canSend as boolean);
      } else if (s.op === "learn") stops.push(c.learn((src: Source) => void calls.push(["learned", src])));
      else if (s.op === "cancel") stops[s.n as number]?.();
      results.push({ res, bank: c.bank, last: c.lastMessage, calls: JSON.parse(JSON.stringify(calls)) });
    }
    out.push({ name: sc.name, doc: sc.doc, steps: sc.steps, results });
  }
  return out;
}

describe("controller shared fixture", () => {
  it("matches what the TypeScript does", async () => {
    const now = JSON.parse(JSON.stringify({ docs, scenarios: await run() }));
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
