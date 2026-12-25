// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Multitrack view state that is not part of the session document:
 * which track and clips are selected, and how times are shown.
 * Selection is not an edit, so it is not undoable.
 */

import { writable, type Readable } from "svelte/store";

/** How times show: minutes and seconds, plain seconds, bars and beats (at the session tempo), samples or timecode. */
export type TimeFormat = "time" | "seconds" | "bars" | "samples" | "timecode";

/** What clip drags and time selections snap to. */
export interface SnapSettings {
  on: boolean;
  clips: boolean;
  playhead: boolean;
  markers: boolean;
  ruler: boolean;
  /** How close, in screen pixels, a clip edge or cursor must be to a target before it snaps. */
  px: number;
}

/** The snap distances the Snapping button's menu offers, weakest first. */
export const SNAP_STRENGTHS: readonly { label: string; px: number }[] = [
  { label: "Light (4 px)", px: 4 },
  { label: "Normal (8 px)", px: 8 },
  { label: "Strong (16 px)", px: 16 },
  { label: "Very Strong (28 px)", px: 28 },
];

/** An empty stretch of a track picked by clicking it: the track and a sample inside the gap. The gap itself is looked up live, so edits never leave it stale. */
export interface GapPick {
  trackId: string;
  at: number;
}

export interface EditorState {
  selectedTrack: string | null;
  selectedClips: ReadonlySet<string>;
  /** The gap picked by a click on empty track space, or null. Picking clips or another track clears it. */
  selectedGap: GapPick | null;
  /** Markers picked in the Markers panel, by id. Independent of the clip selection. */
  selectedMarkers: ReadonlySet<string>;
  timeFormat: TimeFormat;
  /** Width of the lanes in pixels, for zoom commands. */
  width: number;
  snap: SnapSettings;
  /** Overlapping clips on a track crossfade when moved or trimmed into each other. */
  autoCrossfade: boolean;
  /** Waveform editor: a dragged selection moves its edges to the nearest zero crossings when the mouse is let go. */
  snapZero: boolean;
  /** Tracks showing each overlapping layer in its own band (Unfold Layers). Not saved. */
  unfolded: string[];
  /** Clip volume envelopes are shown and editable. */
  showVolume: boolean;
  /** Clip pan envelopes are shown and editable. */
  showPan: boolean;
  /** Clip effect-setting envelopes (Voice Chain automation) are shown and editable. */
  showFx: boolean;
  /** Which effect setting each clip shows, by clip id. Not saved. */
  fxLanes: Record<string, { slot: string; param: string }>;
  /** Which editor the Editor panel shows. */
  mode: EditorMode;
  /** What a drag or click in the multitrack does. */
  tool: EditorTool;
  /** How playback treats the time selection: loop it, skip it, or neither. */
  playMode: PlayMode;
  /** The lanes scroll to keep the playhead in view during playback. */
  followPlayhead: boolean;
  /** The Waveform editor's following scrolls smoothly once the playhead reaches the middle, instead of paging. */
  followSmooth: boolean;
  /** The Waveform editor shows the spectrum under the waveform. */
  showSpectrum: boolean;
  /** The Waveform editor shows the on-canvas level control (HUD). */
  showHud: boolean;
  /** The Waveform editor draws the pitch line over the spectrum. */
  showPitch: boolean;
  showRms: boolean;
  /** Draw what the previewed Voice Chain makes of the audio over the waveform. */
  showChainWave: boolean;
  /** What a drag does in the Waveform editor's spectrum. */
  spectralTool: SpectralTool;
  /** Brush Select and Spot Repair size, in pixels. */
  brushSize: number;
  /** How far Repair moves a selection toward the fill, in percent (100 fills completely). Not saved: it starts at 100. */
  repairStrength: number;
  /** Clips show stretch handles in their top corners; dragging one stretches the clip. */
  stretchHandles: boolean;
}

/**
 * time: select time, as on the waveform.
 * box, lasso, brush: select an area of time and frequency.
 * spot: paint over a short sound to fill it from the audio around it.
 */
export type SpectralTool = "time" | "box" | "lasso" | "brush" | "spot";

export type PlayMode = "normal" | "loop" | "skip";

export type EditorMode = "multitrack" | "waveform";
/**
 * move: select and drag clips, drag empty space to select time.
 * razor: click a clip to split it there (Shift: every track).
 * slip: drag inside a clip to move its audio without moving the clip.
 * time: drag anywhere, even over clips, to select time.
 */
export type EditorTool = "move" | "razor" | "slip" | "time";

