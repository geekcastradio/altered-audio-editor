// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Clip > Remove Music: which selected clips can be split, how the kept part replaces each clip,
 * and the notice afterwards. The splitting is done by the separator program; this decides what
 * to ask for and builds one edit.
 */

import type { RemoverFiles, RemoverStatus } from "./core";
import type { ClipDoc, Op } from "../stores/session";

/** Which part of the recording to keep. */
export type Keep = "voice" | "music";

/** What Remove Music splits: the selected clips of the open session, or recordings from disk. */
export type Source = "clips" | "files";

/** What the new files are saved as. FLAC is lossless at about half the size of a WAV. */
export type FileFormat = "wav" | "flac" | "mp3" | "m4a";

export const FILE_FORMATS: readonly { id: FileFormat; label: string }[] = [
  { id: "wav", label: "WAV (largest, no loss)" },
  { id: "flac", label: "FLAC (about half the size, no loss)" },
  { id: "mp3", label: "MP3 (smallest, a little loss)" },
  { id: "m4a", label: "M4A, AAC (small, a little loss)" },
];

/** The title the progress card shows for a step that has no percentage. */
export function stageTitle(stage: string, file: number | null, total: number): string {
  const of = total > 1 && file !== null ? ` ${file + 1} of ${total}` : "";
  if (stage === "preparing") return `Reading recording${of} for the separator (a long episode takes a few minutes)`;
  if (stage === "saving") return `Saving recording${of} in its new format`;
  return "Splitting a recording into voice and music";
}

/** The page where the model file is downloaded by hand. The app never downloads it. */
export const MODEL_PAGE = "https://huggingface.co/set-soft/audio_separation/tree/main/Demucs";

/** A model the Music Remover can run. More are added here when they are built; the window lists them all. */
export interface SeparatorModel {
  id: string;
  name: string;
  /** How big the file is, for the card. */
  size: string;
  /** What it splits a recording into. */
  makes: string;
  /** Who made it and what it is trained for. */
  about: string;
  /** What is known about the licence of the trained file, in plain words. */
  licence: string;
  /** Built into the editor: no file to get. */
  bundled: boolean;
  /** Where the file is downloaded by hand, when it is not built in. */
  page: string | null;
  /** The name to save the downloaded file under. */
  fileName: string | null;
}

export const SEPARATOR_MODELS: readonly SeparatorModel[] = [
  {
    id: "demucs",
    name: "Demucs",
    size: "about 84 MB",
    makes: "voice and music",
    about: "Made by Meta's Demucs project, trained on songs.",
    licence: "The licence of the trained file is not clear: its author says it is provided for scientific purposes and is not covered by the MIT licence the code has. Check that your use of it is allowed.",
    bundled: false,
    page: MODEL_PAGE,
    fileName: "htdemucs.safetensors",
  },
  {
    id: "mdx",
    name: "MDX-Net (Voc FT)",
    size: "about 67 MB",
    makes: "voice and music",
    about: "From the Ultimate Vocal Remover project, whose code is MIT licensed. It takes the voice out of a recording and keeps the rest as the music. The editor runs it with its own code, so it needs nothing else installed.",
    licence: "It is built into the installer. It was trained on songs, so try a short clip of your own recording first.",
    bundled: true,
    page: null,
    fileName: "UVR-MDX-NET-Voc_FT.onnx",
  },
];

/** Which engines Remove Music can use. */
export type Engine = "demucs" | "mdx";

/** True when the model for `engine` is in place on this computer. */
export function modelReady(status: RemoverStatus, engine: Engine): boolean {
  return engine === "mdx" ? status.mdxModel : status.model;
}

export interface RemoverWork {
  /** Clips that can be split. */
  work: ClipDoc[];
  locked: number;
  /** Looped or stretched clips, which are copied as they are stored, not as they play. */
  unsuitable: number;
}

/** Splits the selected clips into the ones that can be split and the ones left alone. */
export function removerWork(clips: readonly ClipDoc[]): RemoverWork {
  const open = clips.filter((c) => !c.locked);
  const work = open.filter((c) => !c.looped && !c.stretch);
  return { work, locked: clips.length - open.length, unsuitable: open.length - work.length };
}

/** What a split clip becomes: the track it is on, the clip and the new file as the media pool read it back. */
export interface SplitFile {
  trackId: string;
  clip: ClipDoc;
  media: { id: string; path: string; sampleRate: number; channels: number; length: number };
}

/** One edit: add any media the session does not know yet, then swap each clip for one on its new file. */
export function splitOps(files: readonly SplitFile[], known: ReadonlySet<string>): Op[] {
  const have = new Set(known);
  const ops: Op[] = [];
  const restored: [string, ClipDoc][] = [];
  for (const f of files) {
    if (!have.has(f.media.id)) {
      have.add(f.media.id);
      ops.push({
        op: "add_media",
        media: { id: f.media.id, path: f.media.path, relative_path: null, sample_rate: f.media.sampleRate, channels: f.media.channels, length: f.media.length },
      });
    }
    restored.push([f.trackId, { ...f.clip, media_id: f.media.id, source_in: 0, source_out: f.media.length }]);
  }
  ops.push({ op: "remove_clips", ids: files.map((f) => f.clip.id) }, { op: "restore_clips", clips: restored });
  return ops;
}

/** The name of the new file for a clip. */
export function resultName(clipName: string, keep: Keep): string {
  return `${clipName} ${keep === "voice" ? "Voice Only" : "Music Only"}`;
}

/** The notice after a run. */
export function removerSummary(done: number, keep: Keep, w: Pick<RemoverWork, "locked" | "unsuitable">): string {
  const notes: string[] = [];
  if (w.locked > 0) notes.push(`${w.locked} locked ${w.locked === 1 ? "clip was" : "clips were"} left alone`);
  if (w.unsuitable > 0) notes.push(`${w.unsuitable} looped or stretched ${w.unsuitable === 1 ? "clip was" : "clips were"} left alone`);
  const tail = notes.length ? ` ${notes.join(", ")}.` : "";
  const what = keep === "voice" ? "the voice kept and the music taken out" : "the music kept and the voice taken out";
  return `Split ${done} ${done === 1 ? "clip" : "clips"}, with ${what}. One undo puts the originals back. Listen all the way through before you keep it.${tail}`;
}

/** A progress fraction for the card, counting finished clips and how far the running one is. */
export function overallProgress(finished: number, total: number, running: number): number {
  if (total <= 0) return 0;
  return Math.min(1, (finished + Math.min(1, Math.max(0, running))) / total);
}

/** The notice after Remove Music from Files. */
export function filesSummary(r: RemoverFiles, keep: Keep, folder: string, format: FileFormat = "wav"): string {
  const what = keep === "voice" ? "the voice kept and the music taken out" : "the music kept and the voice taken out";
  const lines: string[] = [];
  if (r.done.length > 0) lines.push(`Split ${r.done.length} ${r.done.length === 1 ? "recording" : "recordings"}, with ${what}. The new ${format.toUpperCase()} files are in ${folder}. Your originals were not changed. Listen all the way through before you use them.`);
  if (r.stopped) lines.push(r.done.length > 0 ? "You stopped the list, so the rest were not split." : "Stopped. Nothing was made.");
  for (const f of r.failed) lines.push(`${f.name}: ${f.reason}`);
  if (lines.length === 0) return "Nothing was split.";
  return lines.join("\n");
}
