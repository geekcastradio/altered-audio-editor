// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const core = vi.hoisted(() => ({
  twinMode: vi.fn(async () => "off"),
  twinCompare: vi.fn(async (): Promise<string | null> => null),
  twinRun: vi.fn(async (): Promise<unknown> => "from rust"),
}));
vi.mock("./core", () => core);

import { resetTwinForTests, twinCall, twinModeNow, twinShadow } from "./twin";
import { normalizeLabel, planNormalize } from "../panels/editor/normalize";
import { followMarkers } from "../panels/markers/marker-follow";
import { clipForMarker } from "../panels/markers/marker-attach";
import { effectiveTheme } from "./theme";
import { answerRead, type ReadView } from "./assistant/read-tools";
import type { MarkerDoc, Op, SessionDoc } from "../stores/session";

const flush = () => new Promise((r) => setTimeout(r, 0));
const inApp = (on: boolean) => {
  if (on) (globalThis as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  else delete (globalThis as Record<string, unknown>).__TAURI_INTERNALS__;
};

beforeEach(() => {
  resetTwinForTests();
  for (const f of Object.values(core)) f.mockClear();
  core.twinMode.mockResolvedValue("off");
  core.twinCompare.mockResolvedValue(null);
  core.twinRun.mockResolvedValue("from rust");
});
afterEach(() => inApp(false));

describe("swap seam, off", () => {
  it("outside the app never asks the core", async () => {
    twinShadow("normalize.label", {}, "x");
    expect(await twinCall("a", {}, () => "ts")).toBe("ts");
    expect(twinModeNow()).toBe("off");
    expect(core.twinMode).not.toHaveBeenCalled();
    expect(core.twinCompare).not.toHaveBeenCalled();
  });
  it("inside the app with the variable unset asks once and then compares nothing", async () => {
    inApp(true);
    twinShadow("a", {}, 1);
    await flush();
    twinShadow("a", {}, 1);
    twinShadow("a", {}, 1);
    await flush();
    expect(core.twinMode).toHaveBeenCalledTimes(1);
    expect(twinModeNow()).toBe("off");
    expect(core.twinCompare).not.toHaveBeenCalled();
    expect(await twinCall("a", {}, () => "ts")).toBe("ts");
    expect(core.twinRun).not.toHaveBeenCalled();
  });
  it("leaves the rules' answers alone", () => {
    const l = { peak: [-6, -12], rms: [-20, -26], lufs: [-18, -24], peakBoth: -6, rmsBoth: -22, lufsBoth: -20, seconds: 1, cancelled: false } as never;
    expect(planNormalize(l, "peak", -1, false)).toEqual({ ok: true, plan: { gains: [5, 5], perChannel: false, peakAfter: -1 } });
    expect(normalizeLabel("peak", -1, false)).toBe("Normalize to -1.0 dB");
    expect(core.twinMode).not.toHaveBeenCalled();
  });
});

describe("swap seam, shadow", () => {
  beforeEach(() => {
    inApp(true);
    core.twinMode.mockResolvedValue("shadow");
  });
  it("compares in the background and keeps the TypeScript answer", async () => {
    twinShadow("a", { x: 1 }, 5);
    await flush();
    expect(twinModeNow()).toBe("shadow");
    twinShadow("a", { x: 2 }, 6);
    await flush();
    expect(core.twinCompare).toHaveBeenCalledWith("a", { x: 2 }, 6);
    expect(await twinCall("b", {}, () => "ts")).toBe("ts");
    await flush();
    expect(core.twinCompare).toHaveBeenLastCalledWith("b", {}, "ts");
    expect(core.twinRun).not.toHaveBeenCalled();
  });
  it("logs a difference to the console and never throws", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    twinShadow("a", {}, 1);
    await flush();
    core.twinCompare.mockResolvedValueOnce(".plan.gains[1]: TypeScript 4, Rust 5");
    twinShadow("a", {}, 1);
    await flush();
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("differs"));
    core.twinCompare.mockRejectedValueOnce(new Error("no core"));
    twinShadow("a", {}, 1);
    await flush();
    expect(warn).toHaveBeenCalledTimes(2);
    warn.mockRestore();
  });
});

describe("swap seam, swap", () => {
  beforeEach(() => {
    inApp(true);
    core.twinMode.mockResolvedValue("swap");
  });
  it("uses the Rust answer", async () => {
    expect(await twinCall("a", {}, () => "ts")).toBe("from rust");
    expect(core.twinRun).toHaveBeenCalledWith("a", {});
  });
  it("falls back to the TypeScript answer when Rust cannot answer", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    core.twinRun.mockRejectedValueOnce("No Rust copy named a");
    expect(await twinCall("a", {}, () => "ts")).toBe("ts");
    warn.mockRestore();
  });
  it("an unknown mode word means off", async () => {
    core.twinMode.mockResolvedValue("banana");
    expect(await twinCall("a", {}, () => "ts")).toBe("ts");
    expect(twinModeNow()).toBe("off");
  });
});

