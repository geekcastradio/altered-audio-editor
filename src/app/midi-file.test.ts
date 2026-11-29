// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { clipLengthFor, importOps, toMidiFile, trackNotes, type MidiFileData } from "./midi-file";
import type { MidiClipDoc, SessionDoc } from "../stores/session";

const clip = (start: number, length: number, notes: MidiClipDoc["notes"], muted = false): MidiClipDoc => ({ id: "c", name: "c", start, length, notes, ...(muted ? { muted } : {}) });
const n = (pitch: number, start: number, length: number) => ({ pitch, velocity: 90, start, length });

describe("MIDI file helpers", () => {
  it("places clip notes in beats from the session start and cuts at the clip end", () => {
    const notes = trackNotes([clip(4, 2, [n(60, 0, 1), n(62, 1.5, 2), n(64, 2, 1)]), clip(0, 4, [n(48, 0, 1)], true)]);
    expect(notes).toEqual([
      { pitch: 60, velocity: 90, start: 4, length: 1 },
      { pitch: 62, velocity: 90, start: 5.5, length: 0.5 },
    ]);
  });

  it("writes only MIDI tracks with notes, one channel each, with the tempo", () => {
    const doc = {
      sample_rate: 48000,
      tempo: { bpm: 100, beats_per_bar: 3 },
      tracks: [
        { id: "a", name: "Drums", kind: "midi", clips: [], midi_clips: [clip(0, 4, [n(36, 0, 1)])] },
        { id: "b", name: "Voice", clips: [] },
        { id: "c", name: "Empty", kind: "midi", clips: [], midi_clips: [] },
        { id: "d", name: "Bass", kind: "midi", clips: [], midi_clips: [clip(0, 4, [n(40, 0, 1)])] },
      ],
    } as unknown as SessionDoc;
    const f = toMidiFile(doc);
    expect(f.tracks.map((t) => [t.name, t.channel])).toEqual([["Drums", 1], ["Bass", 2]]);
    expect(f.tempos).toEqual([[0, 100]]);
    expect(f.time_signature).toEqual([3, 4]);
  });

  it("makes a clip long enough for the notes, in whole beats", () => {
    expect(clipLengthFor([])).toBe(1);
    expect(clipLengthFor([n(60, 0, 0.5)])).toBe(1);
    expect(clipLengthFor([n(60, 3, 1.25)])).toBe(5);
    expect(clipLengthFor([n(60, 0, 4)])).toBe(4);
  });

  it("adds each file track as a new MIDI track with one clip", () => {
    const doc = { sample_rate: 48000, tracks: [{ id: "x" }, { id: "y" }] } as unknown as SessionDoc;
    let k = 0;
    const file: MidiFileData = {
      tempos: [[0, 120]],
      time_signature: null,
      tracks: [
        { name: "Keys", channel: 1, notes: [n(60, 0, 2)] },
        { name: "Nothing", channel: 2, notes: [] },
        { name: "Bass", channel: 3, notes: [n(40, 1, 1)] },
      ],
    };
    const ops = importOps(file, doc, () => `id${++k}`, (c) => Array.from({ length: c }, (_, i) => `MIDI ${i + 1}`));
    expect(ops.map((o) => o.op)).toEqual(["add_track", "set_midi_clips", "add_track", "set_midi_clips"]);
    expect(ops[0]).toMatchObject({ id: "id1", name: "MIDI 1", index: 2, midi: true });
    expect(ops[2]).toMatchObject({ id: "id3", index: 3, midi: true });
    expect(ops[1]).toMatchObject({ track_id: "id1", clips: [{ id: "id2", start: 0, length: 2 }] });
  });

  it("keeps the name of a file that has a single track", () => {
    const doc = { sample_rate: 48000, tracks: [] } as unknown as SessionDoc;
    const file: MidiFileData = { tempos: [[0, 120]], time_signature: null, tracks: [{ name: "Lead", channel: 1, notes: [n(60, 0, 1)] }] };
    const ops = importOps(file, doc, () => "i", () => ["MIDI 1"]);
    expect(ops[0]).toMatchObject({ name: "Lead" });
  });
});
