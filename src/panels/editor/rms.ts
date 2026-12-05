// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The average level (RMS) shown inside the waveform. The core sends one RMS value per small step
 * of the file; this combines the steps under one pixel into the level to draw.
 */

export interface RmsOverview {
  channels: number;
  /** Frames in one step. */
  bucket: number;
  /** One value per step and channel, channels interleaved. */
  data: Float32Array;
}

/** The most steps read for one pixel; a very wide pixel samples evenly instead of reading them all. */
const MAX_STEPS = 64;

/**
 * The RMS of channel `ch` over frames `from` to `to`: the steps they cover are combined by power,
 * so loud and quiet steps average the way a meter would. 0 outside the file.
 */
export function rmsOver(o: RmsOverview, ch: number, from: number, to: number): number {
  const steps = Math.floor(o.data.length / o.channels);
  const first = Math.max(0, Math.floor(from / o.bucket));
  const last = Math.min(steps, Math.max(first + 1, Math.ceil(to / o.bucket)));
  if (first >= steps) return 0;
  const c = Math.min(ch, o.channels - 1);
  const stride = Math.max(1, Math.ceil((last - first) / MAX_STEPS));
  let sum = 0;
  let n = 0;
  for (let i = first; i < last; i += stride) {
    const v = o.data[i * o.channels + c] ?? 0;
    sum += v * v;
    n += 1;
  }
  return n === 0 ? 0 : Math.sqrt(sum / n);
}
