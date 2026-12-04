// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Waveform peaks for the multitrack view, loaded from the core's peak
 * cache on first use. A few files build at a time; each reports progress
 * so the clip can show how far along it is.
 */

import type { PeakSummary } from "../app/core";
import type { PeakLevel } from "../panels/editor/timeline";

export interface PeakEntry {
  status: "building" | "ready" | "error";
  progress: number;
  summary: PeakSummary | null;
  levels: PeakLevel[];
  error: string | null;
}

export interface PeakBackend {
  ensure(path: string): Promise<PeakSummary>;
  level(path: string, level: number): Promise<ArrayBuffer>;
  /** Subscribes to build progress. Returns an unsubscribe function. */
  onProgress(fn: (path: string, progress: number) => void): Promise<() => void>;
}

/** Memory the peaks of files not in use may keep before the least recently used go. */
export const PEAK_BUDGET = 256 * 1024 * 1024;
/** Peaks of a file that has not been drawn for this long are released. They load again from the disk cache. */
export const PEAK_MAX_IDLE_MS = 10 * 60 * 1000;
/** Under budget pressure, only files not drawn for this long may go, so nothing on screen is ever dropped. */
export const PEAK_MIN_IDLE_MS = 60 * 1000;

export class PeakStore {
  private readonly entries = new Map<string, PeakEntry>();
  private readonly used = new Map<string, number>();
  private sweeper: ReturnType<typeof setInterval> | null = null;
  private readonly listeners = new Set<() => void>();
  private readonly queue: string[] = [];
  private running = 0;
  private unlisten: (() => void) | null = null;

  constructor(
    private readonly backend: PeakBackend,
    private readonly concurrency = Math.max(2, Math.min(4, Math.floor((globalThis.navigator?.hardwareConcurrency ?? 4) / 2))),
  ) {}

  /** Calls `fn` whenever any entry changes. */
  subscribe(fn: () => void): () => void {
    this.listeners.add(fn);
    if (!this.unlisten) {
      void this.backend
        .onProgress((path, progress) => {
          const e = this.entries.get(path);
          if (e && e.status === "building") {
            e.progress = progress;
            this.emit();
          }
        })
        .then((off) => (this.unlisten = off))
        .catch(() => {});
    }
    return () => {
      this.listeners.delete(fn);
    };
  }

  /** The entry for a file, starting a load if this is the first request. */
  get(path: string): PeakEntry {
    this.used.set(path, Date.now());
    this.startSweeping();
    let e = this.entries.get(path);
    if (!e) {
      e = { status: "building", progress: 0, summary: null, levels: [], error: null };
      this.entries.set(path, e);
      this.queue.push(path);
      this.pump();
    }
    return e;
  }

  /** Forgets a file so the next `get` reloads it. */
  invalidate(path: string): void {
    this.entries.delete(path);
    this.used.delete(path);
    this.emit();
  }

  /** Bytes of peak data held. */
  bytes(): number {
    let n = 0;
    for (const e of this.entries.values()) for (const l of e.levels) n += l.data.byteLength;
    return n;
  }

  /**
   * Releases the peaks of files nobody has drawn for a while: past `maxIdleMs` always, and, over `budget`,
   * the least recently drawn first among those idle for `minIdleMs`. A file being drawn asks for its entry
   * on every draw, so it is never released. Returns the paths released.
   */
  sweep(now: number, budget = PEAK_BUDGET, maxIdleMs = PEAK_MAX_IDLE_MS, minIdleMs = PEAK_MIN_IDLE_MS): string[] {
    const idle = (p: string) => now - (this.used.get(p) ?? 0);
    const ready = [...this.entries.entries()].filter(([, e]) => e.status === "ready");
    const dropped: string[] = [];
    const drop = (p: string) => {
      this.entries.delete(p);
      this.used.delete(p);
      dropped.push(p);
    };
    for (const [p] of ready) if (idle(p) > maxIdleMs) drop(p);
    if (this.bytes() > budget) {
      const byAge = ready.filter(([p]) => this.entries.has(p) && idle(p) > minIdleMs).sort((a, b) => idle(b[0]) - idle(a[0]));
      for (const [p] of byAge) {
        if (this.bytes() <= budget) break;
        drop(p);
      }
    }
    if (dropped.length > 0) this.emit();
    return dropped;
  }

  private startSweeping(): void {
    if (this.sweeper || typeof setInterval === "undefined") return;
    this.sweeper = setInterval(() => this.sweep(Date.now()), 60_000);
  }

  private pump(): void {
    while (this.running < this.concurrency && this.queue.length > 0) {
      const path = this.queue.shift()!;
      this.running++;
      void this.load(path).finally(() => {
        this.running--;
        this.pump();
      });
    }
  }

  private async load(path: string): Promise<void> {
    const e = this.entries.get(path);
    if (!e) return;
    try {
      const summary = await this.backend.ensure(path);
      const levels: PeakLevel[] = [];
      for (let i = 0; i < summary.levels.length; i++) {
        const buf = await this.backend.level(path, i);
        // Some webviews hand raw bytes back as an array or a typed view, not an ArrayBuffer.
        const bytes = buf instanceof ArrayBuffer ? new Uint8Array(buf) : ArrayBuffer.isView(buf) ? new Uint8Array((buf as ArrayBufferView).buffer, (buf as ArrayBufferView).byteOffset, (buf as ArrayBufferView).byteLength) : Uint8Array.from(buf as unknown as ArrayLike<number>);
        const even = bytes.byteLength - (bytes.byteLength % 2);
        levels.push({ block: summary.levels[i]!.block, data: new Int16Array(bytes.slice(0, even).buffer) });
      }
      Object.assign(e, { status: "ready", progress: 1, summary, levels, error: null });
    } catch (err) {
      Object.assign(e, { status: "error", error: err instanceof Error ? err.message : String(err) });
    }
    this.emit();
  }

  private emit(): void {
    for (const fn of this.listeners) fn();
  }
}
