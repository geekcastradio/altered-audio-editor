// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Typed wrappers around Tauri commands. Components call these,
 * never `invoke` directly, so the command surface stays in one place.
 */

import { fetchFrame } from "./video-fast";
import { splitSourceKey } from "./media-source";
import type { ChannelLevels } from "../panels/editor/normalize";
import { listen } from "@tauri-apps/api/event";
import type { OutputFormat } from "./output-format";
import { invoke } from "@tauri-apps/api/core";
import type { EffectChainDoc, EffectSlotDoc, MediaRefDoc, MaskBoxDoc, MidiClipDoc, TrackDoc } from "../stores/session";
import type { VideoMeta, VideoStats } from "./video";
import type { SpectralMask } from "../panels/editor/spectrum";

export interface AppInfo {
  version: string;
  sessionSchemaVersion: number;
}

/** Opens the native window beside this one (experimental). Fails with the reason if it cannot. */
export async function openNativeUi(): Promise<void> {
  await invoke("open_native_ui");
}

/** How the swap seam runs: `off`, `shadow` or `swap`. Set under Experimental in Settings or by `AAE_TWIN_CHECK`; see `twin.ts`. */
export async function twinMode(): Promise<string> {
  return invoke<string>("twin_mode");
}

/** Compares the TypeScript answer for a rule with the Rust one. Returns the difference, or null when they agree. */
export async function twinCompare(name: string, input: unknown, ts: unknown): Promise<string | null> {
  return invoke<string | null>("twin_compare", { name, input, ts });
}

/** The Rust answer for a rule (swap mode only). */
export async function twinRun(name: string, input: unknown): Promise<unknown> {
  return invoke<unknown>("twin_run", { name, input });
}

/** Free bytes on the drive that holds `path`, or the Documents drive; null when unknown. */
export const diskFree = (path?: string | null): Promise<number | null> => invoke<number | null>("disk_free", { path: path ?? null });

export function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}

/** Quits the app. */
export function exitApp(): Promise<void> {
  return invoke<void>("app_exit");
}

/** Minimizes the main window. */
export function minimizeWindow(): Promise<void> {
  return invoke<void>("app_minimize");
}

/** The user's saved shortcut changes. */
export function loadKeymapOverrides(): Promise<Record<string, string[]>> {
  return invoke<Record<string, string[]>>("keymap_load");
}

export function saveKeymapOverrides(bindings: Record<string, string[]>): Promise<void> {
  return invoke<void>("keymap_save", { bindings });
}

/** Opens a thegcrn.com page in the default browser. Other sites are refused by the core. */
export function openLink(url: string): Promise<void> {
  return invoke<void>("open_link", { url });
}

/** What the core reports about one audio file. */
export interface AudioInfo {
  path: string;
  name: string;
  /** Container, for example "WAV" or "M4A". */
  format: string;
  /** Codec, for example "PCM 24-bit" or "MP3". */
  codec: string;
  sampleRate: number;
  channels: number;
  /** Length in sample frames at the file's own rate. */
  length: number;
  /** Bits per sample for lossless files, otherwise null. */
  bitDepth: number | null;
  fileSize: number;
}

/** Expands folders into the audio files inside them. Files pass through. */
export interface CopyInResult {
  /** Where each file is now, in the order given. */
  paths: string[];
  copied: number;
  reused: number;
  failed: string[];
}

/** Copies audio into `folder` in the folder of the session saved at `session`. */
export function mediaCopyIn(session: string, folder: string, paths: string[]): Promise<CopyInResult> {
  return invoke<CopyInResult>("media_copy_in", { session, folder, paths });
}

export function expandMediaPaths(paths: string[]): Promise<string[]> {
  return invoke<string[]>("media_expand", { paths });
}

/** Identifies and measures one audio file. Rejects with a user-facing message. */
export function probeMedia(key: string): Promise<AudioInfo> {
  const { path, stream } = splitSourceKey(key);
  return invoke<AudioInfo>("media_probe", { path, stream });
}

/** One audio stream inside a file, as the core lists it. */
export interface AudioStreamInfo {
  id: number;
  number: number;
  codec: string;
  sample_rate: number | null;
  channels: number | null;
  language: string | null;
  name: string | null;
  is_default: boolean;
}

/** The audio streams inside a file. A file with one stream, or none that can be read, gives a list of at most one. */
export function mediaAudioStreams(path: string): Promise<AudioStreamInfo[]> {
  return invoke<AudioStreamInfo[]>("media_audio_streams", { path });
}

/** Shows the Import Files dialog. Resolves to [] on cancel. */
export function pickMediaFiles(): Promise<string[]> {
  return invoke<string[]>("media_pick_files");
}

/** Opens the system file manager with the file selected. */
export function revealMedia(path: string): Promise<void> {
  return invoke<void>("media_reveal", { path });
}

/** Shows the Import Folder dialog. Resolves to null on cancel. */
export function pickMediaFolder(): Promise<string | null> {
  return invoke<string | null>("media_pick_folder");
}

/** A drive or common folder for the Drive Manager. */
export interface BrowseLocation {
  path: string;
  label: string;
  kind: "drive" | "place";
}

/** One row of a folder listing. */
export interface BrowseEntry {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  /** Milliseconds since 1970, or null. */
  modified: number | null;
  /** An audio file the app can open. */
  audio: boolean;
}

export function browseLocations(): Promise<BrowseLocation[]> {
  return invoke<BrowseLocation[]>("browse_locations");
}

export function browseList(path: string, audioOnly: boolean): Promise<BrowseEntry[]> {
  return invoke<BrowseEntry[]>("browse_list", { path, audioOnly });
}

export interface PreviewStatus {
  playing: boolean;
  /** Highest sample left and right since the last status, 0 to 1. */
  peak: [number, number];
  path: string | null;
  /** Seconds from the start of the file. */
  position: number;
}

/**
 * Plays a file on the default output device, stopping any other preview. The first argument is a source key
 * (see media-source.ts): a plain path, or a path with a chosen audio stream of a video.
 */
export function previewPlay(key: string, start = 0): Promise<void> {
  const { path, stream } = splitSourceKey(key);
  return invoke<void>("preview_play", { path, start, stream: stream ?? null });
}

/** Plays a Soundboard pad over whatever is playing or recording. */
export function padPlay(pad: number, path: string): Promise<void> {
  return invoke<void>("pad_play", { pad, path });
}

export function padsStop(): Promise<void> {
  return invoke<void>("pads_stop");
}

export function previewStop(): Promise<void> {
  return invoke<void>("preview_stop");
}

export function previewStatus(): Promise<PreviewStatus> {
  return invoke<PreviewStatus>("preview_status");
}

export function loadPreferences(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("preferences_load");
}

export function savePreferences(values: Record<string, unknown>): Promise<void> {
  return invoke<void>("preferences_save", { values });
}

/** A library index (`library.json`). Field names match the file format. */
export interface Library {
  format: "altaudio.library";
  schema_version: number;
  id: string;
  name: string;
  scope: "show" | "network";
  created: string;
  items: LibraryItem[];
  collections: LibraryCollection[];
  /** Show badge color (palette token or #rrggbb). */
  color?: string | null;
  /** Cover picture: the id of an image item in this library, shown in place of the badge. */
  cover?: string | null;
}

export interface LibraryItem {
  id: string;
  name: string;
  kind: "audio" | "image";
  /** Relative to the library folder when copied in, absolute when linked. */
  file: string;
  copied: boolean;
  original_path: string | null;
  sample_rate: number;
  channels: number;
  /** Samples at the file's own rate. */
  length: number;
  tags: string[];
  notes: string;
  color: string | null;
  added: string;
  /** Pixels, for a picture. */
  width?: number;
  height?: number;
  /** Set on items copied from a Network Library, and on the items of the Network Library itself. */
  origin?: NetworkOrigin;
}

/** Which Network Library item and version an item came from. */
export interface NetworkOrigin {
  library: string;
  item: string;
  version: number;
  hash: string;
}

/** A bin: a named group of library items. An item can be in several. */
export interface LibraryCollection {
  id: string;
  name: string;
  items: string[];
  /** Palette token or #rrggbb. */
  color?: string | null;
}

export interface LibraryImportResult {
  items: LibraryItem[];
  skipped: { path: string; reason: string }[];
}

export function libraryDefaultRoot(): Promise<string> {
  return invoke<string>("library_default_root");
}

export function libraryCreate(dir: string, name: string): Promise<Library> {
  return invoke<Library>("library_create", { dir, name });
}

export function libraryOpen(dir: string): Promise<Library> {
  return invoke<Library>("library_open", { dir });
}

export function librarySave(dir: string, library: Library): Promise<void> {
  return invoke<void>("library_save", { dir, library });
}

export function libraryImport(dir: string, paths: string[], copy: boolean): Promise<LibraryImportResult> {
  return invoke<LibraryImportResult>("library_import", { dir, paths, copy });
}

/** Deletes unused copied audio files, or with `dryRun` only counts them. */
export function libraryCleanUp(dir: string, library: Library, dryRun: boolean): Promise<number> {
  return invoke<number>("library_clean_up", { dir, library, dryRun });
}

export function libraryPickFolder(title: string): Promise<string | null> {
  return invoke<string | null>("library_pick_folder", { title });
}

export interface PeakSummary {
  sampleRate: number;
  channels: number;
  length: number;
  levels: { block: number; count: number }[];
}

/** Builds the waveform cache for a file if needed. Progress arrives as `peaks-progress` events. */
export function peaksEnsure(key: string): Promise<PeakSummary> {
  const { path, stream } = splitSourceKey(key);
  return invoke<PeakSummary>("peaks_ensure", { path, stream });
}

/** One cached level: little-endian i16 min/max pairs per channel per block. */
export function peaksLevel(key: string, level: number): Promise<ArrayBuffer> {
  const { path, stream } = splitSourceKey(key);
  return invoke<ArrayBuffer>("peaks_level", { path, level, stream });
}

/**
 * Raw bytes from a command, as a fresh Uint8Array. Some webviews hand raw
 * bytes back as an ArrayBuffer, others as a typed view or a plain array.
 */
export function rawBytes(buf: unknown): Uint8Array {
  if (buf instanceof ArrayBuffer) return new Uint8Array(buf.slice(0));
  if (ArrayBuffer.isView(buf)) return new Uint8Array(buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength));
  return Uint8Array.from(buf as ArrayLike<number>);
}

/** Exact samples of a file: `count` frames from frame `start` at its own rate, interleaved. */
export async function mediaFrames(key: string, start: number, count: number): Promise<{ channels: number; data: Float32Array }> {
  const { path, stream } = splitSourceKey(key);
  const bytes = rawBytes(await invoke<unknown>("media_frames", { path, stream, start: Math.max(0, Math.floor(start)), count: Math.max(0, Math.ceil(count)) }));
  if (bytes.byteLength < 4) return { channels: 1, data: new Float32Array(0) };
  const channels = new DataView(bytes.buffer).getUint32(0, true) || 1;
  const n = Math.floor((bytes.byteLength - 4) / 4);
  return { channels, data: new Float32Array(bytes.buffer.slice(4, 4 + n * 4)) };
}

