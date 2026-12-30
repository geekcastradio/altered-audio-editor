// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * App-wide settings from Edit > Settings that are not editor state:
 * zoom step, fades, colors, the output device, autosave and so on.
 * Saved in the app's preferences under one key; read synchronously
 * wherever they apply, so a change takes effect on the next action.
 */

import type { AppTheme } from "../app/theme";
import { cleanBindings, type Binding } from "../app/controller/map";
import { sanitizeFavorites } from "../app/favorites";

/** A fade curve, as the session stores it. */
export type FadeShape = "linear" | "logarithmic" | "cosine" | "exponential" | "equal_power";
export type WheelAnchor = "mouse" | "between" | "playhead";

export interface AppColors {
  /** Waveforms in the Waveform editor. Empty keeps the theme color. */
  wave: string;
  playhead: string;
  accent: string;
  /** The selected track's lane. */
  laneSelected: string;
  /** The Waveform editor's background. */
  editorBg: string;
  /** The background of a selected stretch in the Waveform editor. */
  selectionBg: string;
  /** The waveform inside a selected stretch. */
  selectionWave: string;
  /** Spectrogram: quiet and loud. Both empty uses the scheme below. */
  spectrumLow: string;
  spectrumHigh: string;
  /** Spectrogram scheme used while quiet and loud are both empty: "" is Roseus (the default), "aae" is the teal and gold look, "classic" is the earlier orange look. */
  spectrumScheme: string;
  /** Phase Wheel: lowest and highest frequencies. Empty keeps red to magenta. */
  phaseLow: string;
  phaseHigh: string;
}

/** Interface sizes offered in Settings > Appearance, in percent. */
export const TEXT_SIZES = [90, 100, 110, 125, 150, 175, 200] as const;

