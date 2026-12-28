// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { UndoStack } from "../commands";
import { MediaPool } from "../stores/media-pool";
import { SessionStore, type SessionDoc } from "../stores/session";
import type { Recoverable, SessionResult } from "./core";
import { displayName, isAudioFile, isBlank, isProjectFile, otioSummary, planOpen, SessionFiles, sesxSummary, type Choice, type SessionFileBackend } from "./session-files";

function doc(name = "Untitled Session", media: SessionDoc["media"] = []): SessionDoc {
  return {
    format: "altaudio.session",
    schema_version: 1,
    id: `id-${name}`,
    name,
    sample_rate: 48000,
    bit_depth: 32,
    media,
    tracks: [],
    markers: [],
    view: { samples_per_pixel: 1024, scroll: 0, scroll_y: 0, playhead: 0, selection: null },
    libraries: [],
  };
}

const result = (session: SessionDoc, path: string | null, missing: string[] = []): SessionResult<SessionDoc> => ({
  session,
  path,
  missing,
});

/** A session with something in it worth saving (a marker). */
const withContent = (d: SessionDoc): SessionDoc => ({ ...d, markers: [{ id: "mk", name: "Intro", kind: "cue", start: 0 } as unknown as SessionDoc["markers"][number]] });

function setup(opts: { limit?: number; choice?: Choice; pickSave?: string | null; recoverable?: Recoverable[]; recover?: boolean; blank?: boolean } = {}) {
  const calls: string[] = [];
  let recent: string[] = [];
  const notices: string[] = [];
  let savedPath: string | null = null;
  const backend: SessionFileBackend = {
    create: async () => (calls.push("create"), result(doc(), null)),
    save: async (path, media, _libs) => {
      calls.push(`save:${path}:${media.length}`);
      savedPath = path ?? savedPath;
      return result(doc("Ep"), savedPath);
    },
    restoreBackup: async (b) => (calls.push(`restore:${b}`), "C:\\Shows\\Ep.altaudio"),
    open: async (path) => (
      calls.push(`open:${path}`),
      result(doc("Opened", [{ id: "m1", path: "C:\\a.wav", relative_path: null, sample_rate: 48000, channels: 2, length: 10 }]), path, ["m1"])
    ),
    autosave: async (media) => void calls.push(`autosave:${media.length}`),
    clearAutosave: async () => void calls.push("clear"),
    recoverable: async () => opts.recoverable ?? [],
    recover: async (p) => (calls.push(`recover:${p}`), result(doc("Recovered"), "C:\\Shows\\R.altaudio")),
    discardRecovery: async (id) => void calls.push(`discard:${id}`),
    pickSave: async () => (opts.pickSave === undefined ? "C:\\Shows\\New.altaudio" : opts.pickSave),
    pickOpen: async () => "C:\\Shows\\Picked.altaudio",
    pickSesx: async () => "C:\\Shows\\EP440.sesx",
    pickImport: async () => "C:\\Shows\\EP440.sesx",
    importSesx: async (p) => (
      calls.push(`sesx:${p}`),
      { ...result(doc("EP440"), null), report: { tracks: 6, clips: 6, skippedEffects: 19, missingFiles: ["M:\\x.wav"] } }
    ),
  };
  const session = new SessionStore({
    get: async () => ({ session: doc(), path: null }),
    apply: async () => {
      throw new Error("unused");
    },
    setView: async () => {},
  });
  session.set(opts.blank ? doc() : withContent(doc()), null);
  const pool = new MediaPool({ expand: async (p) => p, probe: async () => ({ path: "", name: "", format: "WAV", codec: "PCM", sampleRate: 48000, channels: 2, length: 10, bitDepth: 16, fileSize: 1 }) });
  const stack = new UndoStack();
  const files = new SessionFiles({
    backend,
    session,
    pool,
    stack,
    askSave: async () => opts.choice ?? "save",
    askRecover: async () => opts.recover ?? true,
    recent: { get: () => recent, set: (v) => (recent = v) },
    ...(opts.limit !== undefined ? { recentLimit: () => opts.limit! } : {}),
    notice: (t) => void notices.push(t),
  });
  const makeDirty = () => stack.execute({ label: "Edit", do() {}, undo() {} });
  return { files, calls, session, stack, pool, notices, recent: () => recent, makeDirty };
}

