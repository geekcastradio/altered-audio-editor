// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * What an assistant may read, once the person turns reading on in Settings,
 * MCP and Tools. Every answer is plain JSON built from the open session;
 * nothing here changes anything. Times are in seconds. Lists are cut at
 * `LIMIT` rows and say so, so a long session cannot flood an assistant.
 */

import { clipLength, type SessionDoc } from "../../stores/session";
import { twinModeNow, twinOn, twinShadow } from "../twin";

export const LIMIT = 500;

/** The loudness numbers handed on, rounded to what a person would read. */
export type LoudnessNumbers = Record<string, number | null | undefined>;

/** What the tools look at. The app fills it from its stores. */
export interface ReadView {
  session: () => SessionDoc | null;
  playhead: () => number;
  selectedClips: () => readonly string[];
  selectedTrack: () => string | null;
  selectedMarkers: () => readonly string[];
  history: () => {
    baseLabel: string;
    entries: readonly { label: string }[];
    position: number;
  };
  actions: () => readonly { id: string; path: string }[];
  loudness: (request: { clipId: string | undefined }) => Promise<LoudnessNumbers>;
}

const NO_SESSION = "No session is open.";

const round = (n: number, places = 3): number => {
  const f = 10 ** places;
  return Math.round(n * f) / f;
};

function secondsOf(samples: number, rate: number): number {
  return rate > 0 ? round(samples / rate) : 0;
}

function pick<T>(rows: T[]): { rows: T[]; truncated: boolean; total: number } {
  return { rows: rows.slice(0, LIMIT), truncated: rows.length > LIMIT, total: rows.length };
}

function trackIds(doc: SessionDoc, key: string): string[] {
  const q = key.trim().toLowerCase();
  return doc.tracks.filter((t) => t.id === key || t.name.toLowerCase() === q).map((t) => t.id);
}

function sessionLength(doc: SessionDoc): number {
  let end = 0;
  for (const t of doc.tracks) {
    for (const c of t.clips) {
      const media = doc.media.find((m) => m.id === c.media_id);
      end = Math.max(end, c.start + clipLength(c, media, doc.sample_rate));
    }
  }
  return end;
}

/** Answers one read tool. Rejects with words an assistant can pass on. */
export async function answerRead(method: string, params: Record<string, unknown>, view: ReadView): Promise<unknown> {
  if (method === "get_loudness" || !twinOn()) return answerReadTs(method, params, view);
  const swap = twinModeNow() === "swap";
  const input = () => ({
    method,
    params,
    session: view.session(),
    playhead: view.playhead(),
    selectedClips: [...view.selectedClips()],
    selectedTrack: view.selectedTrack(),
    selectedMarkers: [...view.selectedMarkers()],
    history: view.history(),
    actions: view.actions(),
  });
  if (swap) {
    // Swap mode: the Rust answer is the answer. If the core cannot be asked at all, the TypeScript answers.
    let rust: { ok?: unknown; error?: string } | null = null;
    try {
      const { twinRun } = await import("../core");
      rust = (await twinRun("assistant.read", input())) as { ok?: unknown; error?: string };
    } catch (e) {
      console.warn("[twin] assistant.read fell back to TypeScript:", e);
    }
    if (rust) {
      if (typeof rust.error === "string") throw new Error(rust.error);
      return rust.ok;
    }
    return answerReadTs(method, params, view);
  }
  try {
    const out = await answerReadTs(method, params, view);
    twinShadow("assistant.read", input(), { ok: out });
    return out;
  } catch (e) {
    twinShadow("assistant.read", input(), { error: (e as Error).message });
    throw e;
  }
}