export interface AppSettings {
  /** How much one Ctrl+wheel step zooms, in percent. */
  zoomStep: number;
  wheelAnchor: WheelAnchor;
  /** The plain mouse wheel over the timeline zooms. Off: it scrolls. Ctrl + wheel always zooms. */
  wheelZooms: boolean;
  /** Shape a new fade starts with. */
  fadeShape: FadeShape;
  /** Several files dropped on the Editor: one after another on one track, or each on its own track from the same time. */
  dropMany: "sequence" | "tracks";
  /** What the space bar does to a playing session. */
  colors: AppColors;
  /** The color theme: dark for long sessions, light, whichever the computer is set to, or classic (chosen in Settings only). */
  theme: AppTheme;
  /** How large the whole interface is, in percent: one of TEXT_SIZES. Text, numbers and controls scale together. */
  textSize: number;
  /** The Rust interface shows a box while files load. This interface has one of its own. */
  loadingBox: boolean;
  /** The language of the Rust interface, as a code such as "es". This interface is in English only. */
  language: string;
  /** Try the decoder built into the app before the system's for video pictures. Off by default. */
  videoBuiltIn: boolean;
  /** Show the video picture in the Video panel. Off: no pictures are decoded, and the video's sound plays as usual. */
  videoPicture: boolean;
  /** How sharp the video picture is while it plays: shrinks to keep up (auto), or a fixed share of full size. */
  videoResolution: "auto" | "full" | "half" | "quarter";
  /** 1 once the sharpness choice was moved to Automatic for everyone (0.75.11); a stored "full" without it is the old default, not a choice. */
  videoAutoRev: number;
  /** Who draws the video: the system's video player (smooth), or the app's own frame decoder. */
  videoPlayer: "system" | "frames";
  /** Experimental: the Waveform editor draws its lanes in a native surface (Windows). */
  nativeWaveformTest: boolean;
  /** System name of the output; null is the system default. */
  output: string | null;
  /** Device outputs (from 0) the stereo mix plays on: left, right. */
  outputPair: [number, number];
  /** 3D Space sessions heard on speakers: each speaker's device output (from 0) by name. Missing speakers play on the output at their place in the layout. */
  speakerOutputs: Record<string, number>;
  /** How lively the level meters are. */
  meterSpeed: "fast" | "medium" | "slow";
  /** How far down the level meters reach, in dB below full scale: one of METER_RANGES. */
  meterRangeDb: number;
  /** The custom loudness target: integrated LUFS and true peak ceiling. */
  customLufs: number;
  customPeak: number;
  /** The loudness card in the export dialogs: scan when asked, or on its own (whole mix or a quick sample), or leave the card out. It never blocks an export. */
  exportScan: "ask" | "always" | "quick" | "never";
  /** Assistant bridge: let a connected assistant read the session. Off until turned on. */
  assistantRead: boolean;
  /** Assistant bridge: let a connected assistant make changes (each one undoable). Off until turned on. */
  assistantChange: boolean;
  /** The shared Network Library folder on this computer. Empty when not connected. Saved per machine. */
  networkLibraryPath: string;
  /** Open the Network Library read-only, so nothing in the shared folder is changed from this computer. */
  networkLibraryReadOnly: boolean;
  /** When a session opens, say if its Network Library items have newer versions. Off by default. */
  networkLibraryCheckOnOpen: boolean;
  /** Show Settings as a menu of its own next to Help, as well as under Edit. Off by default. */
  showSettingsMenu: boolean;
  /** Write a log of video playback timings to a file on this computer, for finding why playback stutters. Off by default. */
  videoLog: boolean;
  /** Fetch video pictures from the app directly, without the command layer (falls back by itself). */
  videoFastRoute: boolean;
  /** Audio driver: the system's own, or ASIO (Windows release builds). */
  driver: "system" | "asio";
  /** Experimental: frames per audio buffer asked of the driver. 0 leaves it to the driver. */
  bufferFrames: number;
  /** Input the Waveform editor records from, as a track input ("Mono: ..." or "Stereo: ..."); null is the system default. */
  waveInput: string | null;
  /** Hear the input while recording in the Waveform editor. */
  waveMonitor: boolean;
  autosave: boolean;
  autosaveMinutes: number;
  /** Mix down sessions that use VST3 plug-ins at playback speed, for plug-ins that only work in real time. */
  realtimePlugins: boolean;
  /** VST3 and CLAP plug-ins may run. Off starts none; their slots stay in the file. */
  usePlugins: boolean;
  /** Show the Voice Chain when an effect is added from the Effects menu. */
  openChainOnAdd: boolean;
  /** Effects > Fill Single Click: Natural adds back matched room noise in the gap; Smooth adds none. */
  fillClickTexture: FillClickTexture;
  /** Soloing a track unsolos the others. */
  soloExclusive: boolean;
  /** Recorded automation drops points within this percent of a lane's range of the line between their neighbors (0 keeps every point). */
  autoThinPercent: number;
  /** Meter color changes, dBFS. */
  meterYellowDb: number;
  meterRedDb: number;
  /** Keep older copies of the session file in a Backups folder when saving. */
  backups: boolean;
  backupCount: number;
  /** How many files and sessions Open Recent remembers. */
  recentCount: number;
  /** Copy audio imported into a saved session into its folder: always, ask each time, or never. */
  copyMedia: "always" | "ask" | "never";
  /** The folder in the session folder that copies go into. */
  mediaFolder: string;
  /** When saving, copy in any audio the session uses from outside its folder. */
  collectOnSave: boolean;
  /** When saving, write recordings and untitled files from the cache as FLAC and use those. */
  compressCache: boolean;
  /** When the app starts, remove old edit results and stream copies nothing uses. */
  autoCleanCache: boolean;
  /** When the app closes, remove edit results and stream copies no recent session uses. */
  cleanCacheOnClose: boolean;
  /** Cache size limit in megabytes. 0 means no limit. Over it, rebuildable files go first, then a notice asks what to do. */
  cacheLimitMb: number;
  /** Settings saved before 0.75.29 hold a 0 nobody picked. Without this mark a 0 becomes the default. */
  cacheLimitChosen: boolean;
  /** Leave files from libraries where they are: libraries keep their own copies. */
  leaveLibraryFiles: boolean;
  /** Seconds counted down before recording starts; 0 starts at once. */
  countdownSec: number;
  /** Name new markers start with, numbered after it. */
  markerName: string;
  /** New markers join the clip under them and move with it. Off keeps markers on the timeline until attached from the menu. */
  attachMarkersToClips: boolean;
  /** Frames per second for timecode. */
  timecodeFps: number;
  /** The Phase Wheel's choices, kept for every file and session. */
  phaseWheel: PhaseWheelPrefs;
  /** View > Music Mode: offers the music tools (MIDI tracks, the Amp Model, the metronome). Off keeps them out of the way. */
  musicMode: boolean;
  /** Which network Remove Music uses to split a recording. */
  musicRemoverEngine: "demucs" | "mdx";
  /** Ask before Save writes over the original audio file in the Waveform editor. */
  askBeforeSave: boolean;
  /** Ask before Save encodes an MP3 again (it loses a little quality each time). On unless turned off. */
  askBeforeReencode: boolean;
  /** View > Quick Actions Bar: a row in the tool strip with the commands pinned to Favorites. Off draws nothing. */
  quickActionsBar: boolean;
  /** Commands pinned to Favorites, as action ids in the order pinned. Starts empty. */
  favorites: string[];
  /** Transport > Return to Start on Stop: Stop (and Space while playing) puts the playhead back where playback began. Off leaves it where playback stopped. */
  returnOnStop: boolean;
  /** Take lanes and comping: the Takes panel and the Make Takes and Flatten Takes commands. Off hides them; sessions with takes still play the chosen takes. */
  takeLanes: boolean;
  /** Playback speed: the Transport > Playback Speed choices (0.5x to 2x, pitch kept). Off until turned on. */
  playbackSpeed: boolean;
  /** Finished export notices offer a button that shows the file in the system file manager. */
  revealAfterExport: boolean;
  /** Dragging the playhead along the ruler plays the audio under it. */
  scrubAudio: boolean;
  /** Double-click on a clip (and Open in Waveform Editor) opens only the clip's part, in a copy with a little extra either side, instead of its whole file. */
  clipEditPart: boolean;
  /** A tab over the Multitrack editor for each open session. Off, the Files panel switches between them. */
  sessionTabs: boolean;
  /** Offer the Amp Model in the Add effect menus even with Music Mode off (it is a music tool, so off by default). */
  ampModelAlways: boolean;
  /** Playback that starts inside a selection stops at its end. On by default, as in most editors. */
  stopAtSelectionEnd: boolean;
  /** The metronome, kept between runs. */
  metronome: MetronomePrefs;
  /** Help > Check for Updates once a week on its own. Off unless turned on (Settings > Privacy). */
  updateCheck: boolean;
  /** How often the on-its-own check runs when it is on: every start, or at most once a week. */
  updateEvery: UpdateEvery;
  /** With the notice on: install a newer version at start-up on its own (only copies that can update themselves). Off: it asks first. */
  updateAutoInstall: boolean;
  /** When the last update check ran, in milliseconds since 1970. 0 means never. */
  lastUpdateCheck: number;
  /** MIDI inputs listened to as controllers (by name). */
  controllerPorts: string[];
  /** What each control on them does. */
  controllerBindings: Binding[];
  /** Send fader positions and button and ring lights back to those devices (motorized faders). */
  controllerFeedback: boolean;
  /** The newest welcome page the person has seen (0: none). See app/welcome.ts. */
  welcomeRev: number;
  /** 3D Space: dots snap to speakers, the center lines and a grid; turns snap to 15 degrees. */
  spaceSnap: boolean;
}