/** The average level (RMS) of a whole file, one value per `bucket` frames and channel (channels interleaved), for drawing it inside the waveform. */
export async function mediaRms(key: string): Promise<{ channels: number; bucket: number; data: Float32Array }> {
  const { path, stream } = splitSourceKey(key);
  const bytes = rawBytes(await invoke<unknown>("media_rms", { path, stream }));
  if (bytes.byteLength < 8) return { channels: 1, bucket: 256, data: new Float32Array(0) };
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const n = Math.floor((bytes.byteLength - 8) / 4);
  return { channels: view.getUint32(0, true) || 1, bucket: view.getUint32(4, true) || 256, data: new Float32Array(bytes.buffer.slice(bytes.byteOffset + 8, bytes.byteOffset + 8 + n * 4)) };
}

/**
 * What the previewed Voice Chain makes of `start..end` of the open file, as the lowest and highest
 * sample of each of `columns` slices per channel (interleaved by channel, low then high). Null when the
 * chain is empty or bypassed, or the stretch is too long to preview.
 */
export async function wavePreviewColumns(chain: import("../stores/session").EffectChainDoc, start: number, end: number, columns: number): Promise<{ channels: number; columns: number; data: Float32Array } | null> {
  const bytes = rawBytes(await invoke<unknown>("wave_preview_columns", { chain, start: Math.max(0, Math.floor(start)), end: Math.max(0, Math.floor(end)), columns: Math.max(1, Math.floor(columns)) }));
  if (bytes.byteLength < 8) return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const n = Math.floor((bytes.byteLength - 8) / 4);
  return { channels: view.getUint32(0, true) || 1, columns: view.getUint32(4, true), data: new Float32Array(bytes.buffer.slice(bytes.byteOffset + 8, bytes.byteOffset + 8 + n * 4)) };
}

/** Stops making a waveform preview that is not wanted any more. */
export function wavePreviewCancel(): Promise<void> {
  return invoke<void>("wave_preview_cancel");
}

/** Makes the reversed copy a reversed clip of `path` plays from (once). */
export function clipReversePrepare(path: string, stream?: number | null): Promise<void> {
  return invoke<void>("clip_reverse_prepare", { path, stream: stream ?? null });
}

/** Plays one note through a MIDI track's instrument (velocity 0 to 1). False when nothing played: the session is playing, or no instrument. */
export function midiAudition(trackId: string, pitch: number, velocity: number, seconds: number): Promise<boolean> {
  return invoke<boolean>("midi_audition", { trackId, pitch, velocity, seconds });
}

/**
 * The spectrum of what is playing (or, with `at`, of the audio just
 * before that spot of the session, or of the Waveform editor's file with
 * `wave`): `points` levels in dBFS from 20 Hz to 20 kHz, even in pitch.
 */
export async function scopeSpectrum(size: number, points: number, at: number | null, wave: boolean): Promise<Float32Array> {
  const bytes = rawBytes(await invoke<unknown>("scope_spectrum", { size, points, at: at === null ? null : Math.max(0, Math.round(at)), wave }));
  return new Float32Array(bytes.buffer, 0, Math.floor(bytes.byteLength / 4));
}

/** What the Phase Wheel compares. */
export type ScopeSignal = "left" | "right" | "mid" | "side";

/**
 * The Phase Wheel's picture of what is playing now: the correlation of
 * `a` and `b`, and per frequency band the phase of `b` relative to `a`
 * (radians, 0 in phase), its level, its pitch (20 Hz to 20 kHz, log) and
 * how consistent its phase is (each 0 to 1), packed in fours.
 */
export async function scopePhase(size: number, a: ScopeSignal, b: ScopeSignal): Promise<{ correlation: number; bins: Float32Array }> {
  const bytes = rawBytes(await invoke<unknown>("scope_phase", { size, a, b }));
  if (bytes.byteLength < 4) return { correlation: 0, bins: new Float32Array(0) };
  const all = new Float32Array(bytes.buffer, 0, Math.floor(bytes.byteLength / 4));
  return { correlation: all[0] ?? 0, bins: all.subarray(1) };
}

/**
 * The same picture while stopped: the `size` frames of the session (or the
 * Waveform editor's file, with `wave`) that end at `position`.
 */
export async function scopePhaseAt(position: number, size: number, a: ScopeSignal, b: ScopeSignal, wave: boolean): Promise<{ correlation: number; bins: Float32Array }> {
  const bytes = rawBytes(await invoke<unknown>("scope_phase_at", { position: Math.max(0, Math.round(position)), size, a, b, wave }));
  if (bytes.byteLength < 4) return { correlation: 0, bins: new Float32Array(0) };
  const all = new Float32Array(bytes.buffer, 0, Math.floor(bytes.byteLength / 4));
  return { correlation: all[0] ?? 0, bins: all.subarray(1) };
}

/** The Waveform editor's file: its edit list as a one-track session. */
export interface WaveDocRaw<S> {
  session: S;
  path: string;
  /** Container, for example "WAV". Only WAV files save in place. */
  format: string;
  bit_depth: number | null;
  /** Made by Paste to New File and not saved anywhere yet. */
  untitled: boolean;
}

/** Paste to New File: renders clips (from 0) into a new untitled file and opens it in the Waveform editor. */
export function waveNewFromClips<S, C, M>(name: string, sampleRate: number, channels: number, clips: C[], media: M[]): Promise<WaveDocRaw<S>> {
  return invoke<WaveDocRaw<S>>("wave_new_from_clips", { name, sampleRate, channels, clips, media });
}

/**
 * Mix Down to New File: renders the session's mix (or a range or some
 * clips) into a new untitled file and opens it in the Waveform editor.
 * Null when cancelled. Progress arrives as `export-progress` events.
 */
export async function waveNewFromMix<S>(name: string, request: { range?: [number, number]; clips?: string[]; realtime?: boolean }): Promise<{ doc: WaveDocRaw<S>; result: MixdownResult } | null> {
  const r = await invoke<[WaveDocRaw<S>, MixdownResult] | null>("wave_new_from_mix", {
    name,
    request: { range: request.range ?? null, clips: request.clips ?? null, bit_depth: null, track: null, realtime: request.realtime ?? false },
  });
  return r ? { doc: r[0], result: r[1] } : null;
}

/** File > New Audio File: an empty untitled file in the Waveform editor. */
export function waveNew<S>(name: string, sampleRate: number, channels: number, bitDepth: number): Promise<WaveDocRaw<S>> {
  return invoke<WaveDocRaw<S>>("wave_new", { name, sampleRate, channels, bitDepth });
}

export function waveOpen<S>(path: string): Promise<WaveDocRaw<S>> {
  return invoke<WaveDocRaw<S>>("wave_open", { path });
}

export function waveClose(): Promise<void> {
  return invoke<void>("wave_close");
}

/** Sets the open Waveform file aside, unsaved edits kept in memory. */
export function wavePark(): Promise<void> {
  return invoke<void>("wave_park");
}

/** Brings back a set-aside file; null when `path` was not set aside. */
export function waveResume<S>(path: string): Promise<WaveDocRaw<S> | null> {
  return invoke<WaveDocRaw<S> | null>("wave_resume", { path });
}

/** Drops a set-aside file and its unsaved edits. */
export function waveForget(path: string): Promise<void> {
  return invoke<void>("wave_forget", { path });
}

/** Renders an open or set-aside Waveform file, edits included, to a new WAV in the cache; returns its path. */
export function waveRenderCopy(path: string): Promise<string> {
  return invoke<string>("wave_render_copy", { path });
}

export function waveApply<O, T>(op: O): Promise<{ session: T; inverse: O }> {
  return invoke<{ session: T; inverse: O }>("wave_apply", { op });
}

export function waveSetView<V>(view: V): Promise<void> {
  return invoke<void>("wave_set_view", { view });
}

export function wavePlay(from?: number, mode: PlayMode = "normal"): Promise<void> {
  return invoke<void>("wave_play", { from: from ?? null, mode });
}

/** Saves the edited file: in place when `path` is null, else as a new file. Reopens the saved file. */
export function waveSave<S>(path: string | null, bitDepth: number | null, format: OutputFormat | null = null): Promise<WaveDocRaw<S>> {
  return invoke<WaveDocRaw<S>>("wave_save", { path, bitDepth, format });
}

/** Saves the selected part of the open file as a new file. The open file is left as it is. */
export function waveSaveSelection(path: string, start: number, end: number, format: OutputFormat, markers: boolean): Promise<void> {
  return invoke<void>("wave_save_selection", { path, start, end, format, markers });
}

/** Highest absolute sample of the edited file in `range` (whole file when null). */
export function wavePeak(range: [number, number] | null): Promise<number> {
  return invoke<number>("wave_peak", { range });
}

/** Peak, average level and loudness of each side of the edited file in `range` (whole file when null). */
export function waveLevels(range: [number, number] | null): Promise<ChannelLevels> {
  return invoke<ChannelLevels>("wave_levels", { range });
}

export function sessionGet<T>(): Promise<T> {
  return invoke<T>("session_get");
}

export function sessionApply<O, T>(op: O): Promise<{ session: T; inverse: O }> {
  return invoke<{ session: T; inverse: O }>("session_apply", { op });
}

export function sessionSetView<V>(view: V): Promise<void> {
  return invoke<void>("session_set_view", { view });
}

/** Result of new, open, save and recover. */
export interface SessionResult<T> {
  session: T;
  path: string | null;
  /** Media ids not found on disk. */
  missing: string[];
}

/** Sets a copy of the session in front aside, so another can take its place. */
export function sessionPark(): Promise<void> {
  return invoke<void>("session_park");
}

/** Brings a set-aside session to the front. */
export function sessionResume<T>(id: string): Promise<SessionResult<T>> {
  return invoke<SessionResult<T>>("session_resume", { id });
}

/** Drops a set-aside session. */
export function sessionForget(id: string): Promise<void> {
  return invoke<void>("session_forget", { id });
}

export function sessionNew<T>(options: NewSessionOptions = {}): Promise<SessionResult<T>> {
  return invoke<SessionResult<T>>("session_new", { options });
}

/** Saves the session. `backups` older copies are kept in a Backups folder beside it (0 keeps none). */
export function sessionSave<T, M>(path: string | null, media: M[], libraries: string[], backups = 0): Promise<SessionResult<T>> {
  return invoke<SessionResult<T>>("session_save", { path, media, libraries, backups });
}

/**
 * The version number of the open session's file on disk when it was made by an
 * older version of the app (so the next Save upgrades it), otherwise null.
 * Asked before a Save; reads the file's header only.
 */
