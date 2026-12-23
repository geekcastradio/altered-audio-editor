// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** Video reference helpers: time mapping, timecode and the frame bytes from the backend. */

export interface VideoMeta {
  width: number;
  height: number;
  fps: number;
  duration: number;
  has_audio: boolean;
  /** The picture codec by its common name; empty or missing when unknown. */
  codec?: string;
}

/** How pictures have been coming for an open video. */
export interface VideoStats {
  frames: number;
  /** Pictures that took longer than one frame of the video to get. */
  slow: number;
  average_ms: number;
  max_ms: number;
  /** True when a hardware decoder was asked for and the system accepted it. */
  hardware: boolean;
  /** Pictures reached by a seek, and the mean time of one. */
  seeks?: number;
  seek_ms?: number;
  /** Pictures reached by reading on, the mean frames read for one, and the mean time of one. */
  reads?: number;
  read_frames?: number;
  read_ms?: number;
  /** Mean time to turn and shrink one picture. */
  scale_ms?: number;
}

/** One line for the Video panel: what the file is and how decoding is going. */
export function describeVideo(meta: VideoMeta, stats: VideoStats | null): string {
  const rate = meta.fps > 0 ? ` at ${Math.round(meta.fps * 100) / 100} fps` : "";
  const parts = [`${meta.codec ? `${meta.codec}, ` : ""}${meta.width}x${meta.height}${rate}`];
  if (stats && stats.frames > 0) {
    parts.push(`${Math.round(stats.average_ms)} ms per picture (slowest ${Math.round(stats.max_ms)})`);
    parts.push(`${stats.slow} of ${stats.frames} slower than one frame`);
  }
  if (stats && ((stats.seeks ?? 0) > 0 || (stats.reads ?? 0) > 0)) {
    const how: string[] = [];
    if (stats.seeks) how.push(`${stats.seeks} seeks (${Math.round(stats.seek_ms ?? 0)} ms each)`);
    if (stats.reads) {
      how.push(`${stats.reads} reads on (${(stats.read_frames ?? 0).toFixed(1)} frames, ${Math.round(stats.read_ms ?? 0)} ms each)`);
    }
    how.push(`scaling ${Math.round(stats.scale_ms ?? 0)} ms`);
    parts.push(how.join(", "));
  }
  parts.push(stats?.hardware ? "hardware decoder in use" : "software decoding");
  return parts.join(" | ");
}

export interface VideoPicture {
  width: number;
  height: number;
  /** Time of the picture in the video, in seconds. */
  time: number;
  rgba: Uint8ClampedArray<ArrayBuffer>;
}

const HEADER = 16;

/** Reads the bytes `video_frame` returns: width u32, height u32, time f64, then RGBA. */
export function decodePicture(input: ArrayBuffer | ArrayBufferView | readonly number[]): VideoPicture | null {
  const bytes = toBuffer(input);
  if (!bytes || bytes.byteLength < HEADER) return null;
  const head = new DataView(bytes, 0, HEADER);
  const width = head.getUint32(0, true);
  const height = head.getUint32(4, true);
  const time = head.getFloat64(8, true);
  if (width === 0 || height === 0 || bytes.byteLength - HEADER !== width * height * 4) return null;
  return { width, height, time, rgba: new Uint8ClampedArray(bytes, HEADER, width * height * 4) };
}

/**
 * The time in the video that plays at `sessionTime`, or null when the video
 * has not started yet or has ended there (show black, not a stale picture).
 */
export function videoTime(sessionTime: number, offset: number, duration: number): number | null {
  const t = sessionTime - offset;
  if (!Number.isFinite(t) || t < 0) return null;
  if (duration > 0 && t > duration) return null;
  return t;
}

/**
 * Why the picture is black at `sessionTime`, in a short sentence for the Video panel, or null when
 * the video is showing. The "Starts at" box places the video on the session's timeline: it does not
 * jump the playhead, so a start later than the playhead leaves the picture black until it arrives.
 */
export function videoWaiting(sessionTime: number, offset: number, duration: number): string | null {
  if (videoTime(sessionTime, offset, duration) !== null) return null;
  const secs = (n: number) => `${n.toFixed(3).replace(/\.?0+$/, "")} s`;
  if (Number.isFinite(sessionTime - offset) && sessionTime < offset) {
    return `The video starts ${secs(offset)} into the session, and the playhead is at ${secs(Math.max(0, sessionTime))}, so there is no picture yet. Move the playhead to ${secs(offset)} or later to see it, or change where the video starts.`;
  }
  return "The playhead is past the end of the video, so there is no picture.";
}