/** How often the optional update notice looks for a new version. */
export type UpdateEvery = "launch" | "week";

export type FillClickTexture = "natural" | "smooth";

export type MetronomeSound = "tick" | "wood" | "beep" | "shaker";
export type MetronomeSubdivide = "none" | "halves" | "triplets" | "quarters";
export interface MetronomePrefs {
  /** The metronome is on: its track shows and it clicks (unless muted). */
  on: boolean;
  /** Its track's mute: silent, but the track stays. */
  muted: boolean;
  /** Click during playback and recording, or while recording only. */
  when: "always" | "recording";
  levelDb: number;
  sound: MetronomeSound;
  /** The first beat of each bar clicks higher. */
  accent: boolean;
  subdivide: MetronomeSubdivide;
}
export const METRONOME_SOUNDS: { value: MetronomeSound; label: string }[] = [
  { value: "tick", label: "Tick" },
  { value: "wood", label: "Wood" },
  { value: "beep", label: "Beep" },
  { value: "shaker", label: "Shaker" },
];
export const METRONOME_SUBDIVIDE: { value: MetronomeSubdivide; label: string }[] = [
  { value: "none", label: "Beats only" },
  { value: "halves", label: "Halves" },
  { value: "triplets", label: "Triplets" },
  { value: "quarters", label: "Quarters" },
];