describe("SessionFiles", () => {
  it("restores a backup over the session file, reads it again and says where the old one went", async () => {
    const { files, calls, session, stack, notices } = setup();
    session.set(withContent(doc()), "C:\\Shows\\Ep.altaudio");
    expect(await files.restoreBackup("C:\\Shows\\Backups\\Ep 2026-10-19 093000.altaudio")).toBe(true);
    expect(calls).toEqual(["restore:C:\\Shows\\Backups\\Ep 2026-10-19 093000.altaudio", "open:C:\\Shows\\Ep.altaudio"]);
    expect(session.path).toBe("C:\\Shows\\Ep.altaudio");
    expect(stack.current.dirty).toBe(false);
    expect(notices.at(-1)).toMatch(/before-restore copy/);
  });

  it("does nothing for a session that was never saved", async () => {
    const { files, calls } = setup();
    expect(await files.restoreBackup("C:\\x.altaudio")).toBe(false);
    expect(calls).toEqual([]);
  });

  it("leaves everything alone when unsaved changes are kept", async () => {
    const { files, calls, session, makeDirty } = setup({ choice: "cancel" });
    session.set(withContent(doc()), "C:\\Shows\\Ep.altaudio");
    await makeDirty();
    expect(await files.restoreBackup("C:\\x.altaudio")).toBe(false);
    expect(calls.some((c) => c.startsWith("restore:"))).toBe(false);
  });

  it("imports a .sesx session as unsaved work and says what came across", async () => {
    const { files, calls, stack, notices, session } = setup();
    expect(await files.importSesx()).toBe(true);
    expect(calls).toEqual(["sesx:C:\\Shows\\EP440.sesx"]);
    expect(session.path).toBeNull();
    expect(stack.current.dirty).toBe(true);
    expect(notices.at(-1)).toBe(
      "Imported 6 tracks and 6 clips. 19 built-in effects were left out; rebuild them in Voice Chain. 1 media file was not found.",
    );
  });

  it("says kept effects are written back on a .sesx export", () => {
    const text = sesxSummary({
      tracks: 1,
      clips: 1,
      skippedEffects: 2,
      skippedNames: ["DeNoise"],
      keptEffects: 2,
      missingFiles: [],
    } as never);
    expect(text).toContain("left out (DeNoise); rebuild them in Voice Chain.");
    expect(text).toContain("kept in the session and written back if you export it as .sesx");
  });

  it("lists an imported .sesx in Open Recent and imports it again from there", async () => {
    const { files, calls, recent } = setup();
    await files.importSesx();
    expect(recent()[0]).toBe("C:\\Shows\\EP440.sesx");
    calls.length = 0;
    expect(await files.open("C:\\Shows\\EP440.sesx")).toBe(true);
    expect(calls).toContain("sesx:C:\\Shows\\EP440.sesx");
    expect(calls.some((c) => c.startsWith("open:"))).toBe(false);
    expect(recent()[0]).toBe("C:\\Shows\\EP440.sesx");
    expect(recent().filter((p) => p.endsWith("EP440.sesx"))).toHaveLength(1);
  });

  it("keeps as many recent files as the limit says, newest first", () => {
    const { files, recent } = setup({ limit: 3 });
    for (const n of ["a", "b", "c", "d"]) files.noteRecent(`C:\\Audio\\${n}.wav`);
    expect(recent()).toEqual(["C:\\Audio\\d.wav", "C:\\Audio\\c.wav", "C:\\Audio\\b.wav"]);
    files.noteRecent("C:\\audio\\B.WAV");
    expect(recent()[0]).toBe("C:\\audio\\B.WAV");
    expect(recent()).toHaveLength(3);
  });

  it("names the window after the file and marks unsaved changes", async () => {
    const { files, makeDirty } = setup();
    expect(files.title()).toBe("Untitled Session - Altered Audio Editor");
    await makeDirty();
    expect(files.title()).toBe("Untitled Session * - Altered Audio Editor");
    expect(displayName("C:\\Shows\\Show 440.altaudio", null)).toBe("Show 440");
  });

  it("the blank session the app opened with is not one to save", async () => {
    const { files, calls, makeDirty, session } = setup({ blank: true });
    await session.load();
    // Files imported into the Files panel only: no star, no question, no recovery copy.
    await makeDirty();
    expect(files.dirty).toBe(true);
    expect(files.unsaved).toBe(false);
    expect(files.title()).toBe("Untitled Session - Altered Audio Editor");
    expect(await files.autosaveNow()).toBe(false);
    expect(await files.newSession()).toBe(true);
    expect(calls).toEqual(["create"]);
    expect(isBlank(withContent(doc()))).toBe(false);
  });

  it("a new session, or a track added, is a real session (tester report: tracks would not show)", async () => {
    const { files, session, makeDirty } = setup({ blank: true });
    await session.load();
    expect(session.isScratch()).toBe(true);
    // A track added to the launch session ends it being scratch.
    session.set({ ...doc(), tracks: [{ id: "t1", name: "Track 1", clips: [] } as unknown as SessionDoc["tracks"][number]] });
    expect(session.isScratch()).toBe(false);
    // So does a session made with New Session, even with nothing in it.
    await files.newSession();
    expect(session.current?.id).toBe("id-Untitled Session");
    session.set({ ...doc(), id: "fresh" });
    await makeDirty();
    expect(session.isScratch()).toBe(false);
    expect(files.unsaved).toBe(true);
  });

  it("asks where to save the first time, then saves in place", async () => {
    const { files, calls, session, stack, makeDirty, recent } = setup();
    await makeDirty();
    expect(await files.save()).toBe(true);
    expect(calls).toEqual(["save:C:\\Shows\\New.altaudio:0"]);
    expect(session.path).toBe("C:\\Shows\\New.altaudio");
    expect(stack.current.dirty).toBe(false);
    await files.save();
    expect(calls[1]).toBe("save:null:0");
    expect(recent()).toEqual(["C:\\Shows\\New.altaudio"]);
  });

  it("cancelling the save dialog keeps the changes", async () => {
    const { files, calls, makeDirty, stack } = setup({ pickSave: null });
    await makeDirty();
    expect(await files.save()).toBe(false);
    expect(calls).toEqual([]);
    expect(stack.current.dirty).toBe(true);
  });

  it("asks before replacing unsaved work and respects Cancel", async () => {
    const { files, calls, makeDirty } = setup({ choice: "cancel" });
    await makeDirty();
    expect(await files.newSession()).toBe(false);
    expect(calls).toEqual([]);
  });

  it("Don't Save drops the recovery copy and continues", async () => {
    const { files, calls, makeDirty, stack } = setup({ choice: "discard" });
    await makeDirty();
    expect(await files.open()).toBe(true);
    expect(calls).toEqual(["clear", "open:C:\\Shows\\Picked.altaudio"]);
    expect(stack.current.entries).toHaveLength(0);
    expect(stack.current.baseLabel).toBe("Open");
  });

  it("opening fills the Files panel and reports missing media", async () => {
    const { files, pool, notices } = setup();
    await files.open("C:\\Shows\\Ep.altaudio");
    expect(pool.current.items.map((i) => i.id)).toEqual(["m1"]);
    expect(notices[0]).toMatch(/1 media file was not found/);
  });

  it("autosaves only when there are unsaved changes", async () => {
    const { files, calls, makeDirty } = setup();
    expect(await files.autosaveNow()).toBe(false);
    await makeDirty();
    expect(await files.autosaveNow()).toBe(true);
    expect(calls).toEqual(["autosave:0"]);
  });

  it("recovers an autosave as unsaved work, or discards it", async () => {
    const rec: Recoverable = {
      autosave: "/data/autosave/x.altaudio",
      note: { session_id: "x", name: "Ep", original_path: null, saved_at: "2026-10-14T03:00:00Z" },
    };
    const yes = setup({ recoverable: [rec], recover: true });
    await yes.files.checkRecovery();
    expect(yes.calls).toEqual(["recover:/data/autosave/x.altaudio"]);
    expect(yes.stack.current.dirty).toBe(true);
    expect(yes.session.current?.name).toBe("Recovered");

    const no = setup({ recoverable: [rec], recover: false });
    await no.files.checkRecovery();
    expect(no.calls).toEqual(["discard:x"]);
  });
});

