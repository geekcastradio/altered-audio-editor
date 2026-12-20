// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the TypeScript edit stack (with compound commands and failing commands) and the fixture
// the Rust test reads (shared-fixtures/undo-stack.json, from src-tauri/src/undo_stack.rs) in
// step. Write the file again with `UPDATE_FIXTURE=1 npx vitest run src/commands/undo-stack-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { CompoundCommand, UndoStack, type Command } from ".";

const FILE = new URL("../../shared-fixtures/undo-stack.json", import.meta.url);

type Leaf = { name: string; key?: string; failDo?: boolean; failUndo?: boolean };
type Spec = { label: string; time: number; leaf?: Leaf; children?: Leaf[] };
type Step = { op: string; spec?: Spec; to?: number; base?: string };

type Keyed = Command & { key?: string | undefined };

function build(spec: Spec, log: string[]): Command {
  const leaf = (l: Leaf, label: string): Keyed => ({
    label,
    key: l.key,
    do() {
      log.push(`do:${l.name}`);
      if (l.failDo) throw new Error(`do failed: ${l.name}`);
    },
    undo() {
      log.push(`undo:${l.name}`);
      if (l.failUndo) throw new Error(`undo failed: ${l.name}`);
    },
    mergeWith(next: Keyed) {
      return this.key !== undefined && next.key === this.key;
    },
  });
  if (spec.children) return new CompoundCommand(spec.label, spec.children.map((c) => leaf(c, c.name)));
  return leaf(spec.leaf!, spec.label);
}

const L = (name: string, extra: Partial<Leaf> = {}): Leaf => ({ name, ...extra });
const exec = (label: string, time: number, leaf: Leaf): Step => ({ op: "exec", spec: { label, time, leaf } });
const group = (label: string, time: number, ...children: Leaf[]): Step => ({ op: "exec", spec: { label, time, children } });

const scenarios: { name: string; steps: Step[] }[] = [
  { name: "plain", steps: [exec("A", 0, L("a")), exec("B", 5000, L("b")), { op: "undo" }, { op: "undo" }, { op: "undo" }, { op: "redo" }, { op: "redo" }, { op: "redo" }, exec("C", 9000, L("c")), { op: "jump", to: 0 }, { op: "jump", to: 5 }] },
  { name: "failing do records nothing", steps: [exec("A", 0, L("a")), exec("Bad", 100, L("bad", { failDo: true })), exec("B", 200, L("b")), { op: "undo" }, { op: "undo" }, { op: "undo" }] },
  { name: "failing undo and redo keep the position", steps: [exec("A", 0, L("a")), exec("Stuck", 5000, L("stuck", { failUndo: true })), { op: "undo" }, { op: "undo" }, { op: "jump", to: 0 }, exec("Redo-bad", 10000, L("rb")), { op: "undo" }] },
  { name: "compound", steps: [group("Delete 3", 0, L("c1"), L("c2"), L("c3")), { op: "undo" }, { op: "redo" }, group("Fails midway", 10000, L("d1"), L("d2", { failDo: true }), L("d3")), exec("After", 20000, L("e")), { op: "undo" }, { op: "undo" }] },
  { name: "compound rollback that fails", steps: [group("Bad rollback", 0, L("r1", { failUndo: true }), L("r2", { failDo: true })), exec("After", 10, L("a")), { op: "undo" }] },
  { name: "compound undo stops at a failing child", steps: [group("Group", 0, L("g1", { failUndo: true }), L("g2"), L("g3")), { op: "undo" }, { op: "undo" }] },
  { name: "merge, save and stash", steps: [exec("Fader", 0, L("f1", { key: "vol" })), exec("Fader", 300, L("f2", { key: "vol" })), exec("Fader", 600, L("f3", { key: "vol" })), { op: "save" }, exec("Fader", 700, L("f4", { key: "vol" })), exec("Fader", 800, L("f5", { key: "vol" })), { op: "undo" }, { op: "undo" }, { op: "stash" }, exec("New", 5000, L("n")), { op: "restore" }, { op: "redo" }, { op: "unsave" }, { op: "clear", base: "Reopened" }, exec("Z", 9, L("z")), { op: "undo" }] },
  { name: "compound is never merged", steps: [group("G", 0, L("x", { key: "k" })), group("G", 10, L("y", { key: "k" })), exec("L", 20, L("l", { key: "k" })), exec("L", 30, L("m", { key: "k" }))] },
];

async function run() {
  const out: unknown[] = [];
  for (const sc of scenarios) {
    let clock = 0;
    const log: string[] = [];
    const st = new UndoStack({ now: () => clock, limit: 4 });
    let stash: unknown = null;
    const results: unknown[] = [];
    for (const s of sc.steps) {
      const before = log.length;
      let res: unknown = null;
      try {
        if (s.op === "exec") {
          clock = s.spec!.time;
          await st.execute(build(s.spec!, log));
        } else if (s.op === "undo") res = await st.undo();
        else if (s.op === "redo") res = await st.redo();
        else if (s.op === "jump") await st.jumpTo(s.to!);
        else if (s.op === "save") await st.markSaved();
        else if (s.op === "unsave") await st.markUnsaved();
        else if (s.op === "clear") await st.clear(s.base);
        else if (s.op === "stash") stash = await st.stash();
        else if (s.op === "restore") await st.restore(stash as never);
      } catch (e) {
        res = { error: (e as Error).message };
      }
      const c = st.current;
      results.push({ res, log: log.slice(before), base: c.baseLabel, entries: c.entries.map((e) => [e.id, e.label, e.time]), position: c.position, undoLabel: c.undoLabel, redoLabel: c.redoLabel, dirty: c.dirty });
    }
    out.push({ name: sc.name, steps: sc.steps, limit: 4, results });
  }
  return out;
}

describe("undo stack shared fixture", () => {
  it("matches what the TypeScript does", async () => {
    const now = JSON.parse(JSON.stringify({ scenarios: await run() }));
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