export type PhaseSignal = "left" | "right" | "mid" | "side";
export interface PhaseWheelPrefs {
  /** Frames analysed each time. */
  size: number;
  /** Pictures a second, at most. */
  fps: number;
  a: PhaseSignal;
  b: PhaseSignal;
}
export const PHASE_SIZES = [1024, 2048, 4096, 8192, 16384] as const;
export const PHASE_RATES = [15, 30, 60, 120] as const;
const PHASE_SIGNALS: readonly PhaseSignal[] = ["left", "right", "mid", "side"];

export const TIMECODE_RATES = [24, 25, 30, 50, 60] as const;

export const NO_COLORS: AppColors = {
  wave: "",
  playhead: "",
  accent: "",
  laneSelected: "",
  editorBg: "",
  selectionBg: "",
  selectionWave: "",
  spectrumLow: "",
  spectrumHigh: "",
  spectrumScheme: "",
  phaseLow: "",
  phaseHigh: "",
};

export const DEFAULT_SETTINGS: AppSettings = {
  zoomStep: 25,
  wheelAnchor: "between",
  wheelZooms: true,
  fadeShape: "cosine",
  dropMany: "tracks",
  colors: { ...NO_COLORS },
  theme: "dark",
  textSize: 100,
  loadingBox: false,
  language: "en",
  videoBuiltIn: false,
  videoPicture: true,
  videoResolution: "auto",
  videoAutoRev: 1,
  videoPlayer: "system",
  nativeWaveformTest: false,
  output: null,
  outputPair: [0, 1],
  speakerOutputs: {},
  waveInput: null,
  waveMonitor: false,
  driver: "system",
  bufferFrames: 0,
  meterSpeed: "fast",
  meterRangeDb: 60,
  customLufs: -18,
  customPeak: -1,
  exportScan: "ask",
  assistantRead: false,
  assistantChange: false,
  networkLibraryPath: "",
  networkLibraryReadOnly: true,
  networkLibraryCheckOnOpen: false,
  showSettingsMenu: false,
  videoLog: false,
  videoFastRoute: true,
  autosave: true,
  autosaveMinutes: 2,
  openChainOnAdd: true,
  fillClickTexture: "natural",
  realtimePlugins: false,
  usePlugins: true,
  soloExclusive: false,
  autoThinPercent: 0.3,
  meterYellowDb: -12,
  meterRedDb: -3,
  backups: false,
  backupCount: 5,
  recentCount: 10,
  copyMedia: "never",
  mediaFolder: "Audio",
  collectOnSave: true,
  compressCache: true,
  autoCleanCache: true,
  cleanCacheOnClose: true,
  cacheLimitMb: 5120,
  cacheLimitChosen: true,
  leaveLibraryFiles: true,
  countdownSec: 0,
  markerName: "Marker",
  timecodeFps: 30,
  phaseWheel: { size: 4096, fps: 60, a: "left", b: "right" },
  musicMode: false,
  attachMarkersToClips: false,
  musicRemoverEngine: "mdx",
  askBeforeSave: false,
  askBeforeReencode: true,
  quickActionsBar: false,
  favorites: [],
  returnOnStop: true,
  takeLanes: true,
  playbackSpeed: false,
  revealAfterExport: true,
  scrubAudio: false,
  clipEditPart: false,
  sessionTabs: false,
  ampModelAlways: false,
  stopAtSelectionEnd: true,
  updateCheck: false,
  updateEvery: "week",
  updateAutoInstall: false,
  lastUpdateCheck: 0,
  controllerPorts: [],
  controllerBindings: [],
  controllerFeedback: false,
  welcomeRev: 0,
  spaceSnap: true,
  metronome: { on: false, muted: false, when: "always", levelDb: -6, sound: "tick", accent: true, subdivide: "none" },
};