/** Hours:minutes:seconds:frames, the way picture editors read time. */
export function timecode(seconds: number, fps: number): string {
  const rate = fps > 0 ? fps : 25;
  const whole = Math.max(0, Math.round(seconds * rate));
  const base = Math.round(rate);
  const frames = whole % base;
  const total = Math.floor(whole / base);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(total / 3600))}:${pad(Math.floor(total / 60) % 60)}:${pad(total % 60)}:${pad(frames)}`;
}

/** Whether the picture should be fetched again: the playhead moved a frame or more. */
export function needsFrame(last: number | null, next: number | null, fps: number): boolean {
  if (next === null) return last !== null;
  if (last === null) return true;
  const frame = 1 / (fps > 0 ? fps : 25);
  return Math.abs(next - last) >= frame * 0.9;
}

/**
 * Whether a request is a small step back from the picture asked for last. While playing, such a step
 * is only jitter in the panel's own clock, and asking for it sends the decoder back to an earlier
 * keyframe (a slow seek that empties its read-ahead line), so the panel keeps the picture it has
 * until the clock catches up. A step of `limitSeconds` or more is a real jump (a loop, a seek).
 */
export function isSmallStepBack(lastAsked: number | null, next: number | null, limitSeconds: number): boolean {
  if (lastAsked === null || next === null) return false;
  const back = lastAsked - next;
  return back > 0 && back < limitSeconds;
}

/**
 * Where the playhead is right now while playing, between the position updates the transport sends
 * (about 28 a second). The last position is carried forward by the time since it arrived, for at most
 * `maxCoastMs`, so a stalled transport does not run the picture away from the sound, then moved on by
 * `leadMs` so the picture asked for is the one the playhead will have reached when it arrives.
 */
export function coastSeconds(base: number, arrivedAtMs: number, nowMs: number, leadMs: number, maxCoastMs: number): number {
  const coast = Math.min(Math.max(nowMs - arrivedAtMs, 0), maxCoastMs);
  return base + (coast + Math.max(leadMs, 0)) / 1000;
}

/** Widest picture asked for. A 1920 wide picture is 8 MB of pixels per frame to copy and paint on the window's thread; 1280 is 3.5 MB and still sharp in a panel. */
const MAX_ASK = 1280;

/** Width to ask for: the panel's width in device pixels, held to a sensible range. */
export function askWidth(panelWidth: number, ratio: number, videoWidth: number): number {
  const want = Math.round(Math.max(1, panelWidth) * Math.max(1, ratio));
  return Math.min(Math.max(want, 160), Math.max(160, videoWidth), MAX_ASK);
}

/**
 * How big a picture to ask for while the video plays. A bigger panel means bigger pictures to carry
 * across and paint, and a machine that cannot keep up at full size falls behind and stutters. This
 * watches how long each picture takes from asking to drawn and steps the size down when the
 * pictures arrive slower than the video's frame time, and back up when they come with room to spare.
 * The picture is asked for at full size again when playback stops.
 */
export class PictureScale {
  /** Share of the panel's width to ask for, from MIN_SCALE to 1. */
  scale = 1;
  private ema = 0;
  private calm = 0;
  static readonly MIN_SCALE = 0.25;
  /** A fixed share chosen in Settings, or null to follow what the machine can keep up with. */
  private fixed: number | null = null;

  /** Picks automatic sizing or a fixed share of full size ("full", "half", "quarter"). */
  setMode(mode: "auto" | "full" | "half" | "quarter"): void {
    this.fixed = mode === "full" ? 1 : mode === "half" ? 0.5 : mode === "quarter" ? 0.25 : null;
    this.reset();
  }

  /** Notes that a picture took `ms` to get and draw, where one frame of the video lasts `budget` ms. */
  record(ms: number, budget: number): void {
    if (this.fixed !== null) {
      this.scale = this.fixed;
      return;
    }
    this.ema = this.ema === 0 ? ms : this.ema * 0.7 + ms * 0.3;
    if (this.ema > budget * 0.9) {
      this.scale = Math.max(PictureScale.MIN_SCALE, this.scale * 0.8);
      this.ema = 0;
      this.calm = 0;
    } else if (this.ema < budget * 0.35 && this.scale < 1) {
      this.calm++;
      if (this.calm >= 15) {
        this.scale = Math.min(1, this.scale * 1.2);
        this.calm = 0;
      }
    } else {
      this.calm = 0;
    }
  }

  reset(): void {
    this.scale = 1;
    this.ema = 0;
    this.calm = 0;
  }
}

/** The bytes of whatever form the bridge handed back (a buffer, a typed array or a plain array), or null. */
function toBuffer(input: unknown): ArrayBuffer | null {
  if (input instanceof ArrayBuffer || Object.prototype.toString.call(input) === "[object ArrayBuffer]") return input as ArrayBuffer;
  if (ArrayBuffer.isView(input)) {
    const v = input as ArrayBufferView;
    return new Uint8Array(v.buffer as ArrayBuffer, v.byteOffset, v.byteLength).slice().buffer;
  }
  if (Array.isArray(input)) return Uint8Array.from(input as number[]).buffer;
  return null;
}

/** A message for an error of any shape; the bridge does not always hand back plain text. */
export function errorText(e: unknown, fallback: string): string {
  if (typeof e === "string" && e) return e;
  if (e instanceof Error && e.message) return e.message;
  if (e && typeof e === "object") {
    const m = (e as { message?: unknown }).message;
    if (typeof m === "string" && m) return m;
    try {
      const j = JSON.stringify(e);
      if (j && j !== "{}") return `${fallback} (${j})`;
    } catch {
      // Not printable; the plain fallback below.
    }
  }
  return fallback;
}

/** True when two paths name the same file, ignoring slash direction and letter case (Windows paths). */
export function samePath(a: string | null | undefined, b: string | null | undefined): boolean {
  if (!a || !b) return false;
  const n = (p: string) => p.replace(/\\/g, "/").toLowerCase();
  return n(a) === n(b);
}

/**
 * The system video player's speed while the session plays, from how far it is `ahead` of the
 * playhead in seconds (negative when behind). Small gaps are closed by running up to 5% fast or
 * slow, so the picture never jumps; larger ones are left to a seek.
 */
export function playerRate(ahead: number): number {
  if (Math.abs(ahead) < 0.02) return 1;
  const nudge = Math.max(-0.05, Math.min(0.05, -ahead * 0.5));
  return 1 + nudge;
}