describe("Import Session", () => {
  it("uses one picker and the importer that matches the file", async () => {
    const { files, calls, session } = setup();
    expect(await files.importSession()).toBe(true);
    expect(calls).toEqual(["sesx:C:\\Shows\\EP440.sesx"]);
    expect(session.path).toBeNull();
  });

  it("knows which files are sessions or projects from other editors", () => {
    for (const f of ["a.sesx", "B.RPP", "c.aup3", "d.AUP4", "e.otio", "f.dawproject", "g.aaf"]) expect(isProjectFile(f)).toBe(true);
    for (const f of ["a.altaudio", "b.wav", "c.aup", "d.otio.txt"]) expect(isProjectFile(f)).toBe(false);
  });
});

describe("planOpen", () => {
  it("sorts picked files by type", () => {
    expect(planOpen(["C:/a/EP1.altaudio", "C:/a/host.WAV", "C:/a/old.sesx", "C:/a/notes.txt", "C:/a/b.altaudio", "C:/a/g.mp3"])).toEqual({
      session: "C:/a/EP1.altaudio",
      sesx: null,
      audio: ["C:/a/host.WAV", "C:/a/g.mp3"],
      video: [],
      skipped: ["C:/a/notes.txt", "C:/a/b.altaudio", "C:/a/old.sesx"],
    });
    expect(planOpen(["/x/old.sesx", "/x/a.flac"])).toEqual({ session: null, sesx: "/x/old.sesx", audio: ["/x/a.flac"], video: [], skipped: [] });
  });

  it("treats an older .ses session like a .sesx (dropped or opened from the file manager)", () => {
    expect(planOpen(["C:/a/garden.ses", "C:/a/a.wav"])).toEqual({ session: null, sesx: "C:/a/garden.ses", audio: ["C:/a/a.wav"], video: [], skipped: [] });
    expect(planOpen(["C:/a/one.ses", "C:/a/two.sesx"]).skipped).toEqual(["C:/a/two.sesx"]);
  });

  it("sets files that may hold a picture aside for the video check", () => {
    expect(planOpen(["/x/ep.MP4", "/x/b.mov", "/x/a.flac"])).toEqual({
      session: null,
      sesx: null,
      audio: ["/x/a.flac"],
      video: ["/x/ep.MP4", "/x/b.mov"],
      skipped: [],
    });
  });
});

