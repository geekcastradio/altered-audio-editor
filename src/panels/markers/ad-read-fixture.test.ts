// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the TypeScript ad read check and the fixture the Rust test reads
// (shared-fixtures/ad-read.json, from src-tauri/src/ad_read.rs) in step.
// Write the file again with `UPDATE_FIXTURE=1 npx vitest run src/panels/markers/ad-read-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { adReadIssues, adReadNote } from "./markers";

const FILE = new URL("../../../shared-fixtures/ad-read.json", import.meta.url);

type M = { name: string; kind: "ad_slot" | "cue" | "chapter"; duration: number; contracted_duration: number | null };
const slot = (name: string, secs: number, contracted: number | null, rate = 1000, kind: M["kind"] = "ad_slot"): M => ({ name, kind, duration: secs * rate, contracted_duration: contracted === null ? null : contracted * rate });

function build() {
  const sets: M[][] = [
    [],
    [slot("A", 30, 30)],
    [slot("A", 36, 30)],
    [slot("A", 35, 30)],
    [slot("A", 35.0001, 30)],
    [slot("A", 24, 30), slot("", 60, 30), slot("C", 29.4, 30)],
    [slot("A", 40, 30), slot("B", 41, 30), slot("C", 42, 30), slot("D", 43, 30), slot("E", 44, 30)],
    [slot("A", 0, 30), slot("B", 100, null), slot("C", 100, 30, 1000, "cue")],
    [slot("Mid", 42.5, 30), slot("Round", 40.49, 30), slot("Up", 40.5, 30)],
    [slot("Gap", 10, 0)],
  ];
  const cases = sets.flatMap((markers) => [1000, 48000, 0, -5].map((rate) => ({ markers, rate, issues: adReadIssues(markers, rate), note: adReadNote(markers, rate) })));
  return JSON.parse(JSON.stringify({ cases }));
}

describe("ad read shared fixture", () => {
  it("matches what the TypeScript does", () => {
    const now = build();
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