export function sessionUpgradeNotice(): Promise<number | null> {
  return invoke<number | null>("session_upgrade_notice");
}

/** The title and text of the question about clips of an older session that play late, when there is one to ask. */
export const sessionLateClips = (): Promise<[string, string] | null> => invoke<[string, string] | null>("session_late_clips");

/** The edit that answers it. */
export const sessionLateClipsOps = <T>(moveThem: boolean): Promise<T[]> => invoke<T[]>("session_late_clips_ops", { moveThem });

/** One copy kept beside a session: an ordinary one from a save, the original before an upgrade, or the file a restore replaced. */
export interface SessionBackup {
  path: string;
  kind: "save" | "upgrade" | "restore";
  version: number | null;
  /** Local time it was made, "2026-10-19 09:30:00". */
  when: string;
  size: number;
}

/** The open session's backups, newest first. */
export const sessionBackups = (): Promise<SessionBackup[]> => invoke<SessionBackup[]>("session_backups");

/** Puts a backup in place of the open session's file (keeping that file as a "before restore" copy). Returns the file's path. */
export const sessionRestoreBackup = (backup: string): Promise<string> => invoke<string>("session_restore_backup", { backup });

export function sessionOpen<T>(path: string): Promise<SessionResult<T>> {
  return invoke<SessionResult<T>>("session_open", { path });
}

export function sessionAutosave<M>(media: M[]): Promise<void> {
  return invoke<void>("session_autosave", { media });
}

export function sessionClearAutosave(): Promise<void> {
  return invoke<void>("session_clear_autosave");
}

export interface Recoverable {
  autosave: string;
  note: { session_id: string; name: string; original_path: string | null; saved_at: string };
}

export function sessionRecoverable(): Promise<Recoverable[]> {
  return invoke<Recoverable[]>("session_recoverable");
}

export function sessionRecover<T>(autosave: string): Promise<SessionResult<T>> {
  return invoke<SessionResult<T>>("session_recover", { autosave });
}

export function sessionDiscardRecovery(sessionId: string): Promise<void> {
  return invoke<void>("session_discard_recovery", { sessionId });
}

export function sessionPickSave(name: string): Promise<string | null> {
  return invoke<string | null>("session_pick_save", { name });
}

export function sessionPickOpen(sesx = false): Promise<string | null> {
  return invoke<string | null>("session_pick_open", { sesx });
}

/** File > Import Session picker: every session and project format, chosen by the dialog's file type list. */
export function sessionPickImport(): Promise<string | null> {
  return invoke<string | null>("session_pick_import");
}

/** File > Open picker: sessions, .sesx sessions and audio files. Empty on cancel. */
export function filePickOpen(): Promise<string[]> {
  return invoke<string[]>("file_pick_open");
}

export interface SessionMix {
  path: string;
  seconds: number;
  missing: number;
  peak: number;
}

/** Insert Session as Clip: mixes the saved session at `sessionPath` to a new WAV in `folder`, named after `name`. */
export function sessionMixCopy(sessionPath: string, folder: string, name: string): Promise<SessionMix> {
  return invoke<SessionMix>("session_mix_copy", { sessionPath, folder, name });
}

export function setWindowTitle(title: string): Promise<void> {
  return invoke<void>("app_set_title", { title });
}

export interface SesxReport {
  tracks: number;
  clips: number;
  skippedEffects: number;
  /** Names of the effects left out, each once. */
  skippedNames?: string[];
  /** Skipped effects whose original data is kept for a .sesx export. */
  keptEffects?: number;
  buses?: number;
  /** Markers brought in. */
  markers?: number;
  /** VST3 plug-ins brought in with their settings. */
  plugins?: number;
  /** Plug-ins brought in that this computer has not scanned. */
  missingPlugins?: string[];
  /** Clips with a time stretch or pitch change. */
  stretched?: number;
  /** The other editor's built-in effects brought in as ours (its per-frequency phase shifter as Phase Curve). */
  converted?: number;
  approximate?: string[];
  missingFiles: string[];
}

/** Imports a .sesx session as the new, unsaved session. */
export function sessionImportSesx<T>(path: string): Promise<SessionResult<T> & { report: SesxReport }> {
  return invoke<SessionResult<T> & { report: SesxReport }>("session_import_sesx", { path });
}

export interface RppReport {
  tracks: number;
  clips: number;
  markers: number;
  stretched: number;
  /** What the project had that is not brought in. */
  leftOut: string[];
  missingFiles: string[];
}

/** Opens the picker for .rpp projects. */
export function sessionPickRpp(): Promise<string | null> {
  return invoke<string | null>("session_pick_rpp");
}

/** Imports a .rpp project as the new, unsaved session. */
export function sessionImportRpp<T>(path: string): Promise<SessionResult<T> & { report: RppReport }> {
  return invoke<SessionResult<T> & { report: RppReport }>("session_import_rpp", { path });
}

export interface AupReport {
  tracks: number;
  clips: number;
  markers: number;
  /** What the project had that is not brought in. */
  leftOut: string[];
  /** Audio blocks the file did not hold; their audio is silence. */
  missingBlocks: number;
  /** Where the audio was written. */
  audioFolder: string;
}

/** Opens the picker for .aup3 and .aup4 projects. */
export function sessionPickAup(): Promise<string | null> {
  return invoke<string | null>("session_pick_aup");
}

/** Imports a .aup3 or .aup4 project as the new, unsaved session. */
export function sessionImportAup<T>(path: string): Promise<SessionResult<T> & { report: AupReport }> {
  return invoke<SessionResult<T> & { report: AupReport }>("session_import_aup", { path });
}

export interface OtioReport {
  tracks: number;
  clips: number;
  markers: number;
  /** What the file had that is not brought in. */
  leftOut: string[];
  missingFiles: string[];
}

/** Opens the picker for OpenTimelineIO (.otio) files. */
export function sessionPickOtio(): Promise<string | null> {
  return invoke<string | null>("session_pick_otio");
}

/** Imports an .otio timeline as the new, unsaved session. */
export function sessionImportOtio<T>(path: string): Promise<SessionResult<T> & { report: OtioReport }> {
  return invoke<SessionResult<T> & { report: OtioReport }>("session_import_otio", { path });
}

export interface ChainLoadedDoc {
  chain: import("./chains").ChainFile;
  problems: { step: number | null; message: string }[];
  resolved: Record<string, unknown>[];
}

/** Opens the picker for process chain files. */
export function chainPickOpen(): Promise<string | null> {
  return invoke<string | null>("chain_pick_open");
}

/** Reads a process chain file and checks it. */
export function chainLoad(path: string): Promise<ChainLoadedDoc> {
  return invoke<ChainLoadedDoc>("chain_load", { path });
}

export interface TransportStatus {
  playing: boolean;
  /** Session samples. */
  position: number;
  trackIds: string[];
  /** Peak per track since the last call, 0 to 1. */
  meters: [number, number][];
  master: [number, number];
  underruns: number;
  /** Per track, its Voice Chain's peaks for the audio just heard: left in, right in, left out, right out. Null when the track's chain does nothing. */
  chainMeters?: ([number, number, number, number] | null)[];
  /** Buses, with their levels after the fader and their chains' peaks. Empty unless the mix is routed. */
  busIds?: string[];
  busMeters?: [number, number][];
  busChainMeters?: ([number, number, number, number] | null)[];
  masterChainMeter?: [number, number, number, number] | null;
  /** 3D Space sessions: the master's speaker channels, after its fader, in the layout's order. */
  bedMeters?: number[];
}

/** How playback treats the time selection. */
export type PlayMode = "normal" | "loop" | "skip";

export function transportPlay(from?: number, mode: PlayMode = "normal"): Promise<void> {
  return invoke<void>("transport_play", { from: from ?? null, mode });
}

/** Stops playback. Resolves to the position reached, or null if it was not playing. */
export function transportStop(): Promise<number | null> {
  return invoke<number | null>("transport_stop");
}

/** Shows an Open dialog for an amp capture (.nam) or a cabinet response; null on cancel. */
export function ampPick(kind: "model" | "ir"): Promise<string | null> {
  return invoke<string | null>("amp_pick", { kind });
}

/** Reads a capture into an Amp Model slot's data; returns the new data. */
export function ampLoadModel(path: string, data: string | null): Promise<string> {
  return invoke<string>("amp_load_model", { path, data });
}

/** Reads a cabinet response into an Amp Model slot's data; returns the new data. */
export function ampLoadIr(path: string, data: string | null): Promise<string> {
  return invoke<string>("amp_load_ir", { path, data });
}

/** A Convolution Reverb response file, described for its window. */
export interface ReverbIr {
  /** The slot data that names it. */
  data: string;
  name: string;
  path: string;
  seconds: number;
  rate: number;
  channels: number;
  /** Its level over time, 0 to 1 per point, for drawing. */
  shape: number[];
}

/** Shows an Open dialog for an impulse response (any audio file); null on cancel. */
export function reverbPick(): Promise<string | null> {
  return invoke<string | null>("reverb_pick");
}

/** Reads an impulse response file and describes it, with the slot data naming it. */
export function reverbLoad(path: string): Promise<ReverbIr> {
  return invoke<ReverbIr>("reverb_load", { path });
}

/** What the metronome plays, as the core takes it. */
export interface MetronomeCore {
  on: boolean;
  levelDb: number;
  sound: "tick" | "wood" | "beep" | "shaker";
  accent: boolean;
  subdivide: "none" | "halves" | "triplets" | "quarters";
}

/** The metronome's settings; heard within the audio already rendered ahead. */
export function setMetronome(settings: MetronomeCore): Promise<void> {
  return invoke<void>("transport_set_metronome", { settings });
}

/** Mono check: hear everything folded to mono. Listening only. */
export function setMonoCheck(on: boolean): Promise<void> {
  return invoke<void>("transport_set_mono_check", { on });
}

/** While a punch-in records: these tracks' clips go silent from `from` (session samples). No tracks clears it. */
export function setRecordSilence(tracks: string[], from: number): Promise<void> {
  return invoke<void>("transport_set_record_silence", { tracks, from });
}

/** Mute the left or right side of what plays. Listening only. */
export function setListenMute(left: boolean, right: boolean): Promise<void> {
  return invoke<void>("transport_set_listen_mute", { left, right });
}

/** Playback speed, 0.5 to 2 with the pitch kept. Playback that is running starts over from where it is. Listening only. */
export function setPlaybackSpeed(speed: number): Promise<void> {
  return invoke<void>("transport_set_speed", { speed });
}

export function transportStatus(): Promise<TransportStatus> {
  return invoke<TransportStatus>("transport_status");
}

/** What the Pre-render switch of a track is doing; null when it is off. */
export interface PrerenderSaid {
  /** The file is made, and playback uses it. */
  ready: boolean;
  words: string;
}

/** Asks about a track's pre-rendered file, and has a missing one made. */
export function prerenderState(track: string): Promise<PrerenderSaid | null> {
  return invoke<PrerenderSaid | null>("prerender_state", { track });
}

