// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

// Keeps the assistant read tools and the fixture the Rust test reads
// (shared-fixtures/assistant-read.json, from src-tauri/src/assistant_read.rs) in step. Write the
// file again with `UPDATE_FIXTURE=1 npx vitest run src/app/assistant/read-fixture`.
import { describe, expect, it } from "vitest";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import type { SessionDoc } from "../../stores/session";
import { answerRead, type ReadView } from "./read-tools";

const FILE = new URL("../../../shared-fixtures/assistant-read.json", import.meta.url);

const clip = (id: string, start: number, extra: Record<string, unknown> = {}) => ({ id, name: `Clip ${id}`, media_id: "m1", start, source_in: 0, source_out: 96_000, gain_db: -3.456, muted: false, ...extra });
const doc = {
  name: "Episode 12",
  sample_rate: 48_000,
  bit_depth: 24,
  loudness_target: -16,
  video: null,
  buses: [{ id: "b1" }],
  media: [
    { id: "m1", path: "C:\\Audio\\host.wav", sample_rate: 48_000 },
    { id: "m2", path: "/home/me/guest.flac", sample_rate: 44_100 },
    { id: "m3", path: "", sample_rate: 0 },
  ],
  tracks: [
    { id: "t1", name: "Host", role: "voice", channels: 1, volume_db: -1.2345, pan: 55.51, muted: false, solo: false, record_armed: true, clips: [clip("c1", 0), clip("c2", 144_000, { audio_type: "dialogue", muted: true }), clip("c9", 500_000, { media_id: "m3", source_out: 48_000 })] },
    { id: "t2", name: "Guest Mic", channels: 2, volume_db: 0, pan: 0, muted: true, solo: true, record_armed: false, clips: [clip("c3", 48_000, { media_id: "m2", source_out: 88_200, stretch: { ratio: 2 } }), clip("c4", 960_000, { source_out: 24_000, looped: { length: 120_000 } })] },
    { id: "t3", name: "Empty", channels: 1, volume_db: 3, pan: -100, muted: false, solo: false, record_armed: false, clips: [] },
  ],
  markers: [
    { id: "k1", name: "Intro", kind: "chapter", position: 0, duration: 0, description: "Start" },
    { id: "k2", name: "Ad", kind: "ad_slot", position: 240_000, duration: 1_440_000, description: "" },
  ],
  view: { selection: { start: 48_000, end: 144_000 } },
} as unknown as SessionDoc;

const noSel = { ...doc, view: {}, video: { path: "v.mp4" }, loudness_target: undefined, buses: undefined } as unknown as SessionDoc;

function view(session: SessionDoc | null): ReadView {
  return {
    session: () => session,
    playhead: () => 100_000,
    selectedClips: () => ["c1", "c3"],
    selectedTrack: () => "t2",
    selectedMarkers: () => ["k1"],
    history: () => ({ baseLabel: "Open", entries: [{ label: "Add Track" }, { label: "Split" }, { label: "Delete" }], position: 2 }),
    actions: () => [{ id: "file.save", path: "File > Save" }, { id: "edit.undo", path: "Edit > Undo" }],
    loudness: async () => ({}),
  };
}

async function build() {
  const calls: [string, Record<string, unknown>][] = [
    ["list_actions", {}], ["get_history", {}], ["get_session", {}], ["get_tracks", {}], ["get_clips", {}], ["get_markers", {}], ["get_selection_and_playhead", {}],
    ["get_clips", { track: "t1" }], ["get_clips", { track: "  guest MIC " }], ["get_clips", { track: "nobody" }], ["get_clips", { from: 1, to: 2 }], ["get_clips", { from: 5 }], ["get_clips", { to: 0.5 }],
    ["get_clips", { track: "Empty" }], ["get_loudness", {}], ["get_loudness", { clip: "c1" }], ["get_loudness", { clip: "zzz" }], ["get_nothing", {}],
  ];
  const cases: unknown[] = [];
  for (const [label, session] of [["full", doc], ["plain", noSel], ["none", null]] as const) {
    for (const [method, params] of calls) {
      let out: unknown;
      try {
        out = { ok: await answerRead(method, params, view(session)) };
      } catch (e) {
        out = { error: (e as Error).message };
      }
      cases.push({ session: label, method, params, out });
    }
  }
  return { docs: { full: doc, plain: noSel }, cases };
}

describe("assistant read tools shared fixture", () => {
  it("matches what the TypeScript answers", async () => {
    const now = JSON.parse(JSON.stringify(await build()));
    if (process.env.UPDATE_FIXTURE || !existsSync(FILE)) writeFileSync(FILE, JSON.stringify(now));
    expect(JSON.parse(readFileSync(FILE, "utf8"))).toEqual(now);
  });
});
