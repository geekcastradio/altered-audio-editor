// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Normalize: raises or lowers audio until its peak, its average level (RMS) or its loudness
 * (LUFS) reaches a target, for both sides together or for each side on its own. This works out
 * the gain from the measured levels; the edit itself is in `wave-edit.ts`.
 */

import { twinShadow } from "../../app/twin";

/** What Normalize aims at. */
export type NormalizeKind = "peak" | "rms" | "lufs";

/** What the editor measures about a selection, in dB (LUFS for loudness); null for silence. */
export interface ChannelLevels {
  peak: [number | null, number | null];
  rms: [number | null, number | null];
  lufs: [number | null, number | null];
  peakBoth: number | null;
  rmsBoth: number | null;
  lufsBoth: number | null;
  seconds: number;
  cancelled: boolean;
}

export interface NormalizeKindInfo {
  id: NormalizeKind;
  label: string;
  unit: string;
  /** What the person types first. */
  initial: number;
  /** Lowest and highest target accepted. */
  min: number;
  max: number;
  hint: string;
}

export const NORMALIZE_KINDS: readonly NormalizeKindInfo[] = [
  { id: "peak", label: "Peak level", unit: "dB", initial: -1, min: -60, max: 0, hint: "The loudest single sample. Good for keeping headroom." },
  { id: "rms", label: "Average level (RMS)", unit: "dB", initial: -20, min: -60, max: 0, hint: "The average level of the whole selection. Quiet gaps count, so it is not the same as how loud it sounds." },
  { id: "lufs", label: "Loudness (LUFS)", unit: "LUFS", initial: -16, min: -60, max: 0, hint: "How loud it sounds, the number podcast platforms use. -16 is the usual stereo podcast target." },
];

export function kindInfo(kind: NormalizeKind): NormalizeKindInfo {
  return NORMALIZE_KINDS.find((k) => k.id === kind) ?? NORMALIZE_KINDS[0]!;
}

/** Which part of the audio a level belongs to: the left side, the right side or both together. */
export type Side = 0 | 1 | "both";

/** The level of `kind` for `side`, or null when that part is silent. */
export function levelOf(l: ChannelLevels, kind: NormalizeKind, side: Side): number | null {
  if (side === "both") return kind === "peak" ? l.peakBoth : kind === "rms" ? l.rmsBoth : l.lufsBoth;
  return (kind === "peak" ? l.peak : kind === "rms" ? l.rms : l.lufs)[side];
}

export interface NormalizePlan {
  /** Gain for the left and right side, dB. The same number twice when both are raised together. */
  gains: [number, number];
  /** True when each side gets its own gain. */
  perChannel: boolean;
  /** The highest sample peak after the change, dBFS. Above 0 it clips when exported. */
  peakAfter: number | null;
}

/** The plan, or the reason there is nothing to do. */
export type PlanResult = { ok: true; plan: NormalizePlan } | { ok: false; reason: string };

const rnd = (x: number) => Math.round(x * 100) / 100;

/**
 * The gain that brings the audio to `target`. With `perChannel` each side is measured and raised
 * on its own (only for two channels); a silent side is left alone. Without it both sides share
 * one gain, from the level of both together.
 */
export function planNormalize(l: ChannelLevels, kind: NormalizeKind, target: number, perChannel: boolean): PlanResult {
  const out = planNormalizeTs(l, kind, target, perChannel);
  twinShadow("normalize.plan", { l, kind, target, pc: perChannel }, out);
  return out;
}

function planNormalizeTs(l: ChannelLevels, kind: NormalizeKind, target: number, perChannel: boolean): PlanResult {
  const info = kindInfo(kind);
  if (!Number.isFinite(target) || target < info.min || target > info.max) {
    return { ok: false, reason: `Enter a target between ${info.min} and ${info.max} ${info.unit}.` };
  }
  if (perChannel) {
    const own = ([0, 1] as const).map((s) => levelOf(l, kind, s));
    if (own.every((v) => v === null)) return { ok: false, reason: "The selection is silent, so there is nothing to normalize." };
    const gains = own.map((v) => (v === null ? 0 : rnd(target - v))) as [number, number];
    if (gains.every((g) => Math.abs(g) < 0.01)) return { ok: false, reason: "Each side is already at that level." };
    const over = tooMuch(Math.max(...gains));
    if (over) return { ok: false, reason: over };
    const peaks = ([0, 1] as const).map((s) => (l.peak[s] === null ? null : l.peak[s]! + gains[s]));
    return { ok: true, plan: { gains, perChannel: true, peakAfter: highest(peaks) } };
  }
  const level = levelOf(l, kind, "both");
  if (level === null) return { ok: false, reason: "The selection is silent, so there is nothing to normalize." };
  const g = rnd(target - level);
  if (Math.abs(g) < 0.01) return { ok: false, reason: `Already at ${target.toFixed(1)} ${info.unit}.` };
  const over = tooMuch(g);
  if (over) return { ok: false, reason: over };
  return { ok: true, plan: { gains: [g, g], perChannel: false, peakAfter: l.peakBoth === null ? null : l.peakBoth + g } };
}

/** One change can add up to 24 dB or take away 96 dB. */
function tooMuch(g: number): string | null {
  if (g > 24) return `That needs ${g.toFixed(1)} dB more, and one change can add at most 24 dB. Raise the level in steps, or aim lower.`;
  if (g < -96) return `That needs ${g.toFixed(1)} dB less, and one change can take away at most 96 dB.`;
  return null;
}

function highest(v: (number | null)[]): number | null {
  const real = v.filter((x): x is number => x !== null);
  return real.length ? Math.max(...real) : null;
}

/** "-12.3" for a level, "silent" when there is none. */
export function show(v: number | null): string {
  return v === null ? "silent" : v.toFixed(1);
}

/** The label for the History panel. */
export function normalizeLabel(kind: NormalizeKind, target: number, perChannel: boolean): string {
  const info = kindInfo(kind);
  const out = `Normalize ${perChannel ? "each side " : ""}to ${target.toFixed(1)} ${info.unit}${kind === "rms" ? " RMS" : ""}`;
  if (Number.isFinite(target)) twinShadow("normalize.label", { kind, target, pc: perChannel }, out);
  return out;
}
