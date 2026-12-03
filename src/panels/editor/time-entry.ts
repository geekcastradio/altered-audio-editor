// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

export type TimeFormat = "time" | "samples" | "timecode" | "seconds" | "bars";

/**
 * Reads a time typed into the position clock and returns it in samples, or null when it is not a time.
 *
 * Accepted: plain seconds (`90`, `12.5`), `m:s`, `h:m:s` with a fraction on the seconds (`1:02:03.5`),
 * and `h:m:s:f` or `h:m:s;f` frames at `fps`. Minutes and seconds after the first part must be under 60
 * and frames under `fps`, so a typo is refused, not guessed at. When the clock shows samples, a plain
 * whole number is samples. The result is never negative.
 */
export function parseTime(text: string, rate: number, format: TimeFormat, fps: number): number | null {
  const t = text.trim();
  if (!t || !(rate > 0)) return null;
  const parts = t.split(/[:;]/);
  if (parts.length > 4) return null;
  const whole = (s: string) => /^\d+$/.test(s);
  const secs = (s: string) => /^\d+(\.\d+)?$/.test(s);
  if (parts.length === 1) {
    if (format === "samples") return whole(t) ? Number(t) : null;
    return secs(t) ? Math.round(Number(t) * rate) : null;
  }
  const hasFrames = parts.length === 4;
  const lead = hasFrames ? parts.slice(0, 3) : parts;
  const last = lead[lead.length - 1]!;
  if (!(hasFrames ? whole(last) : secs(last))) return null;
  if (!lead.slice(0, -1).every(whole)) return null;
  const nums = lead.map(Number);
  // Everything after the first part is a minute or a second: under 60.
  if (nums.slice(1).some((n) => n >= 60)) return null;
  let seconds = 0;
  for (const n of nums) seconds = seconds * 60 + n;
  if (hasFrames) {
    const frames = parts[3]!;
    if (!whole(frames) || !(fps > 0) || Number(frames) >= fps) return null;
    seconds += Number(frames) / fps;
  }
  return Math.round(seconds * rate);
}