const HEX = /^#[0-9a-f]{6}$/i;

/** Saved settings, with defaults for anything missing, out of range or the wrong type. */
export function sanitizeSettings(raw: unknown): AppSettings {
  const o = (raw && typeof raw === "object" ? raw : {}) as Record<
    string,
    unknown
  >;
  const d = DEFAULT_SETTINGS;
  const num = (v: unknown, lo: number, hi: number, def: number) =>
    typeof v === "number" && Number.isFinite(v)
      ? Math.min(hi, Math.max(lo, v))
      : def;
  const bool = (v: unknown, def: boolean) => (typeof v === "boolean" ? v : def);
  const c = (
    o.colors && typeof o.colors === "object" ? o.colors : {}
  ) as Record<string, unknown>;
  const color = (v: unknown) =>
    typeof v === "string" && HEX.test(v) ? v.toLowerCase() : "";
  const yellow = num(o.meterYellowDb, -40, -1, d.meterYellowDb);
  return {
    zoomStep: Math.round(num(o.zoomStep, 5, 100, d.zoomStep)),
    wheelAnchor: o.wheelAnchor === "playhead" || o.wheelAnchor === "between" || o.wheelAnchor === "mouse" ? o.wheelAnchor : d.wheelAnchor,
    wheelZooms: bool(o.wheelZooms, d.wheelZooms),
    dropMany: o.dropMany === "sequence" ? "sequence" : "tracks",
    fadeShape:
      o.fadeShape === "linear" || o.fadeShape === "logarithmic" || o.fadeShape === "exponential" || o.fadeShape === "equal_power"
        ? o.fadeShape
        : "cosine",
    // Older files kept the darker look as a panel setting; it is now the Classic theme.
    theme:
      o.theme === "light" ? "light" : o.theme === "system" ? "system" : o.theme === "classic" || (o.surface === "classic" && (o.theme === undefined || o.theme === "dark")) ? "classic" : "dark",
    textSize: (TEXT_SIZES as readonly number[]).includes(o.textSize as number) ? (o.textSize as number) : 100,
    loadingBox: o.loadingBox === true,
    language: typeof o.language === "string" && /^[A-Za-z0-9-]{2,12}$/.test(o.language) ? o.language : "en",
    videoBuiltIn: o.videoBuiltIn === true,
    videoPicture: o.videoPicture !== false,
    videoResolution:
      o.videoResolution === "half" || o.videoResolution === "quarter"
        ? o.videoResolution
        : o.videoResolution === "full" && o.videoAutoRev === 1
          ? "full"
          : "auto",
    videoAutoRev: 1,
    videoPlayer: o.videoPlayer === "frames" ? "frames" : "system",
    nativeWaveformTest: o.nativeWaveformTest === true,
    colors: {
      wave: color(c.wave),
      playhead: color(c.playhead),
      accent: color(c.accent),
      laneSelected: color(c.laneSelected),
      editorBg: color(c.editorBg),
      selectionBg: color(c.selectionBg),
      selectionWave: color(c.selectionWave),
      spectrumLow: color(c.spectrumLow),
      spectrumHigh: color(c.spectrumHigh),
      spectrumScheme: c.spectrumScheme === "aae" || c.spectrumScheme === "classic" || c.spectrumScheme === "fire" ? c.spectrumScheme : "",
      phaseLow: color(c.phaseLow),
      phaseHigh: color(c.phaseHigh),
    },
    output: typeof o.output === "string" && o.output.trim() ? o.output : null,
    outputPair:
      Array.isArray(o.outputPair) && o.outputPair.length === 2 && o.outputPair.every((v) => Number.isInteger(v) && v >= 0 && v < 64)
        ? [o.outputPair[0] as number, o.outputPair[1] as number]
        : [0, 1],
    speakerOutputs: Object.fromEntries(
      Object.entries(typeof o.speakerOutputs === "object" && o.speakerOutputs ? (o.speakerOutputs as Record<string, unknown>) : {}).filter(
        (e): e is [string, number] => /^[A-Za-z]{1,4}$/.test(e[0]) && Number.isInteger(e[1]) && (e[1] as number) >= 0 && (e[1] as number) < 64,
      ),
    ),
    driver: o.driver === "asio" ? "asio" : "system",
    bufferFrames: typeof o.bufferFrames === "number" && Number.isInteger(o.bufferFrames) && o.bufferFrames >= 0 && o.bufferFrames <= 8192 ? o.bufferFrames : d.bufferFrames,
    meterSpeed:
      o.meterSpeed === "medium" || o.meterSpeed === "slow"
        ? o.meterSpeed
        : "fast",
    meterRangeDb: METER_RANGES.includes(o.meterRangeDb as number) ? (o.meterRangeDb as number) : d.meterRangeDb,
    assistantRead: o.assistantRead === true,
    assistantChange: o.assistantChange === true,
    networkLibraryPath: typeof o.networkLibraryPath === "string" ? o.networkLibraryPath.trim().slice(0, 1000) : "",
    networkLibraryReadOnly: o.networkLibraryReadOnly !== false,
    networkLibraryCheckOnOpen: o.networkLibraryCheckOnOpen === true,
    showSettingsMenu: o.showSettingsMenu === true,
    videoLog: o.videoLog === true,
    videoFastRoute: o.videoFastRoute !== false,
    exportScan: o.exportScan === "always" || o.exportScan === "quick" || o.exportScan === "never" ? o.exportScan : "ask",
    customLufs: Math.round(num(o.customLufs, -40, -5, d.customLufs) * 10) / 10,
    customPeak: Math.round(num(o.customPeak, -10, 0, d.customPeak) * 10) / 10,
    waveInput:
      typeof o.waveInput === "string" && /^(Mono|Stereo): /.test(o.waveInput)
        ? o.waveInput
        : null,
    waveMonitor: bool(o.waveMonitor, d.waveMonitor),
    autosave: bool(o.autosave, d.autosave),
    autosaveMinutes: Math.round(
      num(o.autosaveMinutes, 1, 60, d.autosaveMinutes),
    ),
    openChainOnAdd: bool(o.openChainOnAdd, d.openChainOnAdd),
    fillClickTexture: o.fillClickTexture === "smooth" ? "smooth" : d.fillClickTexture,
    realtimePlugins: bool(o.realtimePlugins, d.realtimePlugins),
    usePlugins: bool(o.usePlugins, d.usePlugins),
    soloExclusive: bool(o.soloExclusive, d.soloExclusive),
    autoThinPercent: Math.round(num(o.autoThinPercent, 0, 2, d.autoThinPercent) * 100) / 100,
    meterYellowDb: yellow,
    // Red sits above yellow.
    meterRedDb: num(
      o.meterRedDb,
      yellow + 1,
      0,
      Math.max(d.meterRedDb, yellow + 1),
    ),
    backups: bool(o.backups, d.backups),
    backupCount: Math.round(num(o.backupCount, 1, 50, d.backupCount)),
    recentCount: Math.round(num(o.recentCount, 1, 20, d.recentCount)),
    copyMedia: o.copyMedia === "ask" || o.copyMedia === "always" ? o.copyMedia : d.copyMedia,
    mediaFolder: typeof o.mediaFolder === "string" && o.mediaFolder.replace(/[\\/:*?"<>|.]/g, "").trim() ? o.mediaFolder.replace(/[\\/:*?"<>|]/g, "").trim().slice(0, 60) : d.mediaFolder,
    collectOnSave: bool(o.collectOnSave, d.collectOnSave),
    compressCache: bool(o.compressCache, d.compressCache),
    autoCleanCache: bool(o.autoCleanCache, d.autoCleanCache),
    cleanCacheOnClose: bool(o.cleanCacheOnClose, d.cleanCacheOnClose),
    cacheLimitMb:
      o.cacheLimitMb === 0 && o.cacheLimitChosen !== true
        ? d.cacheLimitMb
        : Math.round(num(o.cacheLimitMb, 0, 1_000_000, d.cacheLimitMb)),
    cacheLimitChosen: true,
    leaveLibraryFiles: bool(o.leaveLibraryFiles, d.leaveLibraryFiles),
    countdownSec: Math.round(num(o.countdownSec, 0, 10, d.countdownSec)),
    markerName:
      typeof o.markerName === "string" && o.markerName.trim()
        ? o.markerName.trim().slice(0, 40)
        : d.markerName,
    timecodeFps: TIMECODE_RATES.includes(o.timecodeFps as never)
      ? (o.timecodeFps as number)
      : d.timecodeFps,
    phaseWheel: phasePrefs(o.phaseWheel),
    musicMode: bool(o.musicMode, d.musicMode),
    attachMarkersToClips: bool(o.attachMarkersToClips, d.attachMarkersToClips),
    musicRemoverEngine: o.musicRemoverEngine === "demucs" ? "demucs" : d.musicRemoverEngine,
    askBeforeSave: bool(o.askBeforeSave, d.askBeforeSave),
    askBeforeReencode: bool(o.askBeforeReencode, d.askBeforeReencode),
    quickActionsBar: bool(o.quickActionsBar, d.quickActionsBar),
    favorites: sanitizeFavorites(o.favorites),
    returnOnStop: bool(o.returnOnStop, d.returnOnStop),
    takeLanes: bool(o.takeLanes, d.takeLanes),
    playbackSpeed: bool(o.playbackSpeed, d.playbackSpeed),
    revealAfterExport: bool(o.revealAfterExport, d.revealAfterExport),
    scrubAudio: bool(o.scrubAudio, d.scrubAudio),
    clipEditPart: bool(o.clipEditPart, d.clipEditPart),
    sessionTabs: bool(o.sessionTabs, d.sessionTabs),
    ampModelAlways: bool(o.ampModelAlways, d.ampModelAlways),
    stopAtSelectionEnd: bool(o.stopAtSelectionEnd, d.stopAtSelectionEnd),
    updateCheck: bool(o.updateCheck, d.updateCheck),
    updateEvery: o.updateEvery === "launch" ? "launch" : d.updateEvery,
    updateAutoInstall: bool(o.updateAutoInstall, d.updateAutoInstall),
    lastUpdateCheck:
      typeof o.lastUpdateCheck === "number" && Number.isFinite(o.lastUpdateCheck) && o.lastUpdateCheck > 0
        ? Math.floor(o.lastUpdateCheck)
        : d.lastUpdateCheck,
    metronome: metronomePrefs(o.metronome),
    controllerPorts: Array.isArray(o.controllerPorts) ? o.controllerPorts.filter((p): p is string => typeof p === "string" && p.length > 0 && p.length < 200).slice(0, 16) : d.controllerPorts,
    controllerBindings: cleanBindings(o.controllerBindings),
    controllerFeedback: o.controllerFeedback === true,
    welcomeRev:
      typeof o.welcomeRev === "number" && Number.isFinite(o.welcomeRev)
        ? Math.max(0, Math.floor(o.welcomeRev))
        : o.welcomeSeen === true
          ? 1
          : d.welcomeRev,
    spaceSnap: bool(o.spaceSnap, d.spaceSnap),
  };
}

