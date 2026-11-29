// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * What the MIDI file import and export need from the session: turning MIDI tracks into the
 * notes a file holds, and a file's tracks into new MIDI tracks with one clip each. The file
 * format itself is read and written by the Rust core.
 */

import { isMidi, tempoOf, type MidiClipDoc, type NoteDoc, type Op, type SessionDoc } from "../stores/session";
import { segments } from "../stores/tempo";

/** One track of a file, as the core reads and writes it. */
export interface MidiFileTrack {
  name: string;
  /** 1 to 16. */
  channel: number;
  notes: NoteDoc[];
}

export interface MidiFileData {
  /** [beat, quarter notes per minute] pairs, the first at beat 0. */
  tempos: [number, number][];
  /** [top, bottom] of the time signature. */
  time_signature: [number, number] | null;
  tracks: MidiFileTrack[];
}

/** The notes of a track's unmuted clips, placed in beats from the session start. Notes past a clip's end are not played, so they are left out. */
export function trackNotes(clips: readonly MidiClipDoc[]): NoteDoc[] {
  const out: NoteDoc[] = [];
  for (const c of clips) {
    if (c.muted) continue;
    for (const n of c.notes) {
      if (n.start >= c.length) continue;
      out.push({ pitch: n.pitch, velocity: n.velocity, start: c.start + n.start, length: Math.min(n.length, c.length - n.start) });
    }
  }
  return out.sort((a, b) => a.start - b.start || a.pitch - b.pitch);
}

/** The session's MIDI tracks and tempo as a file. Tracks with no notes are left out. */
export function toMidiFile(doc: SessionDoc): MidiFileData {
  const segs = segments(tempoOf(doc));
  const tracks: MidiFileTrack[] = [];
  for (const t of doc.tracks) {
    if (!isMidi(t)) continue;
    const notes = trackNotes(t.midi_clips ?? []);
    if (notes.length === 0) continue;
    tracks.push({ name: t.name, channel: (tracks.length % 16) + 1, notes });
  }
  const first = segs[0];
  return {
    tempos: segs.map((s) => [s.beat, s.bpm] as [number, number]),
    time_signature: first ? [first.beats_per_bar, first.beat_unit] : null,
    tracks,
  };
}

/** Length of a clip that holds the notes, rounded up to whole beats (at least one). */
export function clipLengthFor(notes: readonly NoteDoc[]): number {
  let end = 0;
  for (const n of notes) end = Math.max(end, n.start + n.length);
  return Math.max(1, Math.ceil(end - 1e-9));
}

/**
 * Ops that add a file's tracks as new MIDI tracks at the end of the session, each with one clip
 * from the start. `ids` gives a track id and a clip id for each file track, `names` the track names.
 * Tracks with no notes are skipped.
 */
export function importOps(file: MidiFileData, doc: SessionDoc, ids: () => string, names: (n: number) => string[]): Op[] {
  const used = file.tracks.filter((t) => t.notes.length > 0);
  const labels = names(used.length);
  const ops: Op[] = [];
  used.forEach((t, k) => {
    const id = ids();
    ops.push({ op: "add_track", id, name: file.tracks.length === 1 && t.name ? t.name : (labels[k] ?? t.name), stereo: true, index: doc.tracks.length + k, midi: true });
    ops.push({
      op: "set_midi_clips",
      track_id: id,
      clips: [{ id: ids(), name: t.name, start: 0, length: clipLengthFor(t.notes), notes: t.notes.map((n) => ({ ...n })) }],
    });
  });
  return ops;
}
