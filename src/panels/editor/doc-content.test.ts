// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { sameAudio, type AudioParts } from "./doc-content";

describe("sameAudio", () => {
  const doc = { tracks: [{ clips: [] }], media: [{ id: "m" }], view: { scroll: 0 } };
  it("ignores a change of view, which copies the session but keeps its audio", () => {
    const moved: AudioParts = { ...doc, view: { scroll: 500 } } as AudioParts;
    expect(sameAudio(doc, moved)).toBe(true);
  });
  it("sees an edit, which makes new tracks", () => {
    expect(sameAudio(doc, { ...doc, tracks: [...doc.tracks] })).toBe(false);
  });
  it("sees a new file", () => {
    expect(sameAudio(doc, { ...doc, media: [...doc.media] })).toBe(false);
  });
  it("treats nothing as the same only as nothing", () => {
    expect(sameAudio(null, null)).toBe(true);
    expect(sameAudio(doc, null)).toBe(false);
  });
});
