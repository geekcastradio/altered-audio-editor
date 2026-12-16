// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { answerChange, type ChangeView } from "./change-tools";
import type { Op, SessionDoc } from "../../stores/session";

function doc(): SessionDoc {
  return {
    name: "Episode 12",
    sample_rate: 48000,
    markers: [
      { id: "k1", name: "Intro", kind: "chapter", position: 48000, duration: 0, description: "Start", chapter: null, contracted_duration: null },
      { id: "k2", name: "Outro", kind: "cue", position: 96000, duration: 0, description: "", chapter: null, contracted_duration: null },
    ],
  } as unknown as SessionDoc;
}

function make(over: Partial<ChangeView> = {}) {
  const edits: { label: string; op: Op }[] = [];
  const v: ChangeView = {
    session: () => doc(),
    playhead: () => 24000,
    recording: () => false,
    newId: () => "new1",
    edit: async (label, op) => void edits.push({ label, op }),
    ...over,
  };
  return { v, edits };
}

describe("assistant change tools: markers", () => {
  it("adds a marker at the playhead as one labelled edit", async () => {
    const { v, edits } = make();
    const r = (await answerChange("add_marker", { name: "Ad break" }, v)) as { id: string; timeSeconds: number };
    expect(r).toEqual({ id: "new1", name: "Ad break", timeSeconds: 0.5 });
    expect(edits).toHaveLength(1);
    expect(edits[0]!.label).toBe("Assistant: Add Marker");
    expect(edits[0]!.op).toMatchObject({ op: "add_markers", markers: [{ id: "new1", name: "Ad break", position: 24000, duration: 0, kind: "cue" }] });
  });

  it("adds a chapter region at a given time with notes", async () => {
    const { v, edits } = make();
    await answerChange("add_marker", { timeSeconds: 2, lengthSeconds: 1.5, kind: "chapter", notes: "Cold open" }, v);
    expect(edits[0]!.op).toMatchObject({ markers: [{ position: 96000, duration: 72000, kind: "chapter", description: "Cold open" }] });
  });

  it("refuses bad input without editing", async () => {
    const { v, edits } = make();
    await expect(answerChange("add_marker", { timeSeconds: -1 }, v)).rejects.toThrow(/seconds/);
    await expect(answerChange("add_marker", { kind: "ad_slot" }, v)).rejects.toThrow(/kind/);
    await expect(answerChange("add_marker", { name: "x".repeat(201) }, v)).rejects.toThrow(/200/);
    await expect(answerChange("update_marker", { id: "nope", name: "a" }, v)).rejects.toThrow(/No marker/);
    await expect(answerChange("update_marker", { id: "k1" }, v)).rejects.toThrow(/Nothing to change/);
    await expect(answerChange("remove_markers", { ids: [] }, v)).rejects.toThrow(/ids/);
    await expect(answerChange("remove_markers", { ids: ["k1", "nope"] }, v)).rejects.toThrow(/No marker/);
    await expect(answerChange("delete_clips", {}, v)).rejects.toThrow(/no change tool/);
    expect(edits).toHaveLength(0);
  });

  it("updates only what was given", async () => {
    const { v, edits } = make();
    const r = await answerChange("update_marker", { id: "k1", name: "Welcome", timeSeconds: 3 }, v);
    expect(r).toEqual({ id: "k1", changed: ["name", "position"] });
    expect(edits[0]!.label).toBe("Assistant: Edit Marker");
    expect(edits[0]!.op).toEqual({ op: "set_markers", changes: [{ id: "k1", name: "Welcome", position: 144000 }] });
  });

  it("removes markers in one step", async () => {
    const { v, edits } = make();
    expect(await answerChange("remove_markers", { ids: ["k1", "k2"] }, v)).toEqual({ removed: 2 });
    expect(edits).toHaveLength(1);
    expect(edits[0]!.label).toBe("Assistant: Remove 2 Markers");
    expect(edits[0]!.op).toEqual({ op: "remove_markers", ids: ["k1", "k2"] });
  });

  it("waits while recording and needs a session", async () => {
    const rec = make({ recording: () => true });
    await expect(answerChange("add_marker", {}, rec.v)).rejects.toThrow(/recording/);
    const none = make({ session: () => null });
    await expect(answerChange("add_marker", {}, none.v)).rejects.toThrow(/No session/);
    expect(rec.edits.length + none.edits.length).toBe(0);
  });
});

describe("assistant change tools: tracks", () => {
  const withTracks = () =>
    make({ session: () => ({ ...doc(), tracks: [{ id: "t1", name: "Host" }] }) as unknown as SessionDoc });

  it("changes mute, solo, level and pan as one labelled edit", async () => {
    const { v, edits } = withTracks();
    const r = (await answerChange("update_track", { id: "t1", muted: true, volumeDb: -6, pan: -0.5, name: "Steve" }, v)) as { changed: string[] };
    expect(r.changed.sort()).toEqual(["muted", "name", "pan", "volume_db"]);
    expect(edits).toHaveLength(1);
    expect(edits[0]!.label).toBe("Assistant: Edit Track");
    expect(edits[0]!.op).toEqual({ op: "set_track", id: "t1", changes: { name: "Steve", muted: true, volume_db: -6, pan: -0.5 } });
  });

  it("refuses bad input without editing", async () => {
    const { v, edits } = withTracks();
    await expect(answerChange("update_track", {}, v)).rejects.toThrow(/track id/);
    await expect(answerChange("update_track", { id: "nope", muted: true }, v)).rejects.toThrow(/No track/);
    await expect(answerChange("update_track", { id: "t1" }, v)).rejects.toThrow(/Nothing to change/);
    await expect(answerChange("update_track", { id: "t1", volumeDb: 40 }, v)).rejects.toThrow(/volumeDb/);
    await expect(answerChange("update_track", { id: "t1", pan: 2 }, v)).rejects.toThrow(/pan/);
    await expect(answerChange("update_track", { id: "t1", muted: "yes" }, v)).rejects.toThrow(/true or false/);
    expect(edits).toHaveLength(0);
  });

  it("waits while recording", async () => {
    const { v } = make({ recording: () => true, session: () => ({ ...doc(), tracks: [{ id: "t1", name: "Host" }] }) as unknown as SessionDoc });
    await expect(answerChange("update_track", { id: "t1", muted: true }, v)).rejects.toThrow(/recording/);
  });
});