describe("several open sessions", () => {
  it("sets the session in front aside on Open, switches back with its history, and closes to the next one", async () => {
    const { files, session, stack, makeDirty } = setup();
    const parked = new Map<string, { s: SessionDoc; p: string | null }>();
    const b = (files as unknown as { d: { backend: SessionFileBackend } }).d.backend;
    b.park = async () => void parked.set(session.current!.id, { s: session.current!, p: session.path });
    b.resume = async (id) => {
      const x = parked.get(id)!;
      parked.delete(id);
      return result(x.s, x.p);
    };
    await makeDirty();
    const first = session.current!.id;
    expect(await files.open("C:\\Shows\\Two.altaudio")).toBe(true);
    expect(files.others.map((o) => o.id)).toEqual([first]);
    expect(files.others[0]!.dirty).toBe(true);
    expect(stack.current.dirty).toBe(false);

    // Back to the first: its unsaved edit comes with it.
    expect(await files.switchTo(first)).toBe(true);
    expect(session.current!.id).toBe(first);
    expect(stack.current.canUndo).toBe(true);
    expect(files.others.map((o) => o.name)).toEqual(["Two"]);

    // Opening the second again just brings it to the front.
    expect(await files.open("C:\\Shows\\Two.altaudio")).toBe(true);
    expect(files.others.map((o) => o.id)).toEqual([first]);

    // Closing the one in front brings the other back.
    expect(await files.close()).toBe(true);
    expect(session.current!.id).toBe(first);
    expect(files.others).toEqual([]);
  });
  it("never lists the session in front a second time while another is being set aside (each_key_duplicate)", async () => {
    const { files, session } = setup();
    const parked = new Map<string, { s: SessionDoc; p: string | null }>();
    const b = (files as unknown as { d: { backend: SessionFileBackend; onSessions?: () => void } }).d.backend;
    b.park = async () => void parked.set(session.current!.id, { s: session.current!, p: session.path });
    b.resume = async (id) => {
      const x = parked.get(id)!;
      parked.delete(id);
      return result(x.s, x.p);
    };
    b.open = async (p) => result(withContent(doc(p)), p);
    const seen: string[][] = [];
    (files as unknown as { d: { onSessions?: () => void } }).d.onSessions = () => {
      const ids = [session.current!.id, ...files.others.map((o) => o.id)];
      seen.push(ids);
    };
    await files.open("C:\\Shows\\Two.altaudio");
    await files.open("C:\\Shows\\Three.altaudio");
    await files.switchTo(files.others[0]!.id);
    expect(seen.length).toBeGreaterThan(0);
    for (const ids of seen) expect(new Set(ids).size).toBe(ids.length);
  });
});