describe("swap seam, the hooks send what the core needs", () => {
  const doc = {
    sample_rate: 1000,
    media: [],
    tracks: [{ id: "t", clips: [{ id: "a", start: 1000, source_in: 0, source_out: 2000, media_id: "x" }] }],
    markers: [{ id: "m1", clip_id: "a", position: 1500 }],
  } as unknown as SessionDoc;
  beforeEach(() => {
    inApp(true);
    core.twinMode.mockResolvedValue("shadow");
  });
  it("marker follow, marker attach and theme", async () => {
    effectiveTheme("light", true);
    await flush();
    const op = { op: "set_clips", changes: [{ id: "a", start: 1200 }] } as unknown as Op;
    // One at a time: the test runner loads the mocked module slowly the first time.
    followMarkers(doc, op);
    await vi.waitFor(() => expect(core.twinCompare).toHaveBeenCalledTimes(1));
    clipForMarker(doc, { id: "m", position: 1500 } as MarkerDoc, new Set(["a"]));
    await vi.waitFor(() => expect(core.twinCompare).toHaveBeenCalledTimes(2));
    effectiveTheme("system", false);
    await vi.waitFor(() => expect(core.twinCompare).toHaveBeenCalledTimes(3));
    const calls = core.twinCompare.mock.calls as unknown as [string, unknown, unknown][];
    const byName = Object.fromEntries(calls.map((c) => [c[0], c]));
    expect(byName["marker.follow"]![1]).toEqual({ starts: [["a", 1000]], markers: [{ id: "m1", clip_id: "a", position: 1500 }], op });
    expect(byName["marker.follow"]![2]).toEqual([{ id: "m1", position: 1700 }]);
    expect(byName["marker.attach"]![1]).toEqual({ clips: [{ id: "a", start: 1000, end: 3000 }], position: 1500, preferred: ["a"] });
    expect(byName["marker.attach"]![2]).toBe("a");
    expect(byName["theme.effective"]![1]).toEqual({ choice: "system", light: false });
    expect(byName["theme.effective"]![2]).toBe("dark");
  });
  it("builds nothing when the seam is off", async () => {
    core.twinMode.mockResolvedValue("off");
    effectiveTheme("light", true);
    await flush();
    followMarkers(doc, { op: "set_clips", changes: [{ id: "a", start: 1200 }] } as unknown as Op);
    clipForMarker(doc, { id: "m", position: 1500 } as MarkerDoc);
    await flush();
    expect(core.twinCompare).not.toHaveBeenCalled();
  });
});

describe("swap seam, the assistant read hook", () => {
  const view = (session: unknown): ReadView => ({
    session: () => session as never,
    playhead: () => 48_000,
    selectedClips: () => ["c1"],
    selectedTrack: () => null,
    selectedMarkers: () => [],
    history: () => ({ baseLabel: "Open", entries: [{ label: "Split" }], position: 1 }),
    actions: () => [],
    loudness: async () => ({}),
  });
  beforeEach(() => {
    inApp(true);
    core.twinMode.mockResolvedValue("shadow");
  });
  it("sends the answer or the error, and leaves get_loudness to the TypeScript", async () => {
    await answerRead("get_history", {}, view(null));
    await vi.waitFor(() => expect(twinModeNow()).toBe("shadow"));
    const out = await answerRead("get_history", {}, view(null));
    await vi.waitFor(() => expect(core.twinCompare).toHaveBeenCalledTimes(1));
    const [name, input, ts] = core.twinCompare.mock.calls[0] as unknown as [string, { method: string; playhead: number; selectedClips: string[] }, unknown];
    expect(name).toBe("assistant.read");
    expect(input).toMatchObject({ method: "get_history", playhead: 48_000, selectedClips: ["c1"] });
    expect(ts).toEqual({ ok: out });
    await expect(answerRead("get_tracks", {}, view(null))).rejects.toThrow("No session is open.");
    await vi.waitFor(() => expect(core.twinCompare).toHaveBeenCalledTimes(2));
    expect((core.twinCompare.mock.calls[1] as unknown as unknown[])[2]).toEqual({ error: "No session is open." });
    await answerRead("get_loudness", {}, view(null)).catch(() => {});
    expect(core.twinCompare).toHaveBeenCalledTimes(2);
  });
});

describe("swap seam, the assistant read swap", () => {
  const view = (session: unknown): ReadView => ({
    session: () => session as never,
    playhead: () => 0,
    selectedClips: () => [],
    selectedTrack: () => null,
    selectedMarkers: () => [],
    history: () => ({ baseLabel: "Open", entries: [], position: 0 }),
    actions: () => [],
    loudness: async () => ({}),
  });
  beforeEach(() => {
    inApp(true);
    core.twinMode.mockResolvedValue("swap");
  });
  const warm = async () => {
    await answerRead("get_history", {}, view(null)).catch(() => {});
    await vi.waitFor(() => expect(twinModeNow()).toBe("swap"));
    core.twinRun.mockClear();
  };
  it("uses the Rust answer", async () => {
    await warm();
    core.twinRun.mockResolvedValueOnce({ ok: { from: "rust" } });
    expect(await answerRead("get_tracks", {}, view(null))).toEqual({ from: "rust" });
    expect(core.twinRun).toHaveBeenCalledTimes(1);
  });
  it("passes on an error the Rust side gives, as the TypeScript would", async () => {
    await warm();
    core.twinRun.mockResolvedValueOnce({ error: "No session is open." });
    await expect(answerRead("get_tracks", {}, view(null))).rejects.toThrow("No session is open.");
  });
  it("falls back to the TypeScript when the core cannot be asked", async () => {
    await warm();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    core.twinRun.mockRejectedValueOnce(new Error("no core"));
    await expect(answerRead("get_tracks", {}, view(null))).rejects.toThrow("No session is open.");
    warn.mockRestore();
  });
  it("leaves get_loudness to the TypeScript", async () => {
    await warm();
    await answerRead("get_loudness", {}, view({ tracks: [], sample_rate: 48000 })).catch(() => {});
    expect(core.twinRun).not.toHaveBeenCalled();
  });
});
