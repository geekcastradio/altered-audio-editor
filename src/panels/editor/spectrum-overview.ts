// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The Spectrum for a whole file, worked out ahead of time in the background, so it is on screen the
 * moment the view is opened or scrolled. It is kept in memory in chunks, under a budget, and dropped
 * when it has not been looked at for a while. The fine detail of the stretch in view still comes from
 * the strip the view fetches; this is what is shown until that lands, and all that is needed when the
 * zoom is wide.
 */

/** Rows of the overview picture. The view scales it to its own height. */
export const OVERVIEW_ROWS = 256;
/** The finest the overview goes: one column per this many samples (about 10 ms at 48 kHz). */
export const MIN_SAMPLES_PER_COLUMN = 512;
/** Columns worked out per request, so one request is short and the view stays responsive. */
export const CHUNK_COLUMNS = 1024;
/** One overview takes at most this share of the budget; a longer file gets coarser columns. */
export const MAX_SHARE = 0.4;

export interface Plan {
  /** Samples per overview column. */
  spc: number;
  /** Samples one chunk covers. */
  chunkSamples: number;
  chunkCount: number;
  /** Bytes the finished overview takes. */
  bytes: number;
}

/** How a file of `total` samples is cut up, so the whole overview fits `share` of `budgetBytes`. */
export function planOverview(total: number, budgetBytes: number, rows = OVERVIEW_ROWS, share = MAX_SHARE): Plan {
  const maxColumns = Math.max(CHUNK_COLUMNS, Math.floor((budgetBytes * share) / rows));
  const spc = Math.max(MIN_SAMPLES_PER_COLUMN, Math.ceil(total / maxColumns));
  const chunkSamples = spc * CHUNK_COLUMNS;
  const chunkCount = Math.max(1, Math.ceil(total / chunkSamples));
  const columns = Math.ceil(total / spc);
  return { spc, chunkSamples, chunkCount, bytes: columns * rows };
}

export interface Chunk {
  start: number;
  end: number;
  columns: number;
  rows: number;
  data: Uint8Array;
}

export interface Overview {
  /** The file, so every version of one file can be found. */
  file: string;
  key: string;
  plan: Plan;
  total: number;
  rows: number;
  chunks: (Chunk | null)[];
  /** Bumped each time a chunk lands, for redraws. */
  version: number;
  lastUsed: number;
  /** True while a builder is filling it in. */
  building: boolean;
}

/** The chunk numbers that overlap `start..end`. */
export function chunksFor(plan: Plan, total: number, start: number, end: number): number[] {
  const a = Math.max(0, Math.floor(start / plan.chunkSamples));
  const b = Math.min(plan.chunkCount - 1, Math.floor(Math.max(start, Math.min(total, end) - 1) / plan.chunkSamples));
  const out: number[] = [];
  for (let i = a; i <= b; i++) out.push(i);
  return out;
}

/** The opening stretch of a file that is made ready first and without waiting for the view to be still. */
export const HEAD_SECONDS = 90;

/**
 * The chunks still to build. The opening stretch (`headSamples` from the start) comes first, in order, so the
 * start of a file is drawn before anyone scrubs it; the rest follow nearest the view's centre first, so what
 * is on screen fills in first.
 */
export function buildOrder(ov: Pick<Overview, "chunks" | "plan">, centre: number, headSamples = 0): number[] {
  const todo: number[] = [];
  ov.chunks.forEach((c, i) => {
    if (!c) todo.push(i);
  });
  const isHead = (i: number) => i * ov.plan.chunkSamples < headSamples;
  const head = todo.filter(isHead);
  const mid = (i: number) => (i + 0.5) * ov.plan.chunkSamples;
  const rest = todo.filter((i) => !isHead(i)).sort((x, y) => Math.abs(mid(x) - centre) - Math.abs(mid(y) - centre));
  return [...head, ...rest];
}

/** True when the overview has every chunk that `start..end` touches. */
export function covers(ov: Overview, start: number, end: number): boolean {
  return chunksFor(ov.plan, ov.total, start, end).every((i) => ov.chunks[i] != null);
}

export function overviewBytes(ov: Pick<Overview, "chunks">): number {
  let n = 0;
  for (const c of ov.chunks) if (c) n += c.data.byteLength;
  return n;
}

/**
 * The overviews in memory. Over the budget, the one looked at longest ago goes first; one not looked at
 * for `maxIdleMs` goes whatever the budget. The one in use is never dropped. Opening a file again soon
 * after leaving it finds its overview still here.
 */
export class OverviewCache {
  private items = new Map<string, Overview>();

  constructor(
    readonly budgetBytes: number,
    readonly maxIdleMs: number,
  ) {}

  get(key: string, now: number): Overview | undefined {
    const o = this.items.get(key);
    if (o) o.lastUsed = now;
    return o;
  }

  /** Adds an overview, dropping older versions of the same file first. */
  put(ov: Overview, now: number): void {
    for (const [k, o] of this.items) if (o.file === ov.file && k !== ov.key) this.items.delete(k);
    ov.lastUsed = now;
    this.items.set(ov.key, ov);
  }

  bytes(): number {
    let n = 0;
    for (const o of this.items.values()) n += overviewBytes(o);
    return n;
  }

  size(): number {
    return this.items.size;
  }

  /** Drops what has gone unused and what is over the budget. Returns the keys dropped. */
  sweep(now: number, activeKey: string | null): string[] {
    const dropped: string[] = [];
    for (const [k, o] of this.items) {
      if (k !== activeKey && now - o.lastUsed > this.maxIdleMs) {
        this.items.delete(k);
        dropped.push(k);
      }
    }
    if (this.bytes() > this.budgetBytes) {
      const byAge = [...this.items.entries()].filter(([k]) => k !== activeKey).sort((a, b) => a[1].lastUsed - b[1].lastUsed);
      for (const [k] of byAge) {
        if (this.bytes() <= this.budgetBytes) break;
        this.items.delete(k);
        dropped.push(k);
      }
    }
    return dropped;
  }

  clear(): void {
    this.items.clear();
  }
}

/** Memory the Spectrum overviews may use. */
export const OVERVIEW_BUDGET = 320 * 1024 * 1024;
/** An overview nobody has looked at for this long is dropped. */
export const OVERVIEW_MAX_IDLE_MS = 10 * 60 * 1000;

export const overviews = new OverviewCache(OVERVIEW_BUDGET, OVERVIEW_MAX_IDLE_MS);

let sweeper: ReturnType<typeof setInterval> | null = null;
/** Starts the once-a-minute clean-up, which runs while there is anything to clean. */
export function startSweeping(activeKey: () => string | null): void {
  if (sweeper) return;
  sweeper = setInterval(() => {
    overviews.sweep(Date.now(), activeKey());
    if (overviews.size() === 0 && sweeper) {
      clearInterval(sweeper);
      sweeper = null;
    }
  }, 60_000);
}