function metronomePrefs(raw: unknown): MetronomePrefs {
  const m = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const d = DEFAULT_SETTINGS.metronome;
  const lvl = typeof m.levelDb === "number" && Number.isFinite(m.levelDb) ? Math.min(6, Math.max(-60, m.levelDb)) : d.levelDb;
  return {
    on: typeof m.on === "boolean" ? m.on : d.on,
    muted: typeof m.muted === "boolean" ? m.muted : d.muted,
    when: m.when === "recording" ? "recording" : "always",
    levelDb: Math.round(lvl * 10) / 10,
    sound: METRONOME_SOUNDS.some((x) => x.value === m.sound) ? (m.sound as MetronomeSound) : d.sound,
    accent: typeof m.accent === "boolean" ? m.accent : d.accent,
    subdivide: METRONOME_SUBDIVIDE.some((x) => x.value === m.subdivide) ? (m.subdivide as MetronomeSubdivide) : d.subdivide,
  };
}

function phasePrefs(raw: unknown): PhaseWheelPrefs {
  const p = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const d = DEFAULT_SETTINGS.phaseWheel;
  const sig = (v: unknown, def: PhaseSignal) => (PHASE_SIGNALS.includes(v as PhaseSignal) ? (v as PhaseSignal) : def);
  return {
    size: PHASE_SIZES.includes(p.size as never) ? (p.size as number) : d.size,
    fps: PHASE_RATES.includes(p.fps as never) ? (p.fps as number) : d.fps,
    a: sig(p.a, d.a),
    b: sig(p.b, d.b),
  };
}