const initial: EditorState = {
  selectedTrack: null,
  selectedClips: new Set(),
  selectedGap: null,
  selectedMarkers: new Set(),
  timeFormat: "time",
  width: 800,
  snap: { on: true, clips: true, playhead: true, markers: true, ruler: true, px: 8 },
  autoCrossfade: true,
  snapZero: false,
  unfolded: [],
  showVolume: true,
  showPan: false,
  showFx: false,
  fxLanes: {},
  mode: "multitrack",
  tool: "move",
  playMode: "normal",
  followPlayhead: true,
  followSmooth: false,
  showSpectrum: false,
  showHud: true,
  showPitch: false,
  showRms: false,
  showChainWave: true,
  spectralTool: "time",
  brushSize: 16,
  repairStrength: 100,
  stretchHandles: false,
};
const state = writable<EditorState>(initial);
let value: EditorState = initial;
state.subscribe((v) => (value = v));

export const editor: Readable<EditorState> & {
  current(): EditorState;
  selectTrack(id: string | null): void;
  selectClips(ids: Iterable<string>, track?: string | null): void;
  /** Picks a gap (and its track), or clears the pick. Clips are deselected. */
  selectGap(gap: GapPick | null): void;
  /** Picks markers in the Markers panel (replacing the pick), or clears it with an empty list. */
  selectMarkers(ids: Iterable<string>): void;
  setTimeFormat(f: TimeFormat): void;
  setWidth(w: number): void;
  setSnap(patch: Partial<SnapSettings>): void;
  setAutoCrossfade(on: boolean): void;
  setSnapZero(on: boolean): void;
  /** Unfold or fold the layers of a track. */
  toggleUnfolded(trackId: string): void;
  setShowVolume(on: boolean): void;
  setShowPan(on: boolean): void;
  setShowFx(on: boolean): void;
  pickFxLane(clipId: string, lane: { slot: string; param: string }): void;
  setMode(mode: EditorMode): void;
  setTool(tool: EditorTool): void;
  /** Turns a play mode on, or back to normal if it was already on. */
  togglePlayMode(mode: Exclude<PlayMode, "normal">): void;
  setFollowPlayhead(on: boolean): void;
  setFollowSmooth(on: boolean): void;
  setShowSpectrum(on: boolean): void;
  setShowPitch(on: boolean): void;
  setShowRms(on: boolean): void;
  setShowChainWave(on: boolean): void;
  setShowHud(on: boolean): void;
  setSpectralTool(tool: SpectralTool): void;
  setBrushSize(px: number): void;
  setRepairStrength(pct: number): void;
  setStretchHandles(on: boolean): void;
} = {
  subscribe: state.subscribe,
  current: () => value,
  selectTrack: (id) => state.update((s) => ({ ...s, selectedTrack: id, selectedClips: new Set(), selectedGap: null })),
  selectClips: (ids, track) =>
    state.update((s) => ({ ...s, selectedClips: new Set(ids), selectedGap: null, selectedTrack: track === undefined ? s.selectedTrack : track })),
  selectGap: (gap) => state.update((s) => ({ ...s, selectedGap: gap, selectedClips: new Set(), selectedTrack: gap ? gap.trackId : s.selectedTrack })),
  selectMarkers: (ids) => state.update((s) => ({ ...s, selectedMarkers: new Set(ids) })),
  setTimeFormat: (f) => state.update((s) => ({ ...s, timeFormat: f })),
  setAutoCrossfade: (on) => state.update((s) => ({ ...s, autoCrossfade: on })),
  setSnapZero: (on) => state.update((s) => ({ ...s, snapZero: on })),
  toggleUnfolded: (id) => state.update((s) => ({ ...s, unfolded: s.unfolded.includes(id) ? s.unfolded.filter((x) => x !== id) : [...s.unfolded, id] })),
  setShowVolume: (on) => state.update((s) => ({ ...s, showVolume: on })),
  setShowPan: (on) => state.update((s) => ({ ...s, showPan: on })),
  setShowFx: (on) => state.update((s) => ({ ...s, showFx: on })),
  pickFxLane: (clipId, lane) => state.update((s) => ({ ...s, showFx: true, fxLanes: { ...s.fxLanes, [clipId]: lane } })),
  setMode: (mode) => state.update((s) => (s.mode === mode ? s : { ...s, mode })),
  setTool: (tool) => state.update((s) => (s.tool === tool ? s : { ...s, tool })),
  togglePlayMode: (mode) => state.update((s) => ({ ...s, playMode: s.playMode === mode ? "normal" : mode })),
  setShowPitch: (on) => state.update((s) => ({ ...s, showPitch: on })),
  setShowChainWave: (on) => state.update((s) => ({ ...s, showChainWave: on })),
  setShowRms: (on) => state.update((s) => ({ ...s, showRms: on })),
  setSpectralTool: (tool) => state.update((s) => ({ ...s, spectralTool: tool })),
  setRepairStrength: (pct) => state.update((s) => ({ ...s, repairStrength: Math.max(5, Math.min(100, Math.round(pct))) })),
  setBrushSize: (px) => state.update((s) => ({ ...s, brushSize: Math.max(2, Math.min(80, Math.round(px))) })),
  setShowSpectrum: (on) => state.update((s) => ({ ...s, showSpectrum: on })),
  setShowHud: (on) => state.update((s) => ({ ...s, showHud: on })),
  setFollowPlayhead: (on) => state.update((s) => ({ ...s, followPlayhead: on })),
  setFollowSmooth: (on) => state.update((s) => ({ ...s, followSmooth: on })),
  setStretchHandles: (on) => state.update((s) => ({ ...s, stretchHandles: on })),
  setSnap: (patch) => state.update((s) => ({ ...s, snap: { ...s.snap, ...patch } })),
  setWidth: (w) => {
    if (w > 0 && w !== value.width) state.update((s) => ({ ...s, width: w }));
  },
};