export interface MixdownRequest {
  /** Start and end in session samples. Omit for the whole session. */
  range?: [number, number];
  /** Only these clips. Omit for all. */
  clips?: string[];
  /** 16, 24 or 32 (float). Omit for the session bit depth. */
  bitDepth?: number;
  /** A stem of one track, the length of the whole session. */
  track?: string;
  /** File format, rate and quality; unset writes a WAV at the session rate. */
  format?: OutputFormat;
  /** Only what belongs to the clips: track volume, pan and the Master are left out. */
  clipOnly?: boolean;
  /** Loudness check only: read a few slices of the mix instead of all of it. */
  quick?: boolean;
  /** Leave every Voice Chain out (measuring the raw audio). */
  dry?: boolean;
  /** Render at playback speed, for plug-ins that only work in real time. */
  realtime?: boolean;
  /** 3D Space sessions: the speaker layout to write (omit for the session's). */
  spaceLayout?: string;
  /** 3D Space sessions: a stereo file for headphones. */
  binaural?: boolean;
  /** Bring the mix to this loudness (LUFS) with true peaks under the limit (dBTP) before writing. */
  normalize?: { lufs: number; peak: number };
}

export interface MixdownResult {
  frames: number;
  sampleRate: number;
  bitDepth: number;
  /** Highest absolute sample; above 1 means the mix clipped. */
  peak: number;
  cancelled: boolean;
}

/** Save dialog for a mixdown; `ext` is "wav" (default), "flac" or "mp3". Null on cancel. */
export function exportPickPath(
  name: string,
  folder: string | null,
  title: string | null = null,
  ext: string | null = null,
  all = false,
): Promise<string | null> {
  return invoke<string | null>("export_pick_path", { name, folder, title, ext, all });
}

/** Save dialog for a text file, then writes `content` there. Null when cancelled. */
export function exportText(name: string, folder: string | null, title: string, filter: string, ext: string, content: string): Promise<string | null> {
  return invoke<string | null>("export_text", { name, folder, title, filter, ext, content });
}

/** Which of `paths` already exist. */
export function pathsExist(paths: string[]): Promise<boolean[]> {
  return invoke<boolean[]>("paths_exist", { paths });
}

/** Renders the open session to a file. Progress arrives as `export-progress` events. */
export function exportMixdown(path: string, request: MixdownRequest): Promise<MixdownResult> {
  return invoke<MixdownResult>("export_mixdown", {
    path,
    request: {
      range: request.range ?? null,
      clips: request.clips ?? null,
      bit_depth: request.bitDepth ?? null,
      track: request.track ?? null,
      format: request.format ?? null,
      realtime: request.realtime ?? false,
      space_layout: request.spaceLayout ?? null,
      binaural: request.binaural ?? false,
      normalize: request.normalize ?? null,
    },
  });
}

export interface VideoMixResult {
  peak: number;
  videoSamples: number;
  audioSamples: number;
  droppedAudioTracks: number;
  shiftedSeconds: number;
}

/** Save dialog for a video written by Mixdown Into Video. Null on cancel. */
export function exportPickVideoPath(name: string, folder: string | null): Promise<string | null> {
  return invoke<string | null>("export_pick_video_path", { name, folder });
}

/** Mixes from the video's first picture, then writes a copy of the video with the mix as its sound. Null when cancelled. */
export function exportMixIntoVideo(path: string, format: OutputFormat): Promise<VideoMixResult | null> {
  return invoke<VideoMixResult | null>("export_mix_into_video", { path, request: { format } });
}

export interface MergeResult extends MixdownResult {
  path: string;
}

/**
 * Merge Clips: renders the given clips with only their own settings
 * (gain, fades, envelopes) to a new 32-bit float WAV in `folder`, named
 * after `name` without overwriting anything.
 */
export function exportMerge(folder: string, name: string, request: MixdownRequest): Promise<MergeResult> {
  return invoke<MergeResult>("export_merge", {
    folder,
    name,
    request: { range: request.range ?? null, clips: request.clips ?? null, bit_depth: null, track: request.track ?? null },
  });
}

/** Make Unique Copy: copies source frames `from..to` of `source`, untouched, to a new WAV in `folder`. Returns its path. */
export function exportRegionCopy(source: string, from: number, to: number, folder: string, name: string, stream?: number | null): Promise<string> {
  return invoke<string>("export_region_copy", { source, from, to, folder, name, stream: stream ?? null });
}

/** Folder dialog for track stems. Null on cancel. */
export function exportPickFolder(folder: string | null, title: string | null = null): Promise<string | null> {
  return invoke<string | null>("export_pick_folder", { folder, title });
}

/** File > New Session choices. Everything is optional. */
export interface NewSessionOptions {
  name?: string;
  sample_rate?: number;
  bit_depth?: number;
  mono?: boolean;
  /** Start from this template file. */
  template?: string | null;
  /** Create the session in its own folder here and save it at once. */
  folder?: string | null;
}

export interface TemplateEntry {
  path: string;
  name: string;
  description: string;
  tracks: number;
  clips: number;
  sample_rate: number;
}

export function templateList(): Promise<TemplateEntry[]> {
  return invoke<TemplateEntry[]>("template_list");
}

export function templateSave(name: string, description: string | null = null): Promise<TemplateEntry> {
  return invoke<TemplateEntry>("template_save", { name, description });
}

export function templateDelete(path: string): Promise<void> {
  return invoke<void>("template_delete", { path });
}

/** Documents/Altered Audio/Sessions. */
export function sessionDefaultFolder(): Promise<string> {
  return invoke<string>("session_default_folder");
}

/** The first "`base` N" with no session folder of that name in `folder` yet. */
export function sessionNextName(folder: string, base: string): Promise<string> {
  return invoke<string>("session_next_name", { folder, base });
}

/** Measures the mix's loudness. Progress arrives as `export-progress`; `exportCancel` stops it. */
export function loudnessCheck(request: MixdownRequest): Promise<import("./loudness").LoudnessReport> {
  return invoke("loudness_check", {
    request: { range: request.range ?? null, clips: request.clips ?? null, bit_depth: null, track: request.track ?? null, clip_only: request.clipOnly ?? false, dry: request.dry ?? false, quick: request.quick ?? false },
  });
}

/** Analyzes the mix (spectrum, statistics, histogram). Progress arrives as `export-progress`; `exportCancel` stops it. */
export function analyzeAudio(request: MixdownRequest): Promise<import("./analysis").AnalysisReport> {
  return invoke("analyze_audio", {
    request: { range: request.range ?? null, clips: request.clips ?? null, bit_depth: null, track: request.track ?? null, clip_only: request.clipOnly ?? false, dry: request.dry ?? false },
  });
}

/** Moves each frame to the nearest zero crossing of the Waveform editor's file within `reach` frames. Frames with none nearby come back as they were. */
export function waveZeroCrossings(frames: number[], reach: number): Promise<number[]> {
  return invoke<number[]>("wave_zero_crossings", { frames, reach });
}

export function exportCancel(): Promise<void> {
  return invoke<void>("export_cancel");
}

export interface WorkspaceInfo {
  id: string;
  name: string;
  builtIn: boolean;
}

export function workspaceList(): Promise<WorkspaceInfo[]> {
  return invoke<WorkspaceInfo[]>("workspace_list");
}

export function workspaceGet(id: string): Promise<unknown | null> {
  return invoke<unknown | null>("workspace_get", { id });
}

export function workspacePut(id: string, name: string, builtIn: boolean, layout: unknown): Promise<void> {
  return invoke<void>("workspace_put", { id, name, builtIn, layout });
}

export function workspaceDelete(id: string): Promise<void> {
  return invoke<void>("workspace_delete", { id });
}

export interface AudioInput {
  name: string;
  channels: number;
  isDefault: boolean;
}

/** The computer's audio inputs, for the track input picker. Names only; nothing is opened. */
export async function audioInputs(asio?: boolean): Promise<AudioInput[]> {
  const raw = await invoke<{ name: string; channels: number; is_default: boolean }[]>("audio_inputs", { asio: asio ?? null });
  return raw.map((d) => ({ name: d.name, channels: d.channels, isDefault: d.is_default }));
}

/** The spectrogram of the Waveform editor's file between two samples: `rows` rows of `columns` bytes, top row highest. */
/**
 * The spectrogram of `start..end`. `hz` (optional) gives each row's edges
 * from the top down, one more than `rows`, for a zoomed or linear axis;
 * `fft` the analysis frame length (resolution).
 */
export async function waveSpectrogram(start: number, end: number, columns: number, rows: number, hz?: number[], fft?: number, channels?: boolean[]): Promise<Uint8Array> {
  const buf = await invoke<ArrayBuffer>("wave_spectrogram", { start, end, columns, rows, hz: hz ?? null, fft: fft ?? null, channels: channels ?? null });
  return rawBytes(buf);
}

/** An edit limited to one channel: `op` applied to a copy, `start..end` rendered, each channel taken as `take` says. */
export function waveChannelEdit(op: import("../stores/session").Op, start: number, end: number, take: import("../panels/editor/wave-channels").ChannelTake): Promise<SpectralResult> {
  return invoke<SpectralResult>("wave_channel_edit", { op, start, end, take });
}

export interface SpectralResult {
  media: MediaRefDoc;
  start: number;
  end: number;
}

/** Spectral edit inside `mask`: "gain" turns it down by `gainDb` (-120 or lower removes it), "repair" fills it from the audio around it. */
export function waveSpectralEdit(mask: SpectralMask, mode: "gain" | "repair", gainDb?: number, strength?: number): Promise<SpectralResult> {
  return invoke<SpectralResult>("wave_spectral_edit", { mask, mode, gainDb: gainDb ?? null, strength: strength ?? null });
}

/** Renders `start..end` of the Waveform editor's file through `chain` into a new file, for replaceRange. */
/** Waveform editor Stretch: `start..end` made `frames` long, pitch kept. */
/** Reverse or invert `start..end` of the Waveform editor's file; the result swaps in with replaceRange. */
/** Runs `chain` over the area `mask` covers and keeps the result only inside it: the rest of the file stays as it was. The result swaps in with replaceRange. */
export function waveSpectralChain(mask: SpectralMask, chain: import("../stores/session").EffectChainDoc, channels?: boolean[]): Promise<SpectralResult> {
  return invoke<SpectralResult>("wave_spectral_chain", { mask, chain, channels: channels ?? null });
}

/** Builds the sound of the selected area for the preview player. With `chain`, the Voice Chain filters that are switched on run over it too. */
export function waveSpectralPlay(mask: SpectralMask, channels?: boolean[], chain?: import("../stores/session").EffectChainDoc | null): Promise<{ path: string; seconds: number; start: number }> {
  return invoke<{ path: string; seconds: number; start: number }>("wave_spectral_play", { mask, channels: channels ?? null, chain: chain ?? null });
}

