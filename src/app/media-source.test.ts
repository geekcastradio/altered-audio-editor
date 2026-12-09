// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { mayHaveManyStreams, mediaKey, sourceKey, splitSourceKey, streamLabel } from "./media-source";

describe("media source keys", () => {
  it("keeps a plain file's path as its key", () => {
    expect(sourceKey("C:\\a\\b.mp4")).toBe("C:\\a\\b.mp4");
    expect(sourceKey("/a/b.mp4", null)).toBe("/a/b.mp4");
    expect(mediaKey({ path: "/a/b.mp4" })).toBe("/a/b.mp4");
  });

  it("gives each stream of a file its own key and takes it apart again", () => {
    const k = sourceKey("/a/b.mp4", 2);
    expect(k).not.toBe("/a/b.mp4");
    expect(k).not.toBe(sourceKey("/a/b.mp4", 1));
    expect(splitSourceKey(k)).toEqual({ path: "/a/b.mp4", stream: 2 });
    expect(splitSourceKey("/a/b.mp4")).toEqual({ path: "/a/b.mp4", stream: undefined });
  });

  it("treats stream 0 as a stream", () => {
    expect(splitSourceKey(sourceKey("/a/b.mp4", 0))).toEqual({ path: "/a/b.mp4", stream: 0 });
  });

  it("reads a key with a bad stream number as a plain path", () => {
    expect(splitSourceKey("/a/b.mp4\u0001x")).toEqual({ path: "/a/b.mp4\u0001x", stream: undefined });
  });

  it("asks only the kinds of file that can hold several audio streams", () => {
    expect(mayHaveManyStreams("/a/film.MKV")).toBe(true);
    expect(mayHaveManyStreams("C:\\a\\clip.mp4")).toBe(true);
    expect(mayHaveManyStreams("/a/voice.wav")).toBe(false);
    expect(mayHaveManyStreams("/a/noext")).toBe(false);
  });

  it("describes a stream by its title, language, channels and codec", () => {
    const base = { number: 2, codec: "aac", channels: 2, language: "deu", name: "Deutsch" };
    expect(streamLabel(base)).toBe("Deutsch (deu, stereo, aac)");
    expect(streamLabel({ ...base, name: null })).toBe("deu (stereo, aac)");
    expect(streamLabel({ ...base, name: null, language: null, channels: 1 })).toBe("Audio 2 (mono, aac)");
    expect(streamLabel({ ...base, name: null, language: "und", channels: null, codec: "" })).toBe("Audio 2");
  });
});
