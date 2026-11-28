// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The Waveform editor's document: one audio file, held by the core as a
 * one-track session whose clips are the edit list. It has its own undo
 * history and its own transport, so it never disturbs the multitrack
 * session.
 */

import { editor } from "./editor";
import { writable, type Readable } from "svelte/store";
import { UndoStack } from "../commands";
import type { StashedHistory } from "../commands/undo-stack";
import type { OutputFormat } from "../app/output-format";
import { transportStatus, transportStop, waveApply, waveClose, waveForget, waveNew, waveNewFromClips, waveNewFromMix, type MixdownResult, waveOpen, wavePark, wavePlay, waveRenderCopy, waveResume, waveSave, waveSetView, type WaveDocRaw } from "../app/core";
import { SessionStore, type ClipDoc, type MediaRefDoc, type Op, type SessionDoc, type ViewDoc } from "./session";
import { TransportStore } from "./transport";
import type { SpectralShape } from "../panels/editor/spectrum";
import type { ParkedFile } from "../panels/files/wave-rows";

export interface WaveFile {
  /** The file being edited. */
  path: string;
  /** Container, for example "WAV". Only WAV files save in place. */
  format: string;
  bitDepth: number | null;
  /** Not saved anywhere yet: Save goes to Save As. */
  untitled: boolean;
}

const fileState = writable<WaveFile | null>(null);
let fileValue: WaveFile | null = null;
fileState.subscribe((v) => (fileValue = v));

/** The open file, or null when the Waveform editor is empty. */
export const waveFile: Readable<WaveFile | null> & { current(): WaveFile | null } = {
  subscribe: fileState.subscribe,
  current: () => fileValue,
};

/** The edit list, mirrored from the core. */
export const wave = new SessionStore({
  get: async () => {
    throw new Error("Open a file in the Waveform editor first.");
  },
  apply: (op: Op) => waveApply<Op, SessionDoc>(op),
  setView: (view: ViewDoc) => waveSetView(view),
});

/** Zoom commands of the visible Waveform view, set while it is mounted. */
export const waveZoom: { run: ((kind: "in" | "out" | "full" | "selection" | "amp-in" | "amp-out") => void) | null } = { run: null };

/** Undo history for the Waveform editor's file. */
export const waveHistory = new UndoStack({ baseLabel: "Open" });

/** Play, pause and stop for the Waveform editor's file. */
export const waveTransport = new TransportStore({ play: (from) => wavePlay(from, editor.current().playMode), stop: transportStop, status: transportStatus, stopAtEnd: () => editor.current().playMode !== "loop", skipsSelection: () => editor.current().playMode === "skip" }, wave);
// In the Waveform editor, Stop leaves the cursor where playback stopped, like a file player.
waveTransport.returnOnStop = false;

function adopt(doc: WaveDocRaw<SessionDoc>): void {
  wave.set(doc.session, doc.path);
  fileState.set({ path: doc.path, format: doc.format, bitDepth: doc.bit_depth, untitled: doc.untitled });
}

/**
 * Files set aside when another one was opened, keyed by path, with their
 * undo history. Switching files never asks to save: the edits wait here
 * until the file is opened again, saved, or the app quits.
 */
const parked = new Map<string, { history: StashedHistory; dirty: boolean; format: string; bitDepth: number | null; untitled: boolean }>();

/** Ticks whenever a file is set aside, brought back or dropped, so lists of open files redraw. */
const parkedTick = writable(0);
const bumpParked = () => parkedTick.update((n) => n + 1);
export const waveParkedChanged: Readable<number> = { subscribe: parkedTick.subscribe };

/** The set-aside files, for the Files panel. */
export function parkedFiles(): ParkedFile[] {
  return [...parked.entries()].map(([path, v]) => ({ path, format: v.format, untitled: v.untitled, dirty: v.dirty }));
}

/** Drops one set-aside file and its edits (after the user chose to discard them). */
export async function discardParked(path: string): Promise<void> {
  parked.delete(path);
  await waveForget(path);
  bumpParked();
}

/** Names of set-aside files with unsaved edits. */
export function parkedUnsaved(): string[] {
  return [...parked.entries()].filter(([, v]) => v.dirty).map(([p]) => p.split(/[\\/]/).pop() ?? p);
}

/** Sets the open file aside, if any, leaving the editor empty. */
async function parkCurrent(): Promise<void> {
  const f = fileValue;
  if (!f) return;
  const dirty = waveHistory.current.dirty;
  const history = await waveHistory.stash();
  await wavePark();
  parked.set(f.path, { history, dirty, format: f.format, bitDepth: f.bitDepth, untitled: f.untitled });
  fileState.set(null);
  bumpParked();
}

