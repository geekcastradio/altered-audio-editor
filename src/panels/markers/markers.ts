// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** Marker kinds, their names and colors, and making new markers. */

import type { MarkerChange, MarkerDoc, MarkerKind } from "../../stores/session";

import { matchesWords } from "../../app/text-match";

export const KIND_LABELS: Record<MarkerKind, string> = {
  cue: "Cue",
  subclip: "Subclip",
  chapter: "Chapter",
  ad_slot: "Ad Slot",
  social_clip: "Social Clip",
  cd_track: "CD Track",
  cart_timer: "Cart Timer",
};

/** Design token for each kind's color. */
export const KIND_COLORS: Record<MarkerKind, string> = {
  cue: "--clip-5",
  subclip: "--clip-1",
  chapter: "--clip-3",
  ad_slot: "--clip-4",
  social_clip: "--clip-6",
  cd_track: "--clip-2",
  cart_timer: "--clip-7",
};

/** A marker's color for CSS: its own, or its type's. */
export function markerCss(m: Pick<MarkerDoc, "kind" | "color">): string {
  return m.color ? m.color : `var(${KIND_COLORS[m.kind]})`;
}

export function newMarker(
  id: string,
  name: string,
  position: number,
  duration = 0,
  kind: MarkerKind = "cue",
): MarkerDoc {
  return {
    id,
    name,
    kind,
    position: Math.max(0, Math.round(position)),
    duration: Math.max(0, Math.round(duration)),
    description: "",
    chapter: null,
    contracted_duration: null,
  };
}

/** "Marker 3" style name that is not taken yet. */
export function nextMarkerName(
  markers: readonly MarkerDoc[],
  base = "Marker",
): string {
  const used = new Set(markers.map((m) => m.name));
  for (let n = markers.length + 1; ; n++) {
    const name = `${base} ${n}`;
    if (!used.has(name)) return name;
  }
}

/** The markers whose ids are in `ids`, in time order (markers at the same spot keep their list order). */
export function pickedMarkers(markers: readonly MarkerDoc[], ids: ReadonlySet<string>): MarkerDoc[] {
  return markers.filter((m) => ids.has(m.id)).sort((a, b) => a.position - b.position);
}

/** Ids of every marker from `a` to `b` in time order, both ends included (Shift+click). Empty when either is missing. */
export function markersBetween(markers: readonly MarkerDoc[], a: string, b: string): string[] {
  const ordered = [...markers].sort((x, y) => x.position - y.position);
  const i = ordered.findIndex((m) => m.id === a);
  const j = ordered.findIndex((m) => m.id === b);
  if (i < 0 || j < 0) return [];
  return ordered.slice(Math.min(i, j), Math.max(i, j) + 1).map((m) => m.id);
}

/** The undo label for deleting `n` markers. */
export function deleteLabel(n: number): string {
  return n === 1 ? "Delete Marker" : `Delete ${n} Markers`;
}

/** Where a marker ends, in samples: its start for a point marker. */
export function markerEnd(m: Pick<MarkerDoc, "position" | "duration">): number {
  return m.position + Math.max(0, m.duration);
}

/** The markers that match what was typed in the search box: name, description or type, any case. Empty text keeps all. */
export function filterMarkers(markers: readonly MarkerDoc[], query: string): MarkerDoc[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...markers];
  return markers.filter((m) => matchesWords(q, m.name, m.description, KIND_LABELS[m.kind]));
}

/**
 * How long a point marker becomes when converted to a range: up to the end of the time selection
 * when one reaches past it, else five seconds.
 */
export function rangeLengthFor(m: Pick<MarkerDoc, "position">, selection: { start: number; end: number } | null | undefined, rate: number): number {
  if (selection && selection.end > m.position) return Math.round(selection.end - m.position);
  return Math.round(5 * rate);
}

/** The change that gives a marker a new type. Only ad slots carry a contracted length, so it is added or dropped with the type. */
export function kindChange(m: Pick<MarkerDoc, "kind" | "duration" | "contracted_duration">, kind: MarkerKind, rate: number): Omit<MarkerChange, "id"> {
  if (kind === "ad_slot") return { kind, contracted_duration: m.contracted_duration ?? (m.duration || 30 * rate) };
  return m.contracted_duration !== null ? { kind, clear_contracted: true } : { kind };
}

/** The playlist with the marker added at the end, or taken out when it is already there. Point markers never join. */
export function togglePlaylist(playlist: readonly string[] | undefined, m: Pick<MarkerDoc, "id" | "duration">): string[] {
  const list = playlist ?? [];
  if (list.includes(m.id)) return list.filter((id) => id !== m.id);
  return m.duration > 0 ? [...list, m.id] : [...list];
}

/** The marker whose flag is under `x` (pixels), nearest first, within `tolerance`. */
export function markerAt(
  markers: readonly MarkerDoc[],
  x: number,
  xOf: (sample: number) => number,
  tolerance = 5,
): MarkerDoc | null {
  let best: MarkerDoc | null = null;
  let bestD = Infinity;
  for (const m of markers) {
    const d = Math.abs(xOf(m.position) - x);
    if (d <= tolerance && d < bestD) {
      best = m;
      bestD = d;
    }
  }
  return best;
}

/** How far an ad read may be from its contracted length before an export says so, in seconds. */
export const AD_READ_TOLERANCE_S = 5;

export interface AdReadIssue {
  name: string;
  /** Contracted and actual length, in seconds. */
  contracted: number;
  actual: number;
}

/**
 * Ad slots whose range is more than the tolerance away from the contracted length.
 * A slot with no contracted length, or with no range yet (a point), is skipped.
 */
export function adReadIssues(
  markers: readonly Pick<MarkerDoc, "name" | "kind" | "duration" | "contracted_duration">[],
  rate: number,
): AdReadIssue[] {
  if (!(rate > 0)) return [];
  const out: AdReadIssue[] = [];
  for (const m of markers) {
    if (m.kind !== "ad_slot" || m.contracted_duration === null || m.duration <= 0) continue;
    const contracted = m.contracted_duration / rate;
    const actual = m.duration / rate;
    if (Math.abs(actual - contracted) > AD_READ_TOLERANCE_S) out.push({ name: m.name, contracted, actual });
  }
  return out;
}

/** One sentence for the export notice; empty when every read is close enough. */
export function adReadNote(markers: Parameters<typeof adReadIssues>[0], rate: number): string {
  const issues = adReadIssues(markers, rate);
  if (issues.length === 0) return "";
  const fmt = (n: number) => `${Math.round(n)} s`;
  const list = issues.slice(0, 3).map((i) => `${i.name || "Ad slot"} is ${fmt(i.actual)}, contracted ${fmt(i.contracted)}`).join("; ");
  return ` Ad read length: ${list}${issues.length > 3 ? ` and ${issues.length - 3} more` : ""}.`;
}
