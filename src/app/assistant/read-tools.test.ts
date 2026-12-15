// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { answerRead, LIMIT, type ReadView } from "./read-tools";
import type { SessionDoc } from "../../stores/session";

const clip = (id: string, start: number, len: number) => ({
  id,
  name: id,
  media_id: "m1",
  start,
  source_in: 0,
  source_out: len,
  gain_db: 0,
  muted: false,
  locked: false,
  color: null,
  fade_in: { length: 0, shape: "linear", curve: 0 },
  fade_out: { length: 0, shape: "linear", curve: 0 },
});

function doc(): SessionDoc {
  return {
    name: "Episode 12",
    sample_rate: 48000,
    bit_depth: 24,
    media: [{ id: "m1", path: "C:\\Shows\\host.wav", relative_path: null, sample_rate: 48000, channels: 1, length: 480000 }],
    tracks: [
      { id: "t1", name: "Host", role: "standard", channels: "mono", volume_db: -1.234, pan: 0, muted: false, solo: false, record_armed: false, clips: [clip("c1", 0, 48000), clip("c2", 96000, 48000)] },
      { id: "t2", name: "Guest", role: "guest", channels: "mono", volume_db: 0, pan: 0, muted: true, solo: false, record_armed: false, clips: [clip("c3", 48000, 96000)] },
    ],
    markers: [{ id: "k1", name: "Intro", kind: "chapter", position: 48000, duration: 0, description: "Start", chapter: null, contracted_duration: null }],
    view: { selection: { start: 24000, end: 72000 } },
    libraries: [],
  } as unknown as SessionDoc;
}

function view(d: SessionDoc | null = doc()): ReadView {
  return {
    session: () => d,
    playhead: () => 120000,
    selectedClips: () => ["c1"],
    selectedTrack: () => "t1",
    selectedMarkers: () => [],
    history: () => ({ baseLabel: "Open", entries: [{ label: "Split" }, { label: "Delete" }], position: 1 }),
    actions: () => [{ id: "file.save", path: "File > Save" }],
    loudness: async (r) => ({ integrated: r.clipId ? -20 : -16 }),
  };
}

describe("assistant read tools", () => {
  it("summarises the session in seconds", async () => {
    const r = (await answerRead("get_session", {}, view())) as Record<string, unknown>;
    expect(r.name).toBe("Episode 12");
    expect(r.lengthSeconds).toBe(3);
    expect(r.trackCount).toBe(2);
  });

  it("lists tracks with rounded levels", async () => {
    const r = (await answerRead("get_tracks", {}, view())) as { tracks: { volumeDb: number; muted: boolean }[] };
    expect(r.tracks[0]!.volumeDb).toBe(-1.23);
    expect(r.tracks[1]!.muted).toBe(true);
  });

  it("filters clips by track name or time range", async () => {
    const byTrack = (await answerRead("get_clips", { track: "guest" }, view())) as { clips: { id: string; file: string }[] };
    expect(byTrack.clips.map((c) => c.id)).toEqual(["c3"]);
    expect(byTrack.clips[0]!.file).toBe("host.wav");
    const byTime = (await answerRead("get_clips", { from: 2.5, to: 4 }, view())) as { clips: { id: string }[] };
    expect(byTime.clips.map((c) => c.id)).toEqual(["c2", "c3"]);
    await expect(answerRead("get_clips", { track: "Nobody" }, view())).rejects.toThrow(/No track/);
  });

  it("cuts long lists and says so", async () => {
    const d = doc();
    d.tracks[0]!.clips = Array.from({ length: LIMIT + 5 }, (_, i) => clip(`x${i}`, i * 10, 10));
    const r = (await answerRead("get_clips", {}, view(d))) as { clips: unknown[]; truncated: boolean; total: number };
    expect(r.clips).toHaveLength(LIMIT);
    expect(r.truncated).toBe(true);
    expect(r.total).toBe(LIMIT + 6);
  });

  it("reports markers, selection and playhead", async () => {
    const m = (await answerRead("get_markers", {}, view())) as { markers: { timeSeconds: number }[] };
    expect(m.markers[0]!.timeSeconds).toBe(1);
    const s = (await answerRead("get_selection_and_playhead", {}, view())) as Record<string, unknown>;
    expect(s.playheadSeconds).toBe(2.5);
    expect(s.timeSelection).toEqual({ startSeconds: 0.5, endSeconds: 1.5 });
    expect(s.selectedClips).toEqual(["c1"]);
  });

  it("reads loudness for the session or one clip", async () => {
    expect(await answerRead("get_loudness", {}, view())).toEqual({ integrated: -16 });
    expect(await answerRead("get_loudness", { clip: "c2" }, view())).toEqual({ integrated: -20 });
    await expect(answerRead("get_loudness", { clip: "zzz" }, view())).rejects.toThrow(/No clip/);
  });

  it("lists history and actions without a session", async () => {
    const h = (await answerRead("get_history", {}, view(null))) as { applied: number; entries: { applied: boolean }[] };
    expect(h.applied).toBe(1);
    expect(h.entries.map((e) => e.applied)).toEqual([true, false]);
    const a = (await answerRead("list_actions", {}, view(null))) as { actions: unknown[] };
    expect(a.actions).toHaveLength(1);
  });

  it("says plainly when no session is open and refuses unknown tools", async () => {
    await expect(answerRead("get_session", {}, view(null))).rejects.toThrow("No session is open.");
    await expect(answerRead("delete_everything", {}, view())).rejects.toThrow(/does not know/);
  });
});
