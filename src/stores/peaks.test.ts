// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { PeakStore } from "./peaks";

describe("PeakStore", () => {
  it("loads each file once and reports errors", async () => {
    const ensured: string[] = [];
    const store = new PeakStore({
      ensure: async (path) => {
        ensured.push(path);
        if (path === "bad.wav") throw new Error("Codec not supported");
        return { sampleRate: 48000, channels: 1, length: 512, levels: [{ block: 256, count: 2 }] };
      },
      level: async () => new Int16Array([-1, 1, -2, 2]).buffer,
      onProgress: async () => () => {},
    });
    let changes = 0;
    store.subscribe(() => changes++);
    expect(store.get("a.wav").status).toBe("building");
    store.get("a.wav");
    store.get("bad.wav");
    await new Promise((r) => setTimeout(r, 0));
    await new Promise((r) => setTimeout(r, 0));
    expect(ensured).toEqual(["a.wav", "bad.wav"]);
    const a = store.get("a.wav");
    expect(a.status).toBe("ready");
    expect(Array.from(a.levels[0]!.data)).toEqual([-1, 1, -2, 2]);
    expect(store.get("bad.wav")).toMatchObject({ status: "error", error: "Codec not supported" });
    expect(changes).toBeGreaterThanOrEqual(2);
  });

  describe("release", () => {
    async function loaded(paths: string[], bytesPerFile: number) {
      const store = new PeakStore({
        ensure: async () => ({ sampleRate: 48000, channels: 1, length: 512, levels: [{ block: 256, count: bytesPerFile / 2 }] }),
        level: async () => new Int16Array(bytesPerFile / 2).buffer,
        onProgress: async () => () => {},
      });
      for (const p of paths) store.get(p);
      await new Promise((r) => setTimeout(r, 20));
      return store;
    }

    it("releases a file that has not been drawn for a long time", async () => {
      const store = await loaded(["a.wav", "b.wav"], 1000);
      const now = Date.now();
      store.get("b.wav");
      expect(store.sweep(now + 11 * 60_000, 1e12, 10 * 60_000, 60_000).sort()).toEqual(["a.wav", "b.wav"]);
      expect(store.bytes()).toBe(0);
    });

    it("keeps a file that is still being drawn", async () => {
      const store = await loaded(["a.wav"], 1000);
      const t = Date.now() + 9 * 60_000;
      const realNow = Date.now;
      Date.now = () => t;
      store.get("a.wav");
      Date.now = realNow;
      expect(store.sweep(t + 5 * 60_000, 1e12, 10 * 60_000, 60_000)).toEqual([]);
    });

    it("over budget, drops the least recently drawn of the files idle long enough, not the recent ones", async () => {
      const store = await loaded(["old.wav", "mid.wav", "new.wav"], 1000);
      const base = Date.now();
      const realNow = Date.now;
      for (const [p, at] of [["old.wav", base - 300_000], ["mid.wav", base - 200_000], ["new.wav", base - 1000]] as const) {
        Date.now = () => at;
        store.get(p);
      }
      Date.now = realNow;
      const dropped = store.sweep(base, 1500, 10 * 60_000, 60_000);
      expect(dropped).toEqual(["old.wav", "mid.wav"].slice(0, dropped.length));
      expect(dropped).toContain("old.wav");
      expect(dropped).not.toContain("new.wav");
      expect(store.bytes()).toBeLessThanOrEqual(1500);
    });
  });
});

