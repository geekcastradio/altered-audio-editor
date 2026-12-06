// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** The parts of a session that decide what the audio looks like. */
export interface AudioParts {
  tracks: unknown;
  media: unknown;
}

/**
 * True when two versions of the session hold the same audio: the same tracks and the same files. A change of
 * view (scroll, zoom, playhead) makes a new session object but keeps both, so a picture drawn from the audio
 * stays valid and must not be thrown away or drawn again for it. Every edit makes new tracks or new media.
 */
export function sameAudio(a: AudioParts | null | undefined, b: AudioParts | null | undefined): boolean {
  if (!a || !b) return a === b;
  return a.tracks === b.tracks && a.media === b.media;
}
