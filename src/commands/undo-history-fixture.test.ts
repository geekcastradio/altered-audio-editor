// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Runs the TypeScript undo stack through the fixture the Rust history test reads too
// (shared-fixtures/undo-history.json).
import { describe, expect, it } from "vitest";
import fx from "../../shared-fixtures/undo-history.json";
import { UndoStack, type Command } from ".";

type Keyed = Command & { key?: string };

describe("undo history fixture", () => {
  for (const sc of fx.scenarios) {
    it(sc.name, async () => {
      let clock = 0;
      const o = sc.options as { baseLabel?: string; limit?: number; mergeWindowMs?: number };
      const st = new UndoStack({
        ...(o.baseLabel !== undefined ? { baseLabel: o.baseLabel } : {}),
        ...(o.limit !== undefined ? { limit: o.limit } : {}),
        ...(o.mergeWindowMs !== undefined ? { mergeWindowMs: o.mergeWindowMs } : {}),
        now: () => clock,
      });
      let stash: unknown = null;
      for (const [i, s] of (sc.steps as Record<string, unknown>[]).entries()) {
        let ret: boolean | null = null;
        switch (s.op) {
          case "exec": {
            clock = s.time as number;
            const cmd: Keyed = {
              label: s.label as string,
              key: s.key as string | undefined,
              do() {},
              undo() {},
              mergeWith(next: Keyed) {
                return this.key !== undefined && next.key === this.key;
              },
            } as Keyed;
            await st.execute(cmd);
            break;
          }
          case "undo": ret = await st.undo(); break;
          case "redo": ret = await st.redo(); break;
          case "jump": await st.jumpTo(s.to as number); break;
          case "clear": await st.clear(s.base as string | undefined); break;
          case "save": await st.markSaved(); break;
          case "unsave": await st.markUnsaved(); break;
          case "stash": stash = await st.stash(); break;
          case "restore": await st.restore(stash as never); break;
        }
        const c = st.current;
        const e = sc.expect[i]!;
        const got = { ret, base: c.baseLabel, entries: c.entries.map((x) => [x.id, x.label, x.time]), position: c.position, canUndo: c.canUndo, canRedo: c.canRedo, undoLabel: c.undoLabel, redoLabel: c.redoLabel, dirty: c.dirty };
        expect(got, `${sc.name}, step ${i}`).toEqual(e);
      }
    });
  }
});
