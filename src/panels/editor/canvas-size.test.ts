// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it, vi } from "vitest";
import { prepareCanvas } from "./canvas-size";

function fakeCanvas() {
  const sets = { width: 0, height: 0 };
  let w = 0;
  let h = 0;
  const g = { setTransform: vi.fn(), clearRect: vi.fn() };
  const c = {
    get width() {
      return w;
    },
    set width(v: number) {
      sets.width++;
      w = v;
    },
    get height() {
      return h;
    },
    set height(v: number) {
      sets.height++;
      h = v;
    },
    style: { width: "", height: "" },
    getContext: () => g,
  };
  return { c: c as unknown as HTMLCanvasElement, sets, g };
}

describe("prepareCanvas", () => {
  it("sets the size once, not on every redraw", () => {
    vi.stubGlobal("window", { devicePixelRatio: 2 });
    const { c, sets, g } = fakeCanvas();
    prepareCanvas(c, 300, 100);
    prepareCanvas(c, 300, 100);
    prepareCanvas(c, 300, 100);
    expect(sets).toEqual({ width: 1, height: 1 });
    expect(c.width).toBe(600);
    expect(c.height).toBe(200);
    expect(c.style.width).toBe("300px");
    // Cleared each time, and drawing is in CSS pixels.
    expect(g.clearRect).toHaveBeenCalledTimes(3);
    expect(g.setTransform).toHaveBeenLastCalledWith(2, 0, 0, 2, 0, 0);
  });

  it("sets the size again when it changes", () => {
    vi.stubGlobal("window", { devicePixelRatio: 1 });
    const { c, sets } = fakeCanvas();
    prepareCanvas(c, 300, 100);
    prepareCanvas(c, 320, 100);
    expect(sets).toEqual({ width: 2, height: 1 });
    expect(c.width).toBe(320);
  });

  it("leaves the style alone when asked", () => {
    vi.stubGlobal("window", { devicePixelRatio: 1 });
    const { c } = fakeCanvas();
    prepareCanvas(c, 300, 100, false);
    expect(c.style.width).toBe("");
  });
});
