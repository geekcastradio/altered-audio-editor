// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript keymap against the same fixture the Rust test reads
// (shared-fixtures/keymap.json, from src-tauri/src/keymap_state.rs).
import { describe, expect, it } from "vitest";
import fx from "../../shared-fixtures/keymap.json";
import { Keymap, type Bindings } from "./keymap";

type Step = { op: string; id?: string; chord?: string; value?: Bindings };

describe("keymap shared fixture", () => {
  it("assigns, clears and resets the same way", () => {
    for (const sc of fx.scenarios) {
      const k = new Keymap(Object.fromEntries(sc.defaults) as Bindings);
      const snap = () => ({
        overrides: Object.entries(k.getOverrides()),
        chords: sc.out[0]!.chords.map(([id]) => [id, [...k.chordsFor(id as string)], k.displayFor(id as string) ?? null, k.isChanged(id as string)]),
        actions: sc.out[0]!.actions.map(([c]) => [c, k.actionFor(c as string) ?? null]),
      });
      expect(snap()).toEqual(sc.out[0]);
      for (const [i, s] of (sc.steps as Step[]).entries()) {
        let res: unknown = null;
        try {
          if (s.op === "assign") res = k.assign(s.id!, s.chord!) ?? null;
          else if (s.op === "clear") k.clear(s.id!);
          else if (s.op === "reset") k.reset(s.id!);
          else if (s.op === "resetAll") k.resetAll();
          else k.setOverrides(s.value!);
        } catch (e) {
          res = { error: (e as Error).message };
        }
        expect({ res, ...snap() }).toEqual(sc.out[i + 1]);
      }
    }
  });
});
