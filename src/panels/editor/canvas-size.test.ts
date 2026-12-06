// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it, vi } from "vitest";
import { prepareCanvas, presentCanvas } from "./canvas-size";

function fakeCanvas() {
  const sets = { width: 0, height: 0 };
  let w = 0;
  let h = 0;
  const g = { setTransform: vi.fn(), clearRect: vi.fn(), drawImage: vi.fn(), globalCompositeOperation: "source-over" };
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

  it("presents a finished picture without clearing the visible canvas", () => {
    vi.stubGlobal("window", { devicePixelRatio: 2 });
    const front = fakeCanvas();
    const back = fakeCanvas();
    prepareCanvas(back.c, 300, 100);
    const modes: string[] = [];
    front.g.drawImage.mockImplementation(() => modes.push(front.g.globalCompositeOperation));
    presentCanvas(front.c, back.c, 300, 100);
    presentCanvas(front.c, back.c, 300, 100);
    expect(front.sets).toEqual({ width: 1, height: 1 });
    expect(front.g.clearRect).not.toHaveBeenCalled();
    expect(front.g.drawImage).toHaveBeenCalledTimes(2);
    expect(modes).toEqual(["copy", "copy"]);
    expect(front.g.globalCompositeOperation).toBe("source-over");
  });

  it("draws nothing when the finished picture has no size", () => {
    vi.stubGlobal("window", { devicePixelRatio: 1 });
    const front = fakeCanvas();
    const back = fakeCanvas();
    // A collapsed pane: the off-screen canvas was never given a size, and drawing it would throw.
    presentCanvas(front.c, back.c, 0, 0);
    expect(front.g.drawImage).not.toHaveBeenCalled();
  });
});