type Listener = (s: AppSettings) => void;

class SettingsStore {
  private value: AppSettings = {
    ...DEFAULT_SETTINGS,
    colors: { ...NO_COLORS },
  };
  private readonly listeners = new Set<Listener>();

  get current(): AppSettings {
    return this.value;
  }

  set(next: AppSettings): void {
    this.value = sanitizeSettings(next);
    for (const fn of this.listeners) fn(this.value);
  }

  subscribe(fn: Listener): () => void {
    this.listeners.add(fn);
    fn(this.value);
    return () => {
      this.listeners.delete(fn);
    };
  }
}

export const settings = new SettingsStore();

/** The Ctrl+wheel zoom ratios for zooming in and out. */
/**
 * Where a wheel zoom centers, in pixels across a view `width` wide: the
 * pointer, the playhead (when in view), or between the pointer and the
 * middle of the view (pulled 40% toward the middle, so zooming drifts
 * less). Over a ruler, `exact` keeps it on the pointer.
 */
export function wheelAnchorX(mouse: number, width: number, playheadX: number, exact = false): number {
  const a = settings.current.wheelAnchor;
  if (exact || a === "mouse") return mouse;
  if (a === "playhead") return Math.max(0, Math.min(width, playheadX));
  return mouse + (width / 2 - mouse) * 0.4;
}