/** The editor settings that are saved between runs. */
export interface EditorSettings {
  snap: SnapSettings;
  autoCrossfade: boolean;
  snapZero: boolean;
  timeFormat: TimeFormat;
  showVolume: boolean;
  showPan: boolean;
  playMode: PlayMode;
  followPlayhead: boolean;
  followSmooth: boolean;
  showSpectrum: boolean;
  showHud: boolean;
  showPitch: boolean;
  showRms: boolean;
  /** Draw what the previewed Voice Chain makes of the audio over the waveform. */
  showChainWave: boolean;
  brushSize: number;
  stretchHandles: boolean;
}

export function settingsOf(s: EditorState): EditorSettings {
  return { snap: s.snap, autoCrossfade: s.autoCrossfade, snapZero: s.snapZero, timeFormat: s.timeFormat, showVolume: s.showVolume, showPan: s.showPan, playMode: s.playMode, followPlayhead: s.followPlayhead, followSmooth: s.followSmooth, showSpectrum: s.showSpectrum, showHud: s.showHud, showPitch: s.showPitch, showRms: s.showRms, showChainWave: s.showChainWave, brushSize: s.brushSize, stretchHandles: s.stretchHandles };
}

/** Reads saved settings, keeping defaults for anything missing or the wrong type. */
export function parseSettings(raw: unknown, base: EditorSettings = settingsOf(initial)): EditorSettings {
  const o = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const snapRaw = (o.snap && typeof o.snap === "object" ? o.snap : {}) as Record<string, unknown>;
  const bool = (v: unknown, d: boolean) => (typeof v === "boolean" ? v : d);
  return {
    snap: {
      on: bool(snapRaw.on, base.snap.on),
      clips: bool(snapRaw.clips, base.snap.clips),
      playhead: bool(snapRaw.playhead, base.snap.playhead),
      markers: bool(snapRaw.markers, base.snap.markers),
      ruler: bool(snapRaw.ruler, base.snap.ruler),
      px: typeof snapRaw.px === "number" && snapRaw.px >= 2 && snapRaw.px <= 40 ? Math.round(snapRaw.px) : base.snap.px,
    },
    autoCrossfade: bool(o.autoCrossfade, base.autoCrossfade),
    snapZero: bool(o.snapZero, base.snapZero),
    showVolume: bool(o.showVolume, base.showVolume),
    showPan: bool(o.showPan, base.showPan),
    followPlayhead: bool(o.followPlayhead, base.followPlayhead),
    followSmooth: bool(o.followSmooth, base.followSmooth),
    showSpectrum: bool(o.showSpectrum, base.showSpectrum),
    showHud: bool(o.showHud, base.showHud),
    showPitch: bool(o.showPitch, base.showPitch),
    showRms: bool(o.showRms, base.showRms),
    showChainWave: bool(o.showChainWave, base.showChainWave),
    stretchHandles: bool(o.stretchHandles, base.stretchHandles),
    brushSize: typeof o.brushSize === "number" && o.brushSize >= 2 && o.brushSize <= 80 ? Math.round(o.brushSize) : base.brushSize,
    playMode: o.playMode === "loop" || o.playMode === "skip" || o.playMode === "normal" ? o.playMode : base.playMode,
    timeFormat: ["samples", "time", "timecode", "seconds", "bars"].includes(o.timeFormat as string) ? (o.timeFormat as TimeFormat) : base.timeFormat,
  };
}

/** Applies saved settings at startup. */
export function restoreSettings(raw: unknown): void {
  const s = parseSettings(raw);
  state.update((v) => ({ ...v, ...s }));
}
