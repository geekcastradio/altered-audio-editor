// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * What the window did while audio played: how long it stalled, how long video pictures and
 * drawing took. It only measures while playing or recording, and keeps the numbers in memory
 * for Help > Show Log, so a report about lag can carry real figures. Nothing is stored or sent.
 */

export interface PerfEvent {
  at: string;
  text: string;
}

interface DrawStat {
  count: number;
  total: number;
  worst: number;
  slow: number;
}

const KEEP = 200;
/** A frame that took longer than this counts as a stall. */
const STALL_MS = 100;
/** The same kind of note is made at most once in this long. */
const NOTE_EVERY_MS = 1500;
/** A menu that takes longer than this to appear is noted. */
const MENU_SLOW_MS = 150;

const events: PerfEvent[] = [];
let draws = new Map<string, DrawStat>();
let frames = 0;
let stalls = 0;
let worstStall = 0;
let longTasks = 0;
let worstLongTask = 0;
let pictures = 0;
let pictureTotal = 0;
let pictureWorst = 0;
let pictureSlow = 0;
let seconds = 0;
let activeSince: number | null = null;
const lastNote = new Map<string, number>();
/** The last drawings, with when each ended (performance.now) and how long it took, to say what ran inside a slow task. */
const recentDraws: { name: string; end: number; ms: number }[] = [];
const RECENT_DRAWS = 80;

/** Which timed drawings ran inside a task that started at `start` and lasted `duration`, as text. */
export function drawsInside(start: number, duration: number, list: readonly { name: string; end: number; ms: number }[] = recentDraws): string {
  const end = start + duration;
  const inside = new Map<string, { n: number; ms: number }>();
  for (const d of list) {
    if (d.end - d.ms < start - 1 || d.end > end + 1) continue;
    const s = inside.get(d.name) ?? { n: 0, ms: 0 };
    s.n++;
    s.ms += d.ms;
    inside.set(d.name, s);
  }
  if (inside.size === 0) return "No drawing we time ran inside it, so it was something else (audio meters, a panel, the system, or memory cleanup).";
  return "Drawing inside it: " + [...inside].map(([n, s]) => `${n} x${s.n} (${Math.round(s.ms)} ms)`).join(", ") + ".";
}

let clock: () => number = () => Date.now();
let raf: number | null = null;
let lastFrame: number | null = null;
let observer: PerformanceObserver | null = null;

/** For tests: a clock to use in place of the real one. */
export function setPerfClock(c: () => number): void {
  clock = c;
}

function note(key: string, text: string, now = clock()): void {
  const last = lastNote.get(key);
  if (last !== undefined && now - last < NOTE_EVERY_MS) return;
  lastNote.set(key, now);
  events.push({ at: new Date(now).toISOString(), text });
  if (events.length > KEEP) events.shift();
}

function frame(t: number): void {
  if (activeSince === null) return;
  if (lastFrame !== null) {
    const d = t - lastFrame;
    frames++;
    if (d > STALL_MS) {
      stalls++;
      worstStall = Math.max(worstStall, d);
      note("stall", `The window stalled for ${Math.round(d)} ms while playing.`);
    }
  }
  lastFrame = t;
  raf = requestAnimationFrame(frame);
}

/** Starts or stops measuring. Called when playing or recording starts and stops. */
export function setPerfActive(on: boolean): void {
  if (on === (activeSince !== null)) return;
  if (on) {
    activeSince = clock();
    lastFrame = null;
    if (typeof requestAnimationFrame === "function") raf = requestAnimationFrame(frame);
    if (typeof PerformanceObserver === "function") {
      try {
        observer = new PerformanceObserver((list) => {
          for (const e of list.getEntries()) {
            longTasks++;
            worstLongTask = Math.max(worstLongTask, e.duration);
            if (e.duration > STALL_MS) note("long", `Work on the window's thread took ${Math.round(e.duration)} ms. ${drawsInside(e.startTime, e.duration)}`);
          }
        });
        observer.observe({ entryTypes: ["longtask"] });
      } catch {
        observer = null;
      }
    }
  } else {
    seconds += (clock() - (activeSince ?? clock())) / 1000;
    activeSince = null;
    if (raf !== null && typeof cancelAnimationFrame === "function") cancelAnimationFrame(raf);
    raf = null;
    observer?.disconnect();
    observer = null;
  }
}

