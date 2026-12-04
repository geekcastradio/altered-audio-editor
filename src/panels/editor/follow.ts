// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Follow Playhead lets go when you scroll the view by hand while it plays, so you can look
 * at another part of the file. Zooming does not count: a zoom keeps the playhead in view and
 * the following goes on (it pages if the zoom pushed the playhead off the edge).
 */
export type FollowEffect = "release" | "hold" | "none";

/**
 * What a view change made by the person does to the following, given the view as it was.
 * A move of the playhead brings the following back. A zoom changes nothing. A scroll holds it.
 */
export function followEffect(
  now: { spp: number; scroll: number },
  change: { spp?: number; scroll?: number; playhead?: number },
): FollowEffect {
  if (change.playhead !== undefined) return "release";
  if (change.spp !== undefined && change.spp !== now.spp) return "none";
  if (change.scroll !== undefined && change.scroll !== now.scroll) return "hold";
  return "none";
}

/**
 * The farthest the Waveform editor's view may scroll. It never runs past the end of the file,
 * but while recording the new audio is not in the file yet, so the end it may reach is the end
 * of that audio instead. `liveEnd` is where the recording has got to (null when not recording).
 * Following a recording pages the view so the end sits `lead` pixels from the left edge, which
 * is past the usual limit; a scroll by hand stops where the last audio fills the view.
 */
export function maxScroll(opts: {
  total: number;
  width: number;
  spp: number;
  liveEnd: number | null;
  following: boolean;
  lead?: number;
}): number {
  const lead = opts.lead ?? 20;
  const end = Math.max(opts.total, opts.liveEnd ?? 0);
  const shown = opts.following && opts.liveEnd !== null ? lead : opts.width;
  return Math.max(0, end - shown * opts.spp);
}

/**
 * Smooth following: the view stays put until the playhead reaches the middle of it, then scrolls so the
 * playhead stays in the middle. A playhead out of view (a jump, or a zoom) is brought to the middle at
 * once. The result stays between 0 and `max`, so the playhead runs on to the right edge near the end of the
 * file and sits near the left edge at the start.
 */
export function smoothScroll(opts: { position: number; scroll: number; spp: number; width: number; max: number }): number {
  const { position, scroll, spp, width, max } = opts;
  if (!(spp > 0) || !(width > 0)) return scroll;
  const x = (position - scroll) / spp;
  if (x >= 0 && x < width / 2) return scroll;
  return Math.max(0, Math.min(max, Math.round(position - (width / 2) * spp)));
}

/**
 * How far, in CSS pixels, the content picture is slid left so that the view's scroll lines up with it.
 * Rounded to a whole device pixel so the waveform does not shimmer between frames.
 */
export function contentOffset(scroll: number, contentStart: number, spp: number, dpr: number): number {
  if (!(spp > 0) || !(dpr > 0)) return 0;
  return Math.round(((scroll - contentStart) / spp) * dpr) / dpr;
}
