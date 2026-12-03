// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The box typed into Clip > Mask to Frequency Range: start and end in seconds
 * from the clip's left edge, and a band in Hz. Any entry gives a valid box:
 * the ends are put in order and held inside the clip and the audible range.
 */

import type { MaskBoxDoc } from "../../stores/session";

export interface MaskFields {
  startSeconds: number;
  endSeconds: number;
  lowHz: number;
  highHz: number;
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const num = (v: number) => (Number.isFinite(v) ? v : 0);

/** The box for typed values. `clipLength` is in session samples at `rate`. */
export function maskBox(f: MaskFields, clipLength: number, rate: number): MaskBoxDoc {
  const length = Math.max(1, Math.round(clipLength));
  let a = Math.round(num(f.startSeconds) * rate);
  let b = Math.round(num(f.endSeconds) * rate);
  if (a > b) [a, b] = [b, a];
  a = clamp(a, 0, length);
  b = clamp(b, 0, length);
  if (b <= a) {
    if (a >= length) a = length - 1;
    b = a + 1;
  }
  const top = Math.max(1, rate / 2);
  let low = clamp(num(f.lowHz), 0, top);
  let high = clamp(num(f.highHz), 0, top);
  if (low > high) [low, high] = [high, low];
  if (high - low < 1) {
    if (high >= top) low = top - 1;
    else high = low + 1;
  }
  return { start: a, end: b, low_hz: low, high_hz: high };
}

/** The typed values a box shows. */
export function fieldsOf(box: MaskBoxDoc, rate: number): MaskFields {
  return {
    startSeconds: box.start / rate,
    endSeconds: box.end / rate,
    lowHz: box.low_hz,
    highHz: box.high_hz,
  };
}

/** One line for the dialog: what the mask covers. */
export function describeBox(box: MaskBoxDoc, rate: number): string {
  const s = (n: number) => (n / rate).toFixed(2);
  const hz = (n: number) => (n >= 1000 ? `${+(n / 1000).toFixed(2)} kHz` : `${+n.toFixed(1)} Hz`);
  return `${s(box.start)} to ${s(box.end)} s, ${hz(box.low_hz)} to ${hz(box.high_hz)}`;
}
