// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * A media source is a file plus, for a file with more than one audio stream, the stream to play.
 * Stores that are keyed by file path (peaks, exact samples) are keyed by the source key instead.
 * A plain file keeps its path as its key, so nothing changes for files with one audio stream.
 */

const SEP = "\u0001";

/** The key for a file and the audio stream chosen from it. No stream gives the plain path. */
export function sourceKey(path: string, stream?: number | null): string {
  return stream === undefined || stream === null ? path : `${path}${SEP}${stream}`;
}

/** The file path and stream a source key stands for. */
export function splitSourceKey(key: string): { path: string; stream: number | undefined } {
  const i = key.lastIndexOf(SEP);
  if (i < 0) return { path: key, stream: undefined };
  const n = Number(key.slice(i + 1));
  return Number.isInteger(n) && n >= 0 ? { path: key.slice(0, i), stream: n } : { path: key, stream: undefined };
}

/** The key for a session media entry. */
export function mediaKey(m: { path: string; stream?: number | null }): string {
  return sourceKey(m.path, m.stream);
}

const MANY_STREAMS = new Set(["mp4", "m4v", "mov", "mkv", "mka", "webm", "ogv", "ts", "mts", "m2ts"]);

/** Whether a file of this kind can hold several audio streams, such as a video with more than one language. Other files are never asked. */
export function mayHaveManyStreams(path: string): boolean {
  const dot = path.lastIndexOf(".");
  return dot >= 0 && MANY_STREAMS.has(path.slice(dot + 1).toLowerCase());
}

/** What one audio stream is, in a few words: its title, language, channels and codec. */
export function streamLabel(s: { number: number; codec: string; channels: number | null; language: string | null; name: string | null }): string {
  const layout = s.channels === 1 ? "mono" : s.channels === 2 ? "stereo" : s.channels ? `${s.channels} channels` : "";
  const lang = s.language && s.language !== "und" ? s.language : "";
  const main = s.name?.trim() || (lang ? lang : `Audio ${s.number}`);
  const rest = [s.name?.trim() && lang ? lang : "", layout, s.codec].filter(Boolean).join(", ");
  return rest ? `${main} (${rest})` : main;
}