/** Opens a file. The one open now is set aside with its edits, not closed. */
export async function openWaveFile(path: string): Promise<void> {
  if (fileValue?.path === path) return;
  spectralSelection.set(null);
  await waveTransport.stop();
  await parkCurrent();
  const back = parked.get(path);
  const kept = back ? await waveResume<SessionDoc>(path) : null;
  if (back && kept) {
    parked.delete(path);
    bumpParked();
    adopt(kept);
    await waveHistory.restore(back.history);
    return;
  }
  parked.delete(path);
  bumpParked();
  const doc = await waveOpen<SessionDoc>(path);
  adopt(doc);
  await waveHistory.clear("Open");
}

/** True when `path` is the open file or a set-aside one. */
function isOpenWave(path: string): boolean {
  return fileValue?.path === path || parked.has(path);
}

/**
 * Paths about to be placed in a multitrack session. A file open in the
 * Waveform editor that is new or has unsaved edits is replaced by a
 * rendered copy that holds what the editor shows; every other path stays.
 */
export async function resolveForPlacing(paths: string[]): Promise<string[]> {
  const out: string[] = [];
  for (const p of paths) {
    const dirty = fileValue?.path === p ? waveHistory.current.dirty : parked.get(p)?.dirty;
    out.push(isOpenWave(p) && dirty ? await waveRenderCopy(p) : p);
  }
  return out;
}

/** Drops every set-aside file and its edits (after the user chose to discard them). */
export async function forgetParked(): Promise<void> {
  for (const p of [...parked.keys()]) {
    parked.delete(p);
    await waveForget(p);
  }
  bumpParked();
}

let untitledCount = 0;

/** Paste to New File: a new untitled file made from clips placed from 0. */
export async function newWaveFromClips(sampleRate: number, clips: ClipDoc[], media: MediaRefDoc[]): Promise<void> {
  spectralSelection.set(null);
  await waveTransport.stop();
  await parkCurrent();
  const channels = Math.min(2, Math.max(1, ...media.map((m) => m.channels)));
  untitledCount += 1;
  const doc = await waveNewFromClips<SessionDoc, ClipDoc, MediaRefDoc>(`Untitled ${untitledCount}`, sampleRate, channels, clips, media);
  adopt(doc);
  await waveHistory.clear("New");
  // A new file is unsaved work.
  await waveHistory.markUnsaved();
}

/** Mix Down to New File: the session's mix as a new untitled file. Null when cancelled. */
export async function newWaveFromMix(name: string, request: { range?: [number, number]; clips?: string[]; realtime?: boolean }): Promise<MixdownResult | null> {
  spectralSelection.set(null);
  await waveTransport.stop();
  const made = await waveNewFromMix<SessionDoc>(name, request);
  if (!made) return null;
  await parkCurrent();
  adopt(made.doc);
  await waveHistory.clear("New");
  // A new file is unsaved work.
  await waveHistory.markUnsaved();
  return made.result;
}

/** File > New Audio File: an empty untitled file. */
export async function newEmptyWaveFile(name: string, sampleRate: number, channels: number, bitDepth: number): Promise<void> {
  spectralSelection.set(null);
  await waveTransport.stop();
  await parkCurrent();
  const doc = await waveNew<SessionDoc>(name, sampleRate, channels, bitDepth);
  adopt(doc);
  await waveHistory.clear("New");
}

export async function closeWaveFile(): Promise<void> {
  spectralSelection.set(null);
  await waveTransport.stop();
  await waveClose();
  fileState.set(null);
  await waveHistory.clear("Open");
}

/** True when the file is a WAV, the only kind saved in place. */
export function savesInPlace(f: WaveFile | null): boolean {
  return !!f && !f.untitled && ["WAV", "FLAC", "MP3"].includes(f.format.toUpperCase());
}

/** Set while a save swaps in its fresh document, so the Waveform view does not treat it as a newly opened file. */
export const keepView = { once: false };

/**
 * Saves the edits. Null `path` replaces the open file; a path writes a
 * new file and the editor moves to it. Either way the edit list starts
 * fresh on the saved audio, so the history is cleared.
 */
export async function saveWaveFile(path: string | null, bitDepth: number | null = null, format: OutputFormat | null = null): Promise<void> {
  await waveTransport.stop();
  const doc = await waveSave<SessionDoc>(path, bitDepth, format);
  // Saving hands back a fresh document. The view keeps the zoom and place the user had, instead of refitting as a newly opened file would.
  const view = wave.current?.view ?? null;
  keepView.once = view !== null;
  adopt(doc);
  if (view) wave.setView(view);
  await waveHistory.clear(path ? "Saved As" : "Saved");
  keepView.once = false;
}

/** The current spectral selection in the Waveform editor: boxes, lassos and brush strokes. Null when none. */
export const spectralSelection = writable<readonly SpectralShape[] | null>(null);

/**
 * Which channel the spectral selection was drawn on, when the left and right
 * Spectrum views are stacked: 0 left, 1 right. Null when it follows the
 * channel switches (one Spectrum view, or a selection drawn before stacking).
 */
export const spectralChannel = writable<number | null>(null);

/** While Play Selected Area plays: where it is now, in samples of the open file. Null when it is not playing. */
export const spectralAudition = writable<number | null>(null);
