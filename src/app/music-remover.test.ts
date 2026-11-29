// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import type { ClipDoc } from "../stores/session";
import { overallProgress, removerSummary, removerWork, resultName, splitOps, type SplitFile } from "./music-remover";

const clip = (id: string, extra: Partial<ClipDoc> = {}): ClipDoc =>
  ({ id, name: id, media_id: "m0", start: 0, source_in: 10, source_out: 100, locked: false, ...extra }) as unknown as ClipDoc;

describe("removerWork", () => {
  it("leaves locked, looped and stretched clips alone and counts them", () => {
    const w = removerWork([
      clip("a"),
      clip("b", { locked: true }),
      clip("c", { looped: {} as never }),
      clip("d", { stretch: {} as never }),
    ]);
    expect(w.work.map((c) => c.id)).toEqual(["a"]);
    expect(w.locked).toBe(1);
    expect(w.unsuitable).toBe(2);
  });
});

describe("splitOps", () => {
  const media = (id: string) => ({ id, path: `${id}.wav`, sampleRate: 44100, channels: 2, length: 500 });
  const files: SplitFile[] = [
    { trackId: "t1", clip: clip("a"), media: media("n1") },
    { trackId: "t2", clip: clip("b"), media: media("n2") },
  ];

  it("adds only unknown media, then swaps the clips on their own tracks", () => {
    const ops = splitOps(files, new Set(["n1"]));
    expect(ops.map((o) => o.op)).toEqual(["add_media", "remove_clips", "restore_clips"]);
    const restore = ops[2] as { clips: [string, ClipDoc][] };
    expect(restore.clips.map(([t, c]) => [t, c.media_id, c.source_in, c.source_out])).toEqual([
      ["t1", "n1", 0, 500],
      ["t2", "n2", 0, 500],
    ]);
  });
});

describe("wording", () => {
  it("names the file by what was kept", () => {
    expect(resultName("Episode 12", "voice")).toBe("Episode 12 Voice Only");
    expect(resultName("Episode 12", "music")).toBe("Episode 12 Music Only");
  });

  it("says what was kept and what was left alone", () => {
    const s = removerSummary(2, "voice", { locked: 1, unsuitable: 0 });
    expect(s).toContain("Split 2 clips");
    expect(s).toContain("music taken out");
    expect(s).toContain("1 locked clip was left alone");
    expect(removerSummary(1, "music", { locked: 0, unsuitable: 0 })).toContain("voice taken out");
  });

  it("works out one progress bar for several clips", () => {
    expect(overallProgress(0, 4, 0.5)).toBe(0.125);
    expect(overallProgress(3, 4, 2)).toBe(1);
    expect(overallProgress(0, 0, 0.5)).toBe(0);
  });
});