/**
 * A menu or submenu that took long to appear: the time from the pointer or key that opened it to the
 * second frame after. Unlike the rest of this log it is always on, since a slow menu happens while
 * nothing is playing. Only slow ones are kept.
 */
export function recordMenuOpen(name: string, ms: number): void {
  if (ms < MENU_SLOW_MS) return;
  note(`menu ${name}`, `The ${name} menu took ${Math.round(ms)} ms to appear.`);
}

/** One video picture: how long it took from asking to showing, and how long a picture may take. */
export function recordPicture(ms: number, budgetMs: number): void {
  if (activeSince === null) return;
  pictures++;
  pictureTotal += ms;
  pictureWorst = Math.max(pictureWorst, ms);
  if (ms > budgetMs) pictureSlow++;
  if (ms > budgetMs * 2) note("video", `A video picture took ${Math.round(ms)} ms (one frame is ${Math.round(budgetMs)} ms).`);
}

let pictureSize = "";
let pictureLargest = 0;
/** The size of the pictures the panel is getting, so a report says how big they were. */
export function recordPictureSize(width: number, height: number): void {
  if (activeSince === null) return;
  const mb = (width * height * 4) / 1e6;
  pictureLargest = Math.max(pictureLargest, mb);
  pictureSize = `${width} x ${height} (${mb.toFixed(1)} MB each, largest ${pictureLargest.toFixed(1)} MB)`;
}

/** One redraw of a picture (a waveform, a spectrogram). */
export function recordDraw(name: string, ms: number): void {
  if (activeSince === null) return;
  if (typeof performance !== "undefined") {
    recentDraws.push({ name, end: performance.now(), ms });
    if (recentDraws.length > RECENT_DRAWS) recentDraws.shift();
  }
  const s = draws.get(name) ?? { count: 0, total: 0, worst: 0, slow: 0 };
  s.count++;
  s.total += ms;
  s.worst = Math.max(s.worst, ms);
  if (ms > 16) s.slow++;
  draws.set(name, s);
  if (ms > 40) note(`draw ${name}`, `Drawing the ${name} took ${Math.round(ms)} ms.`);
}

export function perfEvents(): readonly PerfEvent[] {
  return events;
}

/** The numbers so far, one line each. */
export function perfLines(): string[] {
  const secs = seconds + (activeSince !== null ? (clock() - activeSince) / 1000 : 0);
  const out = [`Measured while playing or recording: ${secs.toFixed(0)} s.`];
  if (secs < 1) return [...out, "Nothing to show yet. Play something, then open this again."];
  out.push(`Window frames: ${frames}, stalls over ${STALL_MS} ms: ${stalls}${stalls ? ` (worst ${Math.round(worstStall)} ms)` : ""}.`);
  out.push(`Long tasks: ${longTasks}${longTasks ? ` (worst ${Math.round(worstLongTask)} ms)` : ""}.`);
  if (pictures) {
    out.push(`Video pictures: ${pictures}, average ${(pictureTotal / pictures).toFixed(0)} ms, worst ${Math.round(pictureWorst)} ms, over one frame: ${pictureSlow}.`);
  }
  if (pictureSize) out.push(`Video picture size, last: ${pictureSize}.`);
  for (const [name, s] of draws) {
    out.push(`Drawing the ${name}: ${s.count} times, average ${(s.total / s.count).toFixed(1)} ms, worst ${Math.round(s.worst)} ms, over 16 ms: ${s.slow}.`);
  }
  return out;
}

/** Forgets everything measured so far. */
export function resetPerf(): void {
  events.length = 0;
  draws = new Map();
  frames = stalls = longTasks = pictures = pictureSlow = 0;
  worstStall = worstLongTask = pictureTotal = pictureWorst = seconds = pictureLargest = 0;
  pictureSize = "";
  lastNote.clear();
  if (activeSince !== null) activeSince = clock();
}
