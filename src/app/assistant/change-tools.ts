// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * What an assistant may change, once the person turns changes on in Settings,
 * MCP and Tools. The groups so far are markers and track mix controls. Every call is one edit
 * labelled "Assistant: ..." in History, so one Undo takes it back. Nothing
 * here runs while a recording is going. Times are in seconds.
 */

import type { MarkerChange, MarkerDoc, MarkerKind, Op, SessionDoc, TrackChanges } from "../../stores/session";
import { newMarker } from "../../panels/markers/markers";

/** What the change tools need from the app. The app fills it from its stores. */
export interface ChangeView {
  session: () => SessionDoc | null;
  /** The playhead in session samples. */
  playhead: () => number;
  recording: () => boolean;
  newId: () => string;
  /** Applies the ops as one undoable step with this label. */
  edit: (label: string, op: Op) => Promise<void>;
}

/** The names the companion offers, in the order it lists them. */
export const CHANGE_TOOLS = ["add_marker", "update_marker", "remove_markers", "update_track"] as const;

const KINDS: readonly MarkerKind[] = ["cue", "chapter"];
const NAME_MAX = 200;
const NOTES_MAX = 2000;
const IDS_MAX = 100;
/** The mixer fader range, so an assistant cannot set a gain the fader cannot show. */
const DB_MIN = -60;
const DB_MAX = 12;

function seconds(v: unknown, what: string): number {
  if (typeof v !== "number" || !Number.isFinite(v) || v < 0) throw new Error(`${what} must be a number of seconds, zero or more.`);
  return v;
}

function text(v: unknown, what: string, max: number): string {
  if (typeof v !== "string") throw new Error(`${what} must be text.`);
  if (v.length > max) throw new Error(`${what} can be at most ${max} characters.`);
  return v;
}

function flag(v: unknown, what: string): boolean {
  if (typeof v !== "boolean") throw new Error(`${what} must be true or false.`);
  return v;
}

const samples = (s: number, rate: number): number => Math.round(s * rate);

function find(doc: SessionDoc, id: unknown): MarkerDoc {
  if (typeof id !== "string") throw new Error("A marker id is needed. Use get_markers to see them.");
  const m = doc.markers.find((k) => k.id === id);
  if (!m) throw new Error(`No marker has the id ${id}.`);
  return m;
}

/** Answers one change tool. Rejects with words an assistant can pass on. */
export async function answerChange(method: string, params: Record<string, unknown>, view: ChangeView): Promise<unknown> {
  if (!(CHANGE_TOOLS as readonly string[]).includes(method)) throw new Error(`The editor has no change tool named ${method}.`);
  const doc = view.session();
  if (!doc) throw new Error("No session is open.");
  if (view.recording()) throw new Error("A recording is running, so changes wait until it stops.");
  const rate = doc.sample_rate;

  switch (method) {
    case "add_marker": {
      const at = params.timeSeconds === undefined ? view.playhead() : samples(seconds(params.timeSeconds, "timeSeconds"), rate);
      const length = params.lengthSeconds === undefined ? 0 : samples(seconds(params.lengthSeconds, "lengthSeconds"), rate);
      const kind = params.kind === undefined ? "cue" : params.kind;
      if (typeof kind !== "string" || !(KINDS as readonly string[]).includes(kind)) throw new Error(`kind must be one of: ${KINDS.join(", ")}.`);
      const name = params.name === undefined ? `Marker ${doc.markers.length + 1}` : text(params.name, "name", NAME_MAX);
      const m = newMarker(view.newId(), name, at, length, kind as MarkerKind);
      if (params.notes !== undefined) m.description = text(params.notes, "notes", NOTES_MAX);
      await view.edit("Assistant: Add Marker", { op: "add_markers", markers: [m] });
      return { id: m.id, name: m.name, timeSeconds: m.position / rate };
    }
    case "update_marker": {
      const m = find(doc, params.id);
      const change: MarkerChange = { id: m.id };
      if (params.name !== undefined) change.name = text(params.name, "name", NAME_MAX);
      if (params.timeSeconds !== undefined) change.position = samples(seconds(params.timeSeconds, "timeSeconds"), rate);
      if (params.lengthSeconds !== undefined) change.duration = samples(seconds(params.lengthSeconds, "lengthSeconds"), rate);
      if (params.notes !== undefined) change.description = text(params.notes, "notes", NOTES_MAX);
      if (Object.keys(change).length === 1) throw new Error("Nothing to change. Give a name, timeSeconds, lengthSeconds or notes.");
      await view.edit("Assistant: Edit Marker", { op: "set_markers", changes: [change] });
      return { id: m.id, changed: Object.keys(change).filter((k) => k !== "id") };
    }
    case "update_track": {
      if (typeof params.id !== "string") throw new Error("A track id is needed. Use get_tracks to see them.");
      const t = doc.tracks.find((k) => k.id === params.id);
      if (!t) throw new Error(`No track has the id ${params.id}.`);
      const change: TrackChanges = {};
      if (params.name !== undefined) change.name = text(params.name, "name", NAME_MAX);
      if (params.muted !== undefined) change.muted = flag(params.muted, "muted");
      if (params.solo !== undefined) change.solo = flag(params.solo, "solo");
      if (params.volumeDb !== undefined) {
        const db = params.volumeDb;
        if (typeof db !== "number" || !Number.isFinite(db) || db < DB_MIN || db > DB_MAX) throw new Error(`volumeDb must be a number from ${DB_MIN} to ${DB_MAX}.`);
        change.volume_db = db;
      }
      if (params.pan !== undefined) {
        const pan = params.pan;
        if (typeof pan !== "number" || !Number.isFinite(pan) || pan < -1 || pan > 1) throw new Error("pan must be a number from -1 (left) to 1 (right).");
        // The session counts pan from -100 to 100.
        change.pan = pan * 100;
      }
      const keys = Object.keys(change);
      if (keys.length === 0) throw new Error("Nothing to change. Give a name, muted, solo, volumeDb or pan.");
      await view.edit("Assistant: Edit Track", { op: "set_track", id: t.id, changes: change });
      return { id: t.id, changed: keys };
    }
    default: {
      const ids = params.ids;
      if (!Array.isArray(ids) || ids.length === 0 || ids.length > IDS_MAX) throw new Error(`ids must list 1 to ${IDS_MAX} marker ids.`);
      const found = ids.map((id) => find(doc, id).id);
      await view.edit(found.length === 1 ? "Assistant: Remove Marker" : `Assistant: Remove ${found.length} Markers`, { op: "remove_markers", ids: found });
      return { removed: found.length };
    }
  }
}