export function zoomRatios(step = settings.current.zoomStep): {
  zoomIn: number;
  zoomOut: number;
} {
  const out = 1 + step / 100;
  return { zoomIn: 1 / out, zoomOut: out };
}

/** The theme color overrides as CSS variables; empty ones fall back to the theme. */
export function colorVars(c: AppColors): Record<string, string> {
  const v: Record<string, string> = {};
  if (c.wave) v["--wave"] = c.wave;
  if (c.playhead) v["--playhead"] = c.playhead;
  if (c.accent) v["--accent"] = c.accent;
  if (c.laneSelected) v["--lane-selected"] = c.laneSelected;
  if (c.editorBg) v["--editor-bg"] = c.editorBg;
  if (c.selectionBg) v["--selection-bg"] = c.selectionBg;
  if (c.selectionWave) v["--selection-wave"] = c.selectionWave;
  return v;
}

/** The depths the level meters can reach, in dB below full scale. */
export const METER_RANGES: readonly number[] = [24, 48, 60, 72, 96, 120];

/** Where a level in dBFS sits on a meter with this floor (default -60 to 0 dB), as a percentage. */
export function meterPercent(db: number, floorDb = -60): number {
  return Math.max(0, Math.min(100, ((db - floorDb) / -floorDb) * 100));
}
