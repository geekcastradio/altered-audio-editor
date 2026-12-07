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

/**
 * The stretch of the file the content picture covers: three views wide (never past what a canvas can hold),
 * placed so most of the extra room lies the way the view is moving. The picture is drawn again only when the
 * view leaves it, so a wider picture placed ahead means far fewer redraws while following.
 * `start` is in samples, `width` in CSS pixels.
 */
export function contentPlan(opts: { scroll: number; spp: number; width: number; dir: number; dpr: number }): { start: number; width: number } {
  const { scroll, spp, width, dir, dpr } = opts;
  const cap = Math.max(width, Math.floor(8192 / Math.max(1, dpr)));
  const n = wholeDevicePixels(dpr);
  let bw = Math.max(1, Math.min(Math.round(width * 3), cap));
  // The picture is also a whole number of device pixels wide (a multiple of 4 CSS pixels at 125%). Its
  // canvas holds a whole number of device pixels, so any other width is stretched a little to fit, which
  // blurs the columns by a different amount along the picture, and the blur moves as the picture does.
  if (n > 1) bw = Math.max(Math.floor(bw / n) * n, Math.ceil(width / n) * n);
  const room = (bw - width) * spp;
  const behind = dir > 0 ? 0.25 : dir < 0 ? 0.75 : 0.5;
  // The picture starts on a whole pixel column of the file (a multiple of spp), so each column always
  // holds the same stretch of audio, whenever the picture is drawn again. A start anywhere else gave every
  // redraw columns cut at other places, and the outline of the waveform shifted between redraws.
  // On a display scaled to 110% or 125% a whole pixel is a fractional number of device pixels, so the start
  // also moves in steps that are a whole number of device pixels (4 pixels at 125%): then every redraw
  // lands its columns on the screen's pixels in the same way, and the outline does not shimmer.
  const raw = scroll - room * behind;
  const unit = spp * wholeDevicePixels(dpr);
  const start = spp > 0 ? Math.floor(raw / unit) * unit : raw;
  return { start, width: bw };
}

/** The smallest number of CSS pixels that is a whole number of device pixels (1 at 100%, 4 at 125%, 10 at 110%). */
export function wholeDevicePixels(dpr: number): number {
  if (!(dpr > 0)) return 1;
  for (let n = 1; n <= 20; n++) {
    const d = n * dpr;
    if (Math.abs(d - Math.round(d)) < 1e-6) return n;
  }
  return 1;
}
