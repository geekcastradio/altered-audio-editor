// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The fast route for video pictures. The page fetches each picture from the app's own `altvideo`
 * address, which the core answers inside the program (see `serve_frame` in the core). Nothing
 * leaves the computer. This is the only file allowed to call `fetch`, and only for that address;
 * the privacy check enforces both.
 */

import { convertFileSrc } from "@tauri-apps/api/core";

/** The address of one picture: the same numbers the `video_frame` command takes. */
export function frameUrl(id: number, seconds: number, maxWidth: number): string {
  const q = `id=${Math.trunc(id)}&t=${seconds}&w=${Math.trunc(maxWidth)}`;
  return `${convertFileSrc("frame", "altvideo")}?${q}`;
}

/** One picture's bytes, the same layout the `video_frame` command returns. */
export async function fetchFrame(id: number, seconds: number, maxWidth: number): Promise<ArrayBuffer> {
  const res = await fetch(frameUrl(id, seconds, maxWidth), { cache: "no-store" });
  if (!res.ok) throw new Error(await res.text());
  return res.arrayBuffer();
}