/** Builds the stretch around the selected area with `chain` applied only inside the area, for the preview player. The file is not changed. */
export function waveSpectralPreview(mask: SpectralMask, chain: import("../stores/session").EffectChainDoc, channels?: boolean[], contextSeconds = 2): Promise<{ path: string; seconds: number; start: number }> {
  return invoke<{ path: string; seconds: number; start: number }>("wave_spectral_preview", { mask, chain, channels: channels ?? null, contextSeconds });
}

export function waveReverseInvert(start: number, end: number, mode: "reverse" | "invert"): Promise<SpectralResult> {
  return invoke<SpectralResult>("wave_reverse_invert", { start, end, mode });
}

/** Fill with Room Tone: the stretch to swap in, and where the tone came from. */
export interface RoomToneResult extends SpectralResult {
  /** Timeline sample the tone was copied from. */
  sourceStart: number;
  /** Level of that tone, dBFS RMS. */
  sourceDb: number;
}

/** Fills `start..end` of the Waveform editor's file with room tone found elsewhere in it. Progress arrives as `export-progress`. */
export function waveRoomTone(start: number, end: number): Promise<RoomToneResult> {
  return invoke<RoomToneResult>("wave_room_tone", { start, end });
}

/** Fill Single Click: `start..end` (100 ms or less) filled from the audio each side, for replaceRange. `texture` Natural adds matched room noise in the gap, Smooth adds none. */
export function waveFillClick(start: number, end: number, texture: "natural" | "smooth" = "natural"): Promise<SpectralResult> {
  return invoke<SpectralResult>("wave_fill_click", { start, end, texture });
}

export interface PitchReport {
  frames: number;
  voiced: number;
  moved: number;
}

/** Pitch Tune or Pitch Curve on `start..end` of the Waveform editor's file; the result swaps in with replaceRange. */
export function wavePitchEdit(start: number, end: number, edit: import("./pitch-edit").PitchEdit): Promise<SpectralResult & { report: PitchReport }> {
  return invoke<SpectralResult & { report: PitchReport }>("wave_pitch_edit", { start, end, edit });
}

export function waveStretch(start: number, end: number, frames: number): Promise<SpectralResult> {
  return invoke<SpectralResult>("wave_stretch", { start, end, frames });
}

export function waveApplyChain(chain: import("../stores/session").EffectChainDoc, start: number, end: number): Promise<SpectralResult> {
  return invoke<SpectralResult>("wave_apply_chain", { chain, start, end });
}

/** Pitch of the Waveform editor's file at `columns` points between two samples, in Hz (0 where unclear). */
export function wavePitch(start: number, end: number, columns: number): Promise<number[]> {
  return invoke<number[]>("wave_pitch", { start, end, columns });
}

export interface RecordTarget {
  /** Track id, or "wave" for the Waveform editor. */
  key: string;
  /** The track's input picker value; null is the default input. */
  input: string | null;
  channels: number;
  /** File name without extension. */
  name: string;
  /** Also play the input through the speakers. */
  monitor?: boolean;
  /** With monitor: the Voice Chain whose built-in effects the player hears. */
  chain?: import("../stores/session").EffectChainDoc | null;
}

export interface Take {
  key: string;
  path: string;
  sample_rate: number;
  channels: number;
  length: number;
}

export interface LiveLevel {
  peak: number;
  /** Channels per block (1 or 2). */
  channels: number;
  /** Per block of LIVE_BLOCK frames, per channel: min then max, 16-bit, as the peak cache stores them. */
  blocks: number[];
}

/** Frames per live waveform block (matches the core, and the finest level of a finished file's peaks). */
export const LIVE_BLOCK = 32;

export interface RecordStatus {
  recording: boolean;
  monitoring: boolean;
  rate: number;
  live: Record<string, LiveLevel>;
  seconds: number;
  peak: number;
  overruns: number;
  /** Why input monitoring could not start, when it was asked for. */
  monitorNote?: string;
  /** Set while recording when an input stopped sending sound. */
  lostNote?: string;
  /** Targets that have had no sound at all, some seconds into the take. */
  silent: string[];
}

/** Starts recording. Returns the folder the takes go in. */
export function recordStart(targets: RecordTarget[]): Promise<string> {
  return invoke<string>("record_start", { targets });
}

/** Stops recording and returns the takes. */
export function recordStop(): Promise<Take[]> {
  return invoke<Take[]>("record_stop");
}

export function recordStatus(): Promise<RecordStatus> {
  return invoke<RecordStatus>("record_status");
}

/** The speakers and headphones, the system default first. */
export function audioOutputs(asio?: boolean): Promise<{ name: string; isDefault: boolean }[]> {
  return invoke("audio_outputs", { asio: asio ?? null });
}

/** Plays through `name` from the next time playback starts; null uses the system default. */
export interface AudioDriver {
  /** This build can use ASIO (Windows release builds). */
  asioBuilt: boolean;
  /** ASIO is in use now. */
  asio: boolean;
  /** Installed ASIO drivers. */
  drivers: string[];
}

export function audioDriver(): Promise<AudioDriver> {
  return invoke<AudioDriver>("audio_driver");
}

/** ASIO (true) or the system driver (false), from the next stream opened. */
export function setAudioDriver(asio: boolean): Promise<void> {
  return invoke<void>("set_audio_driver", { asio });
}

/** Experimental: asks the driver for this many frames per buffer from the next stream opened (0: the driver's own). */
export function setAudioBuffer(frames: number): Promise<void> {
  return invoke<void>("set_audio_buffer", { frames });
}

/** What an ASIO driver says about itself. */
export interface AsioDetails {
  name: string;
  inputs: string[];
  outputs: string[];
  rates: number[];
  rate: number | null;
  /** Smallest, largest and preferred buffer in frames. */
  buffer: [number, number, number] | null;
  /** Input and output latency in frames. */
  latency: [number, number] | null;
}

/** Reads one ASIO driver's own details (channel names, rates, buffer range, latency). */
export function asioDetails(driver: string): Promise<AsioDetails> {
  return invoke<AsioDetails>("asio_details", { driver });
}

/** Asks an ASIO driver to run at this rate; returns the rate it reports afterwards. */
export function asioSetRate(driver: string, rate: number): Promise<number> {
  return invoke<number>("asio_set_rate", { driver, rate });
}

/** Opens an ASIO driver's own control panel. */
export function asioControlPanel(driver: string): Promise<void> {
  return invoke<void>("asio_control_panel", { driver });
}

export function setAudioOutput(name: string | null): Promise<void> {
  return invoke<void>("set_audio_output", { name });
}

/** Which device outputs (from 0) playback uses: the stereo pair, and each speaker by name in 3D Space sessions heard on speakers. */
export function setOutputMap(stereo: [number, number], speakers: Record<string, number>): Promise<void> {
  return invoke<void>("set_output_map", { stereo, speakers });
}

/** How many outputs the playback device has. */
export function outputChannels(): Promise<number> {
  return invoke<number>("output_channels");
}

export interface CacheInfo {
  path: string;
  folders: { name: string; bytes: number; clearable: boolean }[];
}

/** Where the app keeps its working files, and how big each folder is. */
export function cacheInfo(): Promise<CacheInfo> {
  return invoke<CacheInfo>("cache_info");
}

/** Deletes the saved waveform drawings (rebuilt when needed). Resolves to the bytes freed. */
/** Deletes Spectrum and Voice Chain results and stream copies that no open or recent session uses. With `everything`, deletes every cache file nothing open uses, recordings and untitled files too. Returns the bytes freed. */
export function cacheClearUnused(recent: string[], mode?: "fresh" | "everything"): Promise<number> {
  return invoke<number>("cache_clear_unused", { recent, mode: mode ?? null });
}

/** One audio stream of a file as a WAV in the cache. The same stream gives the same file again. */
/** The sound of an AVI, WMV or similar file, decoded by the system into a WAV in the cache. */
export function cacheConvertVideo(source: string): Promise<string> {
  return invoke<string>("cache_convert_video", { source });
}
/** What each file is by its first bytes: "audio", "convert" or null. */
export function sniffFiles(paths: string[]): Promise<(string | null)[]> {
  return invoke<(string | null)[]>("sniff_files", { paths });
}
export function cacheStreamCopy(source: string, stream: number, to: number, name: string): Promise<string> {
  return invoke<string>("cache_stream_copy", { source, stream, to, name });
}

/** Working files that were written again as FLAC: the session should use `to`. */
export interface CompressedFile {
  from: string;
  to: string;
}

/** Writes recordings and untitled files from the cache as checked FLAC files. Returns the ones that worked. */
export function cacheCompress(paths: string[]): Promise<CompressedFile[]> {
  return invoke<CompressedFile[]>("cache_compress", { paths });
}

export function cacheClearPeaks(): Promise<number> {
  return invoke<number>("cache_clear_peaks");
}

/** Uses `path` for working files from now on; null goes back to the default folder in Documents. */
export function cacheSetFolder(path: string | null): Promise<void> {
  return invoke<void>("cache_set_folder", { path });
}

/** Opens the system's sound settings (inputs and outputs). */
export function openSoundSettings(): Promise<void> {
  return invoke<void>("open_sound_settings");
}

/** Opens the armed tracks' inputs for their meters. An empty list closes them. */
export function recordMonitor(targets: RecordTarget[]): Promise<void> {
  return invoke<void>("record_monitor", { targets });
}

/** The Voice Chains of monitored tracks changed: what is heard follows, also during a take. */
export function recordChains(targets: RecordTarget[]): Promise<void> {
  return invoke<void>("record_chains", { targets });
}

/** One file for Batch Convert. `id` ties progress events back to the list row. */
export interface BatchJob {
  id: string;
  source: string;
  dest: string;
  /** Tags to write over any copied ones. */
  tags?: Partial<Record<"title" | "artist" | "album" | "year" | "genre" | "comment", string>> | null;
}

export interface BatchProgress {
  id: string;
  status: "running" | "done" | "failed" | "stopped";
  /** Processing, Converting, Saved or Not saved. */
  stage: string;
  /** 0 to 1 while running. */
  progress: number;
  error: string | null;
  dest: string;
}

export interface BatchSummary {
  done: number;
  failed: number;
  stopped: boolean;
}

/** Converts files one at a time. Progress arrives as `batch-progress` events. */
export function batchConvert(
  jobs: BatchJob[],
  format: OutputFormat,
  overwrite: boolean,
  copyTags = false,
  process: EffectChainDoc | null = null,
  shape: { normalizeDb: number | null; fadeInMs: number; fadeOutMs: number; loudnessLufs?: number | null; ceilingDb?: number; trimDb?: number | null; trimKeepMs?: number } | null = null,
  /** A destination name that is taken gets a number instead of failing. */
  numbered = false,
): Promise<BatchSummary> {
  return invoke<BatchSummary>("batch_convert", { jobs, format, overwrite, copyTags, process, shape, numbered });
}

