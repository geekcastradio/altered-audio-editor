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
