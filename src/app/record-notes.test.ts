// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { RecordNotes } from "./record-notes";

const name = (k: string) => ({ a: "Host", b: "Guest" })[k] ?? "";

describe("notices while recording", () => {
  it("says once that an input went away, and that it is back", () => {
    const n = new RecordNotes();
    expect(n.next(undefined, [], name)).toBeNull();
    expect(n.next("Mic stopped.", [], name)).toBe("Mic stopped.");
    expect(n.next("Mic stopped.", ["a"], name)).toBeNull();
    expect(n.next(undefined, [], name)).toContain("The input is back");
    expect(n.next(undefined, [], name)).toBeNull();
  });

  it("names a track without sound once", () => {
    const n = new RecordNotes();
    expect(n.next(undefined, ["b"], name)).toContain("on Guest yet");
    expect(n.next(undefined, ["b"], name)).toBeNull();
    expect(n.next(undefined, ["a", "b"], name)).toContain("on Host yet");
    expect(new RecordNotes().next(undefined, ["wave"], name)).toContain("Nothing is coming in yet");
  });
});
