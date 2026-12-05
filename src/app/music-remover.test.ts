// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import type { ClipDoc } from "../stores/session";
import { FILE_FORMATS, SEPARATOR_MODELS, filesSummary, modelReady, overallProgress, removerSummary, removerWork, resultName, splitOps, stageTitle, type SplitFile } from "./music-remover";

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

describe("filesSummary", () => {
  it("says what was made, where, and that originals are untouched", () => {
    const m = filesSummary({ done: ["a.wav", "b.wav"], failed: [], stopped: false }, "voice", "C:\\Out");
    expect(m).toContain("Split 2 recordings");
    expect(m).toContain("voice kept");
    expect(m).toContain("C:\\Out");
    expect(m).toContain("originals were not changed");
  });
  it("lists failures by name and notes a stopped list", () => {
    const m = filesSummary({ done: ["a.wav"], failed: [{ name: "bad.mp3", reason: "Not audio" }], stopped: true }, "music", "/out");
    expect(m).toContain("Split 1 recording,");
    expect(m).toContain("music kept");
    expect(m).toContain("rest were not split");
    expect(m).toContain("bad.mp3: Not audio");
  });
  it("handles an empty result", () => {
    expect(filesSummary({ done: [], failed: [], stopped: true }, "voice", "/o")).toBe("Stopped. Nothing was made.");
    expect(filesSummary({ done: [], failed: [], stopped: false }, "voice", "/o")).toBe("Nothing was split.");
  });
});

describe("output format and stages", () => {
  it("names the format in the summary and defaults to WAV", () => {
    expect(filesSummary({ done: ["a.flac"], failed: [], stopped: false }, "voice", "/o", "flac")).toContain("The new FLAC files are in /o.");
    expect(filesSummary({ done: ["a.wav"], failed: [], stopped: false }, "voice", "/o")).toContain("The new WAV files are in /o.");
  });

  it("offers WAV, FLAC, MP3 and M4A", () => {
    expect(FILE_FORMATS.map((f) => f.id)).toEqual(["wav", "flac", "mp3", "m4a"]);
  });

  it("says what a step without a percentage is doing", () => {
    expect(stageTitle("preparing", 0, 1)).toMatch(/^Reading recording for the separator/);
    expect(stageTitle("preparing", 1, 3)).toMatch(/^Reading recording 2 of 3/);
    expect(stageTitle("saving", 2, 3)).toBe("Saving recording 3 of 3 in its new format");
    expect(stageTitle("other", null, 1)).toBe("Splitting a recording into voice and music");
  });
});

describe("separator models", () => {
  it("lists each model once, with what the card needs", () => {
    const ids = SEPARATOR_MODELS.map((m) => m.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const m of SEPARATOR_MODELS) {
      expect(m.name && m.size && m.makes && m.about && m.licence).toBeTruthy();
      // A model that is not built in says where to get its file.
      if (!m.bundled) expect(m.page && m.fileName).toBeTruthy();
    }
  });

  it("says the Demucs licence is not clear, never that it is research only", () => {
    const d = SEPARATOR_MODELS.find((m) => m.id === "demucs");
    expect(d?.licence).toContain("not clear");
    expect(d?.licence).toContain("scientific purposes");
    expect(d?.licence.toLowerCase()).not.toContain("research use");
    expect(d?.page?.startsWith("https://")).toBe(true);
  });
});

describe("model readiness", () => {
  const base = { separator: true, model: true, mdxModel: false, mdxBundled: false, modelFolder: "/m" };
  it("looks at the file of the chosen engine", () => {
    expect(modelReady(base, "demucs")).toBe(true);
    expect(modelReady(base, "mdx")).toBe(false);
    expect(modelReady({ ...base, model: false, mdxModel: true }, "mdx")).toBe(true);
  });
});
