// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** Sessions and projects from other editors; everything else in Open Recent is an audio file. */
const SESSION = /\.(altaudio|sesx?|ptx|rpp|aup[34]|otio|fcpxml|dawproject|aaf)$/i;

/** Open Recent with the sessions first and the audio files after them, each group keeping its newest-first order. */
export function orderRecent(paths: readonly string[]): string[] {
  return [...paths.filter((p) => SESSION.test(p)), ...paths.filter((p) => !SESSION.test(p))];
}

/**
 * How many entries come before the divider (the number of sessions), or 0 when there is nothing to divide:
 * the list has no sessions or no audio files.
 */
export function recentBreakAfter(ordered: readonly string[]): number {
  const sessions = ordered.filter((p) => SESSION.test(p)).length;
  return sessions > 0 && sessions < ordered.length ? sessions : 0;
}