/** Stops Batch Convert; the file in progress is discarded. */
export function batchCancel(): Promise<void> {
  return invoke<void>("batch_cancel");
}

/** Shows the Insert Files as Tracks dialog (audio files or zips of them). Resolves to [] on cancel. */
export function pickTrackFiles(): Promise<string[]> {
  return invoke<string[]>("media_pick_tracks");
}

/** Extracts the audio in a zip into a folder beside it and returns those files. */
export function unzipMedia(path: string): Promise<string[]> {
  return invoke<string[]>("media_unzip", { path });
}

/** How loud one clip is, window by window, for QuickPass. */
export interface ClipLevels {
  clipId: string;
  /** Timeline position of the first window, in session samples. */
  start: number;
  /** Session samples in each window. */
  window: number;
  /** RMS level of each window in dBFS. */
  db: number[];
  /** Highest sample in each window in dBFS. */
  peak: number[];
}

/** Renders the masked copy for a clip, so the mask plays without a wait. Does not change the session. */
export function clipMaskPrepare(clipId: string, boxes: MaskBoxDoc[]): Promise<void> {
  return invoke("clip_mask_prepare", { clipId, boxes });
}

export function quickpassLevels(clipIds: string[], windowMs: number, wave = false): Promise<ClipLevels[]> {
  return invoke("quickpass_levels", { clipIds, windowMs, wave });
}

/** Breaths found in the given clips, as [first, last] timeline samples per clip. Experimental. */
export function findBreaths(clipIds: string[]): Promise<{ clipId: string; spans: [number, number][] }[]> {
  return invoke("find_breaths", { clipIds });
}

/** Stops a QuickPass scan that is running. Safe to call when none is. */
export function quickpassCancel(): Promise<void> {
  return invoke("quickpass_cancel");
}

/** What Reduce Bleed can be set to. Anything left out takes the default. */
export interface BleedSettings {
  filter_ms?: number;
  step?: number;
  max_bleed_db?: number;
  quiet_db?: number;
}

/** A cleaned copy of one clip's audio. */
export interface BleedCopy {
  path: string;
  /** How much quieter the clip became overall, in dB. */
  removed_db: number;
}

/**
 * Copies a clip's audio into `folder` and takes the other mic's sound out of the copy.
 * The original file is untouched; point the clip at the copy to use it.
 */
export function bleedReduceCopy(clipId: string, referenceTrack: string, folder: string, name: string, settings: BleedSettings = {}): Promise<BleedCopy> {
  return invoke<BleedCopy>("bleed_reduce_copy", { clipId, referenceTrack, folder, name, settings });
}

/** Clip > Remove Music: what is in place on this computer. */
export interface RemoverStatus {
  /** This build has the separator program. */
  separator: boolean;
  /** The Demucs model file has been added. */
  model: boolean;
  /** The MDX-Net model file is in place (built in, or added by hand). */
  mdxModel: boolean;
  /** The MDX-Net model ships inside this installer. */
  mdxBundled: boolean;
  /** Where the model file is kept. */
  modelFolder: string;
}

export function musicRemoverStatus(): Promise<RemoverStatus> {
  return invoke<RemoverStatus>("music_remover_status");
}

/** Asks for the downloaded model file and keeps a copy of it. Null when cancelled; rejects with a reason when it is not the right file. */
export function musicRemoverPickModel(engine: "demucs" | "mdx" = "demucs"): Promise<RemoverStatus | null> {
  return invoke<RemoverStatus | null>("music_remover_pick_model", { engine });
}

/** Ends the running separation. */
export function musicRemoverCancel(): Promise<void> {
  return invoke<void>("music_remover_cancel");
}

/** Splits a clip's audio and saves the part to keep (`voice` or `music`) in `folder`. Progress arrives as `music-remover-progress`. */
export function musicRemoverRun(clipId: string, folder: string, name: string, keep: "voice" | "music", engine: "demucs" | "mdx" = "demucs"): Promise<{ path: string }> {
  return invoke<{ path: string }>("music_remover_run", { clipId, folder, name, keep, engine });
}

export interface RemoverProgress {
  progress: number | null;
  status: string | null;
  /** Which file of a list is being split, counting from 0; null for a single clip. */
  file: number | null;
  /** A step with no percentage of its own: "preparing" (reading the recording) or "saving" (writing the result). */
  stage?: string | null;
}

/** What happened to a list of files. */
export interface RemoverFiles {
  done: string[];
  failed: { name: string; reason: string }[];
  /** Cancel ended the list early. */
  stopped: boolean;
}

/** Asks for the recordings to split. Empty when cancelled. */
export function musicRemoverPickFiles(): Promise<string[]> {
  return invoke<string[]>("music_remover_pick_files");
}

/** Splits whole files one after another and saves the part to keep in `folder`. Progress arrives as `music-remover-progress`. */
export function musicRemoverFiles(paths: string[], folder: string, keep: "voice" | "music", format: "wav" | "flac" | "mp3" | "m4a" = "wav", engine: "demucs" | "mdx" = "demucs"): Promise<RemoverFiles> {
  return invoke<RemoverFiles>("music_remover_files", { paths, folder, keep, format, engine });
}

/** Calls `fn` as the separator works; resolves to a function that stops listening. */
export function onMusicRemoverProgress(fn: (p: RemoverProgress) => void): Promise<() => void> {
  return listen<RemoverProgress>("music-remover-progress", (e) => fn(e.payload));
}

export interface GenerateRequest {
  kind: "tone" | "white" | "pink" | "silence";
  seconds: number;
  frequency: number;
  levelDb: number;
  sampleRate: number;
  channels: number;
}

/** Writes a tone or noise to `path` as a WAV file. */
export function generateAudio(path: string, request: GenerateRequest): Promise<string> {
  return invoke<string>("generate_audio", { path, request });
}

/** Writes chapters into an exported WAV, FLAC, MP3 or M4A. False when the format has no chapter support here. */
export function exportEmbedChapters(path: string, chapters: { title: string; startMs: number; endMs: number | null; url?: string | null }[], totalMs: number): Promise<boolean> {
  return invoke<boolean>("export_embed_chapters", { path, chapters, totalMs });
}

/** The tags of an audio file. */
export interface FileTags {
  title?: string | null;
  artist?: string | null;
  album?: string | null;
  year?: string | null;
  genre?: string | null;
  comment?: string | null;
  track?: string | null;
}

export function tagsRead(path: string): Promise<FileTags> {
  return invoke<FileTags>("tags_read", { path });
}

/** Writes the filled-in tags into a WAV, FLAC, MP3 or M4A file. False for other formats. */
export function tagsWrite(path: string, tags: FileTags): Promise<boolean> {
  return invoke<boolean>("tags_write", { path, tags });
}

/** The cover art of an MP3 as a data URL, or null. */
export function coverRead(path: string): Promise<string | null> {
  return invoke<string | null>("cover_read", { path });
}

/** Asks for a JPEG or PNG and puts it in an MP3 as its cover art. The new picture, or null when cancelled or the file is not an MP3. */
export function coverChoose(path: string): Promise<string | null> {
  return invoke<string | null>("cover_choose", { path });
}

/** Removes the cover art from an MP3. False when the file is not an MP3. */
export function coverClear(path: string): Promise<boolean> {
  return invoke<boolean>("cover_clear", { path });
}

/** Writes every marker into an exported WAV (cue points, with range lengths) or FLAC (a cue sheet). Returns how many went in. */
export function exportEmbedMarkers(path: string, markers: { title: string; startMs: number; endMs: number | null; kind: string }[]): Promise<number> {
  return invoke<number>("export_embed_markers", { path, markers });
}

/** One line of an export check. */
export interface VerifyCheck {
  name: string;
  ok: boolean;
  detail: string;
}

/** Reads an exported file back and checks it: opens, decodes, length, chapters. */
export function exportVerify(
  path: string,
  expect: { frames: number; sampleRate: number; chapters: { title: string; startMs: number; endMs: number | null }[] },
): Promise<{ ok: boolean; checks: VerifyCheck[] }> {
  return invoke<{ ok: boolean; checks: VerifyCheck[] }>("export_verify", { path, expect });
}

/** Writes the text files of a Publish Package into `folder` (made if missing). Returns their paths. */
export function publishWriteFiles(folder: string, files: { name: string; content: string }[]): Promise<string[]> {
  return invoke<string[]>("publish_write_files", { folder, files });
}

/** One control of a built-in effect, as the core describes it. */
export interface EffectParamInfo {
  key: string;
  name: string;
  unit: string;
  min: number;
  max: number;
  default: number;
  step: number;
  log: boolean;
  choices?: string[];
  toggle: boolean;
  group?: string;
  /** Moving it changes the effect's look-ahead, which restarts playback, so it applies on release. */
  retimes?: boolean;
  /** Stored with the effect but not a control (a learned noise print). */
  hidden?: boolean;
}

export interface EffectInfo {
  id: string;
  name: string;
  category: string;
  description: string;
  params: EffectParamInfo[];
  /** Has a level detector that can listen to another track or bus (sidechain). */
  sidechain?: boolean;
  /** A VST3 plug-in. */
  plugin?: boolean;
  /** A plug-in with a window of its own. */
  hasWindow?: boolean;
}

/** The Plug-in Manager's list. */
export interface PluginRegistry {
  folders: { path: string; standard: boolean; on: boolean }[];
  plugins: { effect: string; name: string; vendor: string; version: string; kind: string; bundle: string; latency: number; hasWindow: boolean; instrument: boolean; note?: string | null; controls: number }[];
  failed: { bundle: string; error: string }[];
  /** Makers whose plug-ins run together in one process (lower case). */
  shared: string[];
}

/** Sets the makers whose plug-ins run together in one process. */
export function pluginsSetShared(makers: string[]): Promise<PluginRegistry> {
  return invoke<PluginRegistry>("plugins_set_shared", { makers });
}

/** What one running plug-in reported. */
export interface PluginEvents {
  slotId: string;
  /** Controls moved in its window: [key, value 0 to 1]. */
  edits: [string, number][];
  dirty: boolean;
  windowClosed: boolean;
  latencyChanged: boolean;
  /** Why it stopped (crashed or hung); it is bypassed. */
  stopped: string | null;
}

export function pluginsRegistry(): Promise<PluginRegistry> {
  return invoke<PluginRegistry>("plugins_registry");
}

/** Scans the plug-in folders; `all` also rescans bundles that did not change. */
/** Scan progress: bundles read so far, of how many, and the latest one's name. */
export interface PluginScanProgress {
  done: number;
  total: number;
  name: string;
}

/** Calls `fn` as a scan goes; resolves to a function that stops listening. */
export function onPluginScanProgress(fn: (p: PluginScanProgress) => void): Promise<() => void> {
  return listen<PluginScanProgress>("plugins-scan-progress", (e) => fn(e.payload));
}

