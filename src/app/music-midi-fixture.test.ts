// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Checks the TypeScript Remove Music wording and MIDI note rules against the same fixture the
// Rust test reads (shared-fixtures/music-midi.json, from src-tauri/src/music_midi_rules.rs).
import { describe, expect, it } from "vitest";
import fx from "../../shared-fixtures/music-midi.json";
import { filesSummary, overallProgress, removerSummary, resultName, stageTitle, type FileFormat, type Keep } from "./music-remover";
import { clipLengthFor, trackNotes } from "./midi-file";
import type { MidiClipDoc } from "../stores/session";

describe("Remove Music and MIDI shared fixture", () => {
  it("wording and progress", () => {
    for (const c of fx.stage) expect(stageTitle(c.s, c.f, c.t)).toBe(c.out);
    for (const c of fx.prog) expect(overallProgress(c.a, c.b, c.c)).toBe(c.out);
    for (const c of fx.names) expect(resultName(c.n, c.k as Keep)).toBe(c.out);
    for (const c of fx.sums) expect(removerSummary(c.done as number, c.k as Keep, { locked: c.l as number, unsuitable: c.u as number })).toBe(c.out);
    for (const c of fx.files) expect(filesSummary(c.r, c.k as Keep, c.folder, c.fmt as FileFormat)).toBe(c.out);
  });
  it("MIDI notes", () => {
    for (const c of fx.lens) expect(clipLengthFor(c.notes)).toBe(c.out);
    for (const c of fx.notes) expect(trackNotes(c.clips as MidiClipDoc[])).toEqual(c.out);
  });
});
