// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { FileDropRouter, type DropTarget } from "./filedrop";
import { sourceKey } from "./media-source";

function target(streams: boolean, got: string[][]): DropTarget {
  const element = { getBoundingClientRect: () => ({ left: 0, top: 0, right: 100, bottom: 100, width: 100, height: 100 }) } as unknown as HTMLElement;
  return { element, streams, onDrop: (paths) => got.push(paths) };
}

describe("dropping source keys", () => {
  it("gives plain paths to a panel that does not know streams, once each", () => {
    const got: string[][] = [];
    const r = new FileDropRouter(() => undefined);
    r.register(target(false, got));
    r.dragEnd([sourceKey("/v/film.mkv", 1), sourceKey("/v/film.mkv", 2), "/a/b.wav"], 10, 10);
    expect(got).toEqual([["/v/film.mkv", "/a/b.wav"]]);
  });

  it("gives the keys to a panel that does", () => {
    const got: string[][] = [];
    const r = new FileDropRouter(() => undefined);
    r.register(target(true, got));
    const keys = [sourceKey("/v/film.mkv", 1)];
    r.dragEnd(keys, 10, 10);
    expect(got).toEqual([keys]);
  });
});