async function answerReadTs(method: string, params: Record<string, unknown>, view: ReadView): Promise<unknown> {
  if (method === "list_actions") {
    const all = view.actions();
    const { rows, truncated, total } = pick(all.map((a) => ({ id: a.id, menu: a.path })));
    return { total, truncated, actions: rows };
  }
  if (method === "get_history") {
    const h = view.history();
    const { rows, truncated, total } = pick(h.entries.map((e, i) => ({ step: i + 1, label: e.label, applied: i < h.position })));
    return { start: h.baseLabel, applied: h.position, total, truncated, entries: rows };
  }

  const doc = view.session();
  if (!doc) throw new Error(NO_SESSION);
  const rate = doc.sample_rate;

  switch (method) {
    case "get_session":
      return {
        name: doc.name,
        sampleRate: rate,
        bitDepth: doc.bit_depth,
        lengthSeconds: secondsOf(sessionLength(doc), rate),
        trackCount: doc.tracks.length,
        busCount: (doc.buses ?? []).length,
        markerCount: doc.markers.length,
        hasVideo: !!doc.video,
        loudnessTarget: doc.loudness_target ?? null,
        tracks: doc.tracks.map((t) => ({ id: t.id, name: t.name, clips: t.clips.length })),
      };
    case "get_tracks": {
      const { rows, truncated, total } = pick(
        doc.tracks.map((t) => ({
          id: t.id,
          name: t.name,
          role: t.role,
          channels: t.channels,
          volumeDb: round(t.volume_db, 2),
          // From -1 to 1, as update_track takes it.
          pan: round(t.pan / 100, 2),
          muted: t.muted,
          solo: t.solo,
          armed: t.record_armed,
          clips: t.clips.length,
        })),
      );
      return { total, truncated, tracks: rows };
    }
    case "get_clips": {
      const want = typeof params.track === "string" && params.track ? trackIds(doc, params.track) : null;
      if (want && want.length === 0) throw new Error(`No track is named or numbered ${String(params.track)}.`);
      const from = typeof params.from === "number" ? params.from : -Infinity;
      const to = typeof params.to === "number" ? params.to : Infinity;
      const out: Record<string, unknown>[] = [];
      for (const t of doc.tracks) {
        if (want && !want.includes(t.id)) continue;
        for (const c of t.clips) {
          const media = doc.media.find((m) => m.id === c.media_id);
          const start = c.start / rate;
          const len = clipLength(c, media, rate) / rate;
          if (start + len < from || start > to) continue;
          out.push({
            id: c.id,
            track: t.name,
            trackId: t.id,
            name: c.name,
            startSeconds: round(start),
            lengthSeconds: round(len),
            file: media ? media.path.split(/[\\/]/).pop() : null,
            gainDb: round(c.gain_db, 2),
            muted: c.muted,
            audioType: c.audio_type ?? null,
          });
        }
      }
      const { rows, truncated, total } = pick(out);
      return { total, truncated, clips: rows };
    }
    case "get_markers": {
      const { rows, truncated, total } = pick(
        doc.markers.map((m) => ({
          id: m.id,
          name: m.name,
          kind: m.kind,
          timeSeconds: secondsOf(m.position, rate),
          lengthSeconds: secondsOf(m.duration, rate),
          notes: m.description,
        })),
      );
      return { total, truncated, markers: rows };
    }
    case "get_selection_and_playhead": {
      const sel = doc.view.selection;
      return {
        playheadSeconds: secondsOf(view.playhead(), rate),
        timeSelection: sel ? { startSeconds: secondsOf(sel.start, rate), endSeconds: secondsOf(sel.end, rate) } : null,
        selectedClips: [...view.selectedClips()],
        selectedTrack: view.selectedTrack(),
        selectedMarkers: [...view.selectedMarkers()],
      };
    }
    case "get_loudness": {
      const clipId = typeof params.clip === "string" && params.clip ? params.clip : undefined;
      if (clipId && !doc.tracks.some((t) => t.clips.some((c) => c.id === clipId))) {
        throw new Error(`No clip has the id ${clipId}.`);
      }
      return view.loudness({ clipId });
    }
    default:
      throw new Error(`The editor does not know the tool ${method}.`);
  }
}
