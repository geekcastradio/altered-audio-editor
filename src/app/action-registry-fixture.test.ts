// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript action registry against the same fixture the Rust test reads
// (shared-fixtures/action-registry.json, from src-tauri/src/action_registry.rs).
import { describe, expect, it } from "vitest";
import fx from "../../shared-fixtures/action-registry.json";
import { ActionRegistry, isRepeatable, type Action } from "./actions";

type Spec = { id: string; tag?: string; enabled?: string; checked?: string; label?: string[]; reason?: string[]; visible?: string };
type Step = { op: string; name?: string; value?: boolean; action?: Spec; when?: string; n?: number; id?: string };

describe("action registry shared fixture", () => {
  it("registers, overlays, runs and repeats the same way", async () => {
    for (const sc of fx.scenarios) {
      const flags: Record<string, boolean> = {};
      const log: string[] = [];
      const build = (s: Spec): Action => ({
        id: s.id,
        run: () => void log.push(s.tag ?? s.id),
        ...(s.enabled ? { enabled: () => !!flags[s.enabled!] } : {}),
        ...(s.checked ? { checked: () => !!flags[s.checked!] } : {}),
        ...(s.label ? { label: () => (flags[s.label![0]!] ? s.label![1]! : null) } : {}),
        ...(s.reason ? { reason: () => (flags[s.reason![0]!] ? s.reason![1]! : null) } : {}),
        ...(s.visible ? { visible: () => !!flags[s.visible!] } : {}),
      });
      const reg = new ActionRegistry();
      const handles: (() => void)[] = [];
      const snap = () => ({
        log: [...log],
        repeat: reg.repeatTarget(),
        probes: fx.probes.map((id) => [id, reg.has(id), reg.isEnabled(id), reg.isChecked(id) ?? null, reg.label(id), reg.isVisible(id), reg.reason(id)]),
      });
      expect(snap()).toEqual(sc.out[0]);
      for (const [i, st] of (sc.steps as Step[]).entries()) {
        let res: boolean | null = null;
        if (st.op === "flag") flags[st.name!] = st.value!;
        else if (st.op === "register") handles.push(reg.register(build(st.action!)));
        else if (st.op === "overlay") handles.push(reg.overlay(() => !!flags[st.when!], build(st.action!)));
        else if (st.op === "drop") handles[st.n!]!();
        else res = await reg.run(st.id!);
        expect({ res, ...snap() }).toEqual(sc.out[i + 1]);
      }
    }
  });
  it("knows which commands repeat", () => {
    for (const c of fx.rep) expect(isRepeatable(c.id)).toBe(c.out);
  });
});