describe("planOpen with .mkv", () => {
  it("tries an .mkv as video first, and it is also a file whose sound can be opened", () => {
    const plan = planOpen(["C:\\Clips\\scene.MKV", "C:\\Clips\\take.wav"]);
    expect(plan.video).toEqual(["C:\\Clips\\scene.MKV"]);
    expect(plan.audio).toEqual(["C:\\Clips\\take.wav"]);
    expect(isAudioFile("scene.mkv")).toBe(true);
    expect(isAudioFile("scene.mov")).toBe(true);
    expect(isAudioFile("scene.m4v")).toBe(true);
  });
});

describe("Open Recent", () => {
  it("holds audio files beside sessions, newest first, each once", () => {
    const { files, recent } = setup();
    files.noteRecent("C:\\Audio\\a.wav");
    files.noteRecent("C:\\Shows\\Ep.altaudio");
    files.noteRecent("c:/audio/A.wav");
    expect(recent()).toEqual(["c:/audio/A.wav", "C:\\Shows\\Ep.altaudio"]);
    files.forgetRecent("C:\\Shows\\Ep.altaudio");
    expect(recent()).toEqual(["c:/audio/A.wav"]);
  });
});

describe("sesxSummary", () => {
  it("mentions markers only when some came across", () => {
    const base = { tracks: 2, clips: 3, skippedEffects: 0, missingFiles: [] };
    expect(sesxSummary(base)).not.toContain("marker");
    expect(sesxSummary({ ...base, markers: 1 })).toContain("1 marker came across.");
    expect(sesxSummary({ ...base, markers: 4 })).toContain("4 markers came across.");
  });
});

describe("otioSummary", () => {
  it("names what came across and what did not", () => {
    const text = otioSummary({ tracks: 2, clips: 5, markers: 1, leftOut: ["transitions"], missingFiles: ["a.wav"] });
    expect(text).toBe("Imported 2 tracks and 5 clips. 1 marker came across. Left out: transitions. 1 media file was not found.");
  });
});
