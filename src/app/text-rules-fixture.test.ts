// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the TypeScript search-box match, notices filter, media source keys, stream labels and
// playhead step size, and the fixture the Rust test reads (shared-fixtures/text-rules.json, from
// src-tauri/src/text_rules.rs) in step.
// Write the file again with `UPDATE_FIXTURE=1 npx vitest run src/app/text-rules-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { matchesWords } from "./text-match";
import { filterNotices, type Notice } from "./notices";
import { mayHaveManyStreams, sourceKey, splitSourceKey, streamLabel } from "./media-source";
import { stepPixels } from "./playhead-keys";
import { setupLines } from "./assistant/setup-lines";

const FILE = new URL("../../shared-fixtures/text-rules.json", import.meta.url);

const FIELDS: string[][] = [
  ["Depeche Mode - Enjoy The Silence"],
  ["Depeche Mode", "Enjoy The Silence"],
  ["", ""],
  [],
  ["Straße", "ÉCOLE"],
  ["İstanbul", "ΟΔΥΣΣΕΥΣ"],
  ["tab\tand\u00a0nbsp", "line\nbreak"],
];
const QUERIES = ["", "   ", "depeche silence", "silence depeche", "DEPECHE", "mode enjoy", "absent", "straße école", "σ", "ΟΔΥΣΣΕΥΣ", "i̇stanbul", "tab nbsp", "\u2003break\u3000line", "enjoy  the   silence", "x"];

const NOTICES: Notice[] = [
  { name: "serde", version: "1.0.0", license: "MIT OR Apache-2.0", kind: "rust" },
  { name: "svelte", version: "5.0.0", license: "MIT", kind: "npm" },
  { name: "symphonia", version: "0.6.1", license: "MPL-2.0", kind: "rust" },
  { name: "Ünicode", version: "1", license: "ISC", kind: "npm" },
];
const NOTICE_QUERIES = ["", "  ", "mit", " MIT ", "mpl", "apache", "S", "ünicode", "zzz", "\u00a0isc\u00a0"];

const PATHS = ["C:\\a\\b.wav", "movie.MKV", "clip.mp4", "noext", "dir.v1/file", "x.TS", "a.m2ts", ".mov", "end.", "m.webm", "a.mp3", "b.OGV"];

function build() {
  const matches = QUERIES.flatMap((query) => FIELDS.map((fields) => ({ query, fields, out: matchesWords(query, ...fields) })));
  const notices = NOTICE_QUERIES.map((query) => ({ query, out: filterNotices(NOTICES, query) }));
  const keys = [
    ["a.wav", undefined],
    ["a.wav", null],
    ["a.wav", 0],
    ["a.wav", 3],
    ["dir/a b.mkv", 12],
  ].map(([path, stream]) => ({ path, stream: stream ?? null, key: sourceKey(path as string, stream as number | null | undefined) }));
  const rawKeys = ["plain.wav", "p\u00011", "p\u00010", "p\u0001", "p\u0001-1", "p\u00011.5", "p\u0001x", "p\u00011e2", "p\u00010x10", "a\u0001b\u00012", "a\u00011\u0001zz", "\u00015", "p\u0001 7 ", "p\u0001Infinity"];
  const splits = rawKeys.map((key) => {
    const r = splitSourceKey(key);
    return { key, path: r.path, stream: r.stream ?? null };
  });
  const many = PATHS.map((path) => ({ path, out: mayHaveManyStreams(path) }));
  const streams = [
    { number: 1, codec: "aac", channels: 2, language: "eng", name: "Commentary" },
    { number: 2, codec: "opus", channels: 1, language: "und", name: null },
    { number: 3, codec: "ac3", channels: 6, language: "fra", name: null },
    { number: 4, codec: "flac", channels: null, language: null, name: "  " },
    { number: 5, codec: "", channels: 0, language: "", name: "" },
    { number: 6, codec: "mp3", channels: 2, language: "und", name: "Host mic" },
    { number: 7, codec: "mp3", channels: 8, language: "deu", name: " Spoken \u00a0" },
    { number: 8, codec: "vorbis", channels: 1, language: "jpn", name: "\u2003" },
  ];
  const labels = streams.map((s) => ({ s, out: streamLabel(s) }));
  const steps = [-1, 0, 1, 5, 6, 12, 13, 24, 25, 1000].map((streak) => ({ streak, out: stepPixels(streak) }));
  const setup = ["C:\\Program Files\\Altered Audio\\altered-audio-mcp.exe", "/opt/aae/altered-audio-mcp", "with \"quote\" and \\ and \ttab", "Ünï/çødé 🎙/x", "", "a\u007fb\u2028c\u0001"].map((path) => ({ path, out: setupLines(path) }));
  return JSON.parse(JSON.stringify({ setup, matches, notices: { all: NOTICES, cases: notices }, keys, splits, many, labels, steps }));
}

describe("text rules shared fixture", () => {
  it("matches what the TypeScript does", () => {
    const now = build();
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