/** Stops the scan in progress; what it read so far is kept. */
export function pluginsScanStop(): Promise<void> {
  return invoke<void>("plugins_scan_stop");
}

export function pluginsScan(all: boolean): Promise<[{ scanned: number; found: number; failed: number; stopped: boolean; off?: boolean }, PluginRegistry]> {
  return invoke("plugins_scan", { all });
}

/** Adds or removes a plug-in folder (a standard one is turned off or on). */
export function pluginsSetFolder(path: string, on: boolean): Promise<PluginRegistry> {
  return invoke<PluginRegistry>("plugins_set_folder", { path, on });
}

/** Holds a track's or bus's setting over its automation lane while a take plays (null gives it back). */
export function automationLive(strip: string, target: import("../stores/session").EnvelopeDoc["target"], value: number | null): Promise<void> {
  return invoke<void>("automation_live", { strip, target, value });
}

/** A take ended: every held setting goes back to its lane. */
export function automationLiveClear(): Promise<void> {
  return invoke<void>("automation_live_clear");
}

/** The MIDI inputs connected now (fader boxes, control surfaces, keyboards). */
export function controllerPorts(): Promise<string[]> {
  return invoke<string[]>("controller_ports");
}

/** Listens to exactly these inputs; resolves to the ones that opened. */
/** The armed MIDI tracks: their keyboards are listened to and their instruments heard. */
export function keysFollow(tracks: TrackDoc[], tempo: unknown, bound: [number, number][]): Promise<void> {
  return invoke<void>("keys_follow", { tracks, tempo, bound });
}
/** Recording begins. True when a MIDI track is armed. */
export function keysBegin(): Promise<boolean> {
  return invoke<boolean>("keys_begin");
}
/** Why the keyboard is not heard, once. */
export function keysNote(): Promise<string | null> {
  return invoke<string | null>("keys_note");
}
/** Recording ended: the MIDI clips of each track that was played. `range` is in seconds. */
export function keysFinish(range: [number, number], tempo: unknown, tracks: Record<string, { clips: MidiClipDoc[]; id: string; name: string }>): Promise<Record<string, MidiClipDoc[]>> {
  return invoke<Record<string, MidiClipDoc[]>>("keys_finish", { range, tempo, tracks });
}

export function controllerOpen(names: string[]): Promise<string[]> {
  return invoke<string[]>("controller_open", { names });
}

/** Resolves when this build can show video pictures, rejects with the reason when it can't. */
export function videoSupport(): Promise<void> {
  return invoke<void>("video_support");
}

/** Looks at a file: its picture size, rate, length and whether it has sound. Rejects when it has no picture. */
export function videoProbe(path: string): Promise<VideoMeta> {
  return invoke<VideoMeta>("video_probe", { path });
}

/** Lets the web view's own video player read this one file. Rejects for a type it does not open. */
export function videoAllowPlayer(path: string): Promise<void> {
  return invoke<void>("video_allow_player", { path });
}

/** Shows the Open Video dialog. Resolves to null on cancel. */
export function videoPick(): Promise<string | null> {
  return invoke<string | null>("video_pick");
}

/** Opens a video for frame requests. */
export function videoOpen(path: string): Promise<{ id: number; meta: VideoMeta }> {
  return invoke<{ id: number; meta: VideoMeta }>("video_open", { path });
}

/** The picture at `seconds` in the video, at most `maxWidth` wide, as the raw bytes `decodePicture` reads. */
export async function videoFrame(id: number, seconds: number, maxWidth: number, fast = false): Promise<ArrayBuffer> {
  if (fast && !fastRouteBroken) {
    try {
      return await fetchFrame(id, seconds, maxWidth);
    } catch (e) {
      // The core answered with an error of its own: that is the same error the command route gives.
      if (!(e instanceof TypeError)) throw e;
      // The web view refused the direct route: use the command route from now on.
      fastRouteBroken = true;
    }
  }
  return invoke<ArrayBuffer>("video_frame", { id, seconds, maxWidth });
}

let fastRouteBroken = false;

/** Which route the next picture takes: "fast" (straight from the program) or "standard" (the command). */
export function videoRoute(fast: boolean): "fast" | "standard" {
  return fast && !fastRouteBroken ? "fast" : "standard";
}

/** Lets go of an open video. */
export function videoClose(id: number): Promise<void> {
  return invoke<void>("video_close", { id });
}

/** How long pictures have taken for an open video, and whether a hardware decoder is in use. */
export function videoStats(id: number): Promise<VideoStats> {
  return invoke<VideoStats>("video_stats", { id });
}

/** Adds lines the panel measured (time to get a picture, to paint it, gap since the last) to the playback log. */
export function videoLogPage(lines: string[]): Promise<void> {
  return invoke<void>("video_log_page", { lines });
}

/** Turns the video playback log on or off. It is a file on this computer and starts fresh each time it is turned on. */
export function videoSetLog(on: boolean): Promise<void> {
  return invoke<void>("video_set_log", { on });
}

/** Where the video playback log is written. */
export function videoLogPath(): Promise<string> {
  return invoke<string>("video_log_path");
}

/** Whether videos opened from now on ask for a hardware decoder first (software if that fails). */
export function videoSetHardware(on: boolean): Promise<void> {
  return invoke<void>("video_set_hardware", { on });
}

/** Whether videos opened from now on try the built-in decoder first. */
export function videoSetBuiltIn(on: boolean): Promise<void> {
  return invoke<void>("video_set_built_in", { on });
}

/** Whether this build has the built-in video decoder. */
export function videoBuiltInAvailable(): Promise<boolean> {
  return invoke<boolean>("video_built_in_available");
}

/** Sends short MIDI messages back to a device (fader positions, lights); resolves false when it has no output. */
export function controllerSend(port: string, messages: number[][]): Promise<boolean> {
  return invoke<boolean>("controller_send", { port, messages });
}

/** What the controllers sent since the last call, oldest first. */
export function controllerEvents(): Promise<import("./controller/map").Message[]> {
  return invoke<import("./controller/map").Message[]>("controller_events");
}

const windowsOpen = new Set<string>();
/** Slots whose own plug-in window was opened and not closed since. */
export const pluginWindowsOpen = (): string[] => [...windowsOpen];
/** Forgets a plug-in window the plug-in reported closed. */
export const pluginWindowClosed = (slotId: string): void => void windowsOpen.delete(slotId);

export function pluginOpenWindow(slot: import("../stores/session").EffectSlotDoc, title: string): Promise<void> {
  return invoke<void>("plugin_open_window", { slot, title }).then(() => void windowsOpen.add(slot.id));
}

export function pluginCloseWindow(slotId: string): Promise<void> {
  windowsOpen.delete(slotId);
  return invoke<void>("plugin_close_window", { slotId });
}

export function pluginEvents(): Promise<PluginEvents[]> {
  return invoke<PluginEvents[]>("plugin_events");
}

export function pluginState(slotId: string): Promise<string | null> {
  return invoke<string | null>("plugin_state", { slotId });
}

export function pluginRestart(slotId: string): Promise<void> {
  return invoke<void>("plugin_restart", { slotId });
}

/** Every built-in effect, with its controls. */
export function effectsCatalog(): Promise<EffectInfo[]> {
  return invoke<EffectInfo[]>("effects_catalog");
}

/** An EQ or filter's response: [frequency, dB] pairs from 20 Hz to 20 kHz. Empty for other effects. */
/** The Shaped Noise Reducer's learned noise and threshold, in dB at `points` frequencies, on the scale of a `scope`-point spectrum. */
export function shapedNoiseCurves(slot: import("../stores/session").EffectSlotDoc, points: number, scope: number): Promise<{ print: [number, number][]; threshold: [number, number][] }> {
  return invoke("shaped_noise_curves", { slot, points, scope });
}

/** An effect's own meter: gain reduction (dB) and output level (dBFS), or null before it has run. */
export function effectMeter(slot: string): Promise<[number, number, number] | null> {
  return invoke<[number, number, number] | null>("effect_meter", { slot });
}

/** The Vox Strip's Tone curve: [Hz, dB] at `points` frequencies from 20 Hz to 20 kHz. */
export function voxToneCurve(slot: EffectSlotDoc, points: number): Promise<[number, number][]> {
  return invoke<[number, number][]>("vox_tone_curve", { slot, points });
}

export function effectResponse(slot: import("../stores/session").EffectSlotDoc, points: number): Promise<[number, number][]> {
  return invoke<[number, number][]>("effect_response", { slot, points });
}

/** Where to learn a noise print from, in timeline samples. */
export type LearnSource = { kind: "wave"; start: number; end: number } | { kind: "track" | "clip"; id: string; start: number; end: number };

/** Learns a noise print: the settings to put on a Noise Print Reducer. */
export function learnNoisePrint(source: LearnSource): Promise<{ params: Record<string, number>; seconds: number }> {
  return invoke("learn_noise_print", { source });
}

/** How far clip `other` trails clip `reference`, searching up to `maxMs` either way. */
export function phaseAlign(reference: string, other: string, maxMs: number): Promise<import("../panels/editor/align").Alignment> {
  return invoke("phase_align", { reference, other, maxMs });
}

/** Auto Mic Mix and Talk Time for these tracks, read from the audio a minute at a time. */
export function mixAnalyze(tracks: string[], options?: import("./multitrack").MixOptions): Promise<import("./multitrack").MixAnalysis> {
  return invoke("mix_analyze", { tracks, options });
}

/** Plans Music Fit for the part of `path` from `start` to `end` seconds: up to three plans, best first, joining in different places. */
export function musicFit(path: string, start: number, end: number, target: number, xfade: number): Promise<import("../panels/editor/musicfit").FitPlan[]> {
  return invoke("music_fit", { path, start, end, target, xfade });
}

/** Sync Tracks: how far track `other` trails track `reference`, and how fast the gap grows. Measures only. */
export function syncTracks(reference: string, other: string): Promise<import("./sync-tracks").TrackSync> {
  return invoke("sync_tracks", { reference, other });
}

/** Clicks or clipped spots found in one clip, as [first, last] timeline samples. */
export interface ClipSpots {
  clipId: string;
  spans: [number, number][];
}

export type SpotsRequest = { kind: "clicks"; sensitivity: number; widthMs: number; floorDb?: number } | { kind: "clipping"; levelDb: number; longestMs: number };

/** Finds clicks or clipping in clips as they play. */
export function quickpassSpots(clipIds: string[], spots: SpotsRequest, wave = false): Promise<ClipSpots[]> {
  return invoke<ClipSpots[]>("quickpass_spots", { clipIds, spots, wave });
}

/** Writes a copy of source frames `from..to` with `spans` (frames from `from`) repaired. Returns its path. */
export function quickpassRepairCopy(source: string, from: number, to: number, folder: string, name: string, spots: SpotsRequest, spans: [number, number][]): Promise<string> {
  return invoke<string>("quickpass_repair_copy", { source, from, to, folder, name, spots, spans });
}

export interface SesxExportReport {
  tracks: number;
  clips: number;
  chainsLeftOut: number;
  envelopesLeftOut: number;
  clipsSimplified: number;
  markersLeftOut: number;
  /** Buses, and tracks routed to a bus, with sends or with a sidechain. */
  routingLeftOut?: number;
}

/** File > Export > Multitrack Session (.sesx). Null when cancelled. */
export function sessionExportSesx(): Promise<{ path: string; report: SesxExportReport } | null> {
  return invoke<{ path: string; report: SesxExportReport } | null>("session_export_sesx");
}

/** One file held in a settings backup. */
export interface BackupItem {
  path: string;
  category: string;
  bytes: number;
}

export interface BackupManifest {
  format: string;
  version: number;
  appVersion: string;
  created: string;
  reason: string;
  signature: string;
  includesSecrets: boolean;
  entries: BackupItem[];
}

export interface BackupSnapshot {
  path: string;
  name: string;
  bytes: number;
  created: string;
  reason: string;
  appVersion: string;
}

export interface BackupOptions {
  syncFolder: string | null;
  keep: number;
}

export interface BackupInfo {
  configDir: string;
  backupsDir: string;
  portable: boolean;
  options: BackupOptions;
  snapshots: BackupSnapshot[];
}

export interface BackupReport {
  added: string[];
  merged: string[];
  replaced: string[];
  renamed: string[];
  unchanged: string[];
}

export const themeSave = (text: string): Promise<string | null> => invoke<string | null>("theme_save", { text });
export const themeOpen = (): Promise<string | null> => invoke<string | null>("theme_open");
export const backupInfo = (): Promise<BackupInfo> => invoke<BackupInfo>("backup_info");
export const backupPickSave = (): Promise<string | null> => invoke<string | null>("backup_pick_save");
export const backupPickOpen = (): Promise<string | null> => invoke<string | null>("backup_pick_open");
export const backupExport = (dest: string, includeSecrets: boolean): Promise<BackupManifest> => invoke<BackupManifest>("backup_export", { dest, includeSecrets });
export const backupInspect = (path: string): Promise<BackupManifest> => invoke<BackupManifest>("backup_inspect", { path });
export const backupImport = (path: string, mode: "merge" | "replace", categories: string[] | null): Promise<BackupReport> =>
  invoke<BackupReport>("backup_import", { path, mode, categories });
export const backupSnapshotNow = (): Promise<string | null> => invoke<string | null>("backup_snapshot_now");
export const backupSetOptions = (options: BackupOptions): Promise<void> => invoke<void>("backup_set_options", { options });

/** A library picture as a data URL, for thumbnails. */
export const libraryImageData = (path: string): Promise<string> => invoke<string>("library_image_data", { path });
/** Shows the Add Pictures dialog. Empty when cancelled. */
export const libraryPickPictures = (): Promise<string[]> => invoke<string[]>("library_pick_pictures");
/** Uses a picture on disk as an MP3's cover art. Returns it as a data URL, or null when the file is not an MP3. */
export const coverSet = (path: string, picture: string): Promise<string | null> => invoke<string | null>("cover_set", { path, picture });

/** Files the app was started with (File Explorer's Open or Open with); empty after the first call. */
export function launchPaths(): Promise<string[]> {
  return invoke<string[]>("launch_paths");
}

/** Stamps a startup stage in the startup timing log (a local file in the settings folder). */
export function startupMark(stage: string): Promise<void> {
  return invoke<void>("startup_mark", { stage });
}

/** What the assistant bridge is doing: the two switches, whether the pipe is open, and how many programs are connected. */
export interface AssistantStatus {
  read: boolean;
  change: boolean;
  running: boolean;
  connections: number;
}

/** Applies the two assistant switches. Both off closes the pipe. Rejects with the reason when the pipe cannot open. */
export function assistantConfigure(read: boolean, change: boolean): Promise<AssistantStatus> {
  return invoke<AssistantStatus>("assistant_configure", { read, change });
}

export function assistantStatus(): Promise<AssistantStatus> {
  return invoke<AssistantStatus>("assistant_status");
}

/** The full path of the companion program, or null when this build has none. */
export function assistantCompanion(): Promise<string | null> {
  return invoke<string | null>("assistant_companion");
}

/** The interface says whether it has a handler for assistant tool calls. */
export function assistantReady(ready: boolean): Promise<void> {
  return invoke("assistant_ready", { ready });
}

/** The interface's answer to one assistant tool call. */
export function assistantAnswer(id: number, ok: boolean, result: unknown, error: string | null): Promise<boolean> {
  return invoke("assistant_answer", { id, ok, result: ok ? (result ?? null) : null, error });
}

export interface AssistantRequest {
  id: number;
  method: string;
  params: Record<string, unknown>;
}

/** Tool calls from an assistant, forwarded by the bridge. Answer each with `assistantAnswer`. */
export function onAssistantRequest(fn: (r: AssistantRequest) => void): Promise<() => void> {
  return listen<AssistantRequest>("assistant-request", (e) => fn(e.payload));
}

/** Closes the loading window (the core waits out its minimum time first). */
export function splashClose(): Promise<void> {
  return invoke<void>("splash_close");
}

/** The startup timing log so far (one line per stage). */
export function startupTiming(): Promise<string> {
  return invoke<string>("startup_timing");
}

/** Calls `fn` with files opened from File Explorer while the app runs. Returns the stop function. */
export function onOpenPaths(fn: (paths: string[]) => void): Promise<() => void> {
  return listen<string[]>("open-paths", (e) => fn(e.payload));
}

/** File > Export > Edit Lists. */
export type InterchangeKind = "edl" | "marker-edl" | "otio" | "xmeml" | "fcpxml" | "aaf" | "dawproject";

export interface InterchangeRequest {
  kind: InterchangeKind;
  /** `23.976`, `24`, `25`, `29.97`, `29.97df` or `30`. */
  rate: string;
  /** Timecode of the session start, for example `01:00:00:00`. */
  start: string;
  /** Resolve marker color name. */
  color: string;
  /** Renders each clip with its Voice Chains, fades and gain to its own audio file, and points the edit list at those files. */
  bake?: boolean;
}

export interface InterchangeResult {
  files: string[];
  warnings: string[];
}

/** Writes the open session as edit lists into `folder`. Existing files are never overwritten. */
export function exportInterchange(folder: string, request: InterchangeRequest): Promise<InterchangeResult> {
  return invoke<InterchangeResult>("export_interchange", { folder, request });
}
/** Scales the whole interface (text, numbers, controls) to `percent`. Does nothing outside the app window. */
export async function setInterfaceSize(percent: number): Promise<void> {
  try {
    const { getCurrentWebview } = await import("@tauri-apps/api/webview");
    await getCurrentWebview().setZoom(Math.min(2, Math.max(0.5, percent / 100)));
  } catch {
    // Not in the app window (tests, a plain browser): nothing to scale.
  }
}

/** Asks which .mid file to import. Null when cancelled. */
export function midiPickOpen(): Promise<string | null> {
  return invoke<string | null>("midi_pick_open");
}

/** Asks where to save a .mid file. Null when cancelled. */
export function midiPickSave(name: string): Promise<string | null> {
  return invoke<string | null>("midi_pick_save", { name });
}

/** Reads a .mid file into notes in beats, one entry per track and channel. */
export function midiRead(path: string): Promise<import("./midi-file").MidiFileData> {
  return invoke<import("./midi-file").MidiFileData>("midi_read", { path });
}

/** Writes tracks and tempo to a .mid file. */
export function midiWrite(path: string, file: import("./midi-file").MidiFileData): Promise<void> {
  return invoke<void>("midi_write", { path, file });
}


/** Native waveform surface (experimental, Windows). Everywhere else these do nothing. */
export const nativeWaveAvailable = (): Promise<boolean> => invoke<boolean>("native_wave_available");
export const nativeWaveStart = (): Promise<boolean> => invoke<boolean>("native_wave_start");
export const nativeWaveRect = (x: number, y: number, w: number, h: number, dpr: number): Promise<void> => invoke<void>("native_wave_rect", { x, y, w, h, dpr });
export const nativeWaveVisible = (visible: boolean): Promise<void> => invoke<void>("native_wave_visible", { visible });

/** What the native surface draws, in CSS pixels of the lane box. Colors are 0..1 RGBA. */
export interface NativeWaveScene {
  path: string;
  stream: number | null;
  framesPerPx: number;
  scroll: number;
  width: number;
  channels: number;
  amp: number;
  selection: [number, number] | null;
  playhead: number | null;
  bg: [number, number, number, number];
  wave: [number, number, number, number];
  selectionColor: [number, number, number, number];
  playheadColor: [number, number, number, number];
  grid: [number, number, number, number];
  /** Level lines as fractions of a lane's half height, and time lines as pixels from the left of the lanes. */
  levelLines: number[];
  timeLines: number[];
}
export const nativeWaveScene = (scene: NativeWaveScene): Promise<void> => invoke<void>("native_wave_scene", { scene });

export interface NetworkLibraryScan {
  library: Library;
  problems: { path: string; message: string }[];
}

/** Reads the shared Network Library folder. Rejects with a plain sentence when the folder is missing or is not one. */
export function networkLibraryScan(dir: string): Promise<NetworkLibraryScan> {
  return invoke<NetworkLibraryScan>("network_library_scan", { dir });
}

export interface NetworkLibraryAdded {
  items: LibraryItem[];
  skipped: { path: string; message: string }[];
}

/** Copies items into the shared folder as new items. Each entry is the audio file path and its item. Nothing there is overwritten. */
export function networkLibraryAdd(dir: string, files: [string, LibraryItem][]): Promise<NetworkLibraryAdded> {
  return invoke<NetworkLibraryAdded>("network_library_add", { dir, files });
}

/** Fetches the Network Library audio a sync program only lists. Gives what happened, in words. */
export function networkLibraryDownload(dir: string): Promise<string> {
  return invoke<string>("network_library_download", { dir });
}

/** Writes the whole Network Library (every version of every item) to one file. Progress arrives as `export-progress` events. */
export function networkLibraryExport(dir: string, dest: string): Promise<{ files: number; bytes: number }> {
  return invoke("network_library_export", { dir, dest });
}

/** Asks for an `.aaelib` export file. Null when cancelled. */
export function networkLibraryPickExport(): Promise<string | null> {
  return invoke<string | null>("network_library_pick_export");
}

/** Restores an export into an empty folder (or the same library's folder). Nothing existing is overwritten. Progress arrives as `export-progress` events. */
export function networkLibraryImport(file: string, dest: string): Promise<{ written: number; kept: number }> {
  return invoke("network_library_import", { file, dest });
}

/** Makes a new, empty Network Library in a folder. */
export function networkLibraryCreate(dir: string, name: string): Promise<unknown> {
  return invoke("network_library_create", { dir, name });
}
