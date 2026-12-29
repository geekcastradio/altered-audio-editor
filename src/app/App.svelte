<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  App shell: menu bar, docking layout, status bar.
-->
<script lang="ts">
  import { metronomeRecording, startMetronome } from "../stores/metronome";
  import { matchesWords } from "./text-match";
  import { onMount, tick, type Component } from "svelte";
  import {
    workspaceDelete,
    exitApp,
    diskFree,
    getAppInfo,
    startupMark,
    splashClose,
    assistantConfigure,
    assistantReady,
    assistantAnswer,
    onAssistantRequest,
    startupTiming,
    loadKeymapOverrides,
    workspaceGet,
    workspaceList,
    minimizeWindow,
    openLink,
    pickMediaFiles,
    videoProbe,
    videoSupport,
    tagsRead,
    tagsWrite,
    type FileTags,
    pickMediaFolder,
    revealMedia,
    saveKeymapOverrides,
    mediaAudioStreams,
    workspacePut,
    type AppInfo,
  } from "./core";
  import { LINKS } from "./links";
  import { sessionHistory } from "../stores/history";
  import { keymap } from "../stores/keymap";
  import { bindKeymap } from "../keymap/dispatch";
  import KeyboardShortcutsDialog from "./KeyboardShortcutsDialog.svelte";
  import { DockController, type PanelContent, type WorkspaceState } from "./docking/dock";
  import { PANELS, panelDef, type PanelId } from "./docking/registry";
  import { clearIn, clearOut, markIn, markOut, type Span } from "./in-out";
  import { adjustSelection, headTarget, jumpTarget, stepPixels, type EdgeMove, type HeadMove } from "./playhead-keys";
  import { laneWidths } from "../panels/time-info/time-info";
  import DockShell from "./docking/DockShell.svelte";
  import { ActionRegistry } from "./actions";
  import { MENUS, MENUS_WITH_SETTINGS, commandList, settingsSlug } from "./menus/model";
  import { answerRead } from "./assistant/read-tools";
  import { answerChange, CHANGE_TOOLS, type ChangeView } from "./assistant/change-tools";
  import { PAGES } from "./settings/pages";
  import MenuBar, { type PopupList } from "./menus/MenuBar.svelte";
  import ContextMenu, { type ContextItem } from "./ContextMenu.svelte";
  import { FAVORITE_SLOT_PREFIX, MAX_FAVORITES, isPinnable, menuLabels, shortLabel, toggleFavorite } from "./favorites";
  import AboutDialog from "./AboutDialog.svelte";
  import LogDialog from "./LogDialog.svelte";
  import { setPerfActive } from "./perf-log";
  import GuideDialog from "./GuideDialog.svelte";
  import WelcomeDialog from "./WelcomeDialog.svelte";
  import { WELCOME_REV, welcomePlan, type WelcomePlan } from "./welcome";
  import UpdateDialog from "./UpdateDialog.svelte";
  import { highlights, updateCheck, updateDue, updateInstall, type UpdateInfo } from "./update";
  import HistoryPanel from "../panels/history/HistoryPanel.svelte";
  import VideoPanel from "../panels/video/VideoPanel.svelte";
  import TakesPanel from "../panels/takes/TakesPanel.svelte";
  import SoundboardPanel from "../panels/soundboard/SoundboardPanel.svelte";
  import { addHit, isPadTrack, padLanes, padTrackName, PadsStore, PAD_COUNT, sanitizePads, withPad, type PadHit } from "../panels/soundboard/soundboard";
  import { deleteTakeOps, flattenOps, makeTakesOps, pickRangeOps, silentGaps } from "../panels/editor/takes";
  import EditorPanel from "../panels/editor/EditorPanel.svelte";
  import { peaks, session, transport } from "../stores/open-session";
  import PhaseWheelPanel from "../panels/phase/PhaseWheelPanel.svelte";
  import SpectrumControlsPanel from "../panels/spectrum-controls/SpectrumControlsPanel.svelte";
  import SpacePanel from "../panels/space/SpacePanel.svelte";
  import PropertiesPanel from "../panels/properties/PropertiesPanel.svelte";
  import { requestSection } from "../panels/properties/focus";
  import LevelsPanel from "../panels/levels/LevelsPanel.svelte";
  import { PreviewMeter } from "../stores/preview-meter";
  import QuickPassPanel from "../panels/quickpass/QuickPassPanel.svelte";
  import BatchConvertPanel from "../panels/batch/BatchConvertPanel.svelte";
  import SampleSettingsDialog from "../panels/batch/SampleSettingsDialog.svelte";
  import { trackNameFromFile } from "./track-names";
  import MixerPanel from "../panels/mixer/MixerPanel.svelte";
  import TimeInfoPanel from "../panels/time-info/TimeInfoPanel.svelte";
  import { editor, restoreSettings, settingsOf } from "../stores/editor";
  import { anchorStart, clipsFrom, clipsUpTo, nextClipId } from "./clip-select";
  import { hasClipIn, hiddenNames, keepByPreset, sanitizePresets, showOnly, withPreset } from "../panels/editor/visibility";
  import { clipLength, sessionEnd, setErrorSink, tempoOf, type ClipDoc, type Op, type TrackDoc } from "../stores/session";
  import { formatSize } from "../panels/files/format";
  import { fit, MIN_TRACK_H, maxSppFor, zoomAround } from "../panels/editor/timeline";
  import ChoiceDialog, { type ChoiceButton } from "./ChoiceDialog.svelte";
  import ExportDialog, { type ExportScopeInfo, type ExportSettings } from "./ExportDialog.svelte";
  import PublishDialog, { type PublishSettings } from "./PublishDialog.svelte";
  import { EMPTY_EPISODE, packageFiles, slugOf, type EpisodeInfo } from "./publish";
  import { DEFAULT_FORMAT, describeFormat, extensionOf, isLossy, kindOfPath, sanitizeFormat, sanitizeMemory, type OutputFormat } from "./output-format";
  import SessionPropertiesDialog from "./SessionPropertiesDialog.svelte";
  import PromptDialog from "./PromptDialog.svelte";
  import ExportProgress from "./ExportProgress.svelte";
  import LoudnessDialog from "./LoudnessDialog.svelte";
  import MatchEqDialog from "./MatchEqDialog.svelte";
  import MicMixDialog from "./MicMixDialog.svelte";
  import { describeMix, micTracks, mixOps, type MixAnalysis, type MixOptions } from "./multitrack";
  import { matchEq, voiceTargetEq, type MatchFit } from "./match-eq";
  import AnalysisDialog from "./AnalysisDialog.svelte";
  import TagsDialog from "./TagsDialog.svelte";
  import { TAGGABLE } from "./tags";
  import type { AnalysisReport, AnalysisTab } from "./analysis";
  import LoudnessMatchDialog, { type MatchHandlers } from "./LoudnessMatchDialog.svelte";
  import { matchView, type MatchState } from "./match-view.svelte";
  import LoudnessMatchPanel from "../panels/LoudnessMatchPanel.svelte";
  import { batchUi } from "../panels/batch/batch-ui";
  import ExportMarkersDialog from "./ExportMarkersDialog.svelte";
  import InterchangeDialog from "./InterchangeDialog.svelte";
  import { findBreaths } from "./core";
  import { twinCall } from "./twin";
  import { cacheClearUnused, cacheCompress, cacheInfo, cacheConvertVideo, cacheStreamCopy, sniffFiles, clipMaskPrepare, exportInterchange, networkLibraryScan, videoSetLog, type InterchangeKind } from "./core";
  import { networkUpdateCounts, networkUpdateNotice } from "../stores/network-library";
  import { sourceKey } from "./media-source";
  import StretchDialog from "./StretchDialog.svelte";
  import PitchDialog from "./PitchDialog.svelte";
  import { DEFAULT_CHOICES, describeReport, editFor, sanitizeChoices, type PitchChoices, type PitchMode } from "./pitch-edit";
  import MusicFitDialog from "./MusicFitDialog.svelte";
  import { describeJoins, describePlan, FIT_XFADE, fitOps, type FitPlan } from "../panels/editor/musicfit";
  import { ALIGN_MAX_MS, alignOps, alignPair, describeAlign } from "../panels/editor/align";
  import SettingsDialog from "./settings/SettingsDialog.svelte";
  import type { Page as SettingsPage } from "./settings/pages";
  import { balance, balanceItems, describeBalance } from "./speaker-balance";
  import { DUCK_DEPTHS, duckPlan, hasDuck, withDuck, withoutDuck } from "./duck";
  import { HOST_PROFILES, profileById, profileOp } from "./host-profiles";
  import type { SettingsDraft } from "./settings/pages";
  import { colorVars, meterPercent, sanitizeSettings, settings, TIMECODE_RATES, type AppSettings } from "../stores/settings";
  import { setMeterSpeed, type TransportStore } from "../stores/transport";
  import GenerateDialog, { type GenerateMode, type GenerateValues } from "./GenerateDialog.svelte";
  import { naturalLength, stretchTo, unstretch } from "../panels/editor/stretch";
  import { CHAPTER_FORMATS, embedList, markerList, type ChapterFormat } from "../panels/markers/chapters";
  import { BASIS_LEVEL, DEFAULT_TOLERANCE, levelRow, matchChanges, matchItems, matchRow, truePeakRow, type MatchBasis, type MatchRow } from "./loudness-match";
  import { DEFAULT_TARGET, guessRegion, setCustomTarget, targetById, targetsFor, type LoudnessReport } from "./loudness";
  import ClipColorDialog from "./ClipColorDialog.svelte";
  import MarkersPanel from "../panels/markers/MarkersPanel.svelte";
  import MetadataPanel from "../panels/metadata/MetadataPanel.svelte";
  import PlaylistPanel from "../panels/playlist/PlaylistPanel.svelte";
  import ReviewPanel from "../panels/review/ReviewPanel.svelte";
  import { exportNames } from "../panels/playlist/playlist";
  import { adReadNote, deleteLabel, newMarker, nextMarkerName, pickedMarkers } from "../panels/markers/markers";
  import { listen } from "@tauri-apps/api/event";
  import {
    clipEnd,
    clipsAt,
    insertTime,
    isolate,
    clearRange,
    copyClips,
    fadeClip,
    findClips,
    loopChanges,
    gapToClose,
    mediaOf,
    LockedError,
    pasteClips,
    rippleDeleteClips,
    rippleDeleteRange,
    splitClips,
    trimToPlayhead,
    trimToRange,
    findMidiClips,
    midiSpan,
    FADE_SHAPES,
    fadeShapeChanges,
    areGroupsSuspended,
    getFocusClip,
    setGroupsSuspended,
    type ClipBoard,
  } from "../panels/editor/clip-edit";
  import { silenceChanges } from "../panels/editor/silence-span";
  import { stackChanges } from "../panels/editor/clip-order";
  import { AUDIO_TYPES, type ClipChange, type MarkerDoc, type MaskBoxDoc } from "../stores/session";
  import { propertiesOp, type SessionProperties } from "./session-properties";
  import { splitChannelsOp, splittable } from "../panels/properties/split-channels";
  import { bandSplitOp, bandSplittable, checkEdges, parseEdges } from "../panels/properties/band-split";
  import { placeTake, punchStopAfter, recordPlan, sanitizeRecordOptions, type RecordOptions, type RecordPlan } from "./recording";
  import RecordOptionsDialog from "./RecordOptionsDialog.svelte";
  import AddTracksDialog, { type AddTracksValues } from "./AddTracksDialog.svelte";
  import ClipMaskDialog from "./ClipMaskDialog.svelte";
  import { fieldsOf } from "../panels/editor/clip-mask";
  import PluginManagerDialog from "./PluginManagerDialog.svelte";
  import { PluginSync } from "./plugin-sync";
  import { markStopped, pluginsVersion } from "../stores/plugins";
  import { newTrackNames } from "./track-names";
  import { importOps as midiImportOps, toMidiFile } from "./midi-file";
  import { allMidiClipIds, deleteClipsOps } from "../panels/editor/midi";
  import { CompoundCommand } from "../commands/compound";
  import { insideAny, repointPlan, toCopy } from "./session-media";
  import { pluginSlots } from "./plugin-sync";
  import { exactSamples } from "../stores/exact-samples";
  import { canStack, channelLabel, editTake, oneChannel, pasteTake, soloChannel, someOff, spectralReach, waveChannels, type ChannelTake } from "../panels/editor/wave-channels";
  import { spectrumView } from "../stores/spectrum-view";
  import { pathsIgnoreCase } from "../lib/platform";
  import { recentBreakAfter } from "./recent-order";
  import { SessionFiles, displayName, isAudioFile, isConvertFile, isProjectFile, isVideoFile, planOpen, type Choice } from "./session-files";
  import { RECENT_SLOTS, WORKSPACE_SLOTS } from "./menus/model";
  import {
    sessionAutosave,
    sessionClearAutosave,
    sessionDiscardRecovery,
    sessionNew,
    sessionPark,
    sessionResume,
    sessionForget,
    mediaCopyIn,
    waveChannelEdit,
    waveZeroCrossings,
    sessionOpen,
    sessionBackups,
    sessionRestoreBackup,
    type SessionBackup,
    sessionPickOpen,
    filePickOpen,
    chainPickOpen,
    chainLoad,
    exportPickPath,
    exportPickVideoPath,
    exportMixIntoVideo,
    exportText,
    exportEmbedChapters,
    exportEmbedMarkers,
    exportVerify,
    publishWriteFiles,
    generateAudio,
    exportMixdown,
    pluginEvents,
    pluginState,
    exportMerge,
    exportRegionCopy,
    templateList,
    templateSave,
    templateDelete,
    sessionDefaultFolder, sessionNextName,
    type TemplateEntry,
    waveLevels,
    exportCancel,
    exportPickFolder,
    waveSaveSelection,
    pathsExist,
    pickTrackFiles,
    unzipMedia,
    loudnessCheck,
    analyzeAudio,
    sessionPickSave,
    sessionImportSesx,
    audioDriver,
    audioOutputs,
    outputChannels,
    sessionImportOtio,
    sessionImportRpp,
    sessionImportAup,
    sessionPickAup,
    sessionPickOtio,
    sessionPickImport,
    sessionPickRpp,
    sessionRecover,
    sessionRecoverable,
    sessionSave,
    sessionUpgradeNotice, sessionLateClips, sessionLateClipsOps,
    setWindowTitle,
    waveSpectralEdit,
    waveSpectralChain,
    waveSpectralPlay,
    waveSpectralPreview,
    previewPlay,
    setInterfaceSize,
    previewStop,
    waveApplyChain,
    phaseAlign,
    syncTracks,
    bleedReduceCopy,
    musicRemoverStatus,
    musicRemoverCancel,
    musicRemoverRun,
    musicRemoverPickFiles,
    musicRemoverFiles,
    onMusicRemoverProgress,
    type RemoverStatus,
    sessionMixCopy,
    mixAnalyze,
    setAudioOutput,
    setOutputMap,
    setAudioDriver,
    setAudioBuffer,
    setPlaybackSpeed,
    launchPaths,
    onOpenPaths,
    recordStart,
    setRecordSilence,
    recordStatus,
    recordStop,
    recordMonitor,
    recordChains,
    padPlay,
    padsStop,
    effectsCatalog,
    learnNoisePrint,
    type LearnSource,
    pluginCloseWindow,
    pluginWindowsOpen,
    pluginWindowClosed,
    pluginsRegistry,
    musicFit,
    quickpassRepairCopy,
    type SpotsRequest,
    type EffectInfo,
    type RecordTarget,
    type Recoverable,
    previewStatus,
    probeMedia,
    sessionExportSesx,
    midiPickOpen,
    midiPickSave,
    midiRead,
    midiWrite,
    waveRoomTone,
    waveFillClick,
    waveStretch,
    wavePitchEdit,
    waveReverseInvert,
    automationLive,
    automationLiveClear,
    controllerEvents,
    controllerOpen,
    keysBegin,
    keysFinish,
    keysFollow,
    keysNote,
    controllerSend,
    batchConvert,
    type BatchProgress,
  } from "./core";
  import { Controller } from "./controller/controller";
  import ControllersDialog from "./ControllersDialog.svelte";
  import { AutoTake } from "./auto-take";
  import { isTauri } from "@tauri-apps/api/core";
  import { PhysicalPosition, PhysicalSize, availableMonitors, getCurrentWindow } from "@tauri-apps/api/window";
  import { planRestore, sanitizeBounds, type WindowBounds } from "./window-bounds";
  import type { EffectChainDoc, EffectTarget, MediaRefDoc, SessionDoc } from "../stores/session";
  import PendingPanel from "../panels/PendingPanel.svelte";
  import AudioFxPanel from "../panels/audio-fx/AudioFxPanel.svelte";
  import SoundTypesPanel from "../panels/audio-fx/SoundTypesPanel.svelte";
  import VoiceChainPanel from "../panels/voice-chain/VoiceChainPanel.svelte";
  import { addSlot, chainOf, newSlot, type MenuPlugin } from "../panels/voice-chain/chain";
  import { effectSearch, vst3Items } from "../panels/voice-chain/slot-drag";
  import { effectWindowRequest, hideEffectWindows } from "../panels/voice-chain/effect-window";
  import { setFxCatalog } from "../panels/editor/envelope";
  import type { Finding } from "../panels/quickpass/quickpass";
  import { closeDeadSpace } from "../panels/quickpass/dead-space";
  import { ChainCommand, chainSummary, preflight } from "./chains";
  import { chainHandlers } from "./chain-actions";
  import { chainEnv } from "./chain-env";
  import { clipById } from "../panels/editor/clip-lookup";
  import { revealScroll } from "../panels/editor/reveal";
  import { sideBySideTargets, tracksWithRoom } from "./place-track";
  import { moveTrack, type TrackSync } from "./sync-tracks";
  import SyncTracksDialog from "./SyncTracksDialog.svelte";
  import ReduceBleedDialog from "./ReduceBleedDialog.svelte";
  import RemoveMusicDialog from "./RemoveMusicDialog.svelte";
  import RestoreBackupDialog from "./RestoreBackupDialog.svelte";
  import { filesSummary, overallProgress, removerSummary, removerWork, resultName, splitOps, stageTitle, type FileFormat, type Keep, type Source, type SplitFile } from "./music-remover";
  import { insertNotice, mixName } from "./insert-session";
  import { bleedSummary, bleedWork, MIN_REMOVED_DB, replaceOps, type CleanedFile } from "./bleed";
  import { isolatedClips, removeIsolated } from "../panels/quickpass/isolated-clips";
  import IsolatedClipsDialog from "../panels/quickpass/IsolatedClipsDialog.svelte";
  import FilesPanel from "../panels/files/FilesPanel.svelte";
  import DriveManagerPanel from "../panels/drive-manager/DriveManagerPanel.svelte";
  import { prefs } from "../stores/prefs";
  import { libraries } from "../stores/library";
  import LibrariesPanel from "../panels/libraries/LibrariesPanel.svelte";
  import { mediaPool } from "../stores/media";
  import { FileDropRouter, bindNativeFileDrop } from "./filedrop";
  import { activeArea, currentArea, trackArea, type Area } from "./area";
  import { revealLabel } from "../lib/platform";
  import ToolStrip from "./ToolStrip.svelte";
  import { effectiveTheme, notifyThemeChanged, systemIsLight, THEME_CHOICES, watchSystemTheme } from "./theme";
  import NewAudioFileDialog, { type NewAudioSettings } from "./NewAudioFileDialog.svelte";
  import NormalizeDialog, { type NormalizeChoice } from "./NormalizeDialog.svelte";
  import { kindInfo, normalizeLabel, planNormalize, type ChannelLevels, type NormalizeKind } from "../panels/editor/normalize";
  import NewSessionDialog, { type NewSessionSettings } from "./NewSessionDialog.svelte";
  import { offerSaveAll } from "./close-prompt";
  import { RecordNotes } from "./record-notes";
  import { closeWaveFile, discardParked, forgetParked, parkedFiles, waveParkedChanged, newEmptyWaveFile, parkedUnsaved, newWaveFromClips, newWaveFromMix, openWaveFile, saveWaveFile, savesInPlace, spectralAudition, spectralChannel, spectralSelection, wave, waveFile, waveHistory, waveTransport, waveZoom } from "../stores/wave";
  import { get, writable } from "svelte/store";
  import { startScreen } from "../stores/start";
  import type { SessionRow } from "../panels/files/session-row";
  import { bugInfoText, recordError } from "./bug-info";
  import { reportUrl } from "./bug-report-link";
  import { waveRows, type WaveRow } from "../panels/files/wave-rows";
  import { rasterize, shapesBounds } from "../panels/editor/spectrum";
  import { inputLevels, liveTakes, LiveWave, meterInputAll, recordControl, recording } from "../stores/record";
  import { stretchRange, amplifyRange, sideGainRange, clampRange, copyRange, crossfadeSeams, cropTo, deleteRange, rippleDeleteAllTracks, fadeRange, insertFile, mixPasteAt, pasteAt, replaceRange, silenceRange, type WaveBoard } from "../panels/editor/wave-edit";

  let info = $state<AppInfo | null>(null);
  let coreError = $state<string | null>(null);
  let lastError = $state<string | null>(null);

  let notice = $state<string | null>(null);
  /** "48 kHz, 24-bit" for the open session. */
  let format = $state<string | null>(null);
  let freeText = $state<string | null>(null);
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;
  let centerNotice = $state<string | null>(null);
  /** A file or folder the finished notice can show in the system file manager. */
  let centerReveal = $state<string | null>(null);
  let centerTimer: ReturnType<typeof setTimeout> | undefined;

  let errorTimer: ReturnType<typeof setTimeout> | undefined;

  function showError(e: unknown) {
    recordError(e);
    lastError = e instanceof Error ? e.message : String(e);
    console.error(e);
    clearTimeout(errorTimer);
    errorTimer = setTimeout(() => (lastError = null), 12000);
  }

  // Errors nothing else catches (in an update, an effect or a promise)
  // show in the status bar, so they can be seen and reported.
  setErrorSink((e) => showError(e));
  onMount(() => {
    const onErr = (ev: ErrorEvent) => {
      // The browser's own note that a resize observer had more work than one frame fits.
      // It changes nothing on screen and is not a fault in the app.
      if (!ev.error && /^ResizeObserver loop/.test(ev.message ?? "")) {
        ev.stopImmediatePropagation();
        return;
      }
      showError(ev.error ?? ev.message);
    };
    const onRej = (ev: PromiseRejectionEvent) => showError(ev.reason);
    window.addEventListener("error", onErr);
    window.addEventListener("unhandledrejection", onRej);
    return () => {
      window.removeEventListener("error", onErr);
      window.removeEventListener("unhandledrejection", onRej);
    };
  });

  /** A short status bar message that clears itself. */
  function showNotice(text: string) {
    notice = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = null), 6000);
  }

  /**
   * A message in the middle of the window for results the person should not miss
   * (export finished or stopped, a session upgraded). It does not block work: click
   * it to close it, or it clears itself.
   */
  function showCenterNotice(text: string, reveal?: string) {
    // Settings > Effects: no box after an export, only the line in the corner.
    if (reveal && !settings.current.revealAfterExport) return showNotice(text);
    centerNotice = text;
    centerReveal = reveal ?? null;
    clearTimeout(centerTimer);
    centerTimer = setTimeout(() => (centerNotice = null), centerReveal ? 20000 : 12000);
  }

  /** Replaces any zips with the audio extracted from them (into a folder beside each zip). */
  async function withUnzipped(paths: string[]): Promise<string[]> {
    const out: string[] = [];
    for (const p of paths) {
      if (!/\.zip$/i.test(p)) {
        out.push(p);
        continue;
      }
      try {
        out.push(...(await unzipMedia(p)));
      } catch (e) {
        showError(e);
      }
    }
    return out;
  }

  /** Puts imported files in Open Recent, so a dropped file is there after a restart. */
  function noteImported(ids: readonly string[]): void {
    for (const id of ids) {
      const it = mediaPool.get(id);
      if (it?.path) files.noteRecent(it.path);
    }
  }

  async function importPaths(raw: string[]) {
    const paths = await withUnzipped(raw);
    if (paths.length === 0) return;
    dock.show("files");
    // A video dropped on the Files panel also becomes the session's picture.
    const clip = paths.find(isVideoFile);
    if (clip) void attachVideo(clip);
    const result = await mediaPool.importPaths(paths, sessionHistory);
    noteImported(result.ids);
    if (result.added === 0) {
      showNotice(result.duplicates > 0 ? "Those files are already in the session." : "No audio files found there.");
    } else if (result.duplicates > 0) {
      showNotice(`Skipped ${result.duplicates} already in the session.`);
    }
  }

  const previewMeter = new PreviewMeter({ status: () => previewStatus() });
  const uuid = () => crypto.randomUUID();

  function nextTrackName(tracks: readonly { name: string }[]): string {
    const names = new Set(tracks.map((t) => t.name));
    let n = tracks.length + 1;
    while (names.has(`Track ${n}`)) n++;
    return `Track ${n}`;
  }

  const stem = (name: string) => name.replace(/\.[^.]+$/, "");

  /** Adds files as clips, one after another, on a track (or a new one) starting at `at`. */
  /**
   * The ops that put `paths` on a track (null makes a new track) one
   * after another from `at`. Null when none of the files can be read.
   */
  async function placeOps(paths: string[], trackId: string | null, at: number, many: "sequence" | "tracks" = settings.current.dropMany): Promise<{ ops: Op[]; clips: { id: string }[]; target: string } | null> {
    if (!session.current || paths.length === 0) return null;
    const imported = await mediaPool.importPaths(paths, sessionHistory);
    noteImported(imported.ids);
    await mediaPool.whenIdle();
    const doc = session.current;
    const items = imported.ids.map((id) => mediaPool.get(id)).filter((it) => it?.status === "ready" && it.info);
    if (items.length === 0) return null;
    const ops: Op[] = [];
    const audio = doc.tracks.filter((t) => t.kind !== "midi");
    const names: { name: string }[] = doc.tracks.map((t) => ({ name: t.name }));
    /** A new track at the bottom for `it`, named after the file when files go side by side. */
    const newTrack = (it: (typeof items)[number], byFile: boolean): string => {
      const id = uuid();
      const name = byFile ? stem(it!.name) : nextTrackName(names);
      ops.push({ op: "add_track", id, name, stereo: (it!.info!.channels ?? 2) > 1, index: names.length });
      names.push({ name });
      return id;
    };
    // Audio never lands on a MIDI track: it gets a new track instead.
    const first = trackId && audio.some((t) => t.id === trackId) ? trackId : null;
    const known = new Set(doc.media.map((m) => m.id));
    const addMedia = (it: (typeof items)[number]) => {
      const info = it!.info!;
      if (known.has(it!.id)) return;
      known.add(it!.id);
      ops.push({ op: "add_media", media: { id: it!.id, path: it!.path, relative_path: null, sample_rate: info.sampleRate, channels: info.channels, length: info.length, ...(it!.stream === undefined ? {} : { stream: it!.stream }) } });
    };
    const start = Math.max(0, Math.round(at));
    const clips: { id: string }[] = [];
    if (items.length > 1 && many === "tracks") {
      // Side by side: the first on the track under the pointer, the rest on the
      // empty audio tracks below it, then on new tracks, all from the same time.
      const lengths = items.map((it) => Math.round((it!.info!.length * doc.sample_rate) / it!.info!.sampleRate));
      const picks = sideBySideTargets(doc, first, start, lengths);
      let target = "";
      items.forEach((it, k) => {
        addMedia(it);
        const info = it!.info!;
        const track = picks[k] ?? newTrack(it, true);
        if (k === 0) target = track;
        const clip = { id: uuid(), name: stem(it!.name), media_id: it!.id, start, source_in: 0, source_out: info.length };
        ops.push({ op: "add_clips", track_id: track, clips: [clip] });
        clips.push(clip);
      });
      return { ops, clips, target };
    }
    const span = items.reduce((n, it) => n + Math.round((it!.info!.length * doc.sample_rate) / it!.info!.sampleRate), 0);
    const target = first ?? tracksWithRoom(doc, start, span)[0] ?? newTrack(items[0]!, false);
    const list = [];
    let pos = start;
    for (const it of items) {
      addMedia(it);
      const info = it!.info!;
      list.push({ id: uuid(), name: stem(it!.name), media_id: it!.id, start: pos, source_in: 0, source_out: info.length });
      pos += Math.round((info.length * doc.sample_rate) / info.sampleRate);
    }
    ops.push({ op: "add_clips", track_id: target, clips: list });
    return { ops, clips: list, target };
  }

  /**
   * Multitrack > Insert Files as Tracks: each file on its own new track,
   * all starting at `at`, named after the file. Made for per-speaker
   * recordings, which line up from the same start. One undo step.
   */
  async function placeAsTracks(raw: string[], at: number) {
    const doc0 = session.current;
    if (!doc0) return;
    const paths = await withUnzipped(raw);
    if (paths.length === 0) return;
    const imported = await mediaPool.importPaths(paths, sessionHistory);
    await mediaPool.whenIdle();
    const doc = session.current ?? doc0;
    const ids = [...new Set([...imported.ids, ...paths.map((p) => mediaPool.current.items.find((it) => it.path === p)?.id).filter((x): x is string => !!x)])];
    const items = ids.map((id) => mediaPool.get(id)).filter((it) => it?.status === "ready" && it.info);
    if (items.length === 0) {
      showNotice("None of those files could be read.");
      return;
    }
    const ops: Op[] = [];
    const known = new Set(doc.media.map((m) => m.id));
    const clipIds: string[] = [];
    const start = Math.max(0, Math.round(at));
    for (const [i, it] of items.entries()) {
      const info = it!.info!;
      const track = uuid();
      ops.push({ op: "add_track", id: track, name: trackNameFromFile(it!.name), stereo: info.channels > 1, index: doc.tracks.length + i });
      if (!known.has(it!.id)) {
        known.add(it!.id);
        ops.push({
          op: "add_media",
          media: { id: it!.id, path: it!.path, relative_path: null, sample_rate: info.sampleRate, channels: info.channels, length: info.length },
        });
      }
      const id = uuid();
      clipIds.push(id);
      ops.push({ op: "add_clips", track_id: track, clips: [{ id, name: stem(it!.name), media_id: it!.id, start, source_in: 0, source_out: info.length }] });
    }
    await session.edit(items.length === 1 ? "Insert File as Track" : `Insert ${items.length} Files as Tracks`, { op: "batch", ops }, sessionHistory);
    editor.selectClips(clipIds);
    editor.setMode("multitrack");
    dock.show("editor");
    // A fresh session shows the whole recording.
    if (doc0.tracks.every((t) => t.clips.length === 0)) await actions.run("view.zoom-session");
  }

  async function placeFiles(paths: string[], trackId: string | null, at: number, many?: "sequence" | "tracks") {
    if (!session.current || paths.length === 0) return;
    const placed = await placeOps(paths, trackId, at, many);
    if (!placed) {
      showNotice("None of those files could be read.");
      return;
    }
    const { ops, clips, target } = placed;
    await session.edit(clips.length === 1 ? "Add Clip" : `Add ${clips.length} Clips`, { op: "batch", ops }, sessionHistory);
    editor.selectClips(
      clips.map((c) => c.id),
      target,
    );
  }

  /** A folder named `name` beside the saved session, asking to save first if needed. Null if not saved. */
  async function folderBesideSession(name: string, why: string): Promise<string | null> {
    if (!session.path) {
      showNotice(`Save the session first. ${why}`);
      await actions.run("file.save-as");
      if (!session.path) return null;
    }
    const sp = session.path;
    const cut = Math.max(sp.lastIndexOf("/"), sp.lastIndexOf("\\"));
    const sep = sp.includes("\\") ? "\\" : "/";
    return `${sp.slice(0, cut)}${sep}${name}`;
  }

  /**
   * QuickPass Repair: each clip with chosen clicks or clipped spots gets a
   * copy of its audio with just those spots repaired, and plays that copy.
   * The original file is never changed; one undo puts every clip back.
   * Returns the ids of the findings that were fixed.
   */
  async function repairSpots(spots: SpotsRequest, list: Finding[]): Promise<string[]> {
    const doc0 = session.current;
    if (!doc0 || exporting) return [];
    const byClip = new Map<string, Finding[]>();
    for (const f of list) if (f.clipId) byClip.set(f.clipId, [...(byClip.get(f.clipId) ?? []), f]);
    const found = findClips(doc0, new Set(byClip.keys())).filter((f) => !f.clip.locked);
    const skipped = found.filter((f) => f.clip.looped || f.clip.stretch);
    const work = found.filter((f) => !f.clip.looped && !f.clip.stretch);
    if (skipped.length) showNotice(`Skipped ${skipped.length === 1 ? `"${skipped[0]!.clip.name}"` : `${skipped.length} clips`}: repair needs a clip that is not looped or stretched.`);
    if (work.length === 0) return [];
    const folder = await folderBesideSession("Repaired", "Repaired audio is kept in a folder next to it.");
    if (!folder) return [];
    exporting = { title: work.length === 1 ? "Repairing clip audio" : `Repairing audio for ${work.length} clips`, progress: 0 };
    try {
      const paths: string[] = [];
      for (const [i, f] of work.entries()) {
        const m = doc0.media.find((x) => x.id === f.clip.media_id);
        if (!m) throw new Error(`The file for "${f.clip.name}" is missing from this session.`);
        const ratio = (m.sample_rate || doc0.sample_rate) / doc0.sample_rate;
        const spans = byClip.get(f.clip.id)!.map((g): [number, number] => [
          Math.max(0, Math.round((g.start - f.clip.start) * ratio)),
          Math.max(0, Math.round((g.end - f.clip.start) * ratio)),
        ]);
        paths.push(await quickpassRepairCopy(m.path, f.clip.source_in, f.clip.source_out, folder, `${f.clip.name} Repaired`, spots, spans));
        exporting = { ...exporting!, progress: (i + 1) / work.length };
      }
      const imported = await mediaPool.importPaths(paths, sessionHistory);
      await mediaPool.whenIdle();
      const doc = session.current!;
      const known = new Set(doc.media.map((x) => x.id));
      const ops: Op[] = [];
      const restored: [string, ClipDoc][] = [];
      for (const [i, f] of work.entries()) {
        const it = mediaPool.get(imported.ids[i]!);
        if (!it || it.status !== "ready" || !it.info) throw new Error(`The repaired copy of "${f.clip.name}" could not be read back.`);
        if (!known.has(it.id)) {
          known.add(it.id);
          ops.push({
            op: "add_media",
            media: { id: it.id, path: it.path, relative_path: null, sample_rate: it.info.sampleRate, channels: it.info.channels, length: it.info.length },
          });
        }
        restored.push([f.track.id, { ...f.clip, media_id: it.id, source_in: 0, source_out: it.info.length }]);
      }
      ops.push({ op: "remove_clips", ids: work.map((f) => f.clip.id) }, { op: "restore_clips", clips: restored });
      const n = work.reduce((a, f) => a + byClip.get(f.clip.id)!.length, 0);
      await session.edit(spots.kind === "clicks" ? `Repair ${n === 1 ? "Click" : `${n} Clicks`}` : `Repair ${n === 1 ? "Clipped Spot" : `${n} Clipped Spots`}`, { op: "batch", ops }, sessionHistory);
      showNotice(`Repaired ${n} ${spots.kind === "clicks" ? (n === 1 ? "click" : "clicks") : n === 1 ? "clipped spot" : "clipped spots"} in ${work.length === 1 ? `"${work[0]!.clip.name}"` : `${work.length} clips`}.`);
      const ok = new Set(work.map((f) => f.clip.id));
      return list.filter((f) => f.clipId && ok.has(f.clipId)).map((f) => f.id);
    } catch (e) {
      showError(e);
      return [];
    } finally {
      exporting = null;
    }
  }

  /**
   * Clip > Make Unique Copy: each selected clip gets its own copy of the
   * audio it plays (just its part of the file, untouched), so later
   * changes to it never reach other clips sharing the original. Gain,
   * fades and envelopes stay as they are. One undo step.
   */
  async function makeUniqueCopy() {
    const doc0 = session.current;
    if (!doc0 || exporting) return;
    const found = findClips(doc0, editor.current().selectedClips).filter((f) => !f.clip.locked);
    if (found.length === 0) return;
    const folder = await folderBesideSession("Clip Copies", "Clip copies are kept in a folder next to it.");
    if (!folder) return;
    exporting = { title: found.length === 1 ? "Copying clip audio" : `Copying audio for ${found.length} clips`, progress: 0 };
    try {
      const paths: string[] = [];
      for (const [i, f] of found.entries()) {
        const m = doc0.media.find((x) => x.id === f.clip.media_id);
        if (!m) throw new Error(`The file for "${f.clip.name}" is missing from this session.`);
        paths.push(await exportRegionCopy(m.path, f.clip.source_in, f.clip.source_out, folder, `${f.clip.name} Copy`, m.stream));
        exporting = { ...exporting!, progress: (i + 1) / found.length };
      }
      const imported = await mediaPool.importPaths(paths, sessionHistory);
      await mediaPool.whenIdle();
      const doc = session.current!;
      const known = new Set(doc.media.map((x) => x.id));
      const ops: Op[] = [];
      const restored: [string, ClipDoc][] = [];
      for (const [i, f] of found.entries()) {
        const it = mediaPool.get(imported.ids[i]!);
        if (!it || it.status !== "ready" || !it.info) throw new Error(`The copy of "${f.clip.name}" could not be read back.`);
        if (!known.has(it.id)) {
          known.add(it.id);
          ops.push({
            op: "add_media",
            media: { id: it.id, path: it.path, relative_path: null, sample_rate: it.info.sampleRate, channels: it.info.channels, length: it.info.length },
          });
        }
        restored.push([f.track.id, { ...f.clip, media_id: it.id, source_in: 0, source_out: it.info.length }]);
      }
      ops.push({ op: "remove_clips", ids: found.map((f) => f.clip.id) }, { op: "restore_clips", clips: restored });
      await session.edit(found.length === 1 ? "Make Unique Copy" : `Make ${found.length} Unique Copies`, { op: "batch", ops }, sessionHistory);
      editor.selectClips(found.map((f) => f.clip.id));
      showNotice(found.length === 1 ? `The clip now plays its own copy, ${paths[0]!.split(/[\\/]/).pop()}.` : `${found.length} clips now play their own copies.`);
    } catch (e) {
      showError(e);
    } finally {
      exporting = null;
    }
  }

  /**
   * Clip > Edit Clip Part in Waveform Editor: opens just the part of the file
   * the clip plays (plus a second either side, to trim into), as a copy kept
   * in a Clip Parts folder beside the session. The clip plays the copy from
   * then on, so a Save in the Waveform editor changes this clip and no other
   * clip of the same file. One undo step puts the clip back on the original.
   * The part is selected when the copy opens.
   */
  const PART_MARGIN_SECONDS = 1;
  async function editClipPart() {
    const doc0 = session.current;
    if (!doc0 || exporting) return;
    const found = findClips(doc0, editor.current().selectedClips);
    if (found.length !== 1) return;
    const { clip } = found[0]!;
    const m = doc0.media.find((x) => x.id === clip.media_id);
    if (!m) {
      showNotice(`The file for "${clip.name}" is missing from this session.`);
      return;
    }
    if (clip.locked || clip.reversed) {
      showNotice(`${clip.locked ? "The clip is locked" : "The clip plays backwards"}, so its whole file was opened. Unlock it${clip.reversed ? " and play it forwards" : ""} to edit just its part.`);
      await openInWaveform(m.path, m.stream);
      return;
    }
    const showPart = async (path: string, start: number, end: number) => {
      await openInWaveform(path);
      const w = wave.current;
      if (w) wave.setView({ ...w.view, selection: { start, end }, playhead: start });
      requestAnimationFrame(() => waveZoom.run?.("selection"));
    };
    // Already its own part and no other clip plays it: edit that file as it is.
    const cut = Math.max(m.path.lastIndexOf("/"), m.path.lastIndexOf("\\"));
    const parent = m.path.slice(0, cut).split(/[\\/]/).pop();
    const shared = doc0.tracks.some((t) => t.clips.some((c) => c.id !== clip.id && c.media_id === m.id));
    if (parent === "Clip Parts" && !shared) {
      await showPart(m.path, clip.source_in, clip.source_out);
      return;
    }
    const folder = await folderBesideSession("Clip Parts", "Clip parts are kept in a folder next to it.");
    if (!folder) return;
    exporting = { title: "Copying the clip's part", progress: 0 };
    let copy: string;
    let from = 0;
    try {
      const rate = m.sample_rate > 0 ? m.sample_rate : doc0.sample_rate;
      const margin = Math.round(PART_MARGIN_SECONDS * rate);
      from = Math.max(0, clip.source_in - margin);
      const to = Math.min(m.length > 0 ? m.length : clip.source_out + margin, clip.source_out + margin);
      copy = await exportRegionCopy(m.path, from, to, folder, `${clip.name} Part`, m.stream);
      const imported = await mediaPool.importPaths([copy], sessionHistory);
      await mediaPool.whenIdle();
      const doc = session.current!;
      const it = mediaPool.get(imported.ids[0]!);
      if (!it || it.status !== "ready" || !it.info) throw new Error(`The copy of "${clip.name}" could not be read back.`);
      const ops: Op[] = [];
      if (!doc.media.some((x) => x.id === it.id)) {
        ops.push({
          op: "add_media",
          media: { id: it.id, path: it.path, relative_path: null, sample_rate: it.info.sampleRate, channels: it.info.channels, length: it.info.length },
        });
      }
      const at = found[0]!.track.id;
      ops.push(
        { op: "remove_clips", ids: [clip.id] },
        { op: "restore_clips", clips: [[at, { ...clip, media_id: it.id, source_in: clip.source_in - from, source_out: clip.source_out - from }]] },
      );
      await session.edit("Edit Clip Part", { op: "batch", ops }, sessionHistory);
      editor.selectClips([clip.id]);
    } catch (e) {
      showError(e);
      return;
    } finally {
      exporting = null;
    }
    await showPart(copy, clip.source_in - from, clip.source_out - from);
  }

  /** Two or more selected clips on one track, none locked: what Merge Clips works on. */
  function mergeTarget(): { trackId: string; clips: ClipDoc[] } | null {
    const doc = session.current;
    if (!doc) return null;
    const found = findClips(doc, editor.current().selectedClips);
    if (found.length < 2) return null;
    const trackId = found[0]!.track.id;
    if (found.some((f) => f.track.id !== trackId || f.clip.locked)) return null;
    return { trackId, clips: found.map((f) => f.clip).sort((a, b) => a.start - b.start) };
  }

  function mergeReason(): string {
    const doc = session.current;
    const found = doc ? findClips(doc, editor.current().selectedClips) : [];
    if (found.length < 2) return "Select two or more clips on one track.";
    if (found.some((f) => f.clip.locked)) return "One of the selected clips is locked.";
    return "The selected clips must be on the same track.";
  }

  /**
   * Clip > Merge Clips: renders the selected clips (with their gain,
   * fades and envelopes, not the track's settings) into one new file in
   * a "Merged Clips" folder beside the session, then swaps them for one
   * clip. One undo step; the original files are untouched.
   */
  async function mergeClips() {
    const m = mergeTarget();
    if (!m || exporting) return;
    const folder = await folderBesideSession("Merged Clips", "Merged clips are kept in a folder next to it.");
    if (!folder) return;
    const doc = session.current!;
    const start = m.clips[0]!.start;
    const end = Math.max(...m.clips.map((c) => c.start + clipLength(c, doc.media.find((x) => x.id === c.media_id), doc.sample_rate)));
    exporting = { title: "Merging clips", progress: 0 };
    let off: (() => void) | null = null;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (exporting) exporting = { ...exporting, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
      });
      const r = await exportMerge(folder, `${m.clips[0]!.name} Merged`, { range: [start, end], clips: m.clips.map((c) => c.id), track: m.trackId });
      if (r.cancelled) {
        showNotice("Merge cancelled. Nothing changed.");
        return;
      }
      const placed = await placeOps([r.path], m.trackId, start);
      if (!placed) {
        showNotice("The merged file could not be read back.");
        return;
      }
      const ops: Op[] = [{ op: "remove_clips", ids: m.clips.map((c) => c.id) }, ...placed.ops];
      await session.edit(`Merge ${m.clips.length} Clips`, { op: "batch", ops }, sessionHistory);
      editor.selectClips(
        placed.clips.map((c) => c.id),
        m.trackId,
      );
      const clipped = r.peak > 1 ? " The merged audio goes above 0 dBFS; it is saved as float, so nothing is lost, but turn the clip down before export." : "";
      showNotice(`Merged ${m.clips.length} clips into ${r.path.split(/[\\/]/).pop()}.${clipped}`);
    } catch (e) {
      showError(e);
    } finally {
      off?.();
      exporting = null;
    }
  }

  /**
   * File > Open. Sessions open as usual. Audio files go into the Files
   * panel; one file also opens in the Waveform editor. A multitrack is never
   * built from them here: that happens when files are dropped on the Editor.
   */
  async function openAny(): Promise<void> {
    await openPaths(await filePickOpen());
  }

  /** Opens picked or dropped files: a session (ours or .sesx), plus any audio files. */
  async function openPaths(picked: string[]): Promise<void> {
    if (picked.length === 0) return;
    // Projects from other editors (.ptx, .rpp, .aup3, .aup4, .otio, .fcpxml, .dawproject, .aaf) open like a .sesx: one at a time.
    const others = picked.filter((p) => isProjectFile(p) && !/\.sesx?$/i.test(p));
    const plan = planOpen(picked.filter((p) => !others.includes(p)));
    if (others.length > 0) {
      if (plan.session || plan.sesx) plan.skipped.push(...others);
      else {
        plan.skipped.push(...others.slice(1));
        if (!(await files.open(others[0]))) return;
      }
    }
    if (plan.session && !(await files.open(plan.session))) return;
    if (plan.sesx && !(await files.importSesx(plan.sesx))) return;
    for (const p of plan.video) {
      if (await openVideo(p)) continue;
      // No picture (an audio-only .mp4, or a system that can't show one): the old behavior.
      if (isAudioFile(p)) plan.audio.push(p);
      else if (isConvertFile(p)) {
        // AVI and WMV: Windows decodes the sound into a WAV copy, and that is what opens.
        try {
          plan.audio.push(await cacheConvertVideo(p));
        } catch (e) {
          showNotice(`Could not read the sound of ${p.split(/[\\/]/).pop()}: ${typeof e === "string" ? e : (e as Error)?.message ?? e}`);
        }
      } else plan.skipped.push(p);
    }
    // Files the extension did not place: the header says whether they are something we can open.
    if (plan.skipped.length > 0) {
      const kinds = await sniffFiles(plan.skipped).catch(() => [] as (string | null)[]);
      const left: string[] = [];
      for (const [i, p] of plan.skipped.entries()) {
        if (kinds[i] === "audio") plan.audio.push(p);
        else if (kinds[i] === "convert") {
          try {
            plan.audio.push(await cacheConvertVideo(p));
          } catch (e) {
            showNotice(`Could not read the sound of ${p.split(/[\\/]/).pop()}: ${typeof e === "string" ? e : ((e as Error)?.message ?? e)}`);
          }
        } else left.push(p);
      }
      plan.skipped.splice(0, plan.skipped.length, ...left);
    }
    if (plan.audio.length > 0) await openAudio(plan.audio);
    if (plan.skipped.length > 0) {
      const names = plan.skipped.map((p) => p.split(/[\\/]/).pop()).join(", ");
      showNotice(`Not opened: ${names}. Pick one session at a time, plus any audio files.`);
    }
  }

  /**
   * Opens a video as the session's reference: the Video panel shows, and its sound goes
   * onto the first track when the session has no audio yet. False when the file has no
   * picture or this system can't show one, so the caller can treat it as audio.
   */
  async function openVideo(path: string): Promise<boolean> {
    const doc = session.current;
    if (!doc) return false;
    let hasAudio = false;
    try {
      await videoSupport();
    } catch (e) {
      // macOS and Linux cannot show the picture yet: say so, and let the caller open the sound.
      showNotice(e instanceof Error ? e.message : String(e));
      return false;
    }
    try {
      hasAudio = (await videoProbe(path)).has_audio;
    } catch {
      return false;
    }
    if (!hasAudio) {
      // The system's video reader sometimes says no sound for a file that has some. The audio reader decides.
      try {
        hasAudio = (await mediaAudioStreams(path)).length > 0;
      } catch {
        hasAudio = false;
      }
    }
    await session.edit("Open Video", { op: "set_video", video: { path, offset: 0 } }, sessionHistory);
    if (!openPanels.has("video")) dock.toggle("video");
    // The video is listed in the Files panel too, like one dragged in (File > Open Recent used to skip this).
    try {
      await mediaPool.importPaths([path], sessionHistory);
    } catch (e) {
      console.warn("video not listed in Files", e);
    }
    if (!hasAudio) {
      showNotice("This video has no sound, so only the picture was added. Import an audio file to put sound under it.");
      return true;
    }
    if (doc.tracks.every((t) => t.clips.length === 0)) {
      try {
        await placeFiles([path], doc.tracks[0]?.id ?? null, 0);
        await actions.run("view.zoom-session");
      } catch (e) {
        showNotice("The picture is open, but its sound could not be read.");
        console.error(e);
      }
    } else {
      showNotice("Video opened. Its sound was not added because this session already has audio; use Import Files to add it.");
    }
    return true;
  }

  /**
   * Makes a video the session's picture and shows the Video panel, without touching the
   * audio. False (quietly) when the file has no picture or this system cannot show one.
   */
  async function attachVideo(path: string): Promise<boolean> {
    if (!session.current) return false;
    try {
      await videoSupport();
      await videoProbe(path);
    } catch {
      return false;
    }
    try {
      if (session.current?.video?.path !== path) {
        await session.edit("Open Video", { op: "set_video", video: { path, offset: 0 } }, sessionHistory);
      }
      if (!openPanels.has("video")) dock.toggle("video");
    } catch (e) {
      showError(e);
      return false;
    }
    return true;
  }

  async function openAudio(paths: string[]): Promise<void> {
    // One audio file opens as itself in the Waveform editor. With two or more, the first opens there and the rest wait in the Files panel.
    if (paths.length === 1) {
      const imported = await mediaPool.importPaths(paths, sessionHistory);
      mediaPool.setSelection(imported.ids);
      await openInWaveform(paths[0]!);
      files.noteRecent(paths[0]!);
      return;
    }
    // Two or more files opened this way (File > Open, the file manager): the first opens in the Waveform
    // editor. A multitrack is made when files are dropped onto the Editor together, or when they are
    // dragged from the Files panel onto tracks.
    // The first one opens in the Waveform editor, and all of them are in the Files panel.
    const imported = await mediaPool.importPaths(paths, sessionHistory);
    mediaPool.setSelection(imported.ids);
    await openInWaveform(paths[0]!);
    for (const p of paths) files.noteRecent(p);
    showNotice(`Opened ${paths[0]!.split(/[\\/]/).pop()} and added ${paths.length - 1} more to the Files panel. Drag them onto the Editor together to build a multitrack.`);
  }

  let addTracksOpen = $state(false);
  /** Clip > Mask to Frequency Range: the clip being masked, and whether its copy is rendering. */
  let maskClipId = $state<string | null>(null);
  let maskBusy = $state(false);
  async function applyMask(clipId: string, box: MaskBoxDoc) {
    maskBusy = true;
    try {
      await clipMaskPrepare(clipId, [box]);
      await editClips("Mask Clip", [{ id: clipId, spectral_mask: { boxes: [box] } }]);
      maskClipId = null;
    } catch (e) {
      showError(e);
    } finally {
      maskBusy = false;
    }
  }
  async function addTracks(v: AddTracksValues) {
    addTracksOpen = false;
    const doc = session.current;
    if (!doc) return;
    if (v.bus) {
      const buses = doc.buses ?? [];
      const names = newTrackNames([...doc.tracks, ...buses].map((t) => t.name), v.count, v.base);
      const ids = names.map(() => uuid());
      const ops: Op[] = names.map((name, k) => ({ op: "add_bus", id: ids[k]!, name, stereo: true, index: buses.length + k }));
      await session.edit(v.count === 1 ? "Add Bus Track" : `Add ${v.count} Bus Tracks`, { op: "batch", ops }, sessionHistory);
      editor.selectTrack(ids[0]!);
      return;
    }
    const sel = editor.current().selectedTrack;
    const i = doc.tracks.findIndex((t) => t.id === sel);
    const start = i >= 0 ? i + 1 : doc.tracks.length;
    const names = newTrackNames(doc.tracks.map((t) => t.name), v.count, v.base);
    const ids = names.map(() => uuid());
    const ops: Op[] = names.map((name, k) => ({ op: "add_track", id: ids[k]!, name, stereo: v.stereo, index: start + k, ...(v.midi ? { midi: true } : {}) }));
    const what = v.midi ? "MIDI Track" : "Track";
    await session.edit(v.count === 1 ? `Add ${what}` : `Add ${v.count} ${what}s`, { op: "batch", ops }, sessionHistory);
    editor.selectTrack(ids[0]!);
  }

  /** Multitrack > Add > Guest Track: a mono track named Guest with the Remote Guest profile on, ready for a guest's recording. */
  async function addGuestTrack() {
    const doc = session.current;
    const p = profileById("remote-guest");
    if (!doc || !p) return;
    const sel = editor.current().selectedTrack;
    const i = doc.tracks.findIndex((t) => t.id === sel);
    const [name] = newTrackNames(doc.tracks.map((t) => t.name), 1, "Guest");
    const id = uuid();
    const add: Op = { op: "add_track", id, name: name ?? "Guest", stereo: false, index: i >= 0 ? i + 1 : doc.tracks.length };
    await session.edit("Add Guest Track", { op: "batch", ops: [add, profileOp({ id } as TrackDoc, p, uuid)] }, sessionHistory);
    editor.selectTrack(id);
  }

  function addTrack(stereo: boolean) {
    const doc = session.current;
    if (!doc) return;
    const sel = editor.current().selectedTrack;
    const i = doc.tracks.findIndex((t) => t.id === sel);
    const id = uuid();
    const index = i >= 0 ? i + 1 : doc.tracks.length;
    return session
      .edit(stereo ? "Add Stereo Track" : "Add Mono Track", { op: "add_track", id, name: nextTrackName(doc.tracks), stereo, index }, sessionHistory)
      .then(() => editor.selectTrack(id));
  }

  /** Multitrack > Add > MIDI Track: after the selected track, ready for an instrument. */
  async function addMidiTrack() {
    const doc = session.current;
    if (!doc) return;
    const sel = editor.current().selectedTrack;
    const i = doc.tracks.findIndex((t) => t.id === sel);
    const id = uuid();
    const [name] = newTrackNames(
      doc.tracks.map((t) => t.name),
      1,
      "MIDI",
    );
    await session.edit("Add MIDI Track", { op: "add_track", id, name: name!, stereo: true, index: i >= 0 ? i + 1 : doc.tracks.length, midi: true }, sessionHistory);
    editor.selectTrack(id);
    showNotice("Added a MIDI track. Pick its instrument in the track header, then double-click the lane to make a clip.");
  }

  /** File > Import > MIDI File: each track of the file becomes a new MIDI track with one clip. */
  async function importMidiFile() {
    const doc = session.current;
    if (!doc) return;
    try {
      const path = await midiPickOpen();
      if (!path) return;
      const file = await midiRead(path);
      const ops = midiImportOps(file, doc, uuid, (n) => newTrackNames(doc.tracks.map((t) => t.name), n, "MIDI"));
      if (ops.length === 0) {
        showNotice("That MIDI file has no notes, so nothing was added.");
        return;
      }
      await session.edit("Import MIDI File", ops.length === 1 ? ops[0]! : { op: "batch", ops }, sessionHistory);
      const added = ops.length / 2;
      const tempo = file.tempos[0]?.[1];
      showNotice(
        `Added ${added} MIDI ${added === 1 ? "track" : "tracks"} from ${path.split(/[\\/]/).pop()}. Pick an instrument for each in its track header.` +
          (tempo !== undefined && Math.abs(tempo - tempoOf(doc).bpm) > 0.01 ? ` The file's tempo is ${Math.round(tempo * 100) / 100} BPM; the session keeps its own.` : ""),
      );
    } catch (e) {
      showError(e);
    }
  }

  /** File > Export > MIDI File: the session's MIDI tracks with their notes and the tempo. */
  async function exportMidiFile() {
    const doc = session.current;
    if (!doc) return;
    try {
      const data = toMidiFile(doc);
      if (data.tracks.length === 0) {
        showNotice("There are no MIDI notes to export.");
        return;
      }
      const path = await midiPickSave(doc.name || "Session");
      if (!path) return;
      await midiWrite(path, data);
      showNotice(`Exported ${path.split(/[\\/]/).pop()}: ${data.tracks.length} ${data.tracks.length === 1 ? "track" : "tracks"}.`);
    } catch (e) {
      showError(e);
    }
  }

  /** Multitrack > Add > Bus Track: a bus at the end of the Mixer, shown there. */
  async function addBus(stereo = true) {
    const doc = session.current;
    if (!doc) return;
    const buses = doc.buses ?? [];
    const taken = new Set(buses.map((b) => b.name));
    let n = buses.length + 1;
    while (taken.has(`Bus ${n}`)) n++;
    const id = uuid();
    await session.edit(stereo ? "Add Bus Track" : "Add Mono Bus Track", { op: "add_bus", id, name: `Bus ${n}`, stereo, index: buses.length }, sessionHistory);
    editor.selectTrack(id);
    showNotice(`Added Bus ${n}. Route a track to it with the track's output or a send (the track header, made taller, the right-click menu, or the Mixer).`);
  }

  /** Effects > Plug-in Manager. */
  let pluginManagerOpen = $state(false);

  /** Brings what is set in plug-in windows into the session (see plugin-sync.ts). */
  const pluginSync = new PluginSync({
    doc: () => session.current,
    events: () => pluginEvents(),
    state: (id) => pluginState(id),
    commit: async (ops) => {
      await session.edit("Plug-in Settings", ops.length === 1 ? ops[0]! : { op: "batch", ops }, sessionHistory);
    },
    // The Waveform editor's file has its own chain, so its plug-ins are kept in step too.
    more: () => [
      {
        doc: wave.current,
        commit: async (ops) => {
          await wave.edit("Plug-in Settings", ops.length === 1 ? ops[0]! : { op: "batch", ops }, waveHistory);
        },
      },
    ],
    openWindows: () => pluginWindowsOpen(),
    onWindowClosed: (id) => pluginWindowClosed(id),
    playing: () => transport.current.playing || waveTransport.current.playing,
    onStopped: (slot, why) => {
      markStopped(slot.id, why);
      showNotice(`A plug-in stopped: ${why} Restart it from its effect window.`);
    },
    onLatency: () => {
      // The plug-in's delay changed: start again where it is, so every track lines up.
      if (transport.current.playing) void transport.play(transport.current.position).catch(showError);
      if (waveTransport.current.playing) void waveTransport.play(waveTransport.current.position).catch(showError);
    },
  });

  /** A mixdown with every plug-in's latest settings saved in the session first. */
  async function exportMix(path: string, req: Parameters<typeof exportMixdown>[1]) {
    await pluginSync.captureAll().catch(showError);
    return exportMixdown(path, { ...req, ...(realtimeMix() ? { realtime: true } : {}) });
  }
  /** Settings > Effects: sessions with VST3 plug-ins mix down at playback speed. */
  function realtimeMix(): boolean {
    const doc = session.current;
    return settings.current.realtimePlugins && !!doc && pluginSlots(doc).length > 0;
  }

  /** Gives every `id` field inside a copied object a new value. */
  function freshIds<T>(value: T): T {
    if (Array.isArray(value)) return value.map(freshIds) as T;
    if (value && typeof value === "object") {
      const out: Record<string, unknown> = {};
      for (const [k, v] of Object.entries(value)) out[k] = k === "id" ? uuid() : freshIds(v);
      return out as T;
    }
    return value;
  }

  const KEY_VIS_PRESETS = "multitrack.visibility.presets";

  /** Track Visibility: set which tracks the Editor and Mixer list, as one undoable step. */
  function visibilityActions() {
    const tracks = () => session.current?.tracks ?? [];
    const apply = async (label: string, keep: (t: TrackDoc) => boolean) => {
      const changes = showOnly(tracks(), keep);
      if (!changes.length) return;
      await session.edit(label, { op: "batch", ops: changes.map((c) => ({ op: "set_track" as const, id: c.id, changes: { hidden: c.hidden } })) }, sessionHistory);
    };
    const spans = (t: TrackDoc) => {
      const d = session.current;
      return t.clips.map((c) => ({ start: c.start, length: clipLength(c, d?.media.find((m) => m.id === c.media_id), d?.sample_rate ?? 48000) }));
    };
    const mk = (id: string, label: string, keep: (t: TrackDoc) => boolean, enabled: () => boolean = () => tracks().length > 0, reason = "No tracks.") =>
      actions.register({ id, run: () => apply(label, keep), enabled, reason: () => reason });
    return [
      actions.register({
        id: "multitrack.vis.hide-selected",
        run: async () => {
          const t = selectedTrack();
          if (t) await apply("Hide Track", (x) => x.id !== t.id && !x.hidden);
        },
        enabled: () => selectedTrack() !== null,
        reason: () => "Select a track first.",
      }),
      mk("multitrack.vis.show-all", "Show All Tracks", () => true, () => tracks().some((t) => t.hidden), "No tracks are hidden."),
      mk("multitrack.vis.only-audio", "Show Only Audio Tracks", () => true, () => tracks().some((t) => t.hidden), "Bus tracks always show below the audio tracks."),
      mk("multitrack.vis.only-bus", "Show Only Bus Tracks", () => false, () => (session.current?.buses ?? []).length > 0 && tracks().some((t) => !t.hidden), "Add a bus track first, or the audio tracks are already hidden."),
      mk("multitrack.vis.only-clips", "Show Only Tracks with Clips", (t) => t.clips.length > 0),
      mk("multitrack.vis.only-selection", "Show Only Tracks with Clips in Selection", (t) => {
        const s = timeSel();
        return !!s && hasClipIn(spans(t), s.start, s.end);
      }, () => tracks().length > 0 && timeSel() !== null, "Make a time selection first."),
      mk("multitrack.vis.only-playhead", "Show Only Tracks with Clips at Playhead", (t) => {
        const p = session.current?.view.playhead ?? 0;
        return hasClipIn(spans(t), p, p);
      }),
      actions.register({
        id: "multitrack.vis.save",
        run: async () => {
          const name = (await promptText("Save Visibility Preset", "Name for the tracks showing now", ""))?.trim();
          if (!name) return;
          prefs.set(KEY_VIS_PRESETS, withPreset(sanitizePresets(prefs.raw(KEY_VIS_PRESETS)), { name, hidden: hiddenNames(tracks()) }));
          actions.invalidate();
          showNotice(`Saved the preset "${name}".`);
        },
        enabled: () => tracks().length > 0,
        reason: () => "No tracks.",
      }),
      actions.register({
        id: "multitrack.vis.load",
        run: async () => {
          const saved = sanitizePresets(prefs.raw(KEY_VIS_PRESETS));
          const pick = await ask("Load Visibility Preset", "Show the tracks saved in a preset. Tracks are matched by name.", [
            ...saved.map((p, i) => ({ label: p.name, value: String(i) })),
            { label: "Cancel", value: "cancel" },
          ]);
          const p = saved[Number(pick)];
          if (p) await apply(`Visibility Preset ${p.name}`, keepByPreset(p.hidden));
        },
        enabled: () => tracks().length > 0 && sanitizePresets(prefs.raw(KEY_VIS_PRESETS)).length > 0,
        reason: () => (tracks().length === 0 ? "No tracks." : "Save a preset first."),
      }),
    ];
  }

  const selectedTrack = () => session.current?.tracks.find((t) => t.id === editor.current().selectedTrack) ?? null;
  /** What Delete Track removes: the picked track or bus, else the track holding the picked clips. */
  function trackToDelete(): { kind: "track" | "bus"; id: string } | null {
    const doc = session.current;
    if (!doc) return null;
    const ed = editor.current();
    if (ed.selectedTrack) {
      if (doc.tracks.some((t) => t.id === ed.selectedTrack)) return { kind: "track", id: ed.selectedTrack };
      if ((doc.buses ?? []).some((b) => b.id === ed.selectedTrack)) return { kind: "bus", id: ed.selectedTrack };
    }
    const clip = [...ed.selectedClips][0];
    const t = clip ? doc.tracks.find((x) => x.clips.some((c) => c.id === clip) || (x.midi_clips ?? []).some((c) => c.id === clip)) : undefined;
    return t ? { kind: "track", id: t.id } : null;
  }

  function usedMedia(): Set<string> {
    const used = new Set<string>();
    for (const t of session.current?.tracks ?? []) for (const c of t.clips) used.add(c.media_id);
    return used;
  }

  // Questions that need an answer before work continues.
  let promptReq = $state<{ title: string; label: string; value: string; resolve: (v: string | null) => void } | null>(null);
  function promptText(title: string, label: string, value: string): Promise<string | null> {
    return new Promise((resolve) => {
      promptReq = { title, label, value, resolve };
    });
  }

  // Clip commands. They act on the selected clips; split and trim also
  // need the playhead inside the clip.
  const selectedClipDocs = () => {
    const doc = session.current;
    return doc ? findClips(doc, editor.current().selectedClips).map((l) => l.clip) : [];
  };
  const playheadNow = () => (transport.current.playing ? transport.current.position : (session.current?.view.playhead ?? 0));

  /** Track height a new track starts with; Zoom Reset (All Axes) puts every open track back to it. */
  const DEFAULT_TRACK_HEIGHT = 124;

  /** Vertical zoom: resize every open track, kept inside what the Editor allows. One undoable step. */
  async function resizeAllTracks(next: (height: number) => number) {
    const doc = session.current;
    if (!doc) return;
    const ops = doc.tracks.flatMap((t) => {
      if (t.collapsed) return [];
      const h = Math.max(MIN_TRACK_H, Math.min(600, Math.round(next(t.height))));
      return h === t.height ? [] : [{ op: "set_track" as const, id: t.id, changes: { height: h } }];
    });
    if (ops.length > 0) await session.edit("Track Height", { op: "batch", ops }, sessionHistory);
  }

  /** Selected clips that can move. */
  const nudgeable = () => {
    const doc = session.current;
    return doc ? findClips(doc, editor.current().selectedClips).filter((f) => !f.clip.locked) : [];
  };

  /** Nudge: moves the selected clips one screen pixel at the current zoom, never before time zero. */
  async function nudgeClips(dir: -1 | 1, times = 1) {
    const doc = session.current;
    if (!doc) return;
    const step = Math.max(1, Math.round(doc.view.samples_per_pixel)) * times;
    const changes = nudgeable()
      .map((f) => ({ id: f.clip.id, start: Math.max(0, f.clip.start + dir * step) }))
      .filter((c, i) => c.start !== nudgeable()[i]!.clip.start);
    await editClips(`${dir < 0 ? "Nudge Left" : "Nudge Right"}${times > 1 ? ` ${times} Steps` : ""}`, changes);
  }

  /** Selected clips (not locked) whose file has two or more channels. */
  const splittableClips = () => {
    const doc = session.current;
    return doc ? splittable(doc, findClips(doc, editor.current().selectedClips).filter((f) => !f.clip.locked)) : [];
  };

  /** Split Channels to Tracks: one track per channel under the clip's track, as one undoable step. */
  async function splitChannels() {
    const doc = session.current;
    if (!doc) return;
    const op = splitChannelsOp(doc, findClips(doc, editor.current().selectedClips).filter((f) => !f.clip.locked), uuid);
    if (!op) {
      showNotice("Select a clip from a file with two or more channels.");
      return;
    }
    await session.edit("Split Channels to Tracks", op, sessionHistory);
    showNotice("Split into one track per channel. The original clip is muted. The LFE track starts muted, as the default fold-down leaves it out.");
  }

  /** Selected clips that Split into Frequency Bands can use. */
  const bandClips = () => {
    const doc = session.current;
    return doc ? bandSplittable(findClips(doc, editor.current().selectedClips)) : [];
  };

  /** Split into Frequency Bands: a track per band under the clip's track, as one undoable step. */
  async function splitBands() {
    const doc = session.current;
    if (!doc) return;
    const found = bandClips();
    if (found.length === 0) {
      showNotice("Select a clip that is not locked or reversed.");
      return;
    }
    const text = await promptText("Split into Frequency Bands", "Crossover frequencies in Hz: one for two bands, or two for three (such as 200, 2000)", "200, 2000");
    if (text === null) return;
    const edges = parseEdges(text);
    const bad = edges ? checkEdges(edges) : "Type one or two frequencies in Hz, such as 200, 2000.";
    if (!edges || bad) {
      showNotice(bad ?? "Type one or two frequencies in Hz.");
      return;
    }
    const op = bandSplitOp(doc, found, edges, uuid);
    if (!op) return;
    await session.edit("Split into Frequency Bands", op, sessionHistory);
    showNotice("Split into one track per band, each with Precision Filters. The original clip is muted. The bands add back to the original level.");
  }

  /** The time selection that Capture Noise Print learns from. */
  const noiseSelection = () => {
    const v = inWave() ? wave.current?.view.selection : session.current?.view.selection;
    return v && v.end > v.start ? v : null;
  };

  /**
   * Capture Noise Print: learns the noise in the time selection and puts
   * it on a Noise Print Reducer in the Voice Chain of the selected clip or
   * track (updating the one already there). One undoable step.
   */
  async function captureNoisePrint() {
    const sel = noiseSelection();
    const at = fxTarget();
    if (!sel || !at) {
      showNotice("Select a stretch of only the noise (a pause or the room before anyone speaks), then choose Capture Noise Print.");
      return;
    }
    const source: LearnSource = at.wave || at.target.kind === "master" || at.target.kind === "bus"
      ? { kind: "wave", start: sel.start, end: sel.end }
      : { kind: at.target.kind, id: at.target.id, start: sel.start, end: sel.end };
    try {
      const learned = await learnNoisePrint(source);
      fxCatalog ??= await effectsCatalog();
      const info = fxCatalog.find((e) => e.id === "altaudio.noise_print");
      if (!info) return;
      const chain = chainOf(at.chain);
      const existing = chain.slots.find((x) => x.effect === info.id);
      let next: EffectChainDoc | null;
      let slotId: string;
      if (existing) {
        slotId = existing.id;
        next = { ...chain, slots: chain.slots.map((x) => (x.id === existing.id ? { ...x, params: { ...x.params, ...learned.params }, preset: null } : x)) };
      } else {
        const slot = newSlot(info, uuid());
        slotId = slot.id;
        next = addSlot(chain, { ...slot, params: { ...slot.params, ...learned.params } });
        if (!next) {
          showNotice("That Voice Chain is full: it holds 16 effects.");
          return;
        }
      }
      const op = { op: "set_effects", target: at.target, chain: next } as const;
      if (at.wave) await wave.apply(op);
      else await session.edit("Capture Noise Print", op, sessionHistory);
      if (settings.current.openChainOnAdd) dock.show("voice-chain");
      effectWindowRequest.set(slotId);
      showNotice(`Learned the noise from ${learned.seconds.toFixed(2)} s and set it on ${at.name}.`);
    } catch (e) {
      showError(e);
    }
  }

  /** Hide All Effect Windows: the floating settings window, and any plug-in's own window. */
  function hideAllEffectWindows() {
    hideEffectWindows.update((n) => n + 1);
    const docs = [session.current, wave.current].filter((d): d is SessionDoc => !!d);
    const slots = docs
      .flatMap((d) => [d.master?.effects, ...(d.buses ?? []).map((b) => b.effects), ...d.tracks.flatMap((t) => [t.effects, ...t.clips.map((c) => c.effects)])])
      .flatMap((c) => c?.slots ?? []);
    for (const s of slots) if (!s.effect.startsWith("altaudio.")) void pluginCloseWindow(s.id).catch(() => {});
  }

  async function editClips(label: string, changes: ClipChange[]) {
    if (changes.length > 0) await session.edit(label, { op: "set_clips", changes }, sessionHistory);
  }

  async function split(all: boolean) {
    const doc = session.current;
    if (!doc) return;
    const at = playheadNow();
    const ids = all ? clipsAt(doc, at, new Set()) : clipsAt(doc, at, editor.current().selectedClips);
    const op = splitClips(doc, ids, at, uuid);
    if (!op) {
      showNotice("Move the playhead inside a clip to split it.");
      return;
    }
    await session.edit(ids.length > 1 ? "Split Clips" : "Split Clip", op, sessionHistory);
  }

  async function trimTo(edge: "start" | "end") {
    const doc = session.current;
    if (!doc) return;
    const at = playheadNow();
    const ids = clipsAt(doc, at, editor.current().selectedClips).filter((id) => editor.current().selectedClips.has(id));
    const changes = trimToPlayhead(doc, ids, at, edge);
    if (changes.length === 0) showNotice("Select a clip and put the playhead inside it.");
    await editClips(edge === "start" ? "Trim Start" : "Trim End", changes);
  }

  async function toggleFade(which: "in" | "out") {
    const doc = session.current;
    if (!doc) return;
    const clips = selectedClipDocs();
    const on = clips.every((c) => (which === "in" ? c.fade_in : c.fade_out).length > 0);
    const second = doc.sample_rate;
    const changes = clips
      .map((c) => fadeClip(doc, c, which, on ? 0 : second))
      .filter((c): c is ClipChange => c !== null);
    await editClips(on ? `Remove Fade ${which === "in" ? "In" : "Out"}` : `Fade ${which === "in" ? "In" : "Out"}`, changes);
  }

  async function clipGain() {
    const clips = selectedClipDocs();
    if (clips.length === 0) return;
    const v = await promptText("Clip Gain", "Gain in dB (-96 to +24)", clips[0]!.gain_db.toFixed(1));
    if (v === null) return;
    const db = Number(v.replace(",", "."));
    if (!Number.isFinite(db)) {
      showNotice("Clip gain must be a number of dB, like -3 or 2.5.");
      return;
    }
    const g = Math.max(-96, Math.min(24, db));
    await editClips("Clip Gain", clips.map((c) => ({ id: c.id, gain_db: g })));
  }

  // Clipboard for clips. Lives for the app session; not the system clipboard.
  let clipBoard: ClipBoard | null = null;
  // Five clipboards. Edit > Set Current Clipboard picks which one Copy, Cut and Paste use, so a
  // few pieces can be kept at once. The live values above are the current slot; the others wait here.
  const BOARDS = 5;
  let boardNow = 0;
  const clipSlots: (ClipBoard | null)[] = Array.from({ length: BOARDS }, () => null);
  const waveSlots: (WaveBoard | null)[] = Array.from({ length: BOARDS }, () => null);
  function setBoard(n: number) {
    if (n === boardNow) return;
    clipSlots[boardNow] = clipBoard;
    waveSlots[boardNow] = waveBoard;
    boardNow = n;
    clipBoard = clipSlots[n] ?? null;
    waveBoard = waveSlots[n] ?? null;
    actions.invalidate();
  }
  const inEditor = () => currentArea() === "multitrack";
  const timeSel = () => session.current?.view.selection ?? null;

  /** Runs an edit that may hit a locked clip, showing why instead of failing silently. */
  async function guarded(label: string, build: () => Op | null, empty: string) {
    let op: Op | null;
    try {
      op = build();
    } catch (e) {
      if (e instanceof LockedError) {
        showNotice(e.message);
        return;
      }
      throw e;
    }
    if (!op) {
      showNotice(empty);
      return;
    }
    await session.edit(label, op, sessionHistory);
  }

  /**
   * Closes the empty space at `at` on a track: the later clips move left. With Sync Lock on, the
   * synced tracks move too, and only the space they all leave empty is removed.
   */
  async function closeGapAt(trackId: string, at: number): Promise<void> {
    const doc = session.current;
    if (!doc) return;
    const g = gapToClose(doc, trackId, at);
    if (g === null) {
      showNotice("Click or put the playhead in an empty space between two clips on the track.");
      return;
    }
    if (g === "blocked") {
      showNotice("A synced track has audio or MIDI in that space, so closing it would cut or misalign that track. Turn Sync Lock off (track right-click menu) to close the gap on one track.");
      return;
    }
    await guarded("Close Gap", () => rippleDeleteRange(doc, g.tracks, g.start, g.end, uuid), "Nothing to close.");
    editor.selectGap(null);
  }

  function copySelected(): boolean {
    const doc = session.current;
    if (!doc) return false;
    clipBoard = copyClips(doc, editor.current().selectedClips);
    actions.invalidate();
    return clipBoard !== null;
  }

  async function pasteAtPlayhead() {
    const doc = session.current;
    if (!doc || !clipBoard) return;
    const sel = editor.current().selectedTrack;
    const row = Math.max(0, doc.tracks.findIndex((t) => t.id === sel));
    const r = pasteClips(doc, clipBoard, playheadNow(), row, uuid);
    if (!r) {
      showNotice("The copied clips' files are no longer in this session.");
      return;
    }
    await session.edit(r.ids.length === 1 ? "Paste Clip" : `Paste ${r.ids.length} Clips`, r.op, sessionHistory);
    editor.selectClips(r.ids);
  }

  // Mixdown. One export at a time, with a progress dialog.
  let exporting = $state<{ title: string; progress: number; floating?: boolean } | null>(null);

  type ScopeSource = "all" | "selection" | "clips";
  // Bounce to New Track also offers a whole track and selected clips inside the time selection.
  type MixSource = ScopeSource | "track" | "clips-in-selection";
  type MixTarget = "file" | "files-panel" | "track";

  function mixRange(source: MixSource): { range?: [number, number]; clips?: string[]; start: number } | null {
    const doc = session.current;
    if (!doc) return null;
    if (source === "selection") {
      const r = timeSel();
      return r ? { range: [r.start, r.end], start: r.start } : null;
    }
    if (source === "track") {
      const t = doc.tracks.find((x) => x.id === editor.current().selectedTrack);
      const own = t ? t.clips : [];
      if (own.length === 0) return null;
      const spans = own.map((c): [number, number] => [c.start, c.start + clipLength(c, doc.media.find((m) => m.id === c.media_id), doc.sample_rate)]);
      const start = Math.min(...spans.map((x) => x[0]));
      return { range: [start, Math.max(...spans.map((x) => x[1]))], clips: own.map((c) => c.id), start };
    }
    if (source === "clips-in-selection") {
      const r = timeSel();
      if (!r) return null;
      const found = findClips(doc, editor.current().selectedClips);
      const inside = found.filter((f) => {
        const end = f.clip.start + clipLength(f.clip, doc.media.find((m) => m.id === f.clip.media_id), doc.sample_rate);
        return f.clip.start < r.end && end > r.start;
      });
      if (inside.length === 0) return null;
      return { range: [r.start, r.end], clips: inside.map((f) => f.clip.id), start: r.start };
    }
    if (source === "clips") {
      const chosen = editor.current().selectedClips;
      const found = findClips(doc, chosen);
      const midi = findMidiClips(doc, chosen);
      if (found.length === 0 && midi.length === 0) return null;
      // MIDI clips sit in beats; their span in session samples follows the tempo map.
      const spans: [number, number][] = [
        ...found.map((f): [number, number] => [f.clip.start, f.clip.start + clipLength(f.clip, doc.media.find((m) => m.id === f.clip.media_id), doc.sample_rate)]),
        ...midi.map((c) => midiSpan(doc, c)),
      ];
      const start = Math.min(...spans.map((x) => x[0]));
      const end = Math.max(...spans.map((x) => x[1]));
      return { range: [start, end], clips: [...found.map((f) => f.clip.id), ...midi.map((c) => c.id)], start };
    }
    return { start: 0 };
  }

  const KEY_EXPORT = "export.mixdown";
  let exportReq = $state<{ initial: ExportSettings; scopes: ExportScopeInfo[]; source: { sampleRate: number; channels: number; bitDepth: number } } | null>(null);

  function sessionFolder(): string | null {
    const sp = session.path;
    return sp ? sp.slice(0, Math.max(sp.lastIndexOf("/"), sp.lastIndexOf("\\"))) || null : null;
  }

  // Effects > Generate, and Insert Silence.
  const KEY_GENERATE = "generate.last";
  let generateMode = $state<GenerateMode | null>(null);
  const generateDefaults = (): GenerateValues => {
    const saved = prefs.raw(KEY_GENERATE) as Partial<GenerateValues> | null;
    return {
      seconds: typeof saved?.seconds === "number" ? saved.seconds : 5,
      frequency: typeof saved?.frequency === "number" ? saved.frequency : 1000,
      levelDb: typeof saved?.levelDb === "number" ? saved.levelDb : -18,
      noise: saved?.noise === "white" ? "white" : "pink",
      channels: saved?.channels === 1 ? 1 : 2,
      allTracks: saved?.allTracks !== false,
      overwrite: false,
    };
  };
  const selectedTrackDoc = () => session.current?.tracks.find((t) => t.id === editor.current().selectedTrack) ?? null;

  async function applyGenerate(mode: GenerateMode, v: GenerateValues) {
    generateMode = null;
    prefs.set(KEY_GENERATE, v);
    const doc = session.current;
    if (!doc) return;
    const at = playheadNow();
    const len = Math.round(v.seconds * doc.sample_rate);
    if (mode === "silence") {
      const tracks = v.allTracks ? doc.tracks.map((t) => t.id) : [editor.current().selectedTrack ?? ""];
      const sel = timeSel();
      if (v.overwrite && sel) {
        await guarded("Silence Time Selection", () => clearRange(doc, tracks, sel.start, sel.end, uuid), "There is no audio in the time selection.");
        return;
      }
      await guarded("Insert Silence", () => insertTime(doc, tracks, at, len, uuid), "Nothing to move.");
      return;
    }
    const folder = await folderBesideSession("Generated", "Generated audio is saved beside the session.");
    if (!folder) return;
    const sep = folder.includes("\\") ? "\\" : "/";
    const what = mode === "tone" ? `Tone ${Math.round(v.frequency)} Hz` : `${v.noise === "pink" ? "Pink" : "White"} noise`;
    const stamp = new Date().toISOString().replace(/[-:]/g, "").replace("T", "-").slice(0, 15);
    const path = `${folder}${sep}${what} ${stamp}.wav`;
    await generateAudio(path, {
      kind: mode === "tone" ? "tone" : v.noise,
      seconds: v.seconds,
      frequency: v.frequency,
      levelDb: v.levelDb,
      sampleRate: doc.sample_rate,
      channels: v.channels,
    });
    await placeFiles([path], editor.current().selectedTrack, at);
  }

  // Clip > Time Stretch.
  // Clip > Fit Music to Length.
  let fitFor = $state<string | null>(null);
  // A plain function, read fresh each time: the cached version kept answering "no clip" and the dialog never opened.
  const fitClip = (id: string | null = fitFor) => clipById(session.current, id);
  function planFit(seconds: number, id: string | null = fitFor): Promise<FitPlan[]> {
    const doc = session.current;
    const f = fitClip(id);
    const m = f ? doc?.media.find((x) => x.id === f.clip.media_id) : undefined;
    if (!doc || !f || !m) return Promise.reject(new Error("The clip is gone."));
    const rate = m.sample_rate || doc.sample_rate;
    return musicFit(m.path, f.clip.source_in / rate, f.clip.source_out / rate, seconds, FIT_XFADE);
  }
  // Multitrack > Duck Music Under Voice. Works on the selected track, or on every track marked Ducked, listening to the Foreground tracks.
  const duckTarget = () => {
    const doc = session.current;
    const plan = doc ? duckPlan(doc, selectedTrack()) : null;
    return doc && plan ? { doc, ...plan } : null;
  };
  async function runDuck() {
    const at = duckTarget();
    if (!at) return;
    const { targets, keys } = at;
    const own = targets.some(hasDuck);
    const buttons: ChoiceButton[] = [
      ...DUCK_DEPTHS.map((d) => ({ label: d.label, value: d.id, primary: d.id === "medium" })),
      ...(own ? [{ label: "Remove Ducking", value: "remove" }] : []),
      { label: "Cancel", value: "cancel" },
    ];
    const who = keys.length === 1 ? keys[0]!.name : `${keys.length} ${at.byRole ? "Foreground" : "voice"} tracks`;
    const what = targets.length === 1 ? targets[0]!.name : `${targets.length} Ducked tracks`;
    const pick = await ask("Duck Music Under Voice", `Turn ${what} down while ${who} talks, and bring it back after. It adds plain Dynamics effects to ${targets.length === 1 ? what : "each one"} that you can still edit in the Voice Chain. How far should it drop?`, buttons);
    if (pick === "cancel" || pick === null) return;
    const depth = pick === "remove" ? null : DUCK_DEPTHS.find((d) => d.id === pick);
    if (pick !== "remove" && !depth) return;
    const ops: Op[] = [];
    const full: string[] = [];
    for (const t of targets) {
      const chain = chainOf(t.effects);
      const next = depth ? withDuck(chain, keys.map((k) => k.id), depth.db, uuid) : withoutDuck(chain);
      if (!next) {
        full.push(t.name);
        continue;
      }
      ops.push({ op: "set_effects", target: { kind: "track", id: t.id }, chain: next });
    }
    if (ops.length === 0) return showNotice(`${full.join(", ")}: the Voice Chain is full, it holds 16 effects.`);
    await session.edit(depth ? "Duck Music Under Voice" : "Remove Ducking", ops.length === 1 ? ops[0]! : { op: "batch", ops }, sessionHistory);
    const skipped = full.length > 0 ? ` ${full.join(", ")} was skipped because its Voice Chain is full.` : "";
    showNotice(depth ? `${what} now ${targets.length === 1 ? "ducks" : "duck"} about ${depth.db} dB under ${who}. Adjust it in the Voice Chain.${skipped}` : `Removed ducking from ${what}.`);
  }

  // Multitrack > Speaker Balance.
  let balancing = $state(false);
  async function runSpeakerBalance() {
    const doc = session.current;
    if (!doc || balancing) return;
    const items = balanceItems(doc);
    if (items.length < 2) return showNotice("Speaker Balance needs at least two voice tracks with audio.");
    balancing = true;
    try {
      const reports: LoudnessReport[] = [];
      for (const [i, item] of items.entries()) {
        showNotice(`Speaker Balance: measuring ${item.label} (${i + 1} of ${items.length})…`);
        reports.push(await loudnessCheck({ track: item.key, clips: item.clipIds, clipOnly: true, dry: true }));
      }
      const now = session.current ?? doc;
      const b = balance(now, items, reports);
      if (b.changes.length > 0) await session.edit("Speaker Balance", { op: "set_clips", changes: b.changes }, sessionHistory);
      showNotice(describeBalance(b));
    } finally {
      balancing = false;
    }
  }

  /** The track a Host Profile command acts on: the selected one. */
  const profileTrack = () => session.current?.tracks.find((t) => t.id === editor.current().selectedTrack) ?? null;
  async function applyProfile(id: string | null) {
    const t = profileTrack();
    if (!t) return;
    const p = id ? (profileById(id) ?? null) : null;
    await session.edit(p ? `Host Profile: ${p.name}` : "Clear Host Profile", profileOp(t, p, uuid), sessionHistory);
    if (p) {
      dock.show("voice-chain");
      showNotice(`${t.name}: ${p.name} profile applied (gate at ${p.gateDb} dB${p.role === "guest" ? ", guest track" : ""}).`);
    }
  }

  async function runPhaseAlign() {
    const d = session.current;
    const pair = d ? alignPair(d, editor.current().selectedClips) : null;
    if (!d || !pair) return;
    const a = await phaseAlign(pair.reference, pair.other, ALIGN_MAX_MS);
    const now = session.current ?? d;
    const op = alignOps(now, pair.other, pair.trackId, a);
    const track = now.tracks.find((t) => t.id === pair.trackId);
    const clip = track?.clips.find((c) => c.id === pair.other);
    if (op) await session.edit("Phase Align", op, sessionHistory);
    showNotice(describeAlign(a, now.sample_rate, clip?.name ?? "the clip", track?.name ?? "its track"));
  }

  async function applyFit(plan: FitPlan, id: string | null = fitFor) {
    const doc = session.current;
    const f = fitClip(id);
    const m = f ? doc?.media.find((x) => x.id === f.clip.media_id) : undefined;
    fitFor = null;
    if (!doc || !f || !m) return;
    await session.edit("Fit Music to Length", fitOps(doc, f.trackId, f.clip, m, plan, uuid), sessionHistory);
    const origin = f.clip.source_in / (m.sample_rate || doc.sample_rate);
    showNotice(`Fit ${f.clip.name}: ${describePlan(plan)}. ${describeJoins(plan, origin)}.`);
  }

  let stretchFor = $state<string | null>(null);
  const stretchClip = (id: string | null = stretchFor) => clipById(session.current, id)?.clip ?? null;

  async function applyStretch(seconds: number, keepPitch: boolean, toSelection: boolean, id: string | null = stretchFor) {
    const doc = session.current;
    const clip = stretchClip(id);
    if (!doc || !clip) return;
    const m = doc.media.find((x) => x.id === clip.media_id);
    const r = stretchTo(clip, m, doc.sample_rate, Math.round(seconds * doc.sample_rate), keepPitch);
    stretchFor = null;
    if (!r) return showNotice("Nothing to change.");
    const sel = toSelection ? timeSel() : null;
    if (sel) r.change.start = sel.start;
    await guarded("Time Stretch", () => ({ op: "set_clips", changes: [r.change] }), "Nothing to change.");
    if (r.limited) showNotice("A clip plays from 25% to 400% of its natural length, so the stretch was limited.");
  }

  async function removeStretch(ids: Iterable<string>) {
    const doc = session.current;
    if (!doc) return;
    const media = mediaOf(doc);
    const changes = findClips(doc, ids).flatMap(({ clip }) => {
      const ch = unstretch(clip, media.get(clip.media_id), doc.sample_rate);
      return ch ? [ch] : [];
    });
    if (changes.length) await editClips("Remove Stretch", changes);
  }

  /** Playlist panel: each range as its own file, numbered in playlist order, in the last export format. */
  async function exportPlaylist(items: MarkerDoc[]) {
    const doc = session.current;
    if (!doc || items.length === 0 || exporting) return;
    const saved = prefs.raw(KEY_EXPORT) as { format?: unknown; folder?: unknown } | null;
    const format = sanitizeFormat(saved?.format);
    const start = (typeof saved?.folder === "string" && saved.folder) || sessionFolder();
    const folder = await exportPickFolder(start || null, "Export Playlist To");
    if (!folder) return;
    const sep = folder.includes("\\") ? "\\" : "/";
    const names = exportNames(items);
    const paths = names.map((n) => `${folder.replace(/[\\/]+$/, "")}${sep}${n}.${extensionOf(format.kind)}`);
    const exist = await pathsExist(paths);
    if (exist.some(Boolean)) {
      const ok = await ask("Replace files?", `${exist.filter(Boolean).length} of these files already exist in that folder.`, [
        { label: "Replace", value: "yes", primary: true },
        { label: "Cancel", value: "no" },
      ]);
      if (ok !== "yes") return;
    }
    exporting = { title: "Exporting playlist", progress: 0, floating: true };
    try {
      for (let i = 0; i < items.length; i++) {
        const m = items[i]!;
        exporting = { title: `Exporting ${i + 1} of ${items.length}: ${m.name}`, progress: i / items.length, floating: true };
        const r = await exportMix(paths[i]!, { range: [m.position, m.position + m.duration], format });
        if (r.cancelled) {
          showCenterNotice(`Export stopped after ${i} of ${items.length} files.`);
          return;
        }
      }
      showCenterNotice(`Exported ${items.length} ${items.length === 1 ? "file" : "files"} as ${describeFormat(format, { sampleRate: doc.sample_rate, channels: 2, bitDepth: doc.bit_depth })}.`, paths[paths.length - 1]);
    } finally {
      exporting = null;
    }
  }

  // File > Export > Markers and Chapters.
  const KEY_CHAPTER_FORMAT = "export.chapters-format";
  let markersExport = $state<{ format: ChapterFormat } | null>(null);
  const KEY_INTERCHANGE = "export.interchange";
  let interchangeOpen = $state(false);
  function interchangeInitial() {
    const s = prefs.raw(KEY_INTERCHANGE) as { kind?: unknown; rate?: unknown; start?: unknown; color?: unknown } | null;
    const kinds = ["edl", "marker-edl", "otio", "xmeml", "fcpxml"];
    return {
      kind: (kinds.includes(s?.kind as string) ? s?.kind : "edl") as InterchangeKind,
      rate: typeof s?.rate === "string" ? s.rate : "29.97",
      start: typeof s?.start === "string" ? s.start : "00:00:00:00",
      color: typeof s?.color === "string" ? s.color : "Blue",
    };
  }

  /** The document whose markers File > Export > Markers and Chapters writes: the open file in the Waveform editor, else the session. */
  const markerDoc = () => (inWave() ? wave.current : session.current);

  async function saveMarkers(content: string, format: ChapterFormat) {
    const doc = markerDoc();
    const f = CHAPTER_FORMATS.find((x) => x.id === format);
    if (!doc || !f) return;
    const wf = inWave() ? waveFile.current() : null;
    const name = wf ? (wf.path.split(/[\\/]/).pop() ?? "").replace(/\.[^.]+$/, "") : doc.name;
    const folder = wf ? wf.path.slice(0, Math.max(wf.path.lastIndexOf("/"), wf.path.lastIndexOf("\\"))) || null : sessionFolder();
    const base = (name || "Session").replace(/[\\/:*?"<>|]+/g, " ").trim() || "Session";
    const path = await exportText(`${base} ${format === "podcast-json" ? "chapters" : "markers"}`, folder, "Export Markers and Chapters", f.filter, f.ext, content);
    if (!path) return;
    markersExport = null;
    showNotice(`Saved ${path.split(/[\\/]/).pop()}.`);
  }

  /** File > Export: opens the Export Mixdown dialog, remembering the last format and folder. */
  function openExportDialog(source: ScopeSource) {
    const doc = session.current;
    if (!doc) return;
    const saved = prefs.raw(KEY_EXPORT) as { format?: unknown; folder?: unknown; addToFiles?: unknown } | null;
    const secs = (src: MixSource): number | null => {
      const r = mixRange(src);
      if (!r) return null;
      const len = r.range ? r.range[1] - r.range[0] : sessionEnd(doc);
      return len > 0 ? len / doc.sample_rate : null;
    };
    const scopes: ExportScopeInfo[] = [
      { scope: "all", label: "Whole session", seconds: secs("all"), reason: "The session has no clips yet." },
      { scope: "selection", label: "Time selection", seconds: secs("selection"), reason: "Drag across empty space or the ruler to select a time range." },
      { scope: "clips", label: "Selected clips", seconds: secs("clips"), reason: "Select clips first." },
    ];
    const folder = (typeof saved?.folder === "string" && saved.folder) || sessionFolder() || "";
    const suffix = source === "all" ? "" : source === "selection" ? " Selection" : " Clips";
    exportReq = {
      initial: {
        scope: source,
        name: `${fileSafe(doc.name)}${suffix}`,
        folder,
        format: sanitizeFormat(saved?.format),
        formats: sanitizeMemory((saved as { formats?: unknown } | null)?.formats),
        addToFiles: saved?.addToFiles === true,
        chapters: (saved as { chapters?: unknown } | null)?.chapters !== false,
        markers: (saved as { markers?: unknown } | null)?.markers === true,
        verify: (saved as { verify?: unknown } | null)?.verify !== false,
        normalize: (() => {
          const n = (saved as { normalize?: unknown } | null)?.normalize;
          return typeof n === "string" && targetsFor().some((t) => t.id === n) ? n : "";
        })(),
        ...(doc.space ? { speakers: doc.space.layout } : {}),
      },
      scopes,
      source: { sampleRate: doc.sample_rate, channels: doc.master?.channels === "mono" ? 1 : 2, bitDepth: doc.bit_depth },
    };
  }

  async function finishExportDialog(v: ExportSettings | null) {
    exportReq = null;
    if (!v) return;
    prefs.set(KEY_EXPORT, { format: v.format, formats: v.formats, folder: v.folder, addToFiles: v.addToFiles, chapters: v.chapters, markers: v.markers === true, verify: v.verify, normalize: v.normalize });
    const sep = v.folder.includes("\\") ? "\\" : "/";
    const path = `${v.folder.replace(/[\\/]+$/, "")}${sep}${fileSafe(v.name)}.${extensionOf(v.format.kind)}`;
    const [exists] = await pathsExist([path]);
    if (exists) {
      const ok = await ask("Replace the file?", `${path.split(/[\\/]/).pop()} already exists in that folder.`, [
        { label: "Replace", value: "yes", primary: true },
        { label: "Cancel", value: "no" },
      ]);
      if (ok !== "yes") return;
    }
    await runMixdown(v.scope, v.addToFiles ? "files-panel" : "file", path, v.format, v.chapters, v.speakers, v.normalize, v.verify, undefined, v.markers === true);
  }

  async function mixDown(source: MixSource, target: MixTarget) {
    const doc = session.current;
    if (!doc || !mixRange(source) || exporting) return;
    if (target === "file") {
      if (source !== "track" && source !== "clips-in-selection") openExportDialog(source);
      return;
    }
    if (target === "files-panel") {
      await mixToNewFile(source);
      return;
    }
    const suffix = source === "all" ? "Mixdown" : source === "selection" ? "Selection" : source === "track" ? "Track" : "Clips";
    const path = await exportPickPath(`${doc.name} ${suffix}`, sessionFolder());
    if (!path) return;
    await runMixdown(source, target, path, null);
  }

  /**
   * Mix Down to New File: the mix opens in the Waveform editor as a new
   * untitled file, nothing asked. Save As puts it on the drive.
   */
  async function mixToNewFile(source: MixSource) {
    const doc = session.current;
    const what = mixRange(source);
    if (!doc || !what || exporting) return;
    const suffix = source === "all" ? "Mixdown" : source === "selection" ? "Selection" : source === "track" ? "Track" : "Clips";
    exporting = { title: "Mixing down to a new file", progress: 0, floating: true };
    let off: (() => void) | null = null;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (exporting) exporting = { ...exporting, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
      });
      await pluginSync.captureAll().catch(showError);
      const r = await newWaveFromMix(`${doc.name} ${suffix}`, {
        ...(realtimeMix() ? { realtime: true } : {}),
        ...(what.range ? { range: what.range } : {}),
        ...(what.clips ? { clips: what.clips } : {}),
      });
      if (!r) {
        showCenterNotice("Mixdown cancelled.");
        return;
      }
      await transport.stop();
      editor.setMode("waveform");
      dock.show("editor");
      actions.invalidate();
      const clipped = r.peak > 1 ? ` It goes above 0 dBFS (peak +${(20 * Math.log10(r.peak)).toFixed(1)} dB); it is kept as float, so nothing is lost, but turn it down before saving to a fixed format.` : "";
      showCenterNotice(`Mixed down to a new file in the Waveform editor. Save As keeps it.${clipped}`);
    } catch (e) {
      showError(e);
    } finally {
      off?.();
      exporting = null;
    }
  }

  /** Measures the mix for an export dialog without writing anything. */
  async function scanForExport(source: MixSource, quick = false): Promise<LoudnessReport | null> {
    const what = mixRange(source);
    if (!what) return null;
    try {
      return await loudnessCheck({
        ...(what.range ? { range: what.range } : {}),
        ...(what.clips ? { clips: what.clips } : {}),
        ...(quick ? { quick: true } : {}),
      });
    } catch (e) {
      showError(e);
      return null;
    }
  }

  // File > Publish Package.
  const KEY_PUBLISH = "publish.package";
  let publishReq = $state<{ initial: PublishSettings; source: { sampleRate: number; channels: number; bitDepth: number } } | null>(null);

  function openPublishDialog() {
    const doc = session.current;
    if (!doc) return;
    const saved = prefs.raw(KEY_PUBLISH) as { format?: unknown; folder?: unknown; normalize?: unknown } | null;
    const format = sanitizeFormat(saved?.format);
    const norm = saved?.normalize;
    publishReq = {
      initial: {
        episode: { ...EMPTY_EPISODE, title: doc.name },
        folder: (typeof saved?.folder === "string" && saved.folder) || sessionFolder() || "",
        // Hosts want MP3; a saved choice of another kind is not carried over.
        format: format.kind === "mp3" ? format : { ...DEFAULT_FORMAT, kind: "mp3", mp3Bitrate: 128 },
        normalize: typeof norm === "string" ? norm : DEFAULT_TARGET,
      },
      source: { sampleRate: doc.sample_rate, channels: doc.master?.channels === "mono" ? 1 : 2, bitDepth: doc.bit_depth },
    };
  }

  async function finishPublishDialog(v: PublishSettings | null) {
    publishReq = null;
    if (!v) return;
    prefs.set(KEY_PUBLISH, { format: v.format, folder: v.folder, normalize: v.normalize });
    const sep = v.folder.includes("\\") ? "\\" : "/";
    const slug = slugOf(v.episode.title);
    const folder = `${v.folder.replace(/[\\/]+$/, "")}${sep}${slug}`;
    const audioName = `${slug}.${extensionOf(v.format.kind)}`;
    const [exists] = await pathsExist([`${folder}${sep}${audioName}`]);
    if (exists) {
      const ok = await ask("Replace the episode?", `${slug} already has ${audioName}. The package will replace it and its files.`, [
        { label: "Replace", value: "yes", primary: true },
        { label: "Cancel", value: "no" },
      ]);
      if (ok !== "yes") return;
    }
    try {
      await publishWriteFiles(folder, []);
    } catch (e) {
      showError(e);
      return;
    }
    await runMixdown("all", "file", `${folder}${sep}${audioName}`, v.format, true, undefined, v.normalize, true, { episode: v.episode, folder, audioName });
  }

  async function runMixdown(source: MixSource, target: MixTarget, path: string, format: OutputFormat | null, chapters = false, speakers?: string, normalize = "", verify = false, pack?: { episode: EpisodeInfo; folder: string; audioName: string }, allMarkers = false) {
    // A 3D Space speaker bed is written as mixed; every other file can be brought to a loudness.
    const bed = !!speakers && speakers !== "binaural" && speakers !== "2.0";
    const goal = normalize && !bed ? targetsFor().find((t) => t.id === normalize) : undefined;
    const what = mixRange(source);
    if (!what || exporting) return;
    exporting = { title: target === "track" ? "Bouncing to a new track" : "Exporting mixdown", progress: 0, floating: true };
    let off: (() => void) | null = null;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (exporting) exporting = { ...exporting, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
      });
      const r = await exportMix(path, {
        ...(what.range ? { range: what.range } : {}),
        ...(what.clips ? { clips: what.clips } : {}),
        ...(format ? { format } : {}),
        ...(speakers === "binaural" ? { binaural: true } : speakers ? { spaceLayout: speakers } : {}),
        ...(goal ? { normalize: { lufs: goal.lufs, peak: goal.peak } } : {}),
      });
      if (r.cancelled) {
        showCenterNotice("Export cancelled. Nothing was saved.");
        return;
      }
      const name = path.split(/[\\/]/).pop();
      let chapterNote = "";
      let writtenChapters: { title: string; startMs: number; endMs: number | null; url?: string | null }[] = [];
      const levelNote = goal ? ` Brought to ${goal.lufs} LUFS with peaks under ${goal.peak} dBTP.` : "";
      const doc = session.current;
      // Every marker as WAV cue points replaces the chapter cue points: chapters are among them.
      const markersAsCues = allMarkers && doc && format?.kind === "wav";
      if (markersAsCues && doc) {
        const all = markerList(doc.markers, doc.sample_rate, what.range ?? null);
        if (all.length) {
          try {
            await exportEmbedMarkers(path, all);
            writtenChapters = all.map((m) => ({ title: m.title, startMs: m.startMs, endMs: null }));
            chapterNote = ` ${all.length} ${all.length === 1 ? "marker" : "markers"} added.`;
          } catch (e) {
            chapterNote = ` The markers could not be added: ${e instanceof Error ? e.message : String(e)}`;
          }
        }
      }
      if (!markersAsCues && chapters && doc && (format?.kind === "mp3" || format?.kind === "flac" || format?.kind === "wav" || format?.kind === "m4a" || format?.kind === "aac" || format?.kind === "ogg" || format?.kind === "opus")) {
        const list = embedList(doc.markers, doc.sample_rate, what.range ?? null);
        if (list.length) {
          try {
            await exportEmbedChapters(path, list, Math.round((r.frames / r.sampleRate) * 1000));
            writtenChapters = list;
            chapterNote = ` ${list.length} ${list.length === 1 ? "chapter" : "chapters"} added.`;
          } catch (e) {
            // The audio is saved either way; say why the chapters are not in it.
            chapterNote = ` The chapters could not be added: ${e instanceof Error ? e.message : String(e)}`;
          }
        }
      }
      if (allMarkers && doc && format?.kind === "flac") {
        const all = markerList(doc.markers, doc.sample_rate, what.range ?? null);
        if (all.length) {
          try {
            const n = await exportEmbedMarkers(path, all);
            chapterNote += ` Cue sheet with ${n} ${n === 1 ? "track" : "tracks"} added.`;
          } catch (e) {
            chapterNote += ` The cue sheet could not be added: ${e instanceof Error ? e.message : String(e)}`;
          }
        }
      }
      let checkNote = "";
      if (verify && target !== "track") {
        exporting = { title: "Checking the file", progress: 0 };
        try {
          const rep = await exportVerify(path, { frames: r.frames, sampleRate: r.sampleRate, chapters: writtenChapters });
          if (rep.ok) checkNote = " Checked: it opens, decodes end to end and is the right length.";
          else {
            const bad = rep.checks.filter((c) => !c.ok).map((c) => `${c.name}: ${c.detail}`).join(" ");
            showError(`${name} was saved, but the check found a problem. ${bad} Export it again; if it repeats, report it.`);
            checkNote = " The check found a problem.";
          }
        } catch (e) {
          checkNote = ` The check could not run: ${e instanceof Error ? e.message : String(e)}`;
        }
      }
      let packNote = "";
      if (pack && doc) {
        const files = packageFiles(pack.episode, pack.audioName, Math.round((r.frames / r.sampleRate) * 1000), doc.markers, doc.sample_rate, checkNote.trim() || "The file was not checked.");
        await publishWriteFiles(pack.folder, files);
        packNote = ` Package ready in ${pack.folder}.`;
      }
      const adNote = doc ? adReadNote(doc.markers, doc.sample_rate) : "";
      const clipped = (r.peak > 1 ? ` The mix clipped (peak +${(20 * Math.log10(r.peak)).toFixed(1)} dB); turn the Master down and export again.` : "") + adNote;
      if (target === "files-panel") {
        const imported = await mediaPool.importPaths([path], sessionHistory);
        mediaPool.setSelection(imported.ids);
        showCenterNotice(`Mixed down to ${name} and added it to the Files panel.${chapterNote}${checkNote}${clipped}`);
      } else if (target === "track") {
        await placeFiles([path], null, what.start);
        showCenterNotice(`Bounced to ${name} on a new track.${clipped}`);
      } else {
        showCenterNotice(pack ? `Exported ${name}.${chapterNote}${levelNote}${checkNote}${packNote}${clipped}` : `Exported ${name}.${chapterNote}${levelNote}${checkNote}${clipped}`, path);
      }
    } catch (e) {
      showError(e);
    } finally {
      off?.();
      exporting = null;
    }
  }

  /** File-safe version of a track or session name. */
  const fileSafe = (name: string) => name.replace(/[<>:"/\\|?*\u0000-\u001f]+/g, " ").replace(/\s+/g, " ").trim() || "Track";

  /**
   * One WAV per track that has clips and is not muted, each the length of
   * the whole session so they line up when imported elsewhere.
   */
  async function exportStems() {
    const doc = session.current;
    if (!doc || exporting) return;
    const tracks = doc.tracks.filter((t) => t.clips.length > 0 && !t.muted);
    if (tracks.length === 0) {
      showCenterNotice("No unmuted tracks with clips to export.");
      return;
    }
    const sp = session.path;
    const start = sp ? sp.slice(0, Math.max(sp.lastIndexOf("/"), sp.lastIndexOf("\\"))) || null : null;
    const folder = await exportPickFolder(start);
    if (!folder) return;
    const sep = folder.includes("\\") ? "\\" : "/";
    let off: (() => void) | null = null;
    let done = 0;
    try {
      let lastStem: string | undefined;
      for (const [i, t] of tracks.entries()) {
        exporting = { title: `Exporting stem ${i + 1} of ${tracks.length}: ${t.name}`, progress: 0, floating: true };
        off?.();
        off = await listen<{ done: number; total: number }>("export-progress", (e) => {
          if (exporting) exporting = { ...exporting, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
        });
        const path = `${folder}${sep}${fileSafe(doc.name)} - ${String(i + 1).padStart(2, "0")} ${fileSafe(t.name)}.wav`;
        const r = await exportMix(path, { track: t.id });
        if (r.cancelled) {
          showCenterNotice(`Stem export cancelled after ${done} of ${tracks.length}.`);
          return;
        }
        done++;
        lastStem = path;
      }
      showCenterNotice(`Exported ${done} ${done === 1 ? "stem" : "stems"} to ${folder}.`, lastStem);
    } catch (e) {
      showError(e);
    } finally {
      off?.();
      exporting = null;
    }
  }

  // Check Loudness: measures the whole session, or the time selection when there is one.
  const KEY_LOUD_TARGET = "loudness.target";
  const KEY_LOUD_REGION = "loudness.region";
  let loud = $state<{ report: LoudnessReport | null; progress: number | null; target: string; region: string; scope: string } | null>(null);

  async function measureLoudness() {
    if (!loud || loud.progress !== null) return;
    const r = timeSel();
    loud = { ...loud, progress: 0, scope: r ? "the time selection" : "the whole session" };
    let off: (() => void) | null = null;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (loud && loud.progress !== null) loud = { ...loud, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
      });
      const report = await loudnessCheck(r ? { range: [r.start, r.end] } : {});
      if (loud) loud = { ...loud, progress: null, report: report.cancelled ? loud.report : report };
    } catch (e) {
      if (loud) loud = { ...loud, progress: null };
      showError(e);
    } finally {
      off?.();
    }
  }

  // Effects > Match EQ: tone of one track moved toward another's, as a Parametric EQ on the first.
  let matchOpen = $state(false);
  let micMixOpen = $state(false);
  let isolatedOpen = $state(false);
  let syncOpen = $state(false);
  let bleedOpen = $state(false);
  let removeMusicOpen = $state<RemoverStatus | null>(null);
  /** File > Restore From Backup: the open session's copies while the dialog is up. */
  let restoreOpen = $state<SessionBackup[] | null>(null);
  /** The recordings picked in the Remove Music window for splitting from disk. */
  let removerFiles = $state<string[]>([]);

  /** Clip > Remove Music: reads what is in place, then opens the window (selected clips or files from disk). */
  async function openRemoveMusic() {
    try {
      removeMusicOpen = await musicRemoverStatus();
    } catch (e) {
      showError(e);
    }
  }

  async function pickRemoverFiles() {
    try {
      const picked = await musicRemoverPickFiles();
      if (picked.length > 0) removerFiles = picked;
    } catch (e) {
      showError(e);
    }
  }

  /**
   * Splits each chosen recording into voice and music and saves the part to keep as a new WAV in a
   * folder you pick. The originals are never changed. Returns the notice for the dialog.
   */
  async function removeMusicFromFiles(keep: Keep, format: FileFormat = "wav"): Promise<string> {
    const paths = removerFiles;
    if (paths.length === 0 || exporting) return paths.length === 0 ? "Choose the recordings first." : "Nothing to do right now.";
    const folder = await exportPickFolder(null, "Choose where the new files go");
    if (!folder) return "Cancelled. Nothing was made.";
    const title = paths.length === 1 ? "Splitting a recording into voice and music" : `Splitting ${paths.length} recordings into voice and music`;
    exporting = { title, progress: 0 };
    const stop = await onMusicRemoverProgress((p) => {
      if (!exporting) return;
      // Reading the recording and saving the result have no percentage; say which one is running.
      if (p.stage) exporting = { title: stageTitle(p.stage, p.file, paths.length), progress: 0 };
      else if (p.progress !== null && p.file !== null) exporting = { title, progress: overallProgress(p.file, paths.length, p.progress) };
    });
    try {
      const r = await musicRemoverFiles(paths, folder, keep, format, settings.current.musicRemoverEngine);
      return filesSummary(r, keep, folder, format);
    } catch (e) {
      return e instanceof Error ? e.message : String(e);
    } finally {
      stop();
      exporting = null;
    }
  }

  /**
   * Clip > Remove Music: each selected clip is copied, split into voice and music on this computer's
   * graphics card, and plays the part you keep. The originals are never changed; one undo puts every
   * clip back. Returns the notice for the dialog.
   */
  async function removeMusic(keep: Keep): Promise<string> {
    const doc0 = session.current;
    if (!doc0 || exporting) return "Nothing to do right now.";
    const located = findClips(doc0, editor.current().selectedClips);
    const w = removerWork(located.map((l) => l.clip));
    const work = located.filter((l) => w.work.includes(l.clip));
    if (work.length === 0) return located.length === 0 ? "Select a clip first." : `Nothing to split: ${w.locked} locked and ${w.unsuitable} looped or stretched clips are left alone.`;
    const folder = await folderBesideSession("Music Removed", "The new audio is kept in a folder next to it.");
    if (!folder) return "Cancelled. Nothing changed.";
    exporting = { title: work.length === 1 ? "Splitting a clip into voice and music" : `Splitting ${work.length} clips into voice and music`, progress: 0 };
    let finished = 0;
    const stop = await onMusicRemoverProgress((p) => {
      if (p.progress !== null && exporting) exporting = { ...exporting, progress: overallProgress(finished, work.length, p.progress) };
    });
    try {
      const paths: string[] = [];
      for (const f of work) {
        const r = await musicRemoverRun(f.clip.id, folder, resultName(f.clip.name, keep), keep, settings.current.musicRemoverEngine);
        paths.push(r.path);
        finished += 1;
      }
      const imported = await mediaPool.importPaths(paths, sessionHistory);
      await mediaPool.whenIdle();
      const files: SplitFile[] = [];
      for (const [i, f] of work.entries()) {
        const it = mediaPool.get(imported.ids[i]!);
        if (!it || it.status !== "ready" || !it.info) throw new Error(`The new audio for "${f.clip.name}" could not be read back.`);
        files.push({ trackId: f.track.id, clip: f.clip, media: { id: it.id, path: it.path, sampleRate: it.info.sampleRate, channels: it.info.channels, length: it.info.length } });
      }
      const known = new Set((session.current ?? doc0).media.map((x) => x.id));
      await session.edit("Remove Music", { op: "batch", ops: splitOps(files, known) }, sessionHistory);
      return removerSummary(work.length, keep, w);
    } catch (e) {
      return e instanceof Error ? e.message : String(e);
    } finally {
      stop();
      exporting = null;
    }
  }

  async function measureMicMix(ids: string[], options: MixOptions): Promise<MixAnalysis | string> {
    try {
      return await mixAnalyze(ids, options);
    } catch (e) {
      return String(e);
    }
  }

  async function writeMicMix(a: MixAnalysis) {
    const d = session.current;
    micMixOpen = false;
    if (!d) return;
    const op = mixOps(d, a);
    if (!op) return showNotice("Nothing to write.");
    await session.edit("Auto Mic Mix", op, sessionHistory);
    showNotice(describeMix(a));
  }

  /** Closes the empty stretches that no track fills, leaving a short pause, as one undo step. */
  async function runCloseDeadSpace() {
    const d = session.current;
    if (!d) return;
    const withClips = d.tracks.filter((t) => t.clips.length > 0 || (t.midi_clips?.length ?? 0) > 0).map((t) => t.id);
    if (withClips.length === 0) return showNotice("There is no audio on the tracks yet.");
    const answer = await promptText("Close Dead Space", "Pause to leave where nobody is talking, in seconds (0 to 2). Stretches where every track is empty get shortened to this.", "0.5");
    if (answer === null) return;
    const secs = Number(answer.trim());
    if (!Number.isFinite(secs) || secs < 0 || secs > 2) return showNotice("Enter a pause between 0 and 2 seconds.");
    let r;
    try {
      r = closeDeadSpace(d, withClips, { pause: Math.round(secs * d.sample_rate), minRemove: Math.round(0.1 * d.sample_rate) });
    } catch (e) {
      if (e instanceof LockedError) return showNotice(e.message);
      throw e;
    }
    if (r === "blocked") return showNotice("A track has MIDI clips, which cannot be moved this way yet. Nothing changed.");
    if (!r) return showNotice("There is no dead space longer than the pause. Nothing changed.");
    await session.edit("Close Dead Space", r.op, sessionHistory);
    const n = r.spaces.length;
    showNotice(`Closed ${n} stretch${n === 1 ? "" : "es"}, ${(r.removed / d.sample_rate).toFixed(1)} s shorter in all.`);
  }

  async function removeIsolatedClips(ids: string[]) {
    const d = session.current;
    if (!d) return;
    const op = removeIsolated(d, ids);
    if (!op) return showNotice("Those clips are locked. Unlock them first (Clip > Lock Position).");
    await session.edit("Remove Isolated Clips", op, sessionHistory);
    showNotice(`Removed ${ids.length} clip${ids.length === 1 ? "" : "s"}. The gaps stay; Close Dead Space can tighten them.`);
  }

  /**
   * Multitrack > Reduce Bleed: each clip on the chosen mic is copied with the other mic's sound taken
   * out, and the clip plays the copy. The originals are never changed; one undo puts every clip back.
   * Returns the notice for the dialog.
   */
  async function reduceBleed(targetId: string, referenceId: string): Promise<string> {
    const doc0 = session.current;
    if (!doc0 || exporting) return "Nothing to do right now.";
    const track = doc0.tracks.find((t) => t.id === targetId);
    if (!track || !doc0.tracks.some((t) => t.id === referenceId)) return "One of those tracks is gone.";
    const w = bleedWork(track.clips);
    if (w.work.length === 0) return track.clips.length === 0 ? "That track has no clips." : `Nothing to clean: ${w.locked} locked and ${w.unsuitable} looped or stretched clips are left alone.`;
    const folder = await folderBesideSession("Bleed Reduced", "Cleaned audio is kept in a folder next to it.");
    if (!folder) return "Cancelled. Nothing changed.";
    exporting = { title: w.work.length === 1 ? "Reducing bleed in a clip" : `Reducing bleed in ${w.work.length} clips`, progress: 0 };
    try {
      const done: { clip: ClipDoc; path: string; removed: number }[] = [];
      for (const [i, c] of w.work.entries()) {
        const r = await bleedReduceCopy(c.id, referenceId, folder, `${c.name} Cleaned`);
        done.push({ clip: c, path: r.path, removed: r.removed_db });
        exporting = { ...exporting!, progress: (i + 1) / w.work.length };
      }
      const keep = done.filter((d) => d.removed >= MIN_REMOVED_DB);
      if (keep.length === 0) return bleedSummary([], w, 0);
      const imported = await mediaPool.importPaths(keep.map((d) => d.path), sessionHistory);
      await mediaPool.whenIdle();
      const files: CleanedFile[] = [];
      for (const [i, d] of keep.entries()) {
        const it = mediaPool.get(imported.ids[i]!);
        if (!it || it.status !== "ready" || !it.info) throw new Error(`The cleaned copy of "${d.clip.name}" could not be read back.`);
        files.push({ clip: d.clip, media: { id: it.id, path: it.path, sampleRate: it.info.sampleRate, channels: it.info.channels, length: it.info.length } });
      }
      const known = new Set((session.current ?? doc0).media.map((x) => x.id));
      await session.edit("Reduce Bleed", { op: "batch", ops: replaceOps(track.id, files, known) }, sessionHistory);
      return bleedSummary(keep.map((d) => d.removed), w, keep.length);
    } catch (e) {
      return e instanceof Error ? e.message : String(e);
    } finally {
      exporting = null;
    }
  }

  // Soundboard pads: nine saved sounds that go on the session at the playhead.
  const KEY_PADS = "soundboard.pads";
  const soundboard = new PadsStore();
  async function assignPad(i: number): Promise<void> {
    const picked = await filePickOpen();
    const path = picked[0];
    if (path) soundboard.set(withPad(soundboard.current, i, path));
  }
  async function pressPad(i: number): Promise<void> {
    const pad = soundboard.current[i];
    if (!pad) return;
    if (!pad.path) return assignPad(i);
    if (!session.current) return;
    // While the session plays or records, the sound is heard at once and goes on the timeline after the stop.
    if (transport.current.playing || take?.mode === "multitrack") {
      padHits = addHit(padHits, i, pad.path, Math.max(0, Math.round(playheadNow())));
      await padPlay(i, pad.path);
      return;
    }
    await placeFiles([pad.path], editor.current().selectedTrack ?? null, playheadNow());
  }

  let padHits: PadHit[] = [];
  /** The pads played while the session ran go on the Soundboard track, where they were heard. One undo step. */
  async function landPads(): Promise<void> {
    const hits = padHits;
    padHits = [];
    if (hits.length === 0) return;
    void padsStop().catch(() => {});
    await mediaPool.importPaths([...new Set(hits.map((h) => h.path))], sessionHistory);
    await mediaPool.whenIdle();
    const doc = session.current;
    if (!doc) return;
    const ops: Op[] = [];
    const known = new Set(doc.media.map((m) => m.id));
    const sounds = hits.flatMap((h) => {
      const it = mediaPool.current.items.find((x) => x.path === h.path && x.status === "ready" && x.info);
      if (!it?.info) return [];
      const whole = Math.round((it.info.length * doc.sample_rate) / it.info.sampleRate);
      const length = Math.min(whole, h.until === null ? whole : h.until - h.at);
      return length > 0 ? [{ h, it, info: it.info, whole, length }] : [];
    });
    if (sounds.length < hits.length) showNotice("Some of the pads' files could not be read.");
    if (sounds.length === 0) return;
    const rows = doc.tracks.filter((t) => t.kind !== "midi" && isPadTrack(t.name));
    const ids = rows.map((t) => t.id);
    const lanes = padLanes(
      rows.map((t) => t.clips.map((c): [number, number] => [c.start, c.start + clipLength(c, doc.media.find((m) => m.id === c.media_id), doc.sample_rate)])),
      sounds.map((s): [number, number] => [s.h.at, s.h.at + s.length]),
    );
    sounds.forEach((s, k) => {
      const lane = lanes[k]!;
      while (ids.length <= lane) {
        const id = uuid();
        ops.push({ op: "add_track", id, name: padTrackName(ids.length), stereo: true, index: doc.tracks.length + ids.length - rows.length });
        ids.push(id);
      }
      if (!known.has(s.it.id)) {
        known.add(s.it.id);
        ops.push({ op: "add_media", media: { id: s.it.id, path: s.it.path, relative_path: null, sample_rate: s.info.sampleRate, channels: s.info.channels, length: s.info.length } });
      }
      const out = s.length === s.whole ? s.info.length : Math.round((s.length * s.info.sampleRate) / doc.sample_rate);
      ops.push({ op: "add_clips", track_id: ids[lane]!, clips: [{ id: uuid(), name: stem(s.it.name), media_id: s.it.id, start: s.h.at, source_in: 0, source_out: Math.max(1, out) }] });
    });
    await session.edit("Play Soundboard", { op: "batch", ops }, sessionHistory);
  }

  /** Clip > Make Takes from Selected Clips: the chosen clips on one track become takes of one passage. */
  async function makeTakes(): Promise<void> {
    const doc = session.current;
    if (!doc) return;
    const op = makeTakesOps(doc, editor.current().selectedClips, uuid);
    if (!op) {
      showNotice("Select two or more clips on one track that are not locked and not takes yet.");
      return;
    }
    await session.edit("Make Takes", op, sessionHistory);
    dock.show("takes");
  }

  /** Takes panel: the chosen take plays over the time selection, or over its whole stretch when nothing is selected. */
  async function pickTake(set: string, number: number): Promise<void> {
    const doc = session.current;
    if (!doc) return;
    const sel = doc.view.selection;
    const found = doc.tracks.flatMap((t) => t.clips).filter((c) => c.take?.set === set);
    if (found.length === 0) return;
    const media = mediaOf(doc);
    const a = sel ? sel.start : Math.min(...found.map((c) => c.start));
    const b = sel ? sel.end : Math.max(...found.map((c) => clipEnd(c, media, doc.sample_rate)));
    try {
      const ops = pickRangeOps(doc, set, number, a, b, uuid);
      if (ops.length === 0) {
        showNotice("That take has no audio in the selected stretch.");
        return;
      }
      await session.edit(`Use Take ${number}`, { op: "batch", ops }, sessionHistory);
    } catch (e) {
      if (e instanceof LockedError) return showNotice(e.message);
      throw e;
    }
  }

  /** Flatten Takes: drops the takes that are not playing and turns the rest into ordinary clips. */
  async function flattenTakes(sets: string[]): Promise<void> {
    const doc = session.current;
    if (!doc) return;
    const ops = sets.flatMap((s) => flattenOps(doc, s));
    if (ops.length === 0) return;
    await session.edit("Flatten Takes", { op: "batch", ops }, sessionHistory);
  }

  /** Takes panel: removes every piece of one take. */
  async function deleteTake(set: string, number: number): Promise<void> {
    const doc = session.current;
    if (!doc) return;
    const ops = deleteTakeOps(doc, set, number);
    if (ops.length === 0) return;
    await session.edit(`Delete Take ${number}`, { op: "batch", ops }, sessionHistory);
    const after = session.current;
    if (after && silentGaps(after, set).length > 0) showNotice("Part of that stretch now has no take playing, so it is silent. Undo brings the take back.");
  }

  /** The sets of takes that the selected clips belong to. */
  const selectedTakeSets = () => {
    const doc = session.current;
    if (!doc) return [];
    return [...new Set(findClips(doc, editor.current().selectedClips).flatMap((f) => (f.clip.take ? [f.clip.take.set] : [])))];
  };

  /**
   * Multitrack > Insert Session as Clip: another saved session is mixed down to one file in a folder
   * beside this session, and that file is placed at the playhead on a new track. The clip is a copy as
   * the session was saved; later changes to that session do not reach it.
   */
  async function insertSessionAsClip(): Promise<void> {
    if (!session.current || exporting) return;
    const picked = await sessionPickOpen(false);
    if (!picked) return;
    if (picked === session.path) {
      showNotice("That is the session you are editing. Pick a different one.");
      return;
    }
    const folder = await folderBesideSession("Inserted Sessions", "The mixed-down sound is kept in a folder next to it.");
    if (!folder) return;
    exporting = { title: "Mixing the session down", progress: 0 };
    try {
      const name = mixName(picked);
      const r = await sessionMixCopy(picked, folder, name);
      await placeFiles([r.path], null, session.current?.view.playhead ?? 0);
      showNotice(insertNotice(name, r));
    } catch (e) {
      showError(e);
    } finally {
      exporting = null;
    }
  }

  async function measureSync(firstId: string, secondId: string): Promise<TrackSync | string> {
    try {
      return await syncTracks(firstId, secondId);
    } catch (e) {
      return String(e);
    }
  }

  async function applySync(secondId: string, r: TrackSync) {
    const d = session.current;
    if (!d) return;
    let op: ReturnType<typeof moveTrack>;
    try {
      op = moveTrack(d, secondId, r.offset);
    } catch (e) {
      if (e instanceof LockedError) return showNotice(e.message);
      throw e;
    }
    if (op === "before-start") return showNotice("Moving that track would push a clip before the start of the session. Move everything later first, then sync.");
    if (op === "blocked") return showNotice("That track has MIDI clips, which cannot be moved this way yet. Nothing changed.");
    if (!op) return showNotice("Nothing to move.");
    await session.edit("Sync Tracks", op, sessionHistory);
    showNotice(`Moved the track ${(Math.abs(r.offset) / d.sample_rate).toFixed(3)} s ${r.offset > 0 ? "earlier" : "later"}.`);
  }

  async function measureEqMatch(sourceId: string, referenceId: string | null): Promise<MatchFit | string> {
    const r = timeSel();
    const range = r ? { range: [r.start, r.end] as [number, number] } : {};
    try {
      const a = await analyzeAudio({ track: sourceId, ...range });
      const b = referenceId === null ? null : await analyzeAudio({ track: referenceId, ...range });
      if (a.cancelled || b?.cancelled) return "Cancelled. Nothing changed.";
      const src = { hz: a.spectrumHz, db: a.spectrumDb };
      const fit = b === null ? voiceTargetEq(src) : matchEq(src, { hz: b.spectrumHz, db: b.spectrumDb });
      return fit ?? "There was not enough audio on those tracks to measure.";
    } catch (e) {
      return String(e);
    }
  }

  async function addMatchEq(trackId: string, fit: MatchFit) {
    const doc = session.current;
    const track = doc?.tracks.find((t) => t.id === trackId);
    if (!doc || !track) return;
    fxCatalog ??= await effectsCatalog();
    const info = fxCatalog.find((e) => e.id === "altaudio.parametric_eq");
    if (!info) return;
    const slot = { ...newSlot(info, uuid()), preset: "Match EQ" };
    slot.params = { ...slot.params, ...fit.params };
    const next = addSlot(chainOf(track.effects), slot);
    if (!next) {
      showNotice("That Voice Chain is full: it holds 16 effects.");
      return;
    }
    await session.edit("Match EQ", { op: "set_effects", target: { kind: "track", id: trackId }, chain: next }, sessionHistory);
    matchOpen = false;
    effectWindowRequest.set(slot.id);
    showNotice(`Added a Parametric EQ to ${track.name}. Listen with it on and off; adjust the bands if a word sounds off.`);
  }

  // Analysis menu: spectrum, statistics and histogram of the mix or the time selection.
  let tagsEdit = $state<{ path: string; tags: FileTags } | null>(null);
  let analysis = $state<{ report: AnalysisReport | null; progress: number | null; tab: AnalysisTab; scope: string } | null>(null);

  async function runAnalysis() {
    if (!analysis || analysis.progress !== null) return;
    const r = timeSel();
    analysis = { ...analysis, progress: 0, scope: r ? "the time selection" : "the whole session" };
    let off: (() => void) | null = null;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (analysis && analysis.progress !== null) analysis = { ...analysis, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
      });
      const report = await analyzeAudio(r ? { range: [r.start, r.end] } : {});
      if (analysis) analysis = { ...analysis, progress: null, report: report.cancelled ? analysis.report : report };
    } catch (e) {
      if (analysis) analysis = { ...analysis, progress: null };
      showError(e);
    } finally {
      off?.();
    }
  }

  function openAnalysis(tab: AnalysisTab) {
    analysis = { report: null, progress: null, tab, scope: "" };
    return runAnalysis();
  }

  async function applyMasterGain(db: number) {
    const cur = session.current?.master?.volume_db ?? 0;
    const next = Math.round((cur + db) * 10) / 10;
    await session.edit("Master Volume", { op: "set_master_volume", volume_db: next }, sessionHistory);
    showNotice(`Master set to ${next > 0 ? "+" : ""}${next.toFixed(1)} dB. Measuring again.`);
    if (loud) loud = { ...loud, report: null };
    await measureLoudness();
  }

  // Effects > Loudness Match: clip gain so each selected clip, or each track, reaches a target.
  const KEY_MATCH_TARGET = "loudness.match-target";
  const KEY_MATCH_BASIS = "loudness.match-basis";
  const KEY_MATCH_TOLERANCE = "loudness.match-tolerance";
  let lmStop = false;

  /** What Loudness Match starts from: the choices kept from last time and what is selected now. */
  function matchStart(inPanel: boolean): MatchState {
    const doc = session.current;
    const { mode, items } = doc ? matchItems(doc, editor.current().selectedClips) : { mode: "tracks" as const, items: [] };
    const basis = ((b) => (b === "peak" || b === "truepeak" || b === "rms" ? b : "loudness"))(prefs.string(KEY_MATCH_BASIS, "loudness")) as MatchBasis;
    const level = basis === "loudness" ? BASIS_LEVEL.peak : BASIS_LEVEL[basis];
    return { inPanel, mode, items, rows: null, progress: null, target: prefs.string(KEY_MATCH_TARGET, DEFAULT_TARGET), region: prefs.string(KEY_LOUD_REGION, guessRegion()), basis, level, tolerance: Math.max(0, prefs.number(KEY_MATCH_TOLERANCE, DEFAULT_TOLERANCE)) };
  }

  function openLoudnessMatch() {
    if (!session.current) return;
    const start = matchStart(false);
    if (start.items.length === 0) return showNotice("There are no clips to match.");
    matchView.now = start;
    void measureMatch();
  }

  /** A changed choice is measured at once; in the panel only when something was measured before. */
  function changeMatch(part: Partial<MatchState>) {
    const was = matchView.now;
    if (!was) return;
    matchView.now = { ...was, ...part, rows: null };
    if (!was.inPanel || was.rows) void measureMatch();
  }
  const matchHandlers: MatchHandlers = {
    onTolerance: (db) => {
      prefs.set(KEY_MATCH_TOLERANCE, db);
      changeMatch({ tolerance: db });
    },
    onBasis: (b) => {
      prefs.set(KEY_MATCH_BASIS, b);
      changeMatch(b === "loudness" ? { basis: b } : { basis: b, level: BASIS_LEVEL[b] });
    },
    onLevel: (db) => changeMatch({ level: db }),
    onTarget: (id) => {
      prefs.set(KEY_MATCH_TARGET, id);
      changeMatch({ target: id });
    },
    onRegion: (id) => {
      prefs.set(KEY_LOUD_REGION, id);
      changeMatch({ region: id });
    },
    onMeasure: () => {
      const now = matchView.now;
      if (now?.inPanel && session.current) {
        // What is selected now is what is measured.
        const { mode, items } = matchItems(session.current, editor.current().selectedClips);
        if (items.length === 0) return showNotice("There are no clips to match.");
        matchView.now = { ...now, mode, items, rows: null };
      }
      void measureMatch();
    },
    onCancel: () => {
      lmStop = true;
      void exportCancel();
    },
    onApply: (rows, limit) => void applyMatch(rows, limit).catch(showError),
    onClose: () => (matchView.now = null),
  };

  async function measureMatch() {
    const doc = session.current;
    if (!matchView.now || !doc || matchView.now.progress !== null) return;
    const t = targetById(matchView.now.target, matchView.now.region);
    const media = mediaOf(doc);
    const rows: MatchRow[] = [];
    lmStop = false;
    matchView.now = { ...matchView.now, progress: 0 };
    try {
      for (let i = 0; i < matchView.now.items.length; i++) {
        const item = matchView.now.items[i]!;
        let request: { range?: [number, number]; clips?: string[]; track?: string; clipOnly: boolean };
        if (matchView.now.mode === "clips") {
          const clip = doc.tracks.flatMap((x) => x.clips).find((c) => c.id === item.clipIds[0]);
          if (!clip) continue;
          request = { range: [clip.start, clipEnd(clip, media, doc.sample_rate)], clips: [clip.id], clipOnly: true };
        } else {
          request = { track: item.key, clipOnly: true };
        }
        if (matchView.now.basis === "loudness" || matchView.now.basis === "truepeak") {
          const report: LoudnessReport = await loudnessCheck(request);
          if (report.cancelled || lmStop || !matchView.now) break;
          rows.push(matchView.now.basis === "loudness" ? matchRow(item, report, t, matchView.now.tolerance) : truePeakRow(item, matchView.now.level, report, matchView.now.tolerance));
        } else {
          const stats = await analyzeAudio(request);
          if (stats.cancelled || lmStop || !matchView.now) break;
          rows.push(levelRow(item, matchView.now.basis, matchView.now.level, stats, matchView.now.tolerance));
        }
        matchView.now = { ...matchView.now, progress: (i + 1) / matchView.now.items.length };
      }
      if (matchView.now) matchView.now = { ...matchView.now, progress: null, rows: lmStop ? matchView.now.rows : rows };
    } catch (e) {
      if (matchView.now) matchView.now = { ...matchView.now, progress: null };
      showError(e);
    }
  }

  /** Applies the ticked rows. With `limit`, a True Peak limiter at that ceiling is added to the tracks of rows that would peak over. */
  async function applyMatch(rows: MatchRow[], limit: number | null) {
    const doc = session.current;
    if (!doc) return;
    const changes = matchChanges(doc, rows);
    const ops: Op[] = [];
    if (changes.length > 0) ops.push({ op: "set_clips", changes });
    const limited: string[] = [];
    const full: string[] = [];
    if (limit !== null) {
      fxCatalog ??= await effectsCatalog();
      const info = fxCatalog.find((e) => e.id === "altaudio.limiter");
      const over = new Set(rows.filter((r) => r.peakWarning).flatMap((r) => r.clipIds));
      for (const t of doc.tracks) {
        if (!info || !t.clips.some((c) => over.has(c.id))) continue;
        const chain = chainOf(t.effects);
        if (chain.slots.some((s) => s.effect === "altaudio.limiter" && s.enabled && s.params["true_peak"] === 1)) continue;
        const slot = newSlot(info, uuid());
        slot.params = { ...slot.params, true_peak: 1, ceiling: limit };
        const next = addSlot(chain, slot);
        if (!next) {
          full.push(t.name);
          continue;
        }
        ops.push({ op: "set_effects", target: { kind: "track", id: t.id }, chain: next });
        limited.push(t.name);
      }
    }
    if (ops.length === 0) return showNotice(full.length > 0 ? `${full.join(", ")}: the Voice Chain is full, it holds 16 effects.` : "Nothing needed changing.");
    await session.edit("Loudness Match", ops.length === 1 ? ops[0]! : { op: "batch", ops }, sessionHistory);
    const gain = changes.length > 0 ? `Clip gain changed on ${changes.length} ${changes.length === 1 ? "clip" : "clips"}. ` : "";
    const lim = limited.length > 0 ? `Added a True Peak limiter to ${limited.join(", ")}. ` : "";
    const skipped = full.length > 0 ? `${full.join(", ")} was skipped because its Voice Chain is full. ` : "";
    // Quiet clips can land short of the target (blocks under the absolute gate count once they are louder), so
    // measure again and nudge what is still off, a few times, so one press does the whole job.
    const keys = new Set(rows.map((r) => r.key));
    let pass = 1;
    let left = 0;
    while (pass < 4) {
      showNotice(`${gain}${lim}${skipped}Measuring again${pass > 1 ? ` (pass ${pass})` : ""} (the check reads clips without their effects).`);
      if (matchView.now) matchView.now = { ...matchView.now, rows: null };
      await measureMatch();
      const now = matchView.now?.rows;
      if (!now) return;
      const again = now.filter((r) => keys.has(r.key) && r.measurable && r.change !== 0 && (limit !== null || !r.peakWarning));
      left = again.length;
      const more = session.current ? matchChanges(session.current, again) : [];
      if (more.length === 0) {
        left = 0;
        break;
      }
      pass++;
      await session.edit(`Loudness Match (pass ${pass})`, { op: "set_clips", changes: more }, sessionHistory);
    }
    showNotice(
      left > 0
        ? `${gain}${lim}${skipped}${left} ${left === 1 ? "item" : "items"} still not within the tolerance after ${pass} passes (very quiet clips may need a higher gain than the clip limit).`
        : `${gain}${lim}${skipped}Everything chosen is within the tolerance.`,
    );
  }

  let colorFor = $state<{ ids: string[]; current: string | null } | null>(null);

  let propertiesOpen = $state(false);
  // File > Convert Sample Type: the Sample Settings choices, applied to the open file as a new file beside it.
  let convertReq = $state<{ source: string; format: OutputFormat } | null>(null);
  async function runConvertSampleType(format: OutputFormat) {
    const req = convertReq;
    convertReq = null;
    if (!req || exporting) return;
    const cut = Math.max(req.source.lastIndexOf("/"), req.source.lastIndexOf("\\"));
    const dir = cut >= 0 ? req.source.slice(0, cut + 1) : "";
    const stem = req.source.slice(cut + 1).replace(/\.[^.]+$/, "");
    const dest = `${dir}${stem} (converted).${extensionOf(format.kind)}`;
    const id = crypto.randomUUID();
    exporting = { title: "Converting", progress: 0 };
    let saved = dest;
    let reason: string | null = null;
    const off = await listen<BatchProgress>("batch-progress", (e) => {
      if (e.payload.id !== id) return;
      if (exporting) exporting = { ...exporting, progress: e.payload.progress };
      if (e.payload.status === "done") saved = e.payload.dest;
      if (e.payload.status === "failed") reason = e.payload.error;
    });
    try {
      const r = await batchConvert([{ id, source: req.source, dest }], $state.snapshot(format), false, true, null, null, true);
      showNotice(r.done > 0 ? `Saved ${saved}. It is open now; the original is untouched.` : r.failed > 0 ? `The file could not be converted${reason ? `: ${reason}` : "."}` : "Conversion stopped.");
      // The converted copy opens in the Waveform editor; the original stays set aside as it was.
      if (r.done > 0) await openInWaveform(saved);
    } catch (e) {
      showError(e);
    } finally {
      off();
      exporting = null;
    }
  }

  async function applyProperties(next: SessionProperties | null) {
    propertiesOpen = false;
    const doc = session.current;
    if (!next || !doc) return;
    const op = propertiesOp(doc, next);
    if (op) await session.edit("Session Properties", op, sessionHistory);
  }

  let choice = $state<{ title: string; message: string; buttons: ChoiceButton[]; resolve: (v: string) => void } | null>(null);

  function ask(title: string, message: string, buttons: ChoiceButton[]): Promise<string> {
    return new Promise((resolve) => {
      choice = { title, message, buttons, resolve };
    });
  }

  // Keeping the session's audio in its own folder (Settings > Session Media).
  const ignorePathCase = pathsIgnoreCase();
  const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

  /** Copies `list` into the session folder; maps each path to where it is now. */
  async function copyIntoSession(list: string[], sessionFile: string): Promise<Map<string, string>> {
    if (!list.length) return new Map();
    const r = await mediaCopyIn(sessionFile, settings.current.mediaFolder, list);
    if (r.failed.length) showCenterNotice(`${plural(r.failed.length, "file")} could not be copied into the session folder. The session still saves and uses them where they are. If one was moved or deleted, put it back at the path shown. ${r.failed.slice(0, 3).join("; ")}`);
    return new Map(list.map((p, i) => [p, r.paths[i] ?? p]));
  }

  mediaPool.setPlacer(async (paths) => {
    const file = session.path;
    const s = settings.current;
    if (!file || s.copyMedia === "never") return paths;
    const list = toCopy(paths, file, s.leaveLibraryFiles ? libraries.current.libs.map((l) => l.dir) : [], ignorePathCase);
    if (!list.length) return paths;
    if (s.copyMedia === "ask") {
      const v = await ask("Copy into the session folder?", `Copy ${plural(list.length, "file")} into the "${s.mediaFolder}" folder beside this session? The session then uses the copies, and the originals stay where they are.`, [
        { label: "Copy", value: "copy", primary: true },
        { label: "Leave Where They Are", value: "leave" },
      ]);
      if (v !== "copy") return paths;
    }
    const moved = await copyIntoSession(list, file);
    return paths.map((p) => moved.get(p) ?? p);
  });

  /**
   * Copies the audio the session uses from outside its folder into it,
   * and points the session and the Files panel at the copies as one
   * undoable step. `everything` includes library files.
   */
  async function collectMedia(sessionFile: string, everything: boolean): Promise<number> {
    const doc = session.current;
    if (!doc) return 0;
    const pool = mediaPool.current.items.map((it) => ({ id: it.id, path: it.path }));
    const leave = everything || !settings.current.leaveLibraryFiles ? [] : libraries.current.libs.map((l) => l.dir);
    const list = toCopy([...doc.media.map((m) => m.path), ...pool.map((p) => p.path)], sessionFile, leave, ignorePathCase);
    const moved = await copyIntoSession(list, sessionFile);
    const plan = repointPlan(doc.media, pool, moved, ignorePathCase);
    const label = "Collect Session Media";
    const parts = [...(plan.ops.length ? [session.command(label, { op: "batch", ops: plan.ops })] : []), ...[mediaPool.repathCommand(plan.pool, label)].filter((c) => c !== null)];
    if (parts.length) await sessionHistory.execute(new CompoundCommand(label, parts));
    return new Set([...plan.pool.map((p) => p.path), ...plan.ops.flatMap((o) => (o.op === "set_media" ? [o.media.path] : []))]).size;
  }

  /**
   * Writes the recordings and untitled files the session uses from the cache as FLAC, and
   * points the session and the Files panel at them as one undoable step. A file that fails
   * its check stays a WAV. Never stops a save.
   */
  // The cache size limit (Settings > Cache and Files). Over it, files the program can rebuild go
  // first; if the cache is still too big, one notice asks the person what to do. Recordings and
  // untitled files are never deleted here.
  let cacheLimitWarned = false;
  async function enforceCacheLimit(tidy: boolean): Promise<void> {
    const limit = settings.current.cacheLimitMb * 1_000_000;
    if (!isTauri() || limit <= 0) return;
    try {
      let total = (await cacheInfo()).folders.reduce((n, f) => n + f.bytes, 0);
      if (total <= limit) {
        cacheLimitWarned = false;
        return;
      }
      if (tidy) await cacheClearUnused(files.recentPaths());
      total = (await cacheInfo()).folders.reduce((n, f) => n + f.bytes, 0);
      if (total > limit && !cacheLimitWarned) {
        cacheLimitWarned = true;
        showNotice(
          `The cache is ${(total / 1e9).toFixed(1)} GB, over your ${(limit / 1e9).toFixed(1)} GB limit. Open Settings > Cache and Files to clear space or raise the limit.`,
        );
      }
    } catch {
      /* the cache is not critical */
    }
  }

  async function compressCacheMedia(): Promise<void> {
    const doc = session.current;
    if (!doc) return;
    try {
      const root = (await cacheInfo()).path;
      const pool = mediaPool.current.items.map((it) => ({ id: it.id, path: it.path }));
      const inCache = (p: string) => /\.wav$/i.test(p) && insideAny(p, [`${root}/untitled`, `${root}/recordings`, `${root}\\untitled`, `${root}\\recordings`], ignorePathCase);
      const paths = [...new Set([...doc.media.map((m) => m.path), ...pool.map((p) => p.path)].filter(inCache))];
      if (!paths.length) return;
      const done = await cacheCompress(paths);
      if (!done.length) return;
      const moved = new Map(done.map((d) => [d.from, d.to]));
      const plan = repointPlan(doc.media, pool, moved, ignorePathCase);
      const label = "Compress Recordings";
      const parts = [...(plan.ops.length ? [session.command(label, { op: "batch", ops: plan.ops })] : []), ...[mediaPool.repathCommand(plan.pool, label)].filter((c) => c !== null)];
      if (parts.length) await sessionHistory.execute(new CompoundCommand(label, parts));
      showNotice(`Saved ${plural(done.length, "recording")} as FLAC to save disk space.`);
    } catch (e) {
      // The session still saves with the WAV files it had.
      console.warn("compress on save skipped", e);
    }
  }

  const KEY_RECENT = "sessions.recent";
  const KEY_EDITOR = "editor.settings";

  /** Clips of an older session that play AAC audio a little late: offers, once, to move them. */
  async function askLateClips(id: string) {
    const said = await sessionLateClips().catch(() => null);
    if (!said || session.current?.id !== id) return;
    const v = await ask(said[0], said[1], [
      { label: "Move Clips", value: "move", primary: true },
      { label: "Leave Them", value: "leave" },
    ]);
    if (session.current?.id !== id) return;
    try {
      const ops = await sessionLateClipsOps<Op>(v === "move");
      await session.edit(v === "move" ? "Move Clips to Exact Start" : "Leave Clips in Place", { op: "batch", ops }, sessionHistory);
    } catch (e) {
      showError(e);
    }
  }

  const files = new SessionFiles({
    backend: {
      create: (options) => sessionNew<SessionDoc>(options),
      save: async (path, media, libs) => {
        // Saving over a file made by an older version upgrades it in place. The core
        // keeps a copy of the original first; say so afterward, once, in plain words.
        const older = path === null ? await sessionUpgradeNotice().catch(() => null) : null;
        const saved = await sessionSave<SessionDoc, MediaRefDoc>(path, media, libs, settings.current.backups ? settings.current.backupCount : 0);
        if (older !== null) showCenterNotice("Upgraded from an older version. The original is kept in the Backups folder. Older versions of Altered Audio can't open this session.");
        return saved;
      },
      open: (path) => sessionOpen<SessionDoc>(path),
      restoreBackup: (b) => sessionRestoreBackup(b),
      autosave: (media) => sessionAutosave(media),
      clearAutosave: () => sessionClearAutosave(),
      recoverable: () => sessionRecoverable(),
      recover: (p) => sessionRecover<SessionDoc>(p),
      discardRecovery: (id) => sessionDiscardRecovery(id),
      pickSave: (name) => sessionPickSave(name),
      pickOpen: () => sessionPickOpen(false),
      pickSesx: () => sessionPickOpen(true),
      importSesx: (p) => sessionImportSesx<SessionDoc>(p),
      pickRpp: () => sessionPickRpp(),
      importRpp: (p) => sessionImportRpp<SessionDoc>(p),
      pickAup: () => sessionPickAup(),
      importAup: (p) => sessionImportAup<SessionDoc>(p),
      pickOtio: () => sessionPickOtio(),
      pickImport: () => sessionPickImport(),
      importOtio: (p) => sessionImportOtio<SessionDoc>(p),
      park: () => sessionPark(),
      resume: (id) => sessionResume<SessionDoc>(id),
      forget: (id) => sessionForget(id),
    },
    beforePark: () => pluginSync.captureAll(),
    onSessions: () => updateTitle(),
    session,
    pool: mediaPool,
    stack: sessionHistory,
    askSave: (name) => askUnsaved(`Save changes to "${name}" before closing it?`),
    askRecover: (r: Recoverable) =>
      ask(
        "Recover unsaved work?",
        `Altered Audio Editor did not close normally. "${r.note.original_path ? displayName(r.note.original_path, null) : r.note.name}" has unsaved work from ${new Date(r.note.saved_at).toLocaleString()}. Recover it?`,
        [
          { label: "Recover", value: "yes", primary: true },
          { label: "Discard", value: "no" },
        ],
      ).then((v) => v === "yes"),
    recent: {
      get: () => {
        const raw = prefs.raw(KEY_RECENT);
        return Array.isArray(raw) ? raw.filter((v): v is string => typeof v === "string") : [];
      },
      set: (paths) => prefs.set(KEY_RECENT, paths),
    },
    recentLimit: () => settings.current.recentCount,
    notice: (t) => showNotice(t),
    libraries: () => libraries.current.libs.map((l) => l.dir),
    beforeSave: async (target) => {
      const s = settings.current;
      if (s.compressCache) await compressCacheMedia();
      if (!s.collectOnSave || s.copyMedia === "never") return;
      try {
        const n = await collectMedia(target, false);
        if (n) showNotice(`Copied ${plural(n, "file")} into the session folder.`);
      } catch (e) {
        showError(e);
      }
    },
    onReplaced: (doc) => {
      editor.selectTrack(null);
      void askLateClips(doc.id);
      // Reopen the libraries this session uses.
      for (const dir of doc.libraries ?? []) {
        if (!libraries.current.libs.some((l) => l.dir === dir)) {
          libraries.openDir(dir).catch(() => showNotice(`Library not found: ${dir}`));
        }
      }
    },
  });

  let lastTitle = "";
  /** The Editor tab names what it shows: the session, or the file in the Waveform editor. */
  function updateEditorTitle() {
    const f = waveFile.current();
    const what = inWave() && f ? (f.path.split(/[\\/]/).pop() ?? "") : files.name;
    dock.setTitle("editor", what ? `Editor - ${what}${inWave() ? "" : files.unsaved ? " *" : ""}` : "Editor");
  }
  /** The open session as a row at the top of the Files panel. */
  const sessionRows = writable<SessionRow[]>([]);
  function updateSessionRow() {
    const d = session.current;
    const rows: SessionRow[] = [];
    // A never-saved session with nothing in it (files imported only) is not listed as "Untitled Session".
    if (d && !session.isScratch(d)) {
      rows.push({ id: d.id, name: files.name, dirty: files.unsaved, seconds: sessionEnd(d) / Math.max(1, d.sample_rate), sampleRate: d.sample_rate, active: !inWave(), front: true });
    }
    for (const p of files.others) rows.push({ id: p.id, name: displayName(p.path, null) === "Untitled Session" ? p.name : displayName(p.path, null), dirty: p.dirty, seconds: p.seconds, sampleRate: p.sampleRate, active: false, front: false });
    const cur = get(sessionRows);
    if (JSON.stringify(cur) !== JSON.stringify(rows)) sessionRows.set(rows);
  }
  /** Audio files open in the Waveform editor that the Files list does not show, as rows at its top. */
  const waveRowStore = writable<WaveRow[]>([]);
  function updateWaveRows() {
    const f = waveFile.current();
    const rows = waveRows(f, waveHistory.current.dirty, parkedFiles(), mediaPool.current.items.map((it) => it.path));
    if (JSON.stringify(get(waveRowStore)) !== JSON.stringify(rows)) waveRowStore.set(rows);
  }
  /** Closes an audio file shown in the Files panel, asking first if it has unsaved edits. */
  async function closeWaveRow(path: string): Promise<boolean> {
    const f = waveFile.current();
    if (f && f.path === path) {
      if (await confirmWaveDiscard()) {
        await closeWaveFile();
        actions.invalidate();
        return true;
      }
      return false;
    }
    const row = get(waveRowStore).find((r) => r.path === path);
    if (row?.dirty) {
      const v = await ask("Unsaved changes", `Discard the changes to ${row.name}? Open it to save them first.`, [
        { label: "Discard", value: "discard" },
        { label: "Cancel", value: "cancel", primary: true },
      ]);
      if (v !== "discard") return false;
    }
    await discardParked(path).catch(showError);
    return true;
  }
  /**
   * Close (Ctrl+W) with the Files panel in front and files selected there closes those files, as
   * Delete does there, not the session or the open audio file. True when it took the command.
   */
  function closeFilesSelection(): boolean {
    if (currentArea() !== "files" || mediaPool.current.selected.size === 0) return false;
    const ids = [...mediaPool.current.selected];
    void closeWaveIfRemoved(ids, () => removeFiles(ids)).catch(showError);
    return true;
  }
  /** File > Close All: every session, then every audio file open in the Waveform editor. Stops if one is cancelled. */
  async function closeEverything(): Promise<void> {
    if (!(await files.closeAll())) return;
    for (const r of [...get(waveRowStore)]) if (!(await closeWaveRow(r.path))) return;
    // Every session is closed, so nothing uses the imported or recorded files any more: clear the list without asking.
    // Closing the file the Waveform editor has open asks first if it has unsaved edits.
    const ids = mediaPool.current.items.map((it) => it.id);
    if (ids.length) await closeWaveIfRemoved(ids, async () => mediaPool.replaceAll([]));
    actions.invalidate();
  }
  /**
   * File > Close Session and its Media: closes the session in front (asking to save first), then
   * takes the files that session lists out of the Files panel. Files it does not list stay open,
   * as do files the session that comes to the front lists.
   */
  async function closeSessionAndMedia(): Promise<void> {
    const doc = session.current;
    if (!doc) return;
    const key = (p: string) => p.replace(/\\/g, "/").toLowerCase();
    const mine = new Set(doc.media.map((m) => key(m.path)));
    if (!(await files.close())) return;
    const kept = new Set((session.current?.media ?? []).map((m) => key(m.path)));
    const ids = mediaPool.current.items.filter((it) => mine.has(key(it.path)) && !kept.has(key(it.path))).map((it) => it.id);
    if (ids.length) await closeWaveIfRemoved(ids, () => mediaPool.remove(ids, sessionHistory));
  }
  /** The close button on a session in the Files panel: closes it and takes its files out of the panel too. */
  async function closeSessionRow(id: string): Promise<void> {
    if (session.current?.id !== id && !(await files.switchTo(id))) return;
    await closeSessionAndMedia();
  }
  function updateTitle() {
    updateSessionRow();
    updateEditorTitle();
    const t = files.title();
    if (t !== lastTitle) {
      lastTitle = t;
      void setWindowTitle(t).catch(() => {});
    }
  }

  /**
   * While closing with more than one unsaved item, the question also offers Save All and
   * Don't Save Any; the answer then covers every item after this one without asking again.
   */
  let quitMany = false;
  let quitAll: "save" | "discard" | null = null;
  async function askUnsaved(message: string): Promise<Choice> {
    if (quitAll === "save") return "save";
    if (quitAll === "discard") return "discard";
    const buttons: ChoiceButton[] = [
      { label: "Save", value: "save", primary: true },
      { label: "Don't Save", value: "discard" },
      ...(quitMany ? [{ label: "Save All", value: "saveAll" }, { label: "Don't Save Any", value: "discardAll" }] : []),
      { label: "Cancel", value: "cancel" },
    ];
    const v = await ask("Unsaved changes", message, buttons);
    if (v === "saveAll") {
      quitAll = "save";
      return "save";
    }
    if (v === "discardAll") {
      quitAll = "discard";
      return "discard";
    }
    return v as Choice;
  }

  /** Asks about unsaved work. False means the user cancelled. */
  async function confirmCloseAll(): Promise<boolean> {
    // Save All and Don't Save Any are for several edited audio files. A session on its own gets Save, Don't Save and Cancel.
    quitMany = offerSaveAll((waveFile.current() && waveHistory.current.dirty ? 1 : 0) + parkedUnsaved().length);
    quitAll = null;
    try {
      return await confirmCloseAllNow();
    } finally {
      quitMany = false;
      quitAll = null;
    }
  }

  async function confirmCloseAllNow(): Promise<boolean> {
    if (!(await files.confirmDiscard())) return false;
    const sessionsLeft = files.others.filter((p) => p.dirty);
    if (quitAll === "save") {
      // Save All covers the other open sessions too: bring each to the front and save it.
      for (const p of sessionsLeft) {
        if (!(await files.switchTo(p.id)) || !(await files.save())) return false;
      }
    } else if (quitAll === "discard") {
      // Don't Save Any: nothing more to ask. Recovery copies are kept.
    } else if (sessionsLeft.length) {
      const v = await ask(
        "Other sessions have unsaved changes",
        `${sessionsLeft.map((p) => p.name).join(", ")} ${sessionsLeft.length === 1 ? "has" : "have"} unsaved changes. Double-click ${sessionsLeft.length === 1 ? "it" : "each one"} in the Files panel to save, or quit without saving. Recovery copies are kept either way.`,
        [
          { label: "Cancel", value: "cancel", primary: true },
          { label: "Quit Without Saving", value: "quit" },
        ],
      );
      if (v !== "quit") return false;
    }
    if (!(await confirmWaveDiscard())) return false;
    const others = parkedUnsaved();
    if (others.length && quitAll === "discard") {
      await forgetParked();
    } else if (others.length) {
      // Files set aside in the Waveform editor can only be saved from the Files panel, so Save All still asks.
      const v = await ask(
        "Other files have unsaved edits",
        `${others.join(", ")} ${others.length === 1 ? "has" : "have"} unsaved edits in the Waveform editor. Open ${others.length === 1 ? "it" : "each one"} from the Files panel to save, or quit without saving.`,
        [
          { label: "Cancel", value: "cancel", primary: true },
          { label: "Quit Without Saving", value: "quit" },
        ],
      );
      if (v !== "quit") return false;
      await forgetParked();
    }
    return true;
  }

  const KEY_WINDOW = "window.bounds";
  /** Remembers where the window is, so it opens there next time. A maximized window keeps its last normal size. */
  async function saveWindowBounds(): Promise<void> {
    try {
      const w = getCurrentWindow();
      const maximized = await w.isMaximized();
      const before = sanitizeBounds(prefs.raw(KEY_WINDOW));
      if (maximized && before) {
        prefs.set(KEY_WINDOW, { ...before, maximized: true });
        return;
      }
      const [p, s] = [await w.outerPosition(), await w.outerSize()];
      const now: WindowBounds = { x: p.x, y: p.y, width: s.width, height: s.height, maximized };
      if (sanitizeBounds(now)) prefs.set(KEY_WINDOW, now);
    } catch {
      // The window could not be asked; the next start uses the default size.
    }
  }
  /** Puts the window back where it was. Does nothing when nothing was saved or the saved size is not sensible. */
  async function restoreWindowBounds(): Promise<void> {
    const stage = (name: string) => void startupMark(name).catch(() => {});
    stage("window restore started");
    try {
      const screens = (await availableMonitors()).map((m) => ({ x: m.position.x, y: m.position.y, width: m.size.width, height: m.size.height }));
      const plan = planRestore(sanitizeBounds(prefs.raw(KEY_WINDOW)), screens);
      if (!plan) return;
      const w = getCurrentWindow();
      stage("window restore planned");
      await w.unmaximize();
      await w.setSize(new PhysicalSize(plan.size[0], plan.size[1]));
      if (plan.position) await w.setPosition(new PhysicalPosition(plan.position[0], plan.position[1]));
      if (plan.maximized) await w.maximize();
      stage("window resized");
    } catch {
      // Keep the window as the app made it.
    } finally {
      // The saved layout goes back on at the window's final size before the window is shown.
      await dock.release().catch(() => {});
      stage("layout released");
      // The window starts hidden so the resize and maximize above are never seen. It shows now, restored or not.
      await getCurrentWindow().show().catch(() => {});
      stage("window shown");
      // The loading window goes after its minimum time.
      await splashClose().catch(() => {});
    }
  }

  async function exitSafely() {
    // A take that is still running is ended first, so it lands in the session and the save questions see it.
    if (take) {
      const v = await ask("Stop recording and close?", "A recording is running. It is stopped and kept, then you are asked about saving.", [
        { label: "Keep Recording", value: "cancel", primary: true },
        { label: "Stop and Close", value: "stop" },
      ]);
      if (v !== "stop") return;
      if (take) await finishRecord();
    }
    if (!(await confirmCloseAll())) return;
    await saveWindowBounds();
    files.stopAutosave();
    await dock.flush();
    await prefs.flush();
    // Tidy the cache on the way out, but never hold the window up for more than a few seconds.
    if (isTauri() && settings.current.cleanCacheOnClose) {
      await Promise.race([cacheClearUnused(files.recentPaths(), "fresh").catch(() => 0), new Promise((r) => window.setTimeout(r, 4000))]);
    }
    await exitApp();
  }

  // A dropped session file (ours or .sesx) opens wherever it lands.
  const fileDrop = new FileDropRouter(
    (paths) => void importPaths(paths).catch(showError),
    (paths) => void openPaths(paths).catch(showError),
  );

  const asComponent = (c: unknown) => c as Component<Record<string, unknown>>;

  function content(id: PanelId): PanelContent {
    switch (id) {
      case "history":
        return {
          component: asComponent(HistoryPanel),
          props: { stack: sessionHistory, waveStack: waveHistory, shortcutFor, onError: showError },
        };
      case "soundboard":
        return {
          component: asComponent(SoundboardPanel),
          props: {
            pads: soundboard,
            onPress: (i: number) => void pressPad(i).catch(showError),
            onAssign: (i: number) => void assignPad(i).catch(showError),
            onClear: (i: number) => soundboard.set(withPad(soundboard.current, i, null)),
          },
        };
      case "takes":
        return {
          component: asComponent(TakesPanel),
          props: {
            session,
            onMake: () => void makeTakes().catch(showError),
            onPick: (set: string, number: number) => void pickTake(set, number).catch(showError),
            onFlatten: (set: string) => void flattenTakes([set]).catch(showError),
            onDelete: (set: string, number: number) => void deleteTake(set, number).catch(showError),
          },
        };
      case "video":
        return { component: asComponent(VideoPanel), props: { session, transport, runner: sessionHistory, wave, waveTransport, waveFile, editorMode: editor, onError: showError } };
      case "files":
        return {
          component: asComponent(FilesPanel),
          props: {
            pool: mediaPool,
            actions,
            drop: fileDrop,
            shortcutFor,
            onDropPaths: (paths: string[]) => void importPaths(paths).catch(showError),
            onOpen: (path: string, stream?: number) => void openInWaveform(path, stream),
            sessions: sessionRows,
            onOpenSession: (id: string) =>
              void files
                .switchTo(id)
                .then(() => actions.run("view.editor.multitrack"))
                .catch(showError),
            onCloseSession: (id: string) => void closeSessionRow(id).catch(showError),
            waves: waveRowStore,
            onOpenWave: (path: string) => void openInWaveform(path),
            onCloseWave: (path: string) => void closeWaveRow(path).then(() => undefined).catch(showError),
          },
        };
      case "drive-manager":
        return {
          component: asComponent(DriveManagerPanel),
          props: {
            router: fileDrop,
            prefs,
            onImport: (paths: string[]) => void importPaths(paths).catch(showError),
            onError: showError,
          },
        };
      case "mixer":
        return {
          component: asComponent(MixerPanel),
          props: { session, transport, runner: sessionHistory, onError: showError, autoTake },
        };
      case "time-info":
        return { component: asComponent(TimeInfoPanel), props: { session, transport, wave, waveTransport } };
      case "levels":
        return { component: asComponent(LevelsPanel), props: { transport, wave: waveTransport, preview: previewMeter, session } };
      case "space":
        return { component: asComponent(SpacePanel), props: { session, runner: sessionHistory, onError: showError, onExport: () => void actions.run("file.export.mixdown") } };
      case "spectrum-controls":
        return { component: asComponent(SpectrumControlsPanel), props: {} };
      case "phase-wheel":
        return { component: asComponent(PhaseWheelPanel), props: { transport, wave: waveTransport } };
      case "batch-convert":
        return {
          component: asComponent(BatchConvertPanel),
          props: { pool: mediaPool, drop: fileDrop, prefs, onNotice: showNotice, onError: showError },
        };
      case "voice-chain":
        return {
          component: asComponent(VoiceChainPanel),
          props: { session, runner: sessionHistory, prefs, ask: promptText, transport, wave, waveTransport, onApplyWave: applyWaveChain, onNotice: showNotice, onError: showError, autoTake },
        };
      case "audio-fx":
        return { component: asComponent(AudioFxPanel), props: { session, runner: sessionHistory, wave, onNotice: showNotice, onError: showError } };
      case "loudness-match":
        return { component: asComponent(LoudnessMatchPanel), props: { handlers: matchHandlers, onReady: () => (matchView.now = matchStart(true)) } };
      case "sound-types":
        return { component: asComponent(SoundTypesPanel), props: { session, runner: sessionHistory, wave, onNotice: showNotice, onError: showError } };
      case "quickpass":
        return {
          component: asComponent(QuickPassPanel),
          props: { session, transport, runner: sessionHistory, prefs, ask: promptText, onRepair: repairSpots, onNotice: showNotice, onError: showError, wave, waveTransport, waveRunner: waveHistory },
        };
      case "libraries":
        return {
          component: asComponent(LibrariesPanel),
          props: {
            store: libraries,
            runner: sessionHistory,
            router: fileDrop,
            peaks,
            shortcutFor,
            onAddToSession: (paths: string[]) => void importPaths(paths).catch(showError),
            onNotice: showNotice,
            onError: showError,
          },
        };
      case "properties":
        return {
          component: asComponent(PropertiesPanel),
          props: {
            session,
            onEdit: editClips,
            onError: showError,
            onFitPlan: (id: string, seconds: number) => planFit(seconds, id),
            onFitApply: (id: string, plan: FitPlan) => applyFit(plan, id),
            onStretchTo: (id: string, seconds: number, keepPitch: boolean, toSelection: boolean) => applyStretch(seconds, keepPitch, toSelection, id),
            selectionSeconds: () => {
              const s = timeSel();
              const d = session.current;
              return s && d ? (s.end - s.start) / d.sample_rate : null;
            },
          },
        };
      case "playlist":
        return {
          component: asComponent(PlaylistPanel),
          props: { session, transport, runner: sessionHistory, onExport: (items: MarkerDoc[]) => void exportPlaylist(items).catch(showError), onError: showError },
        };
      case "metadata":
        return {
          component: asComponent(MetadataPanel),
          props: { prefs, router: fileDrop, ask: promptText, openPath: () => waveFile.current()?.path ?? null, onNotice: showNotice, onError: showError },
        };
      case "markers":
        return {
          component: asComponent(MarkersPanel),
          props: { session, transport, runner: sessionHistory, actions, onError: showError, wave, waveRunner: waveHistory, waveTransport, waveFile },
        };
      case "review":
        return {
          component: asComponent(ReviewPanel),
          props: { session, transport, runner: sessionHistory, actions, onError: showError, wave, waveRunner: waveHistory, waveTransport, waveFile },
        };
      case "editor":
        return {
          component: asComponent(EditorPanel),
          props: {
            onShowChain: () => dock.show("voice-chain"),
            autoTake,
            session,
            runner: sessionHistory,
            peaks,
            transport,
            router: fileDrop,
            actions,
            shortcutFor,
            onError: showError,
            onPlaceFiles: (paths: string[], trackId: string | null, at: number) =>
              void placeFiles(paths, trackId, at).catch(showError),
            onOpenSingle: (path: string) => void openAudio([path]).catch(showError),
            isStartupSession: () => session.isScratch(),
            sessions: sessionRows,
            onSwitchSession: (id: string) => void files.switchTo(id).then(() => actions.run("view.editor.multitrack")).catch(showError),
            onCloseSession: (id: string) => void closeSessionRow(id).catch(showError),
            prompt: promptText,
            wave,
            waveFile,
            waveTransport,
            onWaveLevel: (db: number) => void waveAmplify(db).catch(showError),
            onWaveMarkerEdit: (label: string, op: Op) => void waveEdit(label, op).catch(showError),
          },
        };
      default: {
        const def = panelDef(id);
        return {
          component: asComponent(PendingPanel),
          props: { title: def?.title ?? id, note: def?.pending ?? "Not built yet." },
        };
      }
    }
  }

  const KEY_WORKSPACE = "workspace.current";
  let wsState: WorkspaceState = { current: "default", items: [] };
  /** The same list, for the workspace switcher in the title row. */
  let wsView = $state<WorkspaceState>({ current: "default", items: [] });
  const dock = new DockController({
    content,
    workspaces: { list: workspaceList, get: workspaceGet, put: workspacePut, remove: workspaceDelete },
    currentId: () => prefs.string(KEY_WORKSPACE, "default"),
    setCurrentId: (id) => prefs.set(KEY_WORKSPACE, id),
    ready: () => prefs.load(),
    onError: showError,
  });  // The window is put back to its saved size a moment after start; the layout waits for that (see holdSaves).
  if (isTauri()) dock.holdSaves();


  let aboutOpen = $state(false);
  let logOpen = $state(false);
  let guideOpen = $state(false);
  function closeWelcome() {
    welcomeOpen = null;
    settings.set({ ...settings.current, welcomeRev: WELCOME_REV });
  }
  let welcomeOpen = $state<WelcomePlan | null>(null);
  let updateInfo = $state<UpdateInfo | null>(null);
  let updateOpen = $state(false);
  /** The small corner notice after an automatic check finds a newer version. */
  let updateToast = $state(false);
  let updateBusy = $state(false);

  /**
   * Looks for a newer version. A click (manual) always answers; the weekly
   * check only shows a line when something is found and says nothing on failure.
   */
  async function checkUpdate(manual: boolean) {
    if (updateBusy) return;
    updateBusy = true;
    let autoInstall = false;
    try {
      const found = await updateCheck();
      settings.set({ ...settings.current, lastUpdateCheck: Date.now() });
      if (!found) {
        if (manual) showNotice(`You have the latest version${info?.version ? ` (${info.version})` : ""}.`);
        return;
      }
      updateInfo = found;
      if (manual) updateOpen = true;
      else if (settings.current.updateAutoInstall && found.canInstall) autoInstall = true;
      else updateToast = true;
    } catch (e) {
      if (manual) showNotice(`Could not check for updates: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      updateBusy = false;
    }
    // Chosen in Settings > Privacy. Asks about unsaved work first, as File > Exit does.
    if (autoInstall && updateInfo) {
      showNotice(`Installing version ${updateInfo.version} and restarting...`);
      await installUpdate();
      // Declined or failed: fall back to the corner notice instead of staying silent.
      if (!updateBusy) updateToast = true;
    }
  }

  async function installUpdate() {
    if (updateBusy) return;
    // Same unsaved-work questions as File > Exit; the update restarts the app.
    if (!(await confirmCloseAll())) return;
    updateBusy = true;
    try {
      files.stopAutosave();
      await prefs.flush();
      await updateInstall();
    } catch (e) {
      updateBusy = false;
      showNotice(`The update did not install: ${e instanceof Error ? e.message : String(e)}`);
    }
  }
  let shortcutsOpen = $state(false);

  const shortcutFor = (id: string) => keymap.displayFor(id);

  function saveKeymap() {
    saveKeymapOverrides(keymap.getOverrides()).catch((e: unknown) =>
      showError(`Shortcuts could not be saved: ${String(e)}`),
    );
  }
  let openPanels: ReadonlySet<PanelId> = new Set();
  let body = $state<HTMLElement | null>(null);

  /** What Delete, Select All and Deselect do in each area of the window. */
  interface AreaOps {
    deleteLabel: string;
    selected(): number;
    total(): number;
    remove(): Promise<void> | void;
    selectAll(): void;
    deselect(): void;
  }

  /** Files > Remove: the picked files, and their clips if the user says so. */
  async function removeFiles(ids: string[]): Promise<void> {
    const used = usedMedia();
    const inUse = ids.filter((id) => used.has(id));
    const doc = session.current;
    if (inUse.length === 0 || !doc) return mediaPool.remove(ids, sessionHistory);
    // Files on the timeline: remove them with their clips (one undo step), or keep those.
    const clipIds = doc.tracks.flatMap((t) => t.clips.filter((c) => inUse.includes(c.media_id)).map((c) => c.id));
    const n = inUse.length;
    const choice = await ask(
      "Files in use",
      `${n === 1 ? "This file is" : `${n} of these files are`} used by ${clipIds.length} ${clipIds.length === 1 ? "clip" : "clips"} on the timeline. Remove ${n === 1 ? "it" : "them"} and ${clipIds.length === 1 ? "that clip" : "those clips"} too?`,
      [
        { label: "Remove with Clips", value: "all" },
        { label: ids.length > n ? "Keep Those, Remove the Rest" : "Keep It", value: "keep" },
        { label: "Cancel", value: "cancel" },
      ],
    );
    if (choice === "cancel" || choice === null) return;
    if (choice === "keep") return mediaPool.remove(ids.filter((id) => !used.has(id)), sessionHistory);
    const files = mediaPool.removeCommand(ids);
    const parts = [session.command("Remove Clips", { op: "remove_clips", ids: clipIds }), ...(files ? [files] : [])];
    const label = ids.length === 1 ? "Remove File and Clips" : `Remove ${ids.length} Files and Clips`;
    await sessionHistory.execute(new CompoundCommand(label, parts));
    editor.selectClips([]);
  }

  /**
   * Runs `remove`, then closes the Waveform editor's file if it was one of
   * the removed files (asking first when it has unsaved edits).
   */
  async function closeWaveIfRemoved(ids: readonly string[], remove: () => Promise<void>): Promise<void> {
    const open = waveFile.current();
    const target = open && !open.untitled ? open.path.toLowerCase() : null;
    const hit = target !== null && ids.some((id) => mediaPool.get(id)?.path.toLowerCase() === target);
    await remove();
    const gone = hit && !mediaPool.current.items.some((i) => i.path.toLowerCase() === target);
    if (gone && (await confirmWaveDiscard())) await closeWaveFile();
  }

  const AREA_OPS: Record<NonNullable<Area>, AreaOps> = {
    files: {
      deleteLabel: "Remove from Session",
      selected: () => mediaPool.current.selected.size,
      total: () => mediaPool.size,
      remove: async () => {
        const ids = [...mediaPool.current.selected];
        await closeWaveIfRemoved(ids, () => removeFiles(ids));
      },
      selectAll: () => mediaPool.selectAll(),
      deselect: () => mediaPool.setSelection([]),
    },
    multitrack: {
      // A picked gap (a click on empty track space) is what Delete closes when no clips are selected.
      get deleteLabel() {
        const e = editor.current();
        return e.selectedGap && e.selectedClips.size === 0 ? "Close Gap" : "Delete Clips";
      },
      selected: () => editor.current().selectedClips.size + (editor.current().selectedGap ? 1 : 0),
      total: () => (session.current?.tracks ?? []).reduce((n, t) => n + t.clips.length + (t.midi_clips?.length ?? 0), 0),
      remove: async () => {
        const doc = session.current;
        const gap = editor.current().selectedGap;
        if (gap && editor.current().selectedClips.size === 0) {
          await closeGapAt(gap.trackId, gap.at);
          return;
        }
        const ids = [...editor.current().selectedClips];
        if (!ids.length || !doc) return;
        const ops = deleteClipsOps(doc, new Set(ids));
        if (!ops.length) return;
        await session.edit(ids.length === 1 ? "Delete Clip" : `Delete ${ids.length} Clips`, ops.length === 1 ? ops[0]! : { op: "batch", ops }, sessionHistory);
        editor.selectClips([]);
      },
      selectAll: () => {
        const doc = session.current;
        if (doc) editor.selectClips([...doc.tracks.flatMap((t) => t.clips.map((c) => c.id)), ...allMidiClipIds(doc)]);
      },
      deselect: () => {
        editor.selectClips([]);
        const v = session.current?.view;
        if (v?.selection) session.setView({ ...v, selection: null });
      },
    },
    // Edit actions reach the Waveform editor through overlays; these are the fallbacks.
    waveform: {
      deleteLabel: "Delete Selection",
      selected: () => 0,
      total: () => 0,
      remove: () => {},
      selectAll: () => {},
      deselect: () => {},
    },
    batch: {
      deleteLabel: "Remove from List",
      selected: () => batchUi()?.selected() ?? 0,
      total: () => batchUi()?.total() ?? 0,
      remove: () => batchUi()?.remove(),
      selectAll: () => batchUi()?.selectAll(),
      deselect: () => batchUi()?.deselect(),
    },
    libraries: {
      deleteLabel: "Remove from Library",
      selected: () => libraries.current.selected.size,
      total: () => libraries.shownItems().length,
      remove: () => libraries.removeItems([...libraries.current.selected], sessionHistory),
      selectAll: () => libraries.setSelection(libraries.shownItems().map((i) => i.id)),
      deselect: () => libraries.setSelection([]),
    },
  };

  const areaOps = (): AreaOps | null => {
    const a = currentArea();
    return a ? AREA_OPS[a] : null;
  };
  const AREA_FIRST = "Click in the Files panel, Libraries, or the Editor first.";

  const actions = new ActionRegistry();

  // Waveform editor. Edits act on the selection; Amplify and Normalize
  // act on the whole file when nothing is selected.
  const inWave = () => editor.current().mode === "waveform";
  // Effects menu: adds an effect to the Voice Chain of the one selected
  // clip, or else the selected track, and shows the panel.
  const FX_MENU = [
    "vox_strip",
    "dynamics",
    "limiter",
    "breath_gate",
    "deesser",
    "plosive",
    "speech_leveler",
    "parametric_eq",
    "hum_cut",
    "gain",
    "noise_reducer",
    "noise_print",
    "sound_eraser",
    "hiss_reducer",
    "room_reducer",
    "click_repair",
    "clip_repair",
    "dc_offset",
    "band_eq_10",
    "band_eq_20",
    "band_eq_30",
    "curve_eq",
    "precision_filter",
    "notch",
    "pitch_shift",
    "echo",
    "center_remover",
    "center_extract",
    "dynamics_curve",
    "phase_rotate",
    "convolution_reverb",
    "multiband",
    "expander",
    "dynamics_suite",
    "room-reverb",
    "tape-delay",
    "chorus",
    "flanger",
    "phaser",
    "distortion",
    "channel-mixer",
    "stereo-expander",
  ];
  function fxTarget(): { target: EffectTarget; chain: EffectChainDoc | undefined; name: string; wave?: boolean } | null {
    if (inWave()) {
      const t = wave.current?.tracks[0];
      return t ? { target: { kind: "track", id: t.id }, chain: t.effects, name: "the preview chain", wave: true } : null;
    }
    const d = session.current;
    const ed = editor.current();
    if (!d) return null;
    if (ed.selectedClips.size === 1) {
      const id = [...ed.selectedClips][0]!;
      for (const t of d.tracks) {
        const c = t.clips.find((x) => x.id === id);
        if (c) return { target: { kind: "clip", id }, chain: c.effects, name: c.name };
      }
    }
    const t = d.tracks.find((x) => x.id === ed.selectedTrack);
    return t ? { target: { kind: "track", id: t.id }, chain: t.effects, name: t.name } : null;
  }
  let fxCatalog: EffectInfo[] | null = null;
  // Loaded up front so the Effects menu's search finds everything the first time.
  void effectsCatalog()
    .then((c) => (fxCatalog ??= c))
    .catch(() => {});
  /** Effect plug-ins for Effects > Plug-ins (instruments are picked on MIDI tracks). */
  let menuPlugins: MenuPlugin[] = [];
  /** Effects > VST3 and CLAP: the scanned effect plug-ins, by type and by maker, as in the Audio FX Add list. */
  function vst3Popup(): PopupList {
    const items = vst3Items(fxCatalog ?? [], menuPlugins, (id) => void addEffectFromMenu(id)) as ContextItem[];
    if (!items.length) return { items, reason: "No plug-ins found yet. Scan for them in Effects > Plug-in Manager." };
    if (!fxTarget()) return { items: [], reason: inWave() ? "Open a file in the Waveform editor first." : "Select a track or one clip first." };
    return { items };
  }

  /** The Effects menu's search box: built-in effects and plug-ins by name, added like the menu's own entries. */
  const effectsMenuSearch = {
    placeholder: "Search effects and plug-ins",
    find: (q: string): ContextItem[] => {
      const reason = fxTarget() ? null : inWave() ? "Open a file in the Waveform editor first." : "Select a track or one clip first.";
      return (effectSearch(fxCatalog ?? [], menuPlugins, (id) => void addEffectFromMenu(id))(q) as ContextItem[]).map((r) => (r.kind === "item" && reason ? { ...r, disabled: true, reason } : r));
    },
  };

  async function addEffectFromMenu(effect: string, values?: Record<string, number>) {
    const at = fxTarget();
    if (!at) return;
    fxCatalog ??= await effectsCatalog();
    const info = fxCatalog.find((e) => e.id === effect);
    if (!info) return;
    const made = newSlot(info, uuid());
    const slot = values ? { ...made, params: { ...made.params, ...values } } : made;
    const next = addSlot(chainOf(at.chain), slot);
    if (!next) {
      showNotice("That Voice Chain is full: it holds 16 effects.");
      return;
    }
    const op = { op: "set_effects", target: at.target, chain: next } as const;
    // In the Waveform editor the chain is a preview, not an edit; Apply in the panel writes it.
    if (at.wave) await wave.apply(op);
    else await session.edit(`Add ${info.name}`, op, sessionHistory);
    if (settings.current.openChainOnAdd) dock.show("voice-chain");
    effectWindowRequest.set(slot.id);
    showNotice(at.wave ? `Added ${info.name}. Save writes it into the file; bypass the chain to save without it.` : `Added ${info.name} to ${at.name}.`);
  }

  let stepStreak = 0;
  let stepAt = 0;
  const waveIsOpen = () => inWave() && waveFile.current() !== null;
  const waveFocus = () => waveIsOpen() && currentArea() !== "files" && currentArea() !== "libraries";
  const waveSel = (): [number, number] | null => {
    const d = wave.current;
    const s = d?.view.selection;
    return d && s ? clampRange(d, s.start, s.end) : null;
  };
  const waveAll = (): [number, number] | null => {
    const d = wave.current;
    return d ? (waveSel() ?? clampRange(d, 0, sessionEnd(d))) : null;
  };
  const NEED_WAVE_SEL = "Drag across the waveform to select audio first.";
  let waveBoard: WaveBoard | null = null;
  /** Copy in the Waveform editor: with one channel on, the copy remembers which. */
  function copyOf(r: readonly [number, number]): WaveBoard | null {
    const b = copyRange(wave.current!, r[0], r[1]);
    const one = (wave.current?.media[0]?.channels ?? 1) > 1 ? oneChannel(get(waveChannels)) : null;
    return b && one !== null ? { ...b, channel: one } : b;
  }

  /**
   * Runs a Waveform editor edit. With `range` and only one channel of a
   * stereo file on, the edit reaches that channel alone (or as `take`
   * says): the core renders the range and the other channel keeps what
   * it had.
   */
  async function waveEdit(label: string, op: Op | null, range?: readonly [number, number], take?: ChannelTake | null, suffix?: string): Promise<boolean> {
    if (!op) return false;
    const d = wave.current;
    const how = take !== undefined ? take : editTake(get(waveChannels));
    if (range && how && d && (d.media[0]?.channels ?? 1) > 1) {
      try {
        const res = await waveChannelEdit(op, range[0], range[1], how);
        const one = replaceRange(wave.current ?? d, res.start, res.end, res.media, label, uuid);
        if (!one) return false;
        op = one;
        label += suffix ?? channelLabel(get(waveChannels));
      } catch (e) {
        showError(e);
        return false;
      }
    }
    await wave.edit(label, op, waveHistory);
    return true;
  }
  /** Whether some channels of the Waveform editor's file are switched off. */
  const oneWaveChannel = () => (wave.current?.media[0]?.channels ?? 1) > 1 && someOff(get(waveChannels));

  /** I, O, Shift+I and Shift+O in the Waveform editor: move one end of the selection, leave the playhead alone. */
  function waveInOut(change: (sel: Span, d: SessionDoc) => Span) {
    const d = wave.current;
    if (!d) return;
    const s = waveSel();
    const next = change(s ? { start: s[0], end: s[1] } : null, d);
    waveSetSelection(next ? [next.start, next.end] : null);
  }

  /** The same four commands in the Multitrack editor. */
  function sessionInOut(change: (sel: Span) => Span) {
    const v = session.current?.view;
    if (!v) return;
    session.setView({ ...v, selection: change(v.selection ?? null) });
  }

  function waveSetSelection(sel: [number, number] | null, playhead?: number) {
    const d = wave.current;
    if (!d) return;
    wave.setView({
      ...d.view,
      selection: sel ? { start: sel[0], end: sel[1] } : null,
      playhead: Math.max(0, Math.round(playhead ?? d.view.playhead)),
    });
  }

  const wavePlayhead = () => (waveTransport.current.playing ? waveTransport.current.position : (wave.current?.view.playhead ?? 0));
  const waveName = () => waveFile.current()?.path.split(/[\\/]/).pop() ?? "the file";

  /** Asks about unsaved Waveform edits. False means stop. */
  async function confirmWaveDiscard(): Promise<boolean> {
    if (!waveFile.current() || !waveHistory.current.dirty) return true;
    const v = await askUnsaved(`Save changes to ${waveName()}?`);
    if (v === "cancel") return false;
    if (v === "save") return saveWave(false);
    return true;
  }

  /** Opens a file in the Waveform editor and shows it. */
  async function openInWaveform(path: string, stream?: number) {
    // The video a chosen stream belongs to still shows its picture while that stream is edited.
    const videoSource = stream !== undefined ? path : null;
    // A chosen audio stream of a video opens as its own file: the sound is copied out of the video
    // to the working folder, so the editor holds exactly that stream and not the default one.
    if (stream !== undefined) {
      try {
        const info = await probeMedia(sourceKey(path, stream));
        const streams = await mediaAudioStreams(path).catch(() => []);
        const meta = streams.find((x) => x.id === stream) ?? streams[stream];
        const base = (path.split(/[\\/]/).pop() ?? "audio").replace(/\.[^.]+$/, "");
        const label = (meta?.name ?? "").trim() || (meta?.language ?? "").trim() || `Audio ${stream + 1}`;
        path = await cacheStreamCopy(path, stream, info.length, `${base} - ${label}`);
      } catch (e) {
        showError(e);
        return;
      }
    }
    // The file open now is set aside with its edits, not closed.
    await transport.stop();
    // A video opened from the Files panel also shows its picture in the Video panel.
    if (isVideoFile(path)) void attachVideo(path);
    else if (videoSource && isVideoFile(videoSource)) void attachVideo(videoSource);
    try {
      await openWaveFile(path);
    } catch (e) {
      showError(e);
      return;
    }
    editor.setMode("waveform");
    dock.show("editor");
    actions.invalidate();
  }

  /** Saves the Waveform editor's file. Returns false if cancelled or failed. */
  /** The Waveform editor's selection as a new file: opens the format dialog, then writes only that part. */
  let waveSelReq = $state<{ initial: ExportSettings; scopes: ExportScopeInfo[]; source: { sampleRate: number; channels: number; bitDepth: number }; range: [number, number]; markerCount: number } | null>(null);
  function openSaveSelection() {
    const f = waveFile.current();
    const doc = wave.current;
    const sel = doc?.view.selection;
    if (!f || !doc || !sel || sel.end <= sel.start || exporting) return;
    const saved = prefs.raw(KEY_EXPORT) as { format?: unknown; folder?: unknown } | null;
    const cut = Math.max(f.path.lastIndexOf("/"), f.path.lastIndexOf("\\"));
    const own = cut > 0 ? f.path.slice(0, cut) : "";
    const inRange = doc.markers.filter((m) => m.position >= sel.start && m.position < sel.end).length;
    waveSelReq = {
      initial: {
        scope: "selection",
        name: `${fileSafe(waveName().replace(/\.[^.]+$/, ""))} Selection`,
        folder: own || (typeof saved?.folder === "string" ? saved.folder : ""),
        format: sanitizeFormat(saved?.format),
        formats: sanitizeMemory((saved as { formats?: unknown } | null)?.formats),
        addToFiles: false,
        chapters: false,
        markers: false,
        verify: false,
        normalize: "",
      },
      scopes: [{ scope: "selection", label: "Selection", seconds: (sel.end - sel.start) / doc.sample_rate, reason: "Select a part of the file first." }],
      source: { sampleRate: doc.sample_rate, channels: 2, bitDepth: doc.bit_depth },
      range: [sel.start, sel.end],
      markerCount: inRange,
    };
  }
  async function finishSaveSelection(v: ExportSettings | null) {
    const req = waveSelReq;
    waveSelReq = null;
    if (!v || !req) return;
    const was = prefs.raw(KEY_EXPORT) as Record<string, unknown> | null;
    prefs.set(KEY_EXPORT, { ...(was ?? {}), format: v.format, formats: v.formats, folder: v.folder });
    const sep = v.folder.includes("\\") ? "\\" : "/";
    const path = `${v.folder.replace(/[\\/]+$/, "")}${sep}${fileSafe(v.name)}.${extensionOf(v.format.kind)}`;
    const open = waveFile.current()?.path ?? "";
    if (path.toLowerCase() === open.toLowerCase()) {
      showError("That is the open file. Pick another name so the original is not replaced.");
      return;
    }
    const [exists] = await pathsExist([path]);
    if (exists) {
      const ok = await ask("Replace the file?", `${path.split(/[\\/]/).pop()} already exists in that folder.`, [
        { label: "Replace", value: "yes", primary: true },
        { label: "Cancel", value: "no" },
      ]);
      if (ok !== "yes") return;
    }
    exporting = { title: "Saving the selection", progress: 0 };
    let off: (() => void) | null = null;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (exporting) exporting = { ...exporting, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
      });
      await waveSaveSelection(path, req.range[0], req.range[1], v.format, v.markers === true);
      showNotice(`Saved ${path.split(/[\\/]/).pop()}. The open file is unchanged.`);
    } catch (e) {
      showError(e);
    } finally {
      off?.();
      exporting = null;
      actions.invalidate();
    }
  }

  /** Save Audio As: the same format dialog as Save Selection As, for the whole file. */
  let waveAsReq = $state<{ initial: ExportSettings; scopes: ExportScopeInfo[]; source: { sampleRate: number; channels: number; bitDepth: number } } | null>(null);
  function openSaveAs() {
    const f = waveFile.current();
    const doc = wave.current;
    if (!f || !doc || exporting) return;
    const saved = prefs.raw(KEY_EXPORT) as { format?: unknown; folder?: unknown } | null;
    const cut = Math.max(f.path.lastIndexOf("/"), f.path.lastIndexOf("\\"));
    const own = cut > 0 ? f.path.slice(0, cut) : "";
    waveAsReq = {
      initial: {
        scope: "all",
        name: fileSafe(waveName().replace(/\.[^.]+$/, "")),
        folder: own || (typeof saved?.folder === "string" ? saved.folder : ""),
        format: sanitizeFormat(saved?.format),
        formats: sanitizeMemory((saved as { formats?: unknown } | null)?.formats),
        addToFiles: false,
        chapters: false,
        markers: false,
        verify: false,
        normalize: "",
      },
      scopes: [{ scope: "all", label: "Whole file", seconds: sessionEnd(doc) / doc.sample_rate, reason: "" }],
      source: { sampleRate: doc.sample_rate, channels: 2, bitDepth: doc.bit_depth },
    };
  }
  async function finishSaveAs(v: ExportSettings | null) {
    const req = waveAsReq;
    waveAsReq = null;
    if (!v || !req) return;
    const was = prefs.raw(KEY_EXPORT) as Record<string, unknown> | null;
    prefs.set(KEY_EXPORT, { ...(was ?? {}), format: v.format, formats: v.formats, folder: v.folder });
    const sep = v.folder.includes("\\") ? "\\" : "/";
    const path = `${v.folder.replace(/[\\/]+$/, "")}${sep}${fileSafe(v.name)}.${extensionOf(v.format.kind)}`;
    const open = waveFile.current()?.path ?? "";
    if (path.toLowerCase() !== open.toLowerCase()) {
      const [exists] = await pathsExist([path]);
      if (exists) {
        const ok = await ask("Replace the file?", `${path.split(/[\\/]/).pop()} already exists in that folder.`, [
          { label: "Replace", value: "yes", primary: true },
          { label: "Cancel", value: "no" },
        ]);
        if (ok !== "yes") return;
      }
    }
    await saveWave(true, { path, format: v.format });
  }

  async function saveWave(as: boolean, choice?: { path: string; format: OutputFormat }): Promise<boolean> {
    const f = waveFile.current();
    if (!f || exporting) return false;
    const cut = Math.max(f.path.lastIndexOf("/"), f.path.lastIndexOf("\\"));
    const folder = cut > 0 ? f.path.slice(0, cut) : null;
    const stemName = waveName().replace(/\.[^.]+$/, "");
    let path: string | null = null;
    // The optional guard: Save over the original file asks first (an MP3 re-encode has its own question below).
    if (!choice && !as && savesInPlace(f) && settings.current.askBeforeSave && f.format.toUpperCase() !== "MP3") {
      const ok = await ask("Save over the original?", `Saving writes your changes into ${waveName()}. Use Save Audio As to keep the original.`, [
        { label: "Save", value: "yes", primary: true },
        { label: "Cancel", value: "no" },
      ]);
      if (ok !== "yes") return false;
    }
    if (choice) {
      path = choice.path;
    } else if (as || !savesInPlace(f)) {
      const why = !as && !savesInPlace(f) ? `Save ${f.format || "this file"} as WAV, FLAC, MP3, AAC, Ogg or Opus` : "Save Audio As";
      path = await exportPickPath(stemName, folder, why, kindOfPath(f.path) ?? "wav", true);
      if (!path) return false;
      if (kindOfPath(path) === null) path = `${path}.wav`;
      const lossyKind = kindOfPath(path);
      if (lossyKind !== null && isLossy(lossyKind)) {
        const name = { mp3: "MP3", ogg: "Ogg Vorbis", opus: "Opus" }[lossyKind as string] ?? "AAC";
        const ok = await ask(`Save as ${name}?`, `${name} is lossy: fine for publishing, but keep a WAV or FLAC copy if you'll edit it again.`, [
          { label: `Save ${name}`, value: "yes", primary: true },
          { label: "Cancel", value: "no" },
        ]);
        if (ok !== "yes") return false;
      }
    } else if (f.format.toUpperCase() === "MP3" && settings.current.askBeforeReencode) {
      const ok = await ask(
        "Re-encode the MP3?",
        `Saving ${waveName()} encodes it as MP3 again, which loses a little quality each time. Use Save Audio As and pick WAV or FLAC to keep full quality.`,
        [
          { label: "Save MP3", value: "yes", primary: true },
          { label: "Cancel", value: "no" },
        ],
      );
      if (ok !== "yes") return false;
    }
    if (path === null && session.current?.media.some((m) => m.path === f.path)) {
      const ok = await ask(
        "Save over the original?",
        `Clips in the session play ${waveName()}, so saving changes them too. To keep them as they are, cancel and use Clip > Make Unique Copy first, or use Save As.`,
        [
          { label: "Save", value: "yes", primary: true },
          { label: "Cancel", value: "no" },
        ],
      );
      if (ok !== "yes") return false;
    }
    // Save writes the Voice Chain into the file, unless the chain is bypassed.
    // One undo step takes the applied chain back out.
    const pending = chainOf(wave.current?.tracks[0]?.effects);
    if (pending.enabled && pending.slots.some((x) => x.enabled)) {
      try {
        await applyWaveChain(pending, true);
      } catch (e) {
        showError(e);
        return false;
      }
    }
    exporting = { title: "Saving audio", progress: 0 };
    let off: (() => void) | null = null;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (exporting) exporting = { ...exporting, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
      });
      const markerCount = wave.current?.markers.length ?? 0;
      await saveWaveFile(path, null, choice?.format ?? null);
      const saved = waveFile.current()?.path ?? f.path;
      // MP3, AAC, FLAC, M4A, Ogg and Opus carry chapters inside the file (WAV keeps its markers as cue points). Written before the peaks and the
      // session read the file again, so they see the finished file.
      const saveDoc = wave.current;
      const chapters = saveDoc && /\.(mp3|aac|flac|m4a|ogg|opus)$/i.test(saved) ? embedList(saveDoc.markers, saveDoc.sample_rate, null) : [];
      let added = chapters.length;
      if (saveDoc && added > 0) {
        const totalMs = Math.round((sessionEnd(saveDoc) / saveDoc.sample_rate) * 1000);
        await exportEmbedChapters(saved, chapters, totalMs).catch((e) => {
          added = 0;
          showError(e);
        });
      }
      peaks.invalidate(saved);
      exactSamples.forget(saved);
      await syncSessionMedia(saved);
      const keepsMarkers = /\.wave?$/i.test(saved);
      const left = keepsMarkers ? 0 : markerCount - added;
      const chapterNote = added > 0 ? ` ${added} ${added === 1 ? "chapter" : "chapters"} added.` : "";
      const leftNote = left > 0 ? ` ${left} other ${left === 1 ? "marker stays" : "markers stay"} only while it is open: only WAV files store them.` : "";
      showNotice(`Saved ${saved.split(/[\\/]/).pop()}.${chapterNote}${leftNote}`);
      return true;
    } catch (e) {
      showError(e);
      return false;
    } finally {
      off?.();
      exporting = null;
      actions.invalidate();
    }
  }

  /**
   * Back to the Multitrack editor with unsaved Waveform editor changes to
   * a file the session uses: the session plays files as saved on disk, so
   * offer to save them now.
   */
  // Recording automation: a take runs from Play to Stop, taking the moves of tracks and buses in Write, Latch or Touch.
  const autoTake = new AutoTake({
    doc: () => session.current,
    position: () => transport.current.position,
    thin: () => settings.current.autoThinPercent / 100,
    applyDirect: (op) => session.apply(op),
    commit: (label, op) => session.edit(label, op, sessionHistory),
    live: (owner, target, value) => void automationLive(owner, target, value).catch(() => {}),
    clearLive: () => void automationLiveClear().catch(() => {}),
    catalog: () => fxCatalog ?? [],
  });
  // Hardware controllers (MIDI fader boxes and surfaces) run the same edits the mouse does.
  const controller = new Controller({
    doc: () => session.current,
    edit: (label, op) => session.edit(label, op, sessionHistory),
    autoTake,
    runAction: (id) => void actions.run(id),
    send: (port, messages) => void controllerSend(port, messages).catch(() => {}),
    feedback: () => settings.current.controllerFeedback,
    ports: () => settings.current.controllerPorts,
  });
  let controllersOpen = $state(false);
  $effect(() => {
    let last = "";
    const stop = settings.subscribe((s) => {
      controller.setBindings(s.controllerBindings);
      // Bindings, devices or the feedback switch changed: show the surface where things are now.
      const now = JSON.stringify([s.controllerBindings, s.controllerPorts, s.controllerFeedback]);
      if (now !== last) {
        last = now;
        controller.sync(true);
      }
    });
    // Mouse moves, automation, undo and track changes all reach the surface.
    const offSession = session.subscribe(() => controller.sync());
    return () => {
      stop();
      offSession();
    };
  });
  // Settings > Editing: new markers join the clip under them.
  $effect(() => {
    session.autoAttachMarkers = settings.current.attachMarkersToClips;
  });
  // Listen to the chosen devices, and look at what they sent many times a second while any are open.
  $effect(() => {
    let names: string[] = [];
    let timer: ReturnType<typeof setInterval> | null = null;
    let busy = false;
    const poll = async () => {
      if (busy) return;
      busy = true;
      try {
        for (const m of await controllerEvents()) controller.handle(m);
      } catch {
        // The device went away; the next refresh in the dialog shows it.
      } finally {
        busy = false;
      }
    };
    const stop = settings.subscribe((s) => {
      const want = s.controllerPorts;
      if (want.join("\n") === names.join("\n")) return;
      names = [...want];
      void controllerOpen(names).catch(() => []);
      if (names.length > 0 && !timer) timer = setInterval(() => void poll(), 25);
      if (names.length === 0 && timer) {
        clearInterval(timer);
        timer = null;
      }
    });
    return () => {
      stop();
      if (timer) clearInterval(timer);
    };
  });
  let dropouts = $state(0);
  $effect(() =>
    transport.subscribe((t) => {
      dropouts = t.dropouts ?? 0;
      if (!t.playing && !take && !savingTake && padHits.length > 0) void landPads().catch(showError);
    }),
  );
  // The assistant bridge follows its two switches. If the pipe cannot open, both go back off and the reason is shown.
  // `settings` is a plain store, not reactive state, so this listens to it: an $effect over settings.current
  // would run once at start, before the saved switches load, and never again.
  $effect(() => {
    if (!isTauri()) return;
    let last = "";
    return settings.subscribe((s) => {
      const read = s.assistantRead;
      const change = s.assistantChange;
      const key = `${read}/${change}`;
      if (key === last) return;
      last = key;
      void assistantConfigure(read, change).catch((e: unknown) => {
        if (read || change) settings.set({ ...settings.current, assistantRead: false, assistantChange: false });
        showNotice(`The assistant bridge could not start: ${String(e)}`);
      });
    });
  });
  // The video playback log follows its Settings switch (same reason as above: listen to the store).
  $effect(() => {
    if (!isTauri()) return;
    let last: boolean | null = null;
    return settings.subscribe((s) => {
      if (s.videoLog === last) return;
      if (last === null && !s.videoLog) {
        last = false;
        return;
      }
      last = s.videoLog;
      void videoSetLog(s.videoLog).catch((e: unknown) => showNotice(`The video log could not change: ${String(e)}`));
    });
  });
  // Tool calls from an assistant. The core has already checked the switches and the token; this answers reads, and changes when that switch is on.
  $effect(() => {
    if (!isTauri()) return;
    let stop: (() => void) | null = null;
    let gone = false;
    const view = {
      session: () => session.current,
      playhead: () => transport.current.position,
      selectedClips: () => [...get(editor).selectedClips],
      selectedTrack: () => get(editor).selectedTrack,
      selectedMarkers: () => [...get(editor).selectedMarkers],
      history: () => sessionHistory.current,
      actions: () => commandList(),
      loudness: async (r: { clipId: string | undefined }) => {
        const doc = session.current;
        const track = r.clipId ? doc?.tracks.find((t) => t.clips.some((c) => c.id === r.clipId)) : null;
        const rep = await loudnessCheck(track ? { track: track.id, clips: [r.clipId as string], clipOnly: true, dry: true } : {});
        return {
          integrated: rep.integrated,
          range: rep.range,
          truePeak: rep.truePeak,
          samplePeak: rep.samplePeak,
          noiseFloor: rep.noiseFloor,
          seconds: rep.seconds,
        };
      },
    };
    const changeView: ChangeView = {
      session: () => session.current,
      playhead: () => transport.current.position,
      recording: () => get(recording).active,
      newId: () => uuid(),
      edit: async (label, op) => {
        await session.edit(label, op, sessionHistory);
      },
    };
    void onAssistantRequest((req) => {
      const run = (CHANGE_TOOLS as readonly string[]).includes(req.method)
        ? answerChange(req.method, req.params ?? {}, changeView)
        : answerRead(req.method, req.params ?? {}, view);
      run.then(
        (result) => void assistantAnswer(req.id, true, result, null),
        (e: unknown) => void assistantAnswer(req.id, false, null, e instanceof Error ? e.message : String(e)),
      );
    }).then((un) => {
      if (gone) un();
      else {
        stop = un;
        void assistantReady(true);
      }
    });
    return () => {
      gone = true;
      stop?.();
      void assistantReady(false);
    };
  });
  // The window's own timing is measured only while audio plays, for Help > Show Log.
  $effect(() => {
    const update = () => setPerfActive(transport.current.playing || waveTransport.current.playing);
    update();
    const a = transport.subscribe(update);
    const b = waveTransport.subscribe(update);
    return () => {
      a();
      b();
      setPerfActive(false);
    };
  });
  let wasPlaying = false;
  $effect(() =>
    transport.subscribe((t) => {
      if (t.playing === wasPlaying) return;
      wasPlaying = t.playing;
      if (t.playing) autoTake.start();
      else void autoTake.stop().catch(showError);
    }),
  );

  let lastMode = editor.current().mode;
  $effect(() =>
    editor.subscribe((e) => {
      const was = lastMode;
      lastMode = e.mode;
      if (was !== "waveform" || e.mode !== "multitrack") return;
      const f = waveFile.current();
      const doc = session.current;
      if (!f || f.untitled || !doc || !waveHistory.current.dirty) return;
      const key = (p: string) => p.replace(/\\/g, "/").toLowerCase();
      if (!doc.media.some((m) => key(m.path) === key(f.path))) return;
      void ask("Save changes for the session?", `"${f.path.split(/[\\/]/).pop()}" is used in this session. The session plays files as they are saved on disk, so your Waveform editor changes show here once the file is saved.`, [
        { label: "Save", value: "save", primary: true },
        { label: "Not Now", value: "later" },
      ]).then((v) => {
        if (v === "save") void saveWave(false);
      });
    }),
  );

  /**
   * After the Waveform editor saves a file the session also uses, the
   * session learns its new length (for example after recording more in the
   * Waveform editor), and clips that ran to the old end run to the new one.
   */
  async function syncSessionMedia(path: string) {
    const doc = session.current;
    if (!doc) return;
    const key = (p: string) => p.replace(/\\/g, "/").toLowerCase();
    const used = doc.media.filter((m) => key(m.path) === key(path));
    if (!used.length) return;
    // The session may spell the path differently (slashes, case): redraw it under its own spelling too.
    for (const m of used) {
      peaks.invalidate(m.path);
      exactSamples.forget(m.path);
    }
    try {
      const info = await probeMedia(path);
      for (const m of used) {
        if (m.length === info.length && m.sample_rate === info.sampleRate && m.channels === info.channels) continue;
        await session.edit(
          "Update Changed File",
          { op: "set_media", media: { ...m, length: info.length, sample_rate: info.sampleRate, channels: info.channels } },
          sessionHistory,
        );
      }
    } catch (e) {
      showError(e);
    }
  }

  /** Clips of the selected track whose file has two channels. */
  function stereoClipsOfSelected() {
    const d = session.current;
    const t = selectedTrack();
    if (!d || !t) return [];
    return t.clips.filter((c) => d.media.find((m) => m.id === c.media_id)?.channels === 2 && !c.locked);
  }
  /** Sets the Source Channels of every stereo clip on the selected track: swapped, or both sides to center. */
  async function setTrackChannels(label: string, how: "swap" | "mono") {
    const sends =
      how === "swap"
        ? [{ left: 0, right: 1 }, { left: 1, right: 0 }]
        : [{ left: 0.5, right: 0.5 }, { left: 0.5, right: 0.5 }];
    await editClips(label, stereoClipsOfSelected().map((c) => ({ id: c.id, channel_mix: { sends } })));
  }

  /** Selected clips moved one track up (-1) or down (1), or null when they can't all move. */
  function clipsTrackMove(dir: -1 | 1): ClipChange[] | null {
    const d = session.current;
    const sel = editor.current().selectedClips;
    if (!d || sel.size === 0) return null;
    const changes: ClipChange[] = [];
    // Hidden tracks are skipped, the same as the Editor lists them.
    const listed = d.tracks.filter((t) => !t.hidden);
    for (let i = 0; i < listed.length; i++) {
      for (const c of listed[i]!.clips) {
        if (!sel.has(c.id)) continue;
        const to = listed[i + dir];
        if (!to || c.locked) return null;
        changes.push({ id: c.id, track_id: to.id });
      }
    }
    return changes.length ? changes : null;
  }
  async function moveClipsToTrack(dir: -1 | 1) {
    const changes = clipsTrackMove(dir);
    const d = session.current;
    if (!changes || !d) return;
    await session.edit(dir < 0 ? "Move to Track Above" : "Move to Track Below", { op: "set_clips", changes }, sessionHistory);
    const listed = d.tracks.filter((t) => !t.hidden);
    const first = listed.findIndex((t) => t.clips.some((c) => c.id === changes[0]!.id));
    const target = listed[first + dir];
    if (target) editor.selectClips(editor.current().selectedClips, target.id);
  }

  /** "30", "30.5", "0:30.5" or "1:02:03.5" as seconds; null when it is not a time. */
  function parseSeconds(text: string): number | null {
    const parts = text.trim().split(":").map((p) => p.trim());
    if (parts.length === 0 || parts.length > 3 || parts.some((p) => p === "" || !/^\d*\.?\d+$/.test(p))) return null;
    return parts.reduce((acc, p) => acc * 60 + Number(p), 0);
  }

  /** Effects > Pitch and Time > Stretch (Waveform editor): the selection, or the whole file, to a new length. */
  async function waveReverseOrInvert(mode: "reverse" | "invert") {
    const d = wave.current;
    const r = waveAll();
    const t = d?.tracks[0];
    if (!d || !r || !t) return;
    const label = mode === "reverse" ? "Reverse" : "Invert";
    try {
      const res = await waveReverseInvert(r[0], r[1], mode);
      if (wave.current?.tracks[0]?.id !== t.id) return showNotice("You switched files while that was running, so it was not applied.");
      await waveEdit(label, replaceRange(wave.current ?? d, res.start, res.end, res.media, label, uuid), [res.start, res.end]);
    } catch (e) {
      showError(e);
    }
  }

  const KEY_PITCH = "pitch.edit.choices";
  let pitchDialog = $state<{ choices: PitchChoices; scope: string; busy: boolean } | null>(null);

  /** Pitch Tune / Pitch Curve (Waveform editor): opens the dialog on the selection or the whole file. */
  function openPitchEdit(mode: PitchMode) {
    if (!waveAll()) return;
    const saved = sanitizeChoices(prefs.raw(KEY_PITCH) ?? DEFAULT_CHOICES);
    pitchDialog = { choices: { ...saved, mode }, scope: waveSel() ? "the selection" : "the whole file", busy: false };
  }

  async function applyPitchEdit(choices: PitchChoices) {
    const d = wave.current;
    const r = waveAll();
    const t = d?.tracks[0];
    if (!d || !r || !t || !pitchDialog) return;
    prefs.set(KEY_PITCH, choices);
    pitchDialog = { ...pitchDialog, busy: true };
    try {
      const res = await wavePitchEdit(r[0], r[1], editFor(choices));
      if (wave.current?.tracks[0]?.id !== t.id) {
        pitchDialog = null;
        return showNotice("You switched files while that was running, so it was not applied.");
      }
      const label = choices.mode === "tune" ? "Pitch Tune" : "Pitch Curve";
      await waveEdit(label, replaceRange(wave.current ?? d, res.start, res.end, res.media, label, uuid), [res.start, res.end]);
      pitchDialog = null;
      showNotice(describeReport(res.report));
    } catch (e) {
      pitchDialog = pitchDialog ? { ...pitchDialog, busy: false } : null;
      showError(e);
    }
  }

  async function waveStretchTo() {
    const d = wave.current;
    const r = waveAll();
    if (!d || !r) return;
    const rate = d.sample_rate;
    const now = (r[1] - r[0]) / rate;
    const what = waveSel() ? "the selection" : "the whole file";
    const answer = await promptText("Stretch", `New length for ${what}, now ${now.toFixed(3)} s. Seconds, or minutes:seconds. The pitch stays the same.`, now.toFixed(3));
    if (answer === null) return;
    const secs = parseSeconds(answer);
    if (secs === null || secs <= 0) return showNotice("Type a length like 30, 14.99 or 1:02.5.");
    const frames = Math.round(secs * rate);
    if (frames === r[1] - r[0]) return;
    try {
      const res = await waveStretch(r[0], r[1], frames);
      const label = `Stretch to ${secs.toFixed(3)} s`;
      const op = stretchRange(wave.current ?? d, res.start, res.end, res.media, label, uuid);
      if (op) await waveEdit(label, op);
      showNotice(`${label}: ${now.toFixed(3)} s became ${secs.toFixed(3)} s (${((secs / now) * 100).toFixed(1)}%). Changes past about 25% can sound processed.`);
    } catch (e) {
      showError(e);
    }
  }

  /** Effects > Fill with Room Tone: replaces the selection with room tone copied from the quietest part of the file. */
  async function waveRoomToneFill() {
    const d = wave.current;
    const r = waveSel();
    if (!d || !r || exporting) return;
    exporting = { title: "Finding room tone", progress: 0 };
    let off: (() => void) | null = null;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (exporting) exporting = { ...exporting, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
      });
      const res = await waveRoomTone(r[0], r[1]);
      const label = "Fill with Room Tone";
      await waveEdit(label, replaceRange(wave.current ?? d, res.start, res.end, res.media, label, uuid), [res.start, res.end]);
      const secs = (r[1] - r[0]) / d.sample_rate;
      showNotice(`${label}: ${secs.toFixed(2)} s filled with tone from ${(res.sourceStart / d.sample_rate).toFixed(1)} s into the file (${res.sourceDb.toFixed(0)} dBFS). Undo takes it back.`);
    } catch (e) {
      if (String(e) === "Cancelled.") showNotice("Cancelled. Nothing changed.");
      else showError(e);
    } finally {
      off?.();
      exporting = null;
    }
  }

  /** Effects > Fill Single Click: smooths over the selected click from the audio each side. No dialog, so Repeat Last Command can run it on the next click. */
  async function waveFillSingleClick() {
    const d = wave.current;
    const r = waveSel();
    if (!d || !r) return;
    try {
      const texture = get(settings).fillClickTexture;
      const res = await waveFillClick(r[0], r[1], texture);
      const label = texture === "smooth" ? "Fill Single Click (Smooth)" : "Fill Single Click";
      await waveEdit(label, replaceRange(wave.current ?? d, res.start, res.end, res.media, label, uuid), [res.start, res.end]);
    } catch (e) {
      showError(e);
    }
  }

  /** The last Amplify amount, offered again by the next Amplify and repeated by Repeat Last Command without asking. */
  let lastAmplifyDb = 3;
  /** Commands that repeat with what was chosen last time, without opening their dialog again. */
  const quietRepeats = new Map<string, () => Promise<void>>();

  async function waveAmplify(db: number) {
    const d = wave.current;
    const r = waveAll();
    if (!d || !r || !db) return;
    await waveEdit(`Amplify ${db > 0 ? "+" : ""}${db.toFixed(1)} dB`, amplifyRange(d, r[0], r[1], db, uuid), r);
  }

  /** Writes the Waveform preview chain into the selection (or the whole file), then clears the preview. */
  async function applyWaveChain(chain: EffectChainDoc, wholeFile = false) {
    // What was set in a plug-in's own window goes into the chain first, or the apply would use the old settings.
    await pluginSync.captureAll().catch(showError);
    chain = wave.current?.tracks[0]?.effects ?? chain;
    const d = wave.current;
    const r = wholeFile && d ? clampRange(d, 0, sessionEnd(d)) : waveAll();
    const t = d?.tracks[0];
    if (!d || !r || !t) return;
    const label = !wholeFile && waveSel() ? "Apply Voice Chain to Selection" : "Apply Voice Chain";
    if (exporting) {
      showNotice("Wait for the current export to finish.");
      return;
    }
    // Plug-ins can take a while, so show how far along it is and about how long is left.
    const startedAt = Date.now();
    const heading = wholeFile || !waveSel() ? "Applying the Voice Chain to the file" : "Applying the Voice Chain to the selection";
    const timeLeft = (s: number) => (s < 60 ? s + " s" : Math.floor(s / 60) + " min " + (s % 60) + " s");
    exporting = { title: heading, progress: 0 };
    let off: (() => void) | null = null;
    let res: Awaited<ReturnType<typeof waveApplyChain>>;
    try {
      off = await listen<{ done: number; total: number }>("export-progress", (e) => {
        if (!exporting) return;
        const p = e.payload.total > 0 ? e.payload.done / e.payload.total : 0;
        const elapsed = (Date.now() - startedAt) / 1000;
        const left = p >= 0.05 ? Math.max(1, Math.round((elapsed * (1 - p)) / p)) : null;
        exporting = { ...exporting, progress: p, title: left === null ? heading : heading + ", about " + timeLeft(left) + " left" };
      });
      res = await waveApplyChain(chain, r[0], r[1]);
    } catch (e) {
      if (String(e).includes("Cancelled")) {
        showNotice("Apply cancelled. The file was not changed.");
        return;
      }
      throw e;
    } finally {
      off?.();
      exporting = null;
    }
    // The result belongs to the file the job started on. If another file is open now, do not apply it there.
    if (wave.current?.tracks[0]?.id !== t.id) {
      showNotice("You switched files while the effect was running, so it was not applied. Stay on the file until it finishes. To process many files, use Batch Convert.");
      return;
    }
    await waveEdit(label, replaceRange(wave.current ?? d, res.start, res.end, res.media, label, uuid), [res.start, res.end]);
    await wave.apply({ op: "set_effects", target: { kind: "track", id: t.id }, chain: chainOf(null) });
    if (!wholeFile) showNotice(`${label}: done. Undo takes it back.`);
  }

  /** Spectral edit on the current spectral selection: turn it down by `db` (-120 removes it), or repair it. */
  async function waveSpectral(mode: "gain" | "repair", db: number, label: string) {
    const shapes = get(spectralSelection);
    const owner = get(spectralChannel);
    const d = wave.current;
    const mask = shapes ? rasterize(shapes) : null;
    // A Spot Repair stroke is used once, not kept as a selection.
    if (editor.current().spectralTool === "spot") spectralSelection.set(null);
    if (!mask || !d) return;
    try {
      const r = await waveSpectralEdit(mask, mode, db, mode === "repair" ? editor.current().repairStrength / 100 : undefined);
      // With the left and right views stacked, the edit reaches the channel the area was drawn on.
      const reach = spectralReach(owner, get(waveChannels));
      await waveEdit(label, replaceRange(wave.current ?? d, r.start, r.end, r.media, label, uuid), [r.start, r.end], owner !== null ? editTake(reach) : undefined, owner !== null ? channelLabel(reach) : undefined);
    } catch (e) {
      showError(e);
    }
  }

  /**
   * Effects > Spectrum > Apply Voice Chain to Selected Area: the Voice Chain's effects change only
   * the sound inside the spectral selection. Everything outside it stays as it was. Like Apply,
   * the result is written into the file, so the chain is emptied afterwards. One undo takes it back.
   */
  async function waveSpectralApplyChain() {
    const shapes = get(spectralSelection);
    const owner = get(spectralChannel);
    const d = wave.current;
    const mask = shapes ? rasterize(shapes) : null;
    const t = d?.tracks[0];
    if (!mask || !d || !t) return;
    try {
      await pluginSync.captureAll().catch(showError);
      const chain = wave.current?.tracks[0]?.effects;
      if (!chain) return;
      const reach = spectralReach(owner, get(waveChannels));
      const r = await waveSpectralChain(mask, chain, reach);
      if (wave.current?.tracks[0]?.id !== t.id) {
        showNotice("You switched files while the effect was running, so it was not applied.");
        return;
      }
      const label = "Voice Chain on Selected Area";
      await waveEdit(label, replaceRange(wave.current ?? d, r.start, r.end, r.media, label, uuid), [r.start, r.end], owner !== null ? editTake(reach) : undefined, owner !== null ? channelLabel(reach) : undefined);
      await wave.apply({ op: "set_effects", target: { kind: "track", id: t.id }, chain: chainOf(null) });
      showNotice("Applied the Voice Chain to the selected area only. The rest of the file is unchanged. Undo takes it back.");
    } catch (e) {
      showError(e);
    }
  }

  /** Stops Play Selected Area and hides its playhead. */
  let auditionTimer: ReturnType<typeof setInterval> | null = null;
  /** Whether two paths are the same file, whatever slashes or prefix each one uses. */
  function sameFile(a: string | null | undefined, b: string): boolean {
    const name = (p: string) => p.replace(/\\/g, "/").split("/").pop() ?? p;
    return !!a && name(a) === name(b);
  }
  /** Counts plays, so a late answer from an earlier one cannot stop a newer one. */
  let auditionRun = 0;
  /** True while the sound for a play is being made, so a repeated Space waits for it. */
  let auditionMaking = false;
  function stopAudition(stopPlayer: boolean) {
    auditionRun++;
    if (auditionTimer) clearInterval(auditionTimer);
    auditionTimer = null;
    spectralAudition.set(null);
    if (stopPlayer) void previewStop().catch(() => {});
  }

  /** Effects > Spectrum > Play Selected Area: hear only the sound inside the spectral selection. */
  async function waveSpectralPlayArea(inContext = false) {
    // Holding Space, or pressing it again while a long selection is still being made, must not start a second play.
    if (auditionMaking) return;
    const shapes = get(spectralSelection);
    const mask = shapes ? rasterize(shapes) : null;
    const bounds = shapes ? shapesBounds(shapes) : null;
    if (!mask || !bounds || !wave.current) return;
    auditionMaking = true;
    try {
      // What was set in a plug-in's own window goes into the chain first, so the preview uses it.
      await pluginSync.captureAll().catch(showError);
      const chain = wave.current?.tracks[0]?.effects ?? null;
      if (inContext && !chain) throw new Error("Switch on something in the Voice Chain first, then preview it.");
      const reach = spectralReach(get(spectralChannel), get(waveChannels));
      const r = inContext && chain ? await waveSpectralPreview(mask, chain, reach) : await waveSpectralPlay(mask, reach, chain);
      stopAudition(false);
      const run = auditionRun;
      await previewPlay(r.path, 0);
      const rate = wave.current?.sample_rate ?? 48000;
      const first = inContext ? r.start : Math.max(0, Math.floor(bounds.t0));
      spectralAudition.set(first);
      // The preview player reports its position; the Spectrum view draws the line from it. A few
      // missed or failed answers in a row are ignored, so the line does not drop out mid-play.
      let missed = 0;
      auditionTimer = setInterval(() => {
        void previewStatus()
          .then((st) => {
            if (run !== auditionRun) return;
            if (st.playing && sameFile(st.path, r.path)) {
              missed = 0;
              spectralAudition.set(first + Math.round(st.position * rate));
            } else if (++missed >= 4) {
              stopAudition(false);
            }
          })
          .catch(() => {
            if (run === auditionRun && ++missed >= 4) stopAudition(false);
          });
      }, 33);
      showNotice(
        inContext
          ? `Playing the selected area with the Voice Chain, and the sound around it as it is (${r.seconds.toFixed(1)} s). The file is not changed.`
          : `Playing only the selected area (${r.seconds.toFixed(1)} s). The file is not changed.`,
      );
    } catch (e) {
      showError(e);
    } finally {
      auditionMaking = false;
    }
  }
  /** Space in the Waveform editor: with the spectrum shown and an area selected it plays that area. */
  function waveSpace(): Promise<void> {
    if (get(spectralAudition) !== null) {
      stopAudition(true);
      return Promise.resolve();
    }
    if (editor.current().showSpectrum && get(spectralSelection) !== null && !waveTransport.current.playing) return waveSpectralPlayArea();
    return spaceToggle(waveTransport);
  }

  // Edit > Settings.
  const KEY_SETTINGS = "app.settings";
  let settingsDraft = $state<SettingsDraft | null>(null);
  let settingsPage = $state<SettingsPage>("General");
  function openSettings(page: SettingsPage = "General") {
    settingsPage = page;
    const ed = editor.current();
    settingsDraft = {
      app: structuredClone(settings.current),
      editor: { followPlayhead: ed.followPlayhead, autoCrossfade: ed.autoCrossfade, timeFormat: ed.timeFormat },
      record: recordOptions(),
      loudness: { region: prefs.string(KEY_LOUD_REGION, guessRegion()), target: prefs.string(KEY_LOUD_TARGET, DEFAULT_TARGET) },
    };
  }
  function applySettingsDraft(d: SettingsDraft) {
    settingsDraft = null;
    const autosaveChanged = d.app.autosave !== settings.current.autosave || d.app.autosaveMinutes !== settings.current.autosaveMinutes;
    settings.set(d.app);
    prefs.set(KEY_SETTINGS, settings.current);
    editor.setFollowPlayhead(d.editor.followPlayhead);
    editor.setAutoCrossfade(d.editor.autoCrossfade);
    editor.setTimeFormat(d.editor.timeFormat);
    prefs.set(KEY_RECORD, d.record);
    prefs.set(KEY_LOUD_REGION, d.loudness.region);
    prefs.set(KEY_LOUD_TARGET, d.loudness.target);
    applyAppSettings(settings.current, autosaveChanged);
  }
  /** Puts settings that live outside the interface's own reads into effect. */
  // Playback speed (Settings > Playback and Recording, off until turned on): 0.5x to 2x, pitch kept.
  // Listening only. It starts at 1x each run, goes back to 1x when the setting is turned off, and
  // before a recording starts.
  const SPEEDS = [50, 75, 100, 125, 150, 200] as const;
  let speedNow = $state(100);
  async function chooseSpeed(percent: number): Promise<void> {
    speedNow = percent;
    if (isTauri()) await setPlaybackSpeed(percent / 100);
    actions.invalidate();
    if (percent !== 100) {
      const x = percent / 100;
      showNotice(`Playback speed ${x}x.${percent === 50 || percent === 200 ? " At this speed the sound is smeared." : ""} The metronome is silent until you are back at Normal.`);
    }
  }

  function applyAppSettings(s: AppSettings, autosave: boolean) {
    if (!s.playbackSpeed && speedNow !== 100) void chooseSpeed(100).catch(() => {});
    void setInterfaceSize(s.textSize);
    const shown = effectiveTheme(s.theme, systemIsLight());
    if (document.documentElement.dataset.theme !== shown) {
      document.documentElement.dataset.theme = shown;
      // Canvases read their colors when they draw; tell them to draw again now, in this frame.
      notifyThemeChanged();
      window.dispatchEvent(new Event("resize"));
    }
    const root = document.documentElement.style;
    for (const k of ["--wave", "--playhead", "--accent", "--lane-selected", "--editor-bg", "--selection-bg", "--selection-wave"]) root.removeProperty(k);
    for (const [k, v] of Object.entries(colorVars(s.colors))) root.setProperty(k, v);
    root.setProperty("--meter-yellow", `${meterPercent(s.meterYellowDb, -s.meterRangeDb)}%`);
    root.setProperty("--meter-red", `${meterPercent(s.meterRedDb, -s.meterRangeDb)}%`);
    setCustomTarget({ lufs: s.customLufs, peak: s.customPeak });
    setMeterSpeed(s.meterSpeed);
    transport.stopAtSelection = s.stopAtSelectionEnd;
    waveTransport.stopAtSelection = s.stopAtSelectionEnd;
    if (isTauri()) {
      // Driver first, so the output name is looked up on the right one.
      void setAudioDriver(s.driver === "asio")
        .then(() => setAudioBuffer(s.bufferFrames))
        .then(() => setAudioOutput(s.output))
        .then(() => setOutputMap(s.outputPair, s.speakerOutputs))
        .catch(showError);
    }
    if (autosave) restartAutosave();
  }
  function restartAutosave() {
    files.stopAutosave();
    if (settings.current.autosave) files.startAutosave(settings.current.autosaveMinutes * 60_000);
  }
  /** Space bar: ends a recording, pauses playback where it is, or plays on from the playhead (the multitrack, or the open Waveform file). Stop follows the Return to Start on Stop toggle. */
  function spaceToggle(t: TransportStore): Promise<void> {
    if (take) return finishRecord();
    return t.toggle();
  }
  /** Play, never stop: the L key. Does nothing while playing or recording. */
  function playOnly(t: TransportStore): Promise<void> {
    if (take || t.current.playing) return Promise.resolve();
    return t.play().catch(showError);
  }
  /** Stop: back to where playback began, or, with Return to Start on Stop off, where it stopped. */
  function stopTransport(t: TransportStore): Promise<void> {
    return t.current.playing && !settings.current.returnOnStop ? t.pause() : t.stop();
  }

  // Recording. Multitrack: every armed track records its input into
  // its own file, from the playhead, while the session plays. Waveform
  // editor: the take goes into the file at the playhead.
  /** Loudest input peak seen during the current recording (0 to 1). */
  let recPeakMax = 0;
  let take: { mode: "multitrack" | "wave"; at: number; plan?: RecordPlan; stopAfter?: number | null; keys?: boolean; keysOnly?: boolean } | null = null;
  /** While recording, playback keeps going past the end of the old audio. */
  function holdEnd(on: boolean) {
    transport.holdAtEnd = on;
    waveTransport.holdAtEnd = on;
  }
  const KEY_RECORD = "record.options";
  const recordOptions = (): RecordOptions => sanitizeRecordOptions(prefs.raw(KEY_RECORD));
  let recordOptionsOpen = $state(false);
  let recPoll: ReturnType<typeof setInterval> | undefined;

  function stamp(): string {
    const d = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
  }

  // Settings > Playback and Recording: a count before recording starts.
  let countdown = $state<number | null>(null);
  async function countIn(): Promise<boolean> {
    const secs = settings.current.countdownSec;
    if (secs <= 0) return true;
    for (let n = secs; n > 0; n--) {
      countdown = n;
      await new Promise((r) => setTimeout(r, 1000));
      if (countdown === null) return false;
    }
    countdown = null;
    return true;
  }

  /** Record pressed with nothing open: start recording once the new audio file exists. */
  let recordAfterNew = false;
  async function toggleRecord() {
    if (countdown !== null) {
      // Pressing Record again during the count cancels it.
      countdown = null;
      return;
    }
    if (take) {
      await finishRecord();
      return;
    }
    // Nothing open: ask for a new audio file first, then record into it.
    if (get(startScreen) && !inWave()) {
      recordAfterNew = true;
      askNewAudio();
      return;
    }
    if (speedNow !== 100) await chooseSpeed(100);
    if (!(await countIn())) return;
    try {
      if (inWave()) {
        const d = wave.current;
        const f = waveFile.current();
        if (!d || !f) {
          recordAfterNew = true;
          askNewAudio();
          return;
        }
        await waveTransport.stop();
        const base = f.path.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") ?? "Take";
        const channels = Math.min(2, Math.max(1, d.media[0]?.channels ?? 1));
        const at = wavePlayhead();
        const heard = settings.current.waveMonitor;
        await recordStart([{ key: "wave", input: settings.current.waveInput, channels, name: `${base} take ${stamp()}`, monitor: heard, chain: heard ? (d.tracks[0]?.effects ?? null) : null }]);
        take = { mode: "wave", at };
        liveTakes.set({ at, rate: 0, waves: {}, tick: 0 });
        holdEnd(true);
      } else {
        const doc = session.current;
        if (!doc) return;
        let armed = doc.tracks.filter((t) => t.record_armed);
        if (armed.length === 0) {
          const sel = doc.tracks.find((t) => t.id === editor.current().selectedTrack);
          if (!sel) {
            showNotice("Arm a track first: click R on the track you want to record.");
            return;
          }
          await session.edit("Arm Track", { op: "set_track", id: sel.id, changes: { record_armed: true } }, sessionHistory);
          armed = [sel];
        }
        const mics = armed.filter((t) => t.kind !== "midi");
        const keys = armed.length > mics.length && settings.current.musicMode;
        if (mics.length === 0 && !keys) {
          showNotice("Arm an audio track first: click R on the track you want to record. MIDI tracks record with View > Music Mode on.");
          return;
        }
        const targets: RecordTarget[] = mics.map((t) => ({
          key: t.id,
          input: t.input ?? null,
          channels: t.channels === "mono" ? 1 : 2,
          name: `${t.name} ${stamp()}`,
          monitor: !!t.monitor_input,
          chain: t.monitor_input ? (t.effects ?? null) : null,
        }));
        const plan = recordPlan(playheadNow(), timeSel(), recordOptions(), doc.sample_rate);
        const at = plan.at;
        await transport.stop();
        if (targets.length) await recordStart(targets);
        if (keys) await keysBegin();
        // What a punch-in records over goes quiet from the punch point until it stops.
        if (plan.punch) await setRecordSilence(mics.map((t) => t.id), plan.punch.start).catch(() => {});
        take = { mode: "multitrack", at, plan, stopAfter: punchStopAfter(plan, doc.sample_rate), keys, keysOnly: targets.length === 0 };
        holdEnd(true);
        if (plan.punch) showNotice(`Punch-in: recording stops at the end of the time selection.`);
        liveTakes.set({ at, rate: 0, waves: {}, tick: 0 });
        metronomeRecording(true);
        void transport.play(at);
      }
      recPeakMax = 0;
      recordNotes = new RecordNotes();
      recording.set({ active: true, seconds: 0, peak: 0 });
      startInputPoll();
    } catch (e) {
      take = null;
      void setRecordSilence([], 0).catch(() => {});
      holdEnd(false);
      metronomeRecording(false);
      liveTakes.set(null);
      showError(e);
    }
  }

  // Input meters: armed tracks' inputs stay open for their meters while
  // not recording, and the same poll feeds the live waveform while recording.
  let lastMonitorNote = "";
  let recordNotes = new RecordNotes();
  function startInputPoll() {
    if (recPoll) return;
    recPoll = setInterval(async () => {
      // Only a keyboard is recorded: there is no audio input to ask.
      if (take?.keysOnly) {
        const seconds = Math.max(0, (playheadNow() - take.at) / (session.current?.sample_rate ?? 48_000));
        recording.set({ active: true, seconds, peak: 0 });
        if (take.stopAfter != null && seconds >= take.stopAfter) {
          take = { ...take, stopAfter: null };
          void finishRecord();
        }
        return;
      }
      const st = await recordStatus().catch(() => null);
      if (!st || (!st.recording && !st.monitoring)) {
        inputLevels.set({});
        return;
      }
      // An answer that was on its way when the recording stopped does not bring it back.
      if (st.recording && take) {
        recPeakMax = Math.max(recPeakMax, st.peak);
        recording.set({ active: true, seconds: st.seconds, peak: st.peak });
        const said = recordNotes.next(st.lostNote, st.silent, (k) => session.current?.tracks.find((t) => t.id === k)?.name ?? "");
        if (said) showCenterNotice(said);
      }
      if (st.monitorNote && st.monitorNote !== lastMonitorNote) showNotice(st.monitorNote);
      lastMonitorNote = st.monitorNote ?? "";
      // A punch-in stops by itself at the end of the selection.
      if (st.recording && take?.stopAfter != null && st.seconds >= take.stopAfter) {
        take = { ...take, stopAfter: null };
        void finishRecord();
        return;
      }
      inputLevels.update((old) => {
        const next: Record<string, number> = {};
        for (const k of new Set([...Object.keys(old), ...Object.keys(st.live)])) {
          const fall = (old[k] ?? 0) * 0.8;
          next[k] = Math.max(st.live[k]?.peak ?? 0, fall < 0.002 ? 0 : fall);
        }
        return next;
      });
      if (st.recording) {
        liveTakes.update((lt) => {
          if (!lt) return lt;
          const waves = { ...lt.waves };
          for (const [k, v] of Object.entries(st.live)) {
            if (!v.blocks.length) continue;
            (waves[k] ??= new LiveWave()).push(v.channels, v.blocks, st.rate);
          }
          return { ...lt, rate: st.rate, waves, tick: lt.tick + 1 };
        });
      }
    }, 80);
  }

  function stopInputPoll() {
    clearInterval(recPoll);
    recPoll = undefined;
    inputLevels.set({});
  }

  /** Opens or closes the armed tracks' inputs for their meters. */
  let monitorKey = "";
  let chainKey = "";
  /** What a monitored track sounds like changed: the player hears it, also while recording. */
  function syncChains() {
    const heard = (session.current?.tracks ?? []).filter((t) => t.record_armed && t.monitor_input);
    const key = heard.length ? JSON.stringify(heard.map((t) => [t.id, t.effects])) : "";
    if (key === chainKey) return;
    chainKey = key;
    if (heard.length) void recordChains(heard.map((t) => ({ key: t.id, input: null, channels: 1, name: "", monitor: true, chain: t.effects ?? null }))).catch(() => {});
  }
  /** The armed MIDI tracks are played from a keyboard: which ones, and what they sound like. */
  let keysKey = "";
  let keysNoteTimer: ReturnType<typeof setInterval> | undefined;
  function syncKeys() {
    if (!isTauri()) return;
    const doc = session.current;
    const armed = settings.current.musicMode ? (doc?.tracks ?? []).filter((t) => t.kind === "midi" && t.record_armed) : [];
    const bound = settings.current.controllerPorts.length ? settings.current.controllerBindings.filter((b) => b.source.kind === "note").map((b): [number, number] => [b.source.channel, b.source.number]) : [];
    const key = doc && armed.length ? JSON.stringify([armed.map((t) => [t.id, t.input, t.instrument, t.effects]), tempoOf(doc), bound]) : "";
    if (key === keysKey) return;
    keysKey = key;
    const tempo = doc ? tempoOf(doc) : { bpm: 120, beats_per_bar: 4 };
    void keysFollow(
      armed.map((t) => ({ ...t, clips: [], midi_clips: [] })),
      tempo,
      bound,
    ).catch(showError);
    clearInterval(keysNoteTimer);
    keysNoteTimer = undefined;
    if (armed.length)
      keysNoteTimer = setInterval(() => {
        void keysNote()
          .then((n) => n && showNotice(n))
          .catch(() => {});
      }, 1000);
  }
  function syncMonitor(force = false) {
    syncChains();
    syncKeys();
    if (take) return;
    const meterAll = get(meterInputAll);
    const armed = (session.current?.tracks ?? []).filter((t) => t.kind !== "midi" && (t.record_armed || meterAll));
    const key = armed.map((t) => `${t.id}:${t.input ?? ""}:${t.channels}:${t.record_armed && t.monitor_input ? 1 : 0}`).join("|");
    if (!force && key === monitorKey) return;
    monitorKey = key;
    const targets: RecordTarget[] = armed.map((t) => ({ key: t.id, input: t.input ?? null, channels: t.channels === "mono" ? 1 : 2, name: t.name, monitor: t.record_armed && !!t.monitor_input, chain: t.record_armed && t.monitor_input ? (t.effects ?? null) : null }));
    void recordMonitor(targets).catch(() => {});
    if (targets.length) startInputPoll();
    else stopInputPoll();
  }

  /** Stops recording and places the take. The live waveform stays until the finished clip is in, so nothing is redrawn in between. */
  let savingTake = false;
  async function finishRecord() {
    takePaths = [];
    savingTake = true;
    try {
      await finishRecordInner().finally(() => (savingTake = false));
      await landPads().catch(showError);
      // Keep drawing the live waveform until the finished take's own drawing is ready (up to 4 seconds).
      for (let i = 0; i < 40 && takePaths.some((p) => peaks.get(p).status === "building"); i++) await new Promise((r) => setTimeout(r, 100));
    } finally {
      liveTakes.set(null);
    }
  }
  let takePaths: string[] = [];

  /** What was played on the keyboard, as each armed MIDI track's new clips. */
  async function finishKeys(plan: RecordPlan): Promise<Op[]> {
    const doc = session.current;
    if (!doc) return [];
    const range: [number, number] = [(plan.punch?.start ?? plan.at) / doc.sample_rate, plan.punch ? plan.punch.end / doc.sample_rate : 1e9];
    const onto = Object.fromEntries(doc.tracks.filter((t) => t.kind === "midi").map((t) => [t.id, { clips: t.midi_clips ?? [], id: uuid(), name: t.name }]));
    const got = await keysFinish(range, tempoOf(doc), onto);
    return Object.entries(got).map(([track_id, clips]): Op => ({ op: "set_midi_clips", track_id, clips }));
  }

  async function finishRecordInner() {
    const t = take;
    take = null;
    void setRecordSilence([], 0).catch(() => {});
    holdEnd(false);
    stopInputPoll();
    metronomeRecording(false);
    recording.set({ active: false, seconds: 0, peak: 0 });
    // The keyboard first: keys still down end now, not when the takes are written.
    const keyOps = t?.keys ? await finishKeys(t.plan ?? { at: t.at, punch: null }).catch((e: unknown) => (showError(e), [])) : [];
    let takes: Awaited<ReturnType<typeof recordStop>> = [];
    try {
      if (!t?.keysOnly) takes = await recordStop();
    } catch (e) {
      showError(e);
      syncMonitor(true);
      return;
    } finally {
      // Back to metering the armed inputs.
      setTimeout(() => syncMonitor(true), 0);
    }
    if (!t) return;
    const silent = recPeakMax < 0.0005; // about -66 dBFS: nothing is arriving
    // Stop playing but leave the playhead where the recording ends (moved to the end of the take below).
    if (t.mode === "multitrack") await transport.pause();
    const usable = takes.filter((k) => k.length > 0);
    takePaths = usable.map((k) => k.path);
    if (usable.length === 0 && keyOps.length > 0) {
      await session.edit("Record", { op: "batch", ops: keyOps }, sessionHistory).catch(showError);
      return;
    }
    if (usable.length === 0) {
      if (t.mode === "multitrack") await transport.seek(t.at);
      showNotice("Nothing was recorded.");
      return;
    }
    if (silent && usable[0]!.length / Math.max(1, usable[0]!.sample_rate) >= 1) {
      showNotice(
        "No sound arrived while recording. On Mac, check System Settings > Privacy & Security > Microphone. On Windows, check Settings > Privacy > Microphone. Also check the input choice and its cable or gain.",
      );
    }
    const media = (k: (typeof usable)[number]) => ({
      id: uuid(),
      path: k.path,
      relative_path: null,
      sample_rate: k.sample_rate,
      channels: k.channels,
      length: k.length,
    });
    if (t.mode === "wave") {
      const d = wave.current;
      if (!d) return;
      const r = insertFile(d, t.at, media(usable[0]!), "Take", uuid);
      // The take stays selected and the playhead rests at its end.
      if (r && (await waveEdit("Record", r.op))) waveSetSelection([t.at, t.at + r.length], t.at + r.length);
      return;
    }
    const ops: Op[] = [...keyOps];
    const doc = session.current;
    const opts = recordOptions();
    const plan: RecordPlan = t.plan ?? { at: t.at, punch: null };
    // A punch-in replaces what was in its range on each recorded track.
    if (doc && plan.punch && opts.replace) {
      try {
        const { ops: cut, inside } = isolate(doc, usable.map((k) => k.key), plan.punch.start, plan.punch.end, uuid);
        ops.push(...cut);
        if (inside.length) ops.push({ op: "remove_clips", ids: inside });
      } catch (e) {
        if (e instanceof LockedError) showNotice("A locked clip is under the punch-in, so the new take was laid on top of it.");
        else throw e;
      }
    }
    let endAt = 0;
    for (const k of usable) {
      const placed = placeTake(plan, { length: k.length, sampleRate: k.sample_rate }, doc?.sample_rate ?? k.sample_rate, opts.offsetMs);
      if (!placed) continue;
      endAt = Math.max(endAt, placed.start + Math.round(((placed.sourceOut - placed.sourceIn) * (doc?.sample_rate ?? k.sample_rate)) / k.sample_rate));
      const m = media(k);
      ops.push({ op: "add_media", media: m });
      const name = k.path.split(/[\\/]/).pop()?.replace(/\.wav$/i, "") ?? "Take";
      ops.push({ op: "add_clips", track_id: k.key, clips: [{ id: uuid(), name, media_id: m.id, start: placed.start, source_in: placed.sourceIn, source_out: placed.sourceOut }] });
    }
    if (!ops.some((o) => o.op === "add_clips" || o.op === "set_midi_clips")) {
      await transport.seek(t.at);
      showNotice("The take was shorter than the recording offset, so nothing was added.");
      return;
    }
    try {
      await session.edit(usable.length === 1 ? "Record" : `Record ${usable.length} Tracks`, { op: "batch", ops }, sessionHistory);
      // Rest the playhead at the end of what was just recorded, ignoring Return to Start on Stop.
      if (endAt > 0) await transport.seek(endAt);
      // The takes show in the Files panel too.
      await mediaPool.importPaths(
        usable.map((k) => k.path),
        sessionHistory,
      );
    } catch (e) {
      showError(e);
    }
  }
  recordControl.toggle = () => void toggleRecord();

  /** Effects > Normalize: the levels of the selection, then the chosen target. */
  let normalizeAsk = $state<{ levels: ChannelLevels | null; stereo: boolean; range: [number, number]; initial: NormalizeChoice } | null>(null);
  /** Counts Normalize dialogs, so a measurement that finishes after Cancel is dropped. */
  let normalizeSeq = 0;
  const KEY_NORMALIZE = "normalize.defaults";

  async function waveNormalize() {
    const r = waveAll();
    if (!r) return;
    // The dialog shows at once and fills in the levels when the measurement is done: measuring a long
    // file takes a while, and the window should not seem to ignore the menu in the meantime.
    const seq = ++normalizeSeq;
    const stereo = (wave.current?.media[0]?.channels ?? 0) === 2;
    const last = lastUsed(KEY_NORMALIZE, { kind: "peak" as NormalizeKind, target: -1, perChannel: false });
    const kind = last.kind === "rms" || last.kind === "lufs" ? last.kind : "peak";
    normalizeAsk = { levels: null, stereo, range: r, initial: { kind, target: Number.isFinite(last.target) ? last.target : kindInfo(kind).initial, perChannel: last.perChannel === true } };
    try {
      const levels = await waveLevels(r);
      if (seq !== normalizeSeq || !normalizeAsk) return;
      normalizeAsk = { ...normalizeAsk, levels };
    } catch (e) {
      if (seq === normalizeSeq) normalizeAsk = null;
      showError(e);
    }
  }

  async function runNormalize(ask: NonNullable<typeof normalizeAsk> & { levels: ChannelLevels }, c: NormalizeChoice) {
    prefs.set(KEY_NORMALIZE, c);
    // The swap seam: the Rust plan drives this when AAE_TWIN_CHECK=swap, else the TypeScript one (see docs/swap-seam.md).
    const pc = c.perChannel && ask.stereo;
    const planned = await twinCall("normalize.plan", { l: ask.levels, kind: c.kind, target: c.target, pc }, () => planNormalize(ask.levels, c.kind, c.target, pc));
    if (!planned.ok) {
      showNotice(planned.reason);
      return;
    }
    const doc = wave.current;
    if (!doc) return;
    const [a, b] = ask.range;
    const { gains, perChannel } = planned.plan;
    const op = perChannel ? sideGainRange(doc, a, b, gains[0], gains[1], uuid) : amplifyRange(doc, a, b, gains[0], uuid);
    if (!op) {
      showNotice("Nothing to change.");
      return;
    }
    const label = await twinCall("normalize.label", { kind: c.kind, target: c.target, pc: perChannel }, () => normalizeLabel(c.kind, c.target, perChannel));
    await waveEdit(label, op, ask.range);
  }

  // File > New Audio File.
  let newAudio = $state<NewAudioSettings | null>(null);
  let newAudioCount = 0;
  const KEY_NEW_AUDIO = "newAudio.defaults";
  const KEY_NEW_SESSION = "newSession.defaults";
  /** Last-used settings from prefs, kept only when each field has the right type. */
  function lastUsed<T extends Record<string, unknown>>(key: string, base: T): T {
    const raw = prefs.raw(key);
    if (!raw || typeof raw !== "object") return base;
    const out = { ...base };
    for (const k of Object.keys(base) as (keyof T)[]) {
      const v = (raw as Record<string, unknown>)[k as string];
      if (typeof v === typeof base[k] || (base[k] === null && (typeof v === "string" || v === null))) out[k] = v as T[keyof T];
    }
    return out;
  }

  function askNewAudio() {
    const d = session.current;
    const last = lastUsed(KEY_NEW_AUDIO, { sampleRate: d?.sample_rate ?? 48_000, channels: 2, bitDepth: d?.bit_depth ?? 32 });
    newAudio = { name: `Untitled ${newAudioCount + 1}`, sampleRate: last.sampleRate, channels: last.channels === 1 ? 1 : 2, bitDepth: last.bitDepth };
  }
  async function makeNewAudio(v: NewAudioSettings) {
    prefs.set(KEY_NEW_AUDIO, { sampleRate: v.sampleRate, channels: v.channels, bitDepth: v.bitDepth });
    try {
      await newEmptyWaveFile(v.name, v.sampleRate, v.channels, v.bitDepth);
      newAudioCount += 1;
    } catch (e) {
      showError(e);
      return;
    }
    await transport.stop();
    editor.setMode("waveform");
    dock.show("editor");
    actions.invalidate();
    if (recordAfterNew) {
      recordAfterNew = false;
      await tick();
      await toggleRecord();
    }
  }

  // File > New Session.
  let newSessionReq = $state<{ initial: NewSessionSettings; templates: TemplateEntry[]; error?: string } | null>(null);
  let newSessionCount = 0;
  // Favorites: the commands a person pins. The Quick Actions bar and the Favorites menu show this one list.
  let settingsView = $state(settings.current);
  $effect(() =>
    settings.subscribe((v) => {
      settingsView = v;
    }),
  );
  const favoriteLabels = menuLabels(MENUS);
  const favoriteLabel = (id: string) => favoriteLabels.get(id) ?? id;
  const favoriteTarget = (i: number): string | undefined => settings.current.favorites[i];
  function setFavorites(next: string[]) {
    settings.set({ ...settings.current, favorites: next });
    actions.invalidate();
  }
  let favMenu = $state<{ x: number; y: number; items: ContextItem[] } | null>(null);
  /** The Add to or Remove from Favorites entry for a menu command or a pinned button, or null when it cannot be pinned. */
  function favoriteItems(id: string): ContextItem[] | null {
    const target = id.startsWith(FAVORITE_SLOT_PREFIX) ? favoriteTarget(Number(id.slice(FAVORITE_SLOT_PREFIX.length)) - 1) : id;
    if (!target || !isPinnable(target)) return null;
    const pinned = settings.current.favorites.includes(target);
    const full = !pinned && settings.current.favorites.length >= MAX_FAVORITES;
    return [
      {
        kind: "item",
        label: pinned ? "Remove from Favorites" : "Add to Favorites",
        disabled: full,
        reason: full ? `Favorites holds ${MAX_FAVORITES}. Remove one first.` : null,
        run: () => setFavorites(toggleFavorite(settings.current.favorites, target)),
      },
    ];
  }
  /** Open Recent > Clear Recent Files: asks first, so a stray click does not wipe the list. */
  async function clearRecent() {
    const n = files.recentPaths().length;
    if (n === 0) return;
    const ok = await ask("Clear recent files?", `This empties Open Recent (${n === 1 ? "1 entry" : `${n} entries`}). The files themselves are not touched.`, [
      { label: "Clear", value: "yes", primary: true },
      { label: "Cancel", value: "no" },
    ]);
    if (ok === "yes") for (const p of files.recentPaths()) files.forgetRecent(p);
  }
  /** Open Recent > Find Recent File: a search box over every entry, with the full list under it. */
  function recentPopup(): PopupList {
    const paths = files.recentPaths();
    if (paths.length === 0) return { items: [], reason: "Sessions and audio files you open or save appear here." };
    const rowFor = (p: string): ContextItem => ({
      kind: "item",
      label: p,
      run: () => {
        void openPaths([p]).catch((e) => {
          files.forgetRecent(p);
          showError(e);
        });
      },
    });
    return {
      items: [
        {
          kind: "search",
          placeholder: "Search recent files",
          find: (q: string) => {
            return files
              .recentPaths()
              .filter((p) => matchesWords(q, p))
              .map(rowFor);
          },
        },
        ...paths.map(rowFor),
      ],
    };
  }
  /** Right-click on an Open Recent entry: take it off the list (the file itself is not touched). */
  function recentItemContext(id: string): ContextItem[] | null {
    const m = /^file\.recent\.(\d+)$/.exec(id);
    if (!m) return null;
    const p = files.recentPaths()[Number(m[1]) - 1];
    if (!p) return null;
    return [{ kind: "item", label: "Remove from Recent Files", run: () => files.forgetRecent(p) }];
  }
  function menuItemContext(id: string): ContextItem[] | null {
    return recentItemContext(id) ?? favoriteItems(id);
  }
  /** Right-click on a pinned button: offers Remove from Favorites where the pointer is. */
  function openFavoriteContext(id: string, x: number, y: number) {
    const items = favoriteItems(id);
    if (items) favMenu = { x, y, items };
  }
  async function clearFavorites() {
    const n = settings.current.favorites.length;
    if (n === 0) return;
    const ok = await ask("Remove all favorites?", `This unpins ${n === 1 ? "the one command" : `all ${n} commands`}. The commands themselves stay in their menus.`, [
      { label: "Remove All", value: "yes", primary: true },
      { label: "Cancel", value: "no" },
    ]);
    if (ok === "yes") setFavorites([]);
  }

  async function askNewSession() {
    // Each lookup on its own, so one failing never hides the other.
    const templates = await templateList().catch((e: unknown): TemplateEntry[] => (showError(e), []));
    const folder = await sessionDefaultFolder().catch(() => "");
    const last = lastUsed(KEY_NEW_SESSION, { folder, template: null as string | null, sampleRate: 48_000, bitDepth: 32, mono: false });
    newSessionCount += 1;
    // The next name not taken in the folder it will be saved in (Untitled Session 2 when 1 exists).
    const where = last.folder || folder;
    const name = where ? await sessionNextName(where, "Untitled Session").catch(() => `Untitled Session ${newSessionCount}`) : `Untitled Session ${newSessionCount}`;
    newSessionReq = { initial: { name, ...last }, templates };
  }
  async function makeNewSession(v: NewSessionSettings) {
    prefs.set(KEY_NEW_SESSION, { folder: v.folder, template: v.template, sampleRate: v.sampleRate, bitDepth: v.bitDepth, mono: v.mono });
    try {
      await files.newSession({
        name: v.name,
        sample_rate: v.sampleRate,
        bit_depth: v.bitDepth,
        mono: v.mono,
        template: v.template,
        folder: v.folder || null,
      });
    } catch (e) {
      // A name or folder problem: back to the dialog with what was typed.
      const message = e instanceof Error ? e.message : String(e);
      const templates = await templateList().catch((): TemplateEntry[] => []);
      newSessionReq = { initial: v, templates, error: message };
      return;
    }
    if (inWave()) editor.setMode("multitrack");
    await actions.run("view.zoom-session");
  }
  async function deleteTemplate(t: TemplateEntry): Promise<boolean> {
    const ok = await ask("Delete template", `Delete the template "${t.name}"? Sessions made from it are not affected.`, [
      { label: "Delete", value: "yes", primary: true },
      { label: "Cancel", value: "no" },
    ]);
    if (ok !== "yes") return false;
    try {
      await templateDelete(t.path);
    } catch (e) {
      showError(e);
      return false;
    }
    if (newSessionReq) newSessionReq = { ...newSessionReq, templates: newSessionReq.templates.filter((x) => x.path !== t.path) };
    return true;
  }
  async function saveAsTemplate() {
    const name = await promptText("Save as Session Template", "Template name", session.current?.name ?? "My Show");
    if (!name?.trim()) return;
    try {
      const t = await templateSave(name.trim());
      showNotice(`Saved the template "${t.name}": ${t.tracks} tracks${t.clips ? `, ${t.clips} clips` : ""}. Pick it in File > New Session.`);
    } catch (e) {
      showError(e);
    }
  }

  /** Paste to New File: the Waveform clipboard in the Waveform editor, otherwise the copied clips. */
  async function pasteToNewFile() {
    try {
      if (inWave() && waveBoard) {
        await newWaveFromClips(waveBoard.rate, waveBoard.clips, waveBoard.media);
      } else if (clipBoard && session.current) {
        const doc = session.current;
        const clips = clipBoard.items.map((i) => ({ ...i.clip, id: uuid() }));
        const used = new Set(clips.map((c) => c.media_id));
        await newWaveFromClips(doc.sample_rate, clips, doc.media.filter((m) => used.has(m.id)));
      } else return;
    } catch (e) {
      showError(e);
      return;
    }
    await transport.stop();
    editor.setMode("waveform");
    dock.show("editor");
    actions.invalidate();
  }

  function registerWaveActions(): (() => void)[] {
    const ov = actions.overlay.bind(actions);
    const NOT_WAVE = "Works in the Waveform editor. Double-click a file in the Files panel to open it there.";
    return [
      actions.register({
        id: "view.editor.multitrack",
        run: () => {
          void waveTransport.stop();
          editor.setMode("multitrack");
          dock.show("editor");
        },
        checked: () => !inWave(),
      }),
      actions.register({ id: "file.new-audio", run: () => askNewAudio() }),
      actions.register({
        id: "view.editor.waveform",
        run: () => {
          // With no file open, switching to the Waveform editor starts a new one.
          if (!waveFile.current()) {
            askNewAudio();
            return;
          }
          void transport.stop();
          editor.setMode("waveform");
          dock.show("editor");
        },
        checked: () => inWave(),
      }),
      ...(["move", "razor", "slip", "time"] as const).map((t) =>
        actions.register({
          id: `tool.${t}`,
          run: () => {
            if (inWave() && t === "time") {
              editor.setSpectralTool("time");
              return;
            }
            if (inWave()) editor.setMode("multitrack");
            editor.setTool(t);
          },
          checked: () => (inWave() ? t === "time" && editor.current().spectralTool === "time" : editor.current().tool === t),
        }),
      ),
      // Spectral tools work on the Waveform editor's spectrum.
      ...(["box", "lasso", "brush", "spot"] as const).map((t) =>
        actions.register({
          id: `tool.${t}`,
          run: () => {
            const e = editor.current();
            if (!e.showSpectrum && !e.showPitch) editor.setShowSpectrum(true);
            editor.setSpectralTool(t);
          },
          enabled: () => waveIsOpen(),
          reason: () => "Open a file in the Waveform editor to use the spectral tools.",
          checked: () => inWave() && editor.current().spectralTool === t,
        }),
      ),
      actions.register({
        id: "view.pitch",
        run: () => editor.setShowPitch(!editor.current().showPitch),
        label: () => (editor.current().showPitch ? "Hide Pitch" : "Show Pitch"),
        checked: () => editor.current().showPitch,
      }),
      actions.register({
        id: "clip.edit-source",
        run: () => {
          const c = selectedClipDocs()[0];
          const m = c ? session.current?.media.find((x) => x.id === c.media_id) : undefined;
          if (!m) return;
          // Settings > Multitrack: open only the clip's part rather than the whole file.
          if (settings.current.clipEditPart) return editClipPart();
          return openInWaveform(m.path, m.stream);
        },
        enabled: () => selectedClipDocs().length === 1,
        reason: () => "Select one clip.",
      }),
      actions.register({
        id: "clip.edit-part",
        run: () => editClipPart(),
        enabled: () => exporting === null && selectedClipDocs().length === 1,
        reason: () => (exporting ? "Wait for the current export to finish." : "Select one clip."),
      }),
      // Waveform-only commands: disabled with a reason elsewhere.
      actions.register({
        id: "edit.paste-new",
        run: () => pasteToNewFile(),
        enabled: () => (inWave() ? waveBoard !== null : clipBoard !== null),
        reason: () => "Copy audio in the Waveform editor, or clips in the Multitrack, first.",
      }),
      actions.register({
        id: "view.spectrum",
        run: () => editor.setShowSpectrum(!editor.current().showSpectrum),
        label: () => (editor.current().showSpectrum ? "Hide Spectrum" : "Show Spectrum"),
        checked: () => editor.current().showSpectrum,
      }),
      actions.register({
        id: "view.spectrum-stacked",
        run: () => {
          const on = !get(spectrumView).stacked;
          spectrumView.update((v) => ({ ...v, stacked: on }));
          if (on && !editor.current().showSpectrum) editor.setShowSpectrum(true);
        },
        label: () => (get(spectrumView).stacked ? "Show One Spectrum" : "Stack Left and Right Spectrum"),
        checked: () => get(spectrumView).stacked,
        enabled: () => waveIsOpen() && canStack(wave.current?.media[0]?.channels ?? 1),
        reason: () => (waveIsOpen() ? "Needs a stereo file." : NOT_WAVE),
      }),
      actions.register({
        id: "view.rms",
        run: () => editor.setShowRms(!editor.current().showRms),
        label: () => (editor.current().showRms ? "Hide Average Level (RMS)" : "Show Average Level (RMS)"),
        checked: () => editor.current().showRms,
        enabled: () => waveIsOpen(),
        reason: () => NOT_WAVE,
      }),
      actions.register({
        id: "view.chain-wave",
        run: () => editor.setShowChainWave(!editor.current().showChainWave),
        label: () => (editor.current().showChainWave ? "Hide Voice Chain in Waveform" : "Show Voice Chain in Waveform"),
        checked: () => editor.current().showChainWave,
        enabled: () => waveIsOpen(),
        reason: () => NOT_WAVE,
      }),
      actions.register({
        id: "view.hud",
        run: () => editor.setShowHud(!editor.current().showHud),
        label: () => (editor.current().showHud ? "Hide HUD" : "Show HUD"),
        checked: () => editor.current().showHud,
        enabled: () => waveIsOpen(),
        reason: () => NOT_WAVE,
      }),
      ...["fx.spectrum.reduce-12", "fx.spectrum.reduce-24", "fx.spectrum.remove", "fx.spectrum.repair", "fx.spectrum.play", "fx.spectrum.preview-context", "fx.spectrum.apply-chain"].map((id) =>
        actions.register({ id, run: () => {}, enabled: () => false, reason: () => NOT_WAVE }),
      ),
      ...["edit.mix-paste", "edit.crop", "fx.invert", "fx.reverse", "fx.silence", "fx.room-tone", "fx.fill-click", "fx.fade-in", "fx.fade-out", "fx.fade-in-linear", "fx.fade-out-linear", "fx.amplify", "fx.normalize", "fx.pitch-tune", "fx.pitch-curve"].map((id) =>
        actions.register({ id, run: () => {}, enabled: () => false, reason: () => NOT_WAVE }),
      ),
      ov(waveFocus, {
        id: "edit.undo",
        run: () => waveHistory.undo().then(() => undefined),
        enabled: () => waveHistory.current.canUndo,
        label: () => (waveHistory.current.undoLabel ? `Undo ${waveHistory.current.undoLabel}` : null),
      }),
      ov(waveFocus, {
        id: "edit.redo",
        run: () => waveHistory.redo().then(() => undefined),
        enabled: () => waveHistory.current.canRedo,
        label: () => (waveHistory.current.redoLabel ? `Redo ${waveHistory.current.redoLabel}` : null),
      }),
      ov(waveFocus, {
        id: "edit.select-all",
        run: () => {
          const d = wave.current;
          if (d) waveSetSelection([0, sessionEnd(d)]);
        },
      }),
      ov(waveFocus, { id: "edit.deselect", run: () => waveSetSelection(null), enabled: () => waveSel() !== null, reason: () => "Nothing is selected." }),
      ...(["left", "right"] as const).map((ch) =>
        actions.register({
          id: `wave.channel-${ch}`,
          run: () => waveChannels.update((c) => soloChannel(c, ch === "left" ? 0 : 1)),
          enabled: () => (wave.current?.media[0]?.channels ?? 1) > 1 && inWave(),
          reason: () => "Open a stereo file in the Waveform editor first.",
        }),
      ),
      ov(waveFocus, {
        id: "edit.delete",
        run: async () => {
          const r = waveSel();
          // One channel can't get shorter than the other: deleting from one silences it.
          if (r && oneWaveChannel()) await waveEdit("Delete", silenceRange(wave.current!, r[0], r[1], uuid), r);
          else if (r && (await waveEdit("Delete", deleteRange(wave.current!, r[0], r[1], uuid)))) waveSetSelection(null, r[0]);
        },
        enabled: () => waveSel() !== null,
        label: () => "Delete Selection",
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveFocus, {
        id: "edit.copy",
        run: () => {
          const r = waveSel();
          if (r) waveBoard = copyOf(r);
          actions.invalidate();
        },
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveFocus, {
        id: "edit.cut",
        run: async () => {
          const r = waveSel();
          if (!r) return;
          waveBoard = copyOf(r);
          if (oneWaveChannel()) await waveEdit("Cut", silenceRange(wave.current!, r[0], r[1], uuid), r);
          else if (await waveEdit("Cut", deleteRange(wave.current!, r[0], r[1], uuid))) waveSetSelection(null, r[0]);
        },
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveFocus, {
        id: "edit.paste",
        run: async () => {
          if (!waveBoard) return;
          const take = pasteTake(get(waveChannels), waveBoard.channel);
          if (take && (wave.current?.media[0]?.channels ?? 1) > 1) {
            // Onto one channel (or a one-channel copy onto both): it goes over the audio from the selection or playhead, keeping the file's length.
            const d = wave.current!;
            const at = waveSel()?.[0] ?? wavePlayhead();
            const len = Math.round(waveBoard.length * (d.sample_rate / waveBoard.rate));
            const end = Math.min(sessionEnd(d), at + len);
            const quiet = silenceRange(d, at, end, uuid);
            const p = mixPasteAt(d, waveBoard, at, 0, uuid);
            if (!quiet || !p || end <= at) return;
            if (await waveEdit("Paste", { op: "batch", ops: [quiet, p.op] }, [at, end], take)) waveSetSelection([at, end], at);
            return;
          }
          // Pasting over a selection replaces it.
          const r = waveSel();
          if (r) await waveEdit("Delete", deleteRange(wave.current!, r[0], r[1], uuid));
          const at = r ? r[0] : wavePlayhead();
          const p = pasteAt(wave.current!, waveBoard, at, uuid);
          if (p && (await waveEdit("Paste", p.op))) waveSetSelection([at, at + p.length], at);
        },
        enabled: () => waveBoard !== null,
        reason: () => "Copy or cut audio in the Waveform editor first.",
      }),
      actions.register({
        id: "edit.snap-zero",
        run: async () => {
          const r = waveSel();
          const d = wave.current;
          if (!r || !d) return;
          try {
            // Looks up to 20 ms either way for the nearest place the sound crosses zero.
            const [a, b] = await waveZeroCrossings([r[0], r[1]], Math.round(d.sample_rate * 0.02));
            if (a === undefined || b === undefined) return;
            if (b <= a) return showNotice("The two edges would land on the same spot, so the selection was left as it was.");
            if (a === r[0] && b === r[1]) return showNotice("Both edges were already at zero crossings, or none is within 20 ms.");
            waveSetSelection([a, b]);
            const ms = (n: number) => Math.round((Math.abs(n) / d.sample_rate) * 10000) / 10;
            showNotice(`Selection edges moved ${ms(a - r[0])} ms and ${ms(b - r[1])} ms to the nearest zero crossings.`);
          } catch (e) {
            showError(e);
          }
        },
        enabled: () => waveFocus() && waveSel() !== null,
        reason: () => (waveIsOpen() ? NEED_WAVE_SEL : NOT_WAVE),
      }),
      actions.register({
        id: "edit.paste-crossfade",
        run: async () => {
          if (!waveBoard) return;
          const d0 = wave.current;
          if (!d0) return;
          const v = await promptText("Paste with Crossfade", "Crossfade length (ms, 1 to 500)", "10");
          if (v === null) return;
          const ms = Number(v);
          if (!Number.isFinite(ms) || ms < 1 || ms > 500) return showNotice("Enter a length between 1 and 500 milliseconds.");
          if (pasteTake(get(waveChannels), waveBoard.channel) && (d0.media[0]?.channels ?? 1) > 1) {
            return showNotice("Paste with Crossfade works on all channels at once. Switch every channel on first.");
          }
          // Pasting over a selection replaces it, as Paste does.
          const r = waveSel();
          if (r) await waveEdit("Delete", deleteRange(wave.current!, r[0], r[1], uuid));
          const at = r ? r[0] : wavePlayhead();
          const p = pasteAt(wave.current!, waveBoard, at, uuid);
          if (!p || !(await waveEdit("Paste", p.op))) return;
          const x = crossfadeSeams(wave.current!, [at, at + p.length], Math.round((ms / 1000) * wave.current!.sample_rate));
          if (x) await waveEdit("Crossfade", x.op);
          waveSetSelection([at, at + p.length], at);
          showNotice(x ? `Pasted with a ${ms} ms crossfade at ${x.joins === 1 ? "one join" : "both joins"}. Undo takes it back in steps: the crossfade, then the paste.` : "Pasted. There was no audio left to run on at the joins, so no crossfade was made.");
        },
        enabled: () => waveFocus() && waveBoard !== null,
        reason: () => (waveIsOpen() ? "Copy or cut audio in the Waveform editor first." : NOT_WAVE),
      }),
      ov(waveFocus, {
        id: "edit.mix-paste",
        run: async () => {
          if (!waveBoard) return;
          const v = await promptText("Mix Paste", "Level of the pasted audio (dB)", "0.0");
          if (v === null) return;
          const db = Number(v);
          if (!Number.isFinite(db) || Math.abs(db) > 48) {
            showNotice("Enter a number of decibels between -48 and 48.");
            return;
          }
          const at = waveSel()?.[0] ?? wavePlayhead();
          const p = mixPasteAt(wave.current!, waveBoard, at, db, uuid);
          const take = pasteTake(get(waveChannels), waveBoard.channel);
          if (p && take && (wave.current?.media[0]?.channels ?? 1) > 1) {
            // Mixed into one channel only: from the original channel plus the pasted one.
            const end = Math.min(sessionEnd(wave.current!), at + p.length);
            if (end > at && (await waveEdit("Mix Paste", p.op, [at, end], take))) waveSetSelection([at, end], at);
            return;
          }
          if (p && (await waveEdit("Mix Paste", p.op))) waveSetSelection([at, at + p.length], at);
        },
        enabled: () => waveBoard !== null,
        reason: () => "Copy or cut audio in the Waveform editor first.",
      }),
      ov(waveFocus, {
        id: "edit.crop",
        run: async () => {
          const r = waveSel();
          if (r && (await waveEdit("Crop", cropTo(wave.current!, r[0], r[1], uuid)))) waveSetSelection([0, r[1] - r[0]], 0);
        },
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveIsOpen, {
        id: "fx.silence",
        run: async () => {
          const r = waveSel();
          if (r) await waveEdit("Silence", silenceRange(wave.current!, r[0], r[1], uuid), r);
        },
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveIsOpen, {
        id: "fx.room-tone",
        run: () => waveRoomToneFill(),
        enabled: () => waveSel() !== null && exporting === null,
        reason: () => (exporting ? "Wait for the current job to finish." : NEED_WAVE_SEL),
      }),
      ov(waveIsOpen, {
        id: "fx.fill-click",
        run: () => waveFillSingleClick(),
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      // Fades cover the selection, or the whole file when nothing is selected.
      ...(
        [
          ["fx.fade-in", "in", "power", "Fade In"],
          ["fx.fade-out", "out", "power", "Fade Out"],
          ["fx.fade-in-linear", "in", "linear", "Fade In (Linear)"],
          ["fx.fade-out-linear", "out", "linear", "Fade Out (Linear)"],
        ] as const
      ).map(([id, dir, shape, label]) =>
        ov(waveIsOpen, {
          id,
          run: async () => {
            const r = waveAll();
            if (r) await waveEdit(label, fadeRange(wave.current!, r[0], r[1], dir, uuid, shape), r);
          },
        }),
      ),
      ov(waveIsOpen, {
        id: "fx.amplify",
        run: async () => {
          const v = await promptText("Amplify", waveSel() ? "Change the selection by (dB)" : "Change the whole file by (dB)", lastAmplifyDb.toFixed(1));
          if (v === null) return;
          const db = Number(v);
          if (!Number.isFinite(db) || Math.abs(db) > 48) {
            showNotice("Enter a number of decibels between -48 and 48.");
            return;
          }
          lastAmplifyDb = db;
          quietRepeats.set("fx.amplify", () => waveAmplify(db));
          await waveAmplify(db);
        },
      }),
      ov(waveIsOpen, { id: "fx.normalize", run: () => waveNormalize() }),
      ov(waveIsOpen, { id: "fx.pitch-tune", run: () => openPitchEdit("tune") }),
      ov(waveIsOpen, { id: "fx.pitch-curve", run: () => openPitchEdit("bend") }),
      ov(waveIsOpen, { id: "fx.invert", run: () => waveReverseOrInvert("invert") }),
      ov(waveIsOpen, { id: "fx.reverse", run: () => waveReverseOrInvert("reverse") }),
      ov(waveIsOpen, { id: "clip.stretch", run: () => waveStretchTo(), label: () => "Stretch Selection or File..." }),
      ...(
        [
          ["fx.spectrum.reduce-12", "gain", -12, "Spectral Reduce 12 dB"],
          ["fx.spectrum.reduce-24", "gain", -24, "Spectral Reduce 24 dB"],
          ["fx.spectrum.remove", "gain", -120, "Spectral Remove"],
          ["fx.spectrum.repair", "repair", 0, "Spot Repair"],
        ] as const
      ).map(([id, mode, db, label]) =>
        ov(waveIsOpen, {
          id,
          run: () => waveSpectral(mode, db, label),
          enabled: () => get(spectralSelection) !== null,
          reason: () => "Show the spectrum and drag a rectangle on it first.",
        }),
      ),
      ov(waveIsOpen, {
        id: "fx.spectrum.apply-chain",
        run: () => waveSpectralApplyChain(),
        enabled: () => get(spectralSelection) !== null,
        reason: () => "Show the spectrum and drag a rectangle on it first.",
      }),
      ov(waveIsOpen, {
        id: "fx.spectrum.preview-context",
        run: () => waveSpectralPlayArea(true),
        enabled: () => get(spectralSelection) !== null,
        reason: () => "Show the spectrum and drag a rectangle on it first.",
      }),
      ov(waveIsOpen, {
        id: "fx.spectrum.play",
        run: () => waveSpectralPlayArea(),
        enabled: () => get(spectralSelection) !== null,
        reason: () => "Show the spectrum and drag a rectangle on it first.",
      }),
      ov(waveIsOpen, { id: "file.save", run: () => saveWave(false).then(() => undefined), label: () => "Save Audio" }),
      ov(waveIsOpen, { id: "file.save-as", run: () => { openSaveAs(); return Promise.resolve(); }, label: () => "Save Audio As..." }),
      // The same chord and the Export submenu entry save the selection while the Waveform editor is in front.
      ov(waveIsOpen, {
        id: "file.export.selection",
        run: () => openSaveSelection(),
        label: () => "Save Selection As...",
        enabled: () => exporting === null && (wave.current?.view.selection?.end ?? 0) > (wave.current?.view.selection?.start ?? 0),
        reason: () => "Select a part of the file first.",
      }),
      actions.register({
        id: "file.save-selection-as",
        run: () => openSaveSelection(),
        enabled: () => waveIsOpen() && exporting === null && (wave.current?.view.selection?.end ?? 0) > (wave.current?.view.selection?.start ?? 0),
        reason: () => (waveIsOpen() ? "Select a part of the file first." : NOT_WAVE),
      }),
      ov(waveIsOpen, {
        id: "file.close",
        run: async () => {
          if (closeFilesSelection()) return;
          const open = waveFile.current();
          if (!(await confirmWaveDiscard())) return;
          await closeWaveFile();
          // The file leaves the Files panel with its window, unless a clip of the session uses it.
          const item = open ? mediaPool.current.items.find((it) => it.path.toLowerCase() === open.path.toLowerCase()) : undefined;
          if (item && !usedMedia().has(item.id)) mediaPool.remove([item.id], sessionHistory);
        },
        label: () => "Close Audio File",
      }),
      ov(waveIsOpen, {
        id: "edit.marker.cue",
        run: async () => {
          const d = wave.current;
          if (!d) return;
          const m = newMarker(uuid(), nextMarkerName(d.markers, settings.current.markerName), wavePlayhead());
          await waveEdit("Add Marker", { op: "add_markers", markers: [m] });
        },
      }),
      ov(waveIsOpen, {
        id: "edit.marker.retake",
        run: async () => {
          const d = wave.current;
          if (!d) return;
          const m = newMarker(uuid(), nextMarkerName(d.markers, "Retake"), wavePlayhead());
          await waveEdit("Add Retake Marker", { op: "add_markers", markers: [m] });
          if (take) showNotice("Retake marked.");
        },
      }),
      ov(waveIsOpen, {
        id: "edit.marker.cut-this",
        run: async () => {
          const d = wave.current;
          if (!d) return;
          const m = newMarker(uuid(), nextMarkerName(d.markers, "Cut this"), wavePlayhead());
          await waveEdit("Add Cut this Marker", { op: "add_markers", markers: [m] });
          if (take) showNotice("Cut this marked.");
        },
      }),
      ov(waveIsOpen, {
        id: "edit.marker.great-bit",
        run: async () => {
          const d = wave.current;
          if (!d) return;
          const m = newMarker(uuid(), nextMarkerName(d.markers, "Great bit"), wavePlayhead());
          await waveEdit("Add Great bit Marker", { op: "add_markers", markers: [m] });
          if (take) showNotice("Great bit marked.");
        },
      }),
      ov(waveIsOpen, {
        id: "edit.set-in",
        run: () => waveInOut((sel, d) => markIn(sel, wavePlayhead(), sessionEnd(d))),
      }),
      ov(waveIsOpen, {
        id: "edit.set-out",
        run: () => waveInOut((sel) => markOut(sel, wavePlayhead())),
      }),
      ov(waveIsOpen, {
        id: "edit.clear-in",
        run: () => waveInOut((sel, d) => clearIn(sel, sessionEnd(d))),
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveIsOpen, {
        id: "edit.clear-out",
        run: () => waveInOut((sel, d) => clearOut(sel, sessionEnd(d))),
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveIsOpen, {
        id: "edit.marker.subclip",
        run: async () => {
          const d = wave.current;
          const r = waveSel();
          if (!d || !r) return;
          const m = newMarker(uuid(), nextMarkerName(d.markers, "Subclip"), r[0], r[1] - r[0], "subclip");
          await waveEdit("Add Subclip Marker", { op: "add_markers", markers: [m] });
        },
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveIsOpen, {
        id: "edit.marker.cd-track",
        run: async () => {
          const d = wave.current;
          if (!d) return;
          const n = d.markers.filter((x) => x.kind === "cd_track").length + 1;
          await waveEdit("Add CD Track Marker", { op: "add_markers", markers: [newMarker(uuid(), `Track ${n}`, wavePlayhead(), 0, "cd_track")] });
        },
      }),
      ov(waveIsOpen, {
        id: "edit.marker.cart",
        run: async () => {
          const d = wave.current;
          if (!d) return;
          const r = waveSel();
          const m = r
            ? newMarker(uuid(), nextMarkerName(d.markers, "Cart"), r[0], r[1] - r[0], "cart_timer")
            : newMarker(uuid(), nextMarkerName(d.markers, "Cart"), wavePlayhead(), 0, "cart_timer");
          await waveEdit("Add Cart Timer Marker", { op: "add_markers", markers: [m] });
        },
      }),
      ov(waveIsOpen, {
        id: "edit.marker.range",
        run: async () => {
          const d = wave.current;
          const r = waveSel();
          if (!d || !r) return;
          const m = newMarker(uuid(), nextMarkerName(d.markers, "Range"), r[0], r[1] - r[0]);
          await waveEdit("Add Range Marker", { op: "add_markers", markers: [m] });
        },
        enabled: () => waveSel() !== null,
        reason: () => NEED_WAVE_SEL,
      }),
      ov(waveIsOpen, { id: "multitrack.play-pause", run: () => waveSpace() }),
      ov(waveIsOpen, { id: "multitrack.stop", run: () => { stopAudition(true); return take ? finishRecord() : stopTransport(waveTransport); } }),
      ov(waveIsOpen, { id: "transport.play", run: () => playOnly(waveTransport) }),
      ov(waveIsOpen, {
        id: "transport.toggle-loop",
        run: () => editor.togglePlayMode("loop"),
        checked: () => editor.current().playMode === "loop",
      }),
      ov(waveIsOpen, { id: "transport.go-start", run: () => waveTransport.seek(0) }),
      ov(waveIsOpen, { id: "transport.go-end", run: () => waveTransport.seek(wave.current ? sessionEnd(wave.current) : 0) }),
      ov(waveIsOpen, { id: "view.zoom-in", run: () => waveZoom.run?.("in") }),
      ov(waveIsOpen, { id: "view.zoom-out", run: () => waveZoom.run?.("out") }),
      ov(waveIsOpen, { id: "view.zoom-session", run: () => waveZoom.run?.("full") }),
      ov(waveIsOpen, { id: "view.zoom-selection", run: () => waveZoom.run?.("selection"), enabled: () => waveSel() !== null }),
      waveHistory.subscribe(() => (actions.invalidate(), updateWaveRows())),
      waveFile.subscribe(() => (actions.invalidate(), updateWaveRows())),
      waveParkedChanged.subscribe(() => updateWaveRows()),
      mediaPool.subscribe(() => updateWaveRows()),
      editor.subscribe(() => actions.invalidate()),
      wave.subscribe(() => actions.invalidate()),
    ];
  }

  function registerActions(): (() => void)[] {
    const offs = [
      actions.register({
        id: "edit.undo",
        run: () => sessionHistory.undo().then(() => undefined),
        enabled: () => sessionHistory.current.canUndo,
        label: () => (sessionHistory.current.undoLabel ? `Undo ${sessionHistory.current.undoLabel}` : null),
      }),
      actions.register({
        id: "edit.redo",
        run: () => sessionHistory.redo().then(() => undefined),
        enabled: () => sessionHistory.current.canRedo,
        label: () => (sessionHistory.current.redoLabel ? `Redo ${sessionHistory.current.redoLabel}` : null),
      }),
      // Unsaved-changes prompt arrives with session save (task 12).
      actions.register({ id: "file.exit", run: () => exitSafely() }),
      actions.register({ id: "window.reset-layout", run: () => dock.resetToDefault() }),
      actions.register({ id: "window.minimize", run: () => minimizeWindow() }),
      actions.register({ id: "edit.keyboard-shortcuts", run: () => void (shortcutsOpen = true) }),
      actions.register({
        id: "edit.clear-cache",
        run: async () => {
          const freed = await cacheClearUnused(files.recentPaths(), "fresh");
          showNotice(freed > 0 ? `Cleared ${(freed / 1e9).toFixed(2)} GB of cache. Settings > Cache can clear more.` : "Nothing in the cache was free to clear. Settings > Cache can clear more.");
        },
      }),
      actions.register({ id: "edit.settings", run: () => openSettings() }),
      actions.register({ id: "settingsbar.open", run: () => openSettings() }),
      ...PAGES.map((page) => actions.register({ id: `settingsbar.page.${settingsSlug(page)}`, run: () => openSettings(page) })),
      ...PAGES.flatMap((page) => [
        actions.register({ id: `edit.settings.page.${settingsSlug(page)}`, run: () => openSettings(page) }),
      ]),
      actions.register({ id: "edit.controllers", run: () => void (controllersOpen = true) }),
      actions.register({ id: "help.shortcuts", run: () => void (shortcutsOpen = true) }),
      actions.register({ id: "help.website", run: () => openLink(LINKS.website) }),
      actions.register({ id: "help.book", run: () => openLink(LINKS.book) }),
      actions.register({ id: "help.discord", run: () => openLink(LINKS.discord) }),
      actions.register({ id: "help.discord-forum", run: () => openLink(LINKS.discordForum) }),
      actions.register({ id: "help.update", run: () => void checkUpdate(true) }),
      actions.register({ id: "help.github", run: () => openLink(LINKS.github) }),
      actions.register({ id: "help.discussions", run: () => openLink(LINKS.discussions) }),
      actions.register({ id: "help.discord-aae", run: () => openLink(LINKS.discordAae) }),
      actions.register({ id: "help.report", run: () => openLink(reportUrl(info?.version ?? null, navigator.userAgent)) }),
      actions.register({
        id: "help.bug-info",
        run: async () => {
          const doc = session.current;
          const w = wave.current;
          const plugins = [...new Set([...(doc ? pluginSlots(doc) : []), ...(w ? pluginSlots(w) : [])].map((s) => s.effect))];
          // The sound device and driver, so a "device did not respond" report says which one.
          const drv = await audioDriver().catch(() => null);
          const outs = await audioOutputs(drv?.asio).catch(() => []);
          const picked = outs.find((o) => o.isDefault)?.name;
          const channels = await outputChannels().catch(() => 0);
          const audio = [
            `Audio driver: ${drv ? (drv.asio ? "ASIO" : "system") : "unknown"}${drv ? ` (ASIO ${drv.asioBuilt ? `built in, ${drv.drivers.length} installed` : "not in this build"})` : ""}`,
            `Output device: ${settings.current.output ?? picked ?? "unknown"}${settings.current.output ? "" : " (system default)"}`,
            `Output channels: ${channels || "unknown"}`,
            `Buffer request: ${settings.current.bufferFrames ? `${settings.current.bufferFrames} frames` : "the driver's own"}`,
          ];
          const startup = (await startupTiming().catch(() => ""))
            .split("\n")
            .filter((l) => l.trim());
          const text = bugInfoText({
            appVersion: info?.version ?? "unknown",
            system: navigator.userAgent,
            state: [`Editor: ${inWave() ? "Waveform" : "Multitrack"}`, `Playing: ${transport.current.playing || waveTransport.current.playing ? "yes" : "no"}`],
            plugins,
            audio,
            startup,
          });
          try {
            await navigator.clipboard.writeText(text);
            showNotice("Details copied. Paste them into your bug report.");
          } catch {
            showError("Could not copy to the clipboard.");
          }
        },
      }),
      actions.register({ id: "help.about", run: () => void (aboutOpen = true) }),
      actions.register({ id: "help.log", run: () => void (logOpen = true) }),
      actions.register({ id: "help.guide", run: () => void (guideOpen = true) }),
      actions.register({
        id: "file.import-files",
        run: async () => importPaths(await pickMediaFiles()),
      }),
      actions.register({
        id: "file.edit-tags",
        run: async () => {
          const [path] = await pickMediaFiles();
          if (!path) return;
          if (waveFile.current()?.path === path) {
            showNotice("That file is open in the Waveform editor. Save and close it first, then edit its tags.");
            return;
          }
          try {
            tagsEdit = { path, tags: await tagsRead(path) };
          } catch (e) {
            showError(e);
          }
        },
      }),
      actions.register({
        id: "file.import-folder",
        run: async () => {
          const folder = await pickMediaFolder();
          if (folder) await importPaths([folder]);
        },
      }),
      actions.register({
        id: "file.reveal",
        run: () => {
          const first = mediaPool.selectedItems()[0];
          return first ? revealMedia(first.path) : undefined;
        },
        enabled: () => mediaPool.current.selected.size === 1,
        label: () => revealLabel(),
        reason: () => "Select one file in the Files panel.",
      }),
      actions.register({
        id: "edit.delete",
        run: () => areaOps()?.remove(),
        enabled: () => (areaOps()?.selected() ?? 0) > 0,
        label: () => areaOps()?.deleteLabel ?? null,
        reason: () => (areaOps() ? "Nothing is selected." : AREA_FIRST),
      }),
      actions.register({
        id: "edit.select-all",
        run: () => areaOps()?.selectAll(),
        enabled: () => (areaOps()?.total() ?? 0) > 0,
        reason: () => (areaOps() ? "Nothing to select." : AREA_FIRST),
      }),
      actions.register({
        id: "edit.deselect",
        run: () => areaOps()?.deselect(),
        enabled: () => (areaOps()?.selected() ?? 0) > 0,
        reason: () => (areaOps() ? "Nothing is selected." : AREA_FIRST),
      }),
      actions.register({
        id: "edit.find",
        run: () => {
          // The Editor has nothing to search yet, so Find goes to the Files panel.
          const area = currentArea() === "libraries" ? "libraries" : "files";
          dock.show(area);
          // The panel may have just been opened; wait a frame for it to render.
          requestAnimationFrame(() =>
            document.querySelector<HTMLInputElement>(`[data-area="${area}"] input[type="search"]`)?.focus(),
          );
        },
      }),
    ];
    const view = () => session.current?.view;
    /** Moves the playhead, and scrolls the Editor to it when it jumped out of view. */
    const seekAndShow = async (to: number, at = 0.5) => {
      await transport.seek(to);
      const v = view();
      if (!v) return;
      const scroll = revealScroll(v.scroll, Math.round(editor.current().width * v.samples_per_pixel), to, at);
      if (scroll !== null) session.setView({ ...v, scroll });
    };
    const zoomBy = (factor: number) => {
      const v = view();
      if (!v) return;
      const w = editor.current().width;
      const z = zoomAround({ spp: v.samples_per_pixel, scroll: v.scroll }, factor, w / 2, maxSppFor(w, contentEnd(), session.current?.sample_rate ?? 48000));
      session.setView({ ...v, samples_per_pixel: z.spp, scroll: z.scroll });
    };
    /** Moves the playhead to the previous or next marker, or (not `markersOnly`) clip edge or selection edge. */
    const jumpEdge = (dir: -1 | 1, markersOnly: boolean) => {
      const doc = session.current;
      if (!doc) return Promise.resolve();
      const here = transport.current.position;
      const edges = new Set<number>(doc.markers.map((m) => m.position));
      if (!markersOnly) {
        const media = new Map(doc.media.map((m) => [m.id, m]));
        for (const t of doc.tracks)
          for (const c of t.clips) {
            edges.add(c.start);
            edges.add(c.start + clipLength(c, media.get(c.media_id), doc.sample_rate));
          }
        const sel = doc.view.selection;
        if (sel) {
          edges.add(sel.start);
          edges.add(sel.end);
        }
      }
      const slack = Math.max(1, Math.round(doc.sample_rate / 1000));
      const list = [...edges].filter((e) => (dir < 0 ? e < here - slack : e > here + slack));
      const to = list.length ? (dir < 0 ? Math.max(...list) : Math.min(...list)) : dir < 0 ? 0 : contentEnd();
      return seekAndShow(to);
    };
    /** Where the session's last clip (audio or MIDI) ends. */
    const contentEnd = () => {
      const doc = session.current;
      return doc ? sessionEnd(doc) : 0;
    };
    /** Where a "clips to ..." selection starts or ends: the chosen clips, or the playhead when none are chosen. */
    const clipSpan = () => {
      const doc = session.current;
      if (!doc) return null;
      const media = new Map(doc.media.map((m) => [m.id, m]));
      let first = Infinity;
      let last = -Infinity;
      let any = false;
      for (const t of doc.tracks)
        for (const c of t.clips) {
          if (!editor.current().selectedClips.has(c.id)) continue;
          any = true;
          first = Math.min(first, c.start);
          last = Math.max(last, c.start + clipLength(c, media.get(c.media_id), doc.sample_rate));
        }
      return any ? { first, last } : { first: playheadNow(), last: playheadNow() };
    };
    const selectClipActions = () => {
      const pick = (label: string, ids: string[], track: string | null) => {
        if (ids.length === 0) {
          showNotice(`${label}: no clips there.`);
          return;
        }
        editor.selectClips(ids, track);
      };
      return [
        actions.register({
          id: "edit.select-next-clip",
          run: () => {
            const t = selectedTrack();
            if (!t) return;
            const id = nextClipId(t.clips, editor.current().selectedClips, playheadNow());
            if (id) editor.selectClips([id], t.id);
            else showNotice("There is no next clip in this track.");
          },
          enabled: () => (selectedTrack()?.clips.length ?? 0) > 0,
          reason: () => "Select a track with clips first.",
        }),
        actions.register({
          id: "edit.select-clips-track-end",
          run: () => {
            const t = selectedTrack();
            if (!t) return;
            const from = anchorStart(t.clips, editor.current().selectedClips, playheadNow());
            pick("Clips to End of Track", clipsFrom(t.clips, from), t.id);
          },
          enabled: () => (selectedTrack()?.clips.length ?? 0) > 0,
          reason: () => "Select a track with clips first.",
        }),
        actions.register({
          id: "edit.select-clips-session-start",
          run: () => {
            const doc = session.current;
            if (!doc) return;
            const all = doc.tracks.flatMap((t) => t.clips);
            const to = anchorStart(all, editor.current().selectedClips, playheadNow());
            pick("Clips to Start of Session", all.length ? clipsUpTo(all, to) : [], editor.current().selectedTrack);
          },
          enabled: () => contentEnd() > 0,
          reason: () => "The session has no clips yet.",
        }),
        actions.register({
          id: "edit.select-clips-session-end",
          run: () => {
            const doc = session.current;
            if (!doc) return;
            const all = doc.tracks.flatMap((t) => t.clips);
            const from = anchorStart(all, editor.current().selectedClips, playheadNow());
            pick("Clips to End of Session", clipsFrom(all, from), editor.current().selectedTrack);
          },
          enabled: () => contentEnd() > 0,
          reason: () => "The session has no clips yet.",
        }),
        actions.register({
          id: "edit.select-view-time",
          run: () => {
            const v = view();
            if (!v) return;
            const w = editor.current().width;
            session.setView({ ...v, selection: { start: Math.max(0, v.scroll), end: Math.max(0, v.scroll) + Math.round(w * v.samples_per_pixel) } });
          },
          enabled: () => session.current !== null,
        }),
        actions.register({
          id: "edit.select-all-time",
          run: () => {
            const v = view();
            const end = contentEnd();
            if (v && end > 0) session.setView({ ...v, selection: { start: 0, end } });
          },
          enabled: () => contentEnd() > 0,
          reason: () => "The session has no clips yet.",
        }),
        actions.register({
          id: "edit.select-time-around-clips",
          run: () => {
            const v = view();
            const span = clipSpan();
            if (v && span && editor.current().selectedClips.size > 0) session.setView({ ...v, selection: { start: span.first, end: span.last } });
          },
          enabled: () => editor.current().selectedClips.size > 0,
          reason: () => "Select clips first.",
        }),
        actions.register({
          id: "edit.clear-time-selection",
          run: () => {
            const v = view();
            if (v) session.setView({ ...v, selection: null });
          },
          enabled: () => timeSel() !== null,
          reason: () => "There is no time selection.",
        }),
      ];
    };
    offs.push(
      actions.register({ id: "multitrack.play-pause", run: () => spaceToggle(transport) }),
      actions.register({
        id: "multitrack.record",
        run: () => toggleRecord(),
        label: () => (take ? "Stop Recording" : "Record"),
      }),
      actions.register({ id: "multitrack.stop", run: () => (take ? finishRecord() : stopTransport(transport)) }),
      actions.register({ id: "transport.play", run: () => playOnly(transport) }),
      actions.register({
        id: "transport.toggle-loop",
        run: () => undefined,
        enabled: () => false,
        reason: () => "Loop Playback repeats the time selection in the Waveform Editor.",
      }),
      actions.register({
        id: "multitrack.properties",
        enabled: () => session.current !== null,
        run: () => {
          propertiesOpen = true;
        },
      }),
      actions.register({ id: "multitrack.add.mono", run: () => addTrack(false) }),
      actions.register({
        id: "multitrack.add-tracks",
        run: () => {
          addTracksOpen = true;
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "multitrack.return-on-stop",
        run: () => {
          settings.set({ ...settings.current, returnOnStop: !settings.current.returnOnStop });
          actions.invalidate();
        },
        checked: () => settings.current.returnOnStop,
      }),
      actions.register({
        id: "multitrack.stop-at-selection",
        run: () => {
          settings.set({ ...settings.current, stopAtSelectionEnd: !settings.current.stopAtSelectionEnd });
          applyAppSettings(settings.current, false);
          actions.invalidate();
        },
        checked: () => settings.current.stopAtSelectionEnd,
      }),
      actions.register({ id: "multitrack.add.stereo", run: () => addTrack(true) }),
      actions.register({ id: "multitrack.add.guest", run: () => addGuestTrack(), enabled: () => session.current !== null }),
      ...(
        [
          ["view.mode.podcast", "default"],
          ["view.mode.voiceover", "voiceover"],
        ] as const
      ).map(([id, ws]) =>
        actions.register({
          id,
          run: () => {
            const cur = settings.current;
            if (cur.musicMode) settings.set({ ...cur, musicMode: false, metronome: { ...cur.metronome, on: false } });
            return dock.switchTo(ws);
          },
          checked: () => wsState.current === ws && !settings.current.musicMode,
        }),
      ),
      actions.register({ id: "multitrack.add.midi", run: () => addMidiTrack(), enabled: () => session.current !== null, visible: () => settings.current.musicMode }),
      ...THEME_CHOICES.map((t) =>
        actions.register({
          id: `view.theme.${t.id}`,
          run: () => {
            settings.set({ ...settings.current, theme: t.id });
            applyAppSettings(settings.current, false);
            actions.invalidate();
          },
          checked: () => settings.current.theme === t.id,
        }),
      ),
      actions.register({
        id: "view.quick-actions",
        run: () => {
          settings.set({ ...settings.current, quickActionsBar: !settings.current.quickActionsBar });
          actions.invalidate();
        },
        checked: () => settings.current.quickActionsBar,
      }),
      actions.register({
        id: "favorites.none",
        run: () => {},
        enabled: () => false,
        visible: () => settings.current.favorites.length === 0,
        reason: () => "Right-click any menu command and pick Add to Favorites.",
      }),
      actions.register({
        id: "favorites.clear",
        run: () => clearFavorites(),
        enabled: () => settings.current.favorites.length > 0,
        reason: () => "Nothing is pinned yet.",
      }),
      ...Array.from({ length: MAX_FAVORITES }, (_, i) =>
        actions.register({
          id: `${FAVORITE_SLOT_PREFIX}${i + 1}`,
          run: async () => {
            const t = favoriteTarget(i);
            if (t) await actions.run(t);
          },
          visible: () => favoriteTarget(i) !== undefined,
          enabled: () => {
            const t = favoriteTarget(i);
            return t !== undefined && actions.isEnabled(t);
          },
          reason: () => {
            const t = favoriteTarget(i);
            return t ? (actions.reason(t) ?? "Not available in this editor right now.") : null;
          },
          label: () => {
            const t = favoriteTarget(i);
            return t ? (actions.label(t) ?? favoriteLabel(t)) : null;
          },
          checked: () => {
            const t = favoriteTarget(i);
            return t ? actions.isChecked(t) : undefined;
          },
        }),
      ),
      actions.register({
        id: "view.mode.music",
        run: () => {
          const cur = settings.current;
          // Turning it off also stops the metronome, so nothing keeps clicking out of sight.
          settings.set({ ...cur, musicMode: !cur.musicMode, metronome: cur.musicMode ? { ...cur.metronome, on: false } : cur.metronome });
          actions.invalidate();
        },
        checked: () => settings.current.musicMode,
      }),
      actions.register({ id: "multitrack.add.bus", run: () => addBus(true), enabled: () => session.current !== null }),
      actions.register({ id: "multitrack.add.bus-mono", run: () => addBus(false), enabled: () => session.current !== null }),
      actions.register({
        id: "multitrack.delete-track",
        run: async () => {
          const t = trackToDelete();
          if (t?.kind === "track") await session.edit("Delete Track", { op: "remove_track", id: t.id }, sessionHistory);
          else if (t?.kind === "bus") await session.edit("Delete Bus", { op: "remove_bus", id: t.id }, sessionHistory);
          editor.selectTrack(null);
        },
        enabled: () => trackToDelete() !== null,
        reason: () => "Select a track first.",
      }),
      actions.register({
        id: "multitrack.duplicate-track",
        run: async () => {
          const doc = session.current;
          const t = selectedTrack();
          if (!doc || !t) return;
          const copy = freshIds(JSON.parse(JSON.stringify(t)) as typeof t);
          copy.name = `${t.name} copy`;
          const index = doc.tracks.findIndex((x) => x.id === t.id) + 1;
          await session.edit("Duplicate Track", { op: "restore_track", track: copy, index }, sessionHistory);
          editor.selectTrack(copy.id);
        },
        enabled: () => selectedTrack() !== null,
        reason: () => "Select a track first.",
      }),
      actions.register({
        id: "multitrack.swap-stereo",
        run: () => setTrackChannels("Swap Stereo Channels", "swap"),
        enabled: () => stereoClipsOfSelected().length > 0,
        reason: () => "Select a track that has stereo clips.",
      }),
      actions.register({
        id: "multitrack.stereo-to-mono",
        run: () => setTrackChannels("Split Stereo to Center Mono", "mono"),
        enabled: () => stereoClipsOfSelected().length > 0,
        reason: () => "Select a track that has stereo clips.",
      }),
      actions.register({
        id: "multitrack.delete-empty",
        run: async () => {
          const empty = (session.current?.tracks ?? []).filter((t) => t.clips.length === 0);
          if (!empty.length) return;
          await session.edit(
            empty.length === 1 ? "Delete Empty Track" : "Delete Empty Tracks",
            { op: "batch", ops: empty.map((t) => ({ op: "remove_track" as const, id: t.id })) },
            sessionHistory,
          );
        },
        enabled: () => (session.current?.tracks ?? []).some((t) => t.clips.length === 0),
        reason: () => "No empty tracks.",
      }),
      ...visibilityActions(),
      actions.register({
        id: "multitrack.insert-files",
        run: async () => {
          const paths = await pickMediaFiles();
          if (paths.length) await placeFiles(paths, editor.current().selectedTrack, view()?.playhead ?? 0);
        },
      }),
      actions.register({
        id: "multitrack.insert-tracks",
        run: async () => {
          const paths = await pickTrackFiles();
          if (paths.length) await placeAsTracks(paths, 0);
        },
        enabled: () => session.current !== null,
        reason: () => "Open or create a session first.",
      }),
      // Files panel right-click.
      actions.register({
        id: "files.edit",
        run: () => {
          const it = mediaPool.selectedItems().find((x) => x.status === "ready");
          if (it) void openInWaveform(it.path, it.stream);
        },
        enabled: () => mediaPool.selectedItems().some((x) => x.status === "ready"),
        reason: () => "Select a file that has finished reading.",
      }),
      actions.register({
        id: "files.insert-at-playhead",
        run: async () => {
          const paths = mediaPool.selectedItems().filter((x) => x.status === "ready").map((x) => x.path);
          if (!paths.length) return;
          if (inWave()) editor.setMode("multitrack");
          // Always one after another on one track, whatever the drop setting says.
          await placeFiles(paths, editor.current().selectedTrack, view()?.playhead ?? 0, "sequence");
        },
        enabled: () => session.current !== null && mediaPool.selectedItems().some((x) => x.status === "ready"),
        reason: () => (session.current ? "Select files in the Files panel first." : "Open or create a session first."),
      }),
      actions.register({
        id: "files.insert-each-track",
        run: async () => {
          const paths = mediaPool.selectedItems().filter((x) => x.status === "ready").map((x) => x.path);
          if (!paths.length) return;
          if (inWave()) editor.setMode("multitrack");
          // Side by side: the selected track and the empty ones below it, then new tracks, all from the playhead.
          await placeFiles(paths, editor.current().selectedTrack, view()?.playhead ?? 0, "tracks");
        },
        enabled: () => session.current !== null && mediaPool.selectedItems().some((x) => x.status === "ready"),
        reason: () => (session.current ? "Select files in the Files panel first." : "Open or create a session first."),
      }),
      actions.register({
        id: "multitrack.insert-selected-tracks",
        run: () => placeAsTracks(mediaPool.selectedItems().map((it) => it.path), 0),
        enabled: () => session.current !== null && mediaPool.selectedItems().length > 0,
        reason: () => (session.current ? "Select files in the Files panel first." : "Open or create a session first."),
      }),
      actions.register({ id: "view.zoom-in", run: () => zoomBy(0.5), enabled: () => session.current !== null }),
      actions.register({ id: "view.zoom-out", run: () => zoomBy(2), enabled: () => session.current !== null }),
      actions.register({ id: "view.editor.toggle", run: async () => void (await actions.run(inWave() ? "view.editor.multitrack" : "view.editor.waveform")) }),
      ...SPEEDS.map((p) =>
        actions.register({
          id: `transport.speed-${p}`,
          run: () => chooseSpeed(p).catch(showError),
          enabled: () => settings.current.playbackSpeed,
          reason: () => "Turn on Playback speed in Settings > Playback and Recording first.",
          checked: () => speedNow === p,
        }),
      ),
      actions.register({ id: "transport.go-start", run: () => seekAndShow(0), enabled: () => session.current !== null }),
      actions.register({ id: "transport.go-end", run: () => seekAndShow(contentEnd(), 0.9), enabled: () => session.current !== null }),
      actions.register({ id: "transport.prev-edge", run: () => jumpEdge(-1, false), enabled: () => session.current !== null }),
      actions.register({ id: "transport.next-edge", run: () => jumpEdge(1, false), enabled: () => session.current !== null }),
      actions.register({ id: "transport.prev-marker", run: () => jumpEdge(-1, true), enabled: () => session.current !== null }),
      actions.register({ id: "transport.next-marker", run: () => jumpEdge(1, true), enabled: () => session.current !== null }),
      ...(
        [
          ["transport.step-left", "step-left"],
          ["transport.step-right", "step-right"],
          ["transport.page-left", "page-left"],
          ["transport.page-right", "page-right"],
          ["transport.to-in", "to-in"],
          ["transport.to-out", "to-out"],
        ] as [string, HeadMove][]
      ).map(([id, move]) =>
        actions.register({
          id,
          run: async () => {
            const wv = waveIsOpen();
            const d = wv ? wave.current : session.current;
            if (!d) return;
            const t = wv ? waveTransport : transport;
            // Steps in quick succession mean the key is held: each covers more.
            const now = performance.now();
            stepStreak = move.startsWith("step") && now - stepAt < 220 ? stepStreak + 1 : 0;
            if (move.startsWith("step")) stepAt = now;
            const to = headTarget(move, {
              pixels: stepPixels(stepStreak),
              // Stopped, the playhead is the one in the view (a click sets it); the transport's own position is only live while playing.
              pos: t.current.playing ? t.current.position : d.view.playhead,
              end: sessionEnd(d),
              spp: d.view.samples_per_pixel,
              width: get(laneWidths)[wv ? "waveform" : "multitrack"],
              sel: d.view.selection ?? null,
            });
            if (to === null) return;
            if (wv) await waveTransport.seek(to);
            else await seekAndShow(to);
          },
          enabled: () => (waveIsOpen() ? wave.current !== null : session.current !== null),
          reason: () => "Open a session or a file first.",
        }),
      ),
      ...(
        [
          ["edit.sel.start-left", "start-left"],
          ["edit.sel.start-right", "start-right"],
          ["edit.sel.end-left", "end-left"],
          ["edit.sel.end-right", "end-right"],
        ] as [string, EdgeMove][]
      ).map(([id, move]) =>
        actions.register({
          id,
          run: () => {
            const wv = waveIsOpen();
            const d = wv ? wave.current : session.current;
            if (!d) return;
            const step = Math.max(1, Math.round(d.view.samples_per_pixel));
            const sel = d.view.selection ?? null;
            const next = adjustSelection(sel, move, step, Math.max(sessionEnd(d), (sel?.end ?? 0) + step));
            if (!next) return;
            (wv ? wave : session).setView({ ...d.view, selection: next });
          },
          enabled: () => {
            const d = waveIsOpen() ? wave.current : session.current;
            return !!d?.view.selection && d.view.selection.end > d.view.selection.start;
          },
          reason: () => "There is no time selection.",
        }),
      ),
      actions.register({
        id: "transport.jump-to",
        run: async () => {
          const wv = waveIsOpen();
          const d = wv ? wave.current : session.current;
          if (!d) return;
          const text = await promptText("Jump to Time", "Move the playhead to (for example 1:05.250)", "0:00.000");
          if (text === null) return;
          const to = jumpTarget(text, d.sample_rate, editor.current().timeFormat, settings.current.timecodeFps, sessionEnd(d));
          if (to === null) {
            showNotice("That is not a time. Try 1:05.250 or 65.25.");
            return;
          }
          if (wv) await waveTransport.seek(to);
          else await seekAndShow(to);
        },
        enabled: () => (waveIsOpen() ? wave.current !== null : session.current !== null),
        reason: () => "Open a session or a file first.",
      }),
      actions.register({
        id: "view.zoom-session",
        run: () => {
          const v = view();
          if (!v) return;
          const f = fit(contentEnd(), editor.current().width);
          session.setView({ ...v, samples_per_pixel: f.spp, scroll: 0 });
        },
        enabled: () => contentEnd() > 0,
        reason: () => "The session has no clips yet.",
      }),
      // Zoom Out Full shows the whole session (or the whole file in the Waveform editor), like Zoom to Session.
      actions.register({
        id: "view.zoom-out-full",
        run: () => actions.run("view.zoom-session").then(() => undefined),
        enabled: () => (inWave() ? waveIsOpen() : contentEnd() > 0),
        reason: () => "The session has no clips yet.",
      }),
      // Vertical zoom is track height: every open track, one undoable step.
      actions.register({
        id: "view.zoom-in-vertical",
        run: () => resizeAllTracks((h) => h * 1.25),
        enabled: () => !inWave() && (session.current?.tracks.some((t) => !t.collapsed) ?? false),
        reason: () => "Open a session with tracks in the Multitrack Editor first.",
      }),
      actions.register({
        id: "view.zoom-out-vertical",
        run: () => resizeAllTracks((h) => h / 1.25),
        enabled: () => !inWave() && (session.current?.tracks.some((t) => !t.collapsed) ?? false),
        reason: () => "Open a session with tracks in the Multitrack Editor first.",
      }),
      actions.register({
        id: "view.zoom-all-axes",
        run: async () => {
          if (inWave()) return void (await actions.run("view.zoom-session"));
          await actions.run("view.zoom-session");
          await resizeAllTracks(() => DEFAULT_TRACK_HEIGHT);
        },
        enabled: () => (inWave() ? waveIsOpen() : contentEnd() > 0 || (session.current?.tracks.length ?? 0) > 0),
        reason: () => "Open a session first.",
      }),
      actions.register({
        id: "clip.nudge-left",
        run: () => nudgeClips(-1),
        enabled: () => !inWave() && nudgeable().length > 0,
        reason: () => "Select clips that are not locked first.",
      }),
      actions.register({
        id: "clip.nudge-right",
        run: () => nudgeClips(1),
        enabled: () => !inWave() && nudgeable().length > 0,
        reason: () => "Select clips that are not locked first.",
      }),
      actions.register({
        id: "clip.nudge-left-5",
        run: () => nudgeClips(-1, 5),
        enabled: () => !inWave() && nudgeable().length > 0,
        reason: () => "Select clips that are not locked first.",
      }),
      actions.register({
        id: "clip.nudge-right-5",
        run: () => nudgeClips(1, 5),
        enabled: () => !inWave() && nudgeable().length > 0,
        reason: () => "Select clips that are not locked first.",
      }),
      actions.register({
        id: "view.follow-playhead",
        run: () => editor.setFollowPlayhead(!editor.current().followPlayhead),
        checked: () => editor.current().followPlayhead,
      }),
      actions.register({
        id: "clip.split-channels",
        run: () => splitChannels(),
        enabled: () => !inWave() && exporting === null && splittableClips().length > 0,
        reason: () => "Select a clip from a file with two or more channels.",
      }),
      actions.register({
        id: "clip.split-bands",
        run: () => splitBands(),
        enabled: () => !inWave() && exporting === null && bandClips().length > 0,
        reason: () => "Select a clip that is not locked or reversed.",
      }),
      actions.register({
        id: "fx.capture-noise-print",
        run: () => captureNoisePrint(),
        enabled: () => noiseSelection() !== null && fxTarget() !== null,
        reason: () => "Select a stretch of only the noise, and a track or clip to put the print on.",
      }),
      actions.register({
        id: "fx.hide-windows",
        run: () => hideAllEffectWindows(),
        enabled: () => true,
        reason: () => "",
      }),
      actions.register({
        id: "edit.select-track-clips",
        run: () => {
          const t = selectedTrack();
          if (t) editor.selectClips(t.clips.map((c) => c.id), t.id);
        },
        enabled: () => (selectedTrack()?.clips.length ?? 0) > 0,
        reason: () => "Select a track with clips first.",
      }),
      actions.register({
        id: "view.time.decimal",
        run: () => editor.setTimeFormat("time"),
        checked: () => editor.current().timeFormat === "time",
      }),
      actions.register({
        id: "view.time.seconds",
        run: () => editor.setTimeFormat("seconds"),
        checked: () => editor.current().timeFormat === "seconds",
      }),
      actions.register({
        id: "view.time.bars",
        run: () => editor.setTimeFormat("bars"),
        checked: () => editor.current().timeFormat === "bars",
        visible: () => settings.current.musicMode || editor.current().timeFormat === "bars",
      }),
      actions.register({
        id: "view.time.samples",
        run: () => editor.setTimeFormat("samples"),
        checked: () => editor.current().timeFormat === "samples",
      }),
      actions.register({
        id: "view.env.volume",
        run: () => editor.setShowVolume(!editor.current().showVolume),
        checked: () => editor.current().showVolume,
      }),
      actions.register({
        id: "view.env.fx",
        run: () => editor.setShowFx(!editor.current().showFx),
        checked: () => editor.current().showFx,
      }),
      actions.register({
        id: "view.env.pan",
        run: () => editor.setShowPan(!editor.current().showPan),
        checked: () => editor.current().showPan,
      }),
      actions.register({
        id: "view.time.timecode",
        run: () => editor.setTimeFormat("timecode"),
        checked: () => editor.current().timeFormat === "timecode",
      }),
      ...TIMECODE_RATES.map((r) =>
        actions.register({
          id: `view.timecode-rate.${r}`,
          run: () => {
            settings.set({ ...settings.current, timecodeFps: r });
            editor.setTimeFormat("timecode");
          },
          checked: () => settings.current.timecodeFps === r,
        }),
      ),
      ...(
        [
          ["file.export.mixdown", "all", "file"],
          ["file.export.selection", "selection", "file"],
          ["file.export.clips", "clips", "file"],
          ["multitrack.mixdown.all", "all", "files-panel"],
          ["multitrack.mixdown.selection", "selection", "files-panel"],
          ["multitrack.mixdown.clips", "clips", "files-panel"],
          ["multitrack.bounce.selection", "selection", "track"],
          ["multitrack.bounce.clips", "clips", "track"],
          ["multitrack.bounce.track", "track", "track"],
          ["multitrack.bounce.clips-in-selection", "clips-in-selection", "track"],
        ] as const
      ).map(([id, source, target]) =>
        actions.register({
          id,
          run: () => mixDown(source, target),
          enabled: () => exporting === null && mixRange(source) !== null && contentEnd() > 0,
          reason: () =>
            contentEnd() === 0
              ? "The session has no clips yet."
              : source === "selection"
                ? "Drag across empty space or the ruler to select a time range."
                : source === "track"
                  ? "Select a track that has clips."
                  : source === "clips-in-selection"
                    ? "Select clips and drag across them to select a time range."
                    : "Select clips first.",
        }),
      ),
      ...Array.from({ length: WORKSPACE_SLOTS }, (_, i) =>
        actions.register({
          id: `window.workspace.${i + 1}`,
          run: () => {
            const w = wsState.items[i];
            if (w) return dock.switchTo(w.id);
          },
          label: () => wsState.items[i]?.name ?? null,
          visible: () => i < wsState.items.length,
          checked: () => wsState.items[i]?.id === wsState.current,
        }),
      ),
      actions.register({ id: "window.workspace.reset", run: () => dock.resetCurrent() }),
      actions.register({
        id: "window.workspace.save-changes",
        run: async () => {
          await dock.saveChanges();
          showNotice(`Saved "${dock.currentWorkspace.name}". Reset Workspace now returns to this arrangement.`);
        },
        enabled: () => !dock.currentWorkspace.builtIn,
        reason: () => "Built-in workspaces keep their own starting layout. Use Save as New Workspace.",
      }),
      actions.register({
        id: "window.workspace.save-as",
        run: async () => {
          const name = await promptText("Save as New Workspace", "Workspace name", `${dock.currentWorkspace.name} copy`);
          if (name) await dock.saveAs(name);
        },
      }),
      actions.register({
        id: "window.workspace.delete",
        run: async () => {
          const w = dock.currentWorkspace;
          const ok = await ask("Delete workspace", `Delete the workspace "${w.name}"? This cannot be undone.`, [
            { label: "Delete", value: "yes", primary: true },
            { label: "Cancel", value: "no" },
          ]);
          if (ok === "yes") await dock.remove(w.id);
        },
        enabled: () => !dock.currentWorkspace.builtIn,
        reason: () => "Built-in workspaces cannot be deleted.",
      }),
      actions.register({
        id: "clip.group",
        run: () => {
          const g = uuid();
          return editClips("Group Clips", selectedClipDocs().map((c) => ({ id: c.id, group: g })));
        },
        enabled: () => editor.current().selectedClips.size > 1,
        reason: () => "Select two or more clips (Ctrl+click) first.",
      }),
      actions.register({
        id: "clip.group-suspend",
        run: () => {
          setGroupsSuspended(!areGroupsSuspended());
          actions.invalidate();
          showNotice(areGroupsSuspended() ? "Groups are suspended: clicking a grouped clip picks only that clip." : "Groups are back on.");
        },
        checked: () => areGroupsSuspended(),
      }),
      actions.register({
        id: "clip.group-remove-focus",
        run: () => {
          const id = getFocusClip();
          return id ? editClips("Remove Clip from Group", [{ id, ungroup: true }]) : undefined;
        },
        enabled: () => {
          const id = getFocusClip();
          const doc = session.current;
          return !!id && !!doc && !!findClips(doc, [id])[0]?.clip.group;
        },
        reason: () => "Click a grouped clip first.",
      }),
      actions.register({
        id: "multitrack.meter-input",
        run: () => {
          meterInputAll.update((v) => !v);
          syncMonitor(true);
          actions.invalidate();
        },
        checked: () => get(meterInputAll),
        enabled: () => session.current !== null,
        reason: () => "Open a session first.",
      }),
      actions.register({
        id: "clip.ungroup",
        run: () =>
          editClips(
            "Ungroup Clips",
            selectedClipDocs()
              .filter((c) => c.group)
              .map((c) => ({ id: c.id, ungroup: true })),
          ),
        enabled: () => selectedClipDocs().some((c) => c.group),
        reason: () => "Select a grouped clip first.",
      }),
      actions.register({
        id: "file.check-loudness",
        run: () => {
          loud = { report: null, progress: null, target: session.current?.loudness_target || prefs.string(KEY_LOUD_TARGET, DEFAULT_TARGET), region: prefs.string(KEY_LOUD_REGION, guessRegion()), scope: "" };
          return measureLoudness();
        },
        enabled: () => exporting === null && contentEnd() > 0,
        reason: () => "The session has no clips yet.",
      }),
      ...(["frequency", "statistics", "histogram", "problems"] as const).map((tab) =>
        actions.register({
          id: `analysis.${tab}`,
          run: () => openAnalysis(tab),
          enabled: () => exporting === null && contentEnd() > 0,
          reason: () => "The session has no clips yet.",
        }),
      ),
      actions.register({
        id: "file.publish-package",
        run: () => openPublishDialog(),
        enabled: () => exporting === null && contentEnd() > 0,
        reason: () => "The session has no clips yet.",
      }),
      actions.register({
        id: "file.export.video-mix",
        run: async () => {
          const doc = session.current;
          if (!doc?.video || exporting) return;
          const path = await exportPickVideoPath(doc.name, sessionFolder());
          if (!path) return;
          exporting = { title: "Writing the video", progress: 0, floating: true };
          let off: (() => void) | null = null;
          try {
            off = await listen<{ done: number; total: number }>("export-progress", (e) => {
              if (exporting) exporting = { ...exporting, progress: e.payload.total > 0 ? e.payload.done / e.payload.total : 0 };
            });
            await pluginSync.captureAll().catch(showError);
            const r = await exportMixIntoVideo(path, { ...DEFAULT_FORMAT, kind: "m4a", sampleRate: 48_000, channels: 2, aacBitrate: 192 });
            if (!r) {
              showNotice("Export cancelled.");
              return;
            }
            const own = r.droppedAudioTracks ? " The video's own sound is not in the copy." : "";
            const hot = r.peak > 1 ? " The mix goes above 0 dBFS, so it may be clipped in the file." : "";
            showNotice(`Video written. The picture is copied as it was, with your mix as the sound.${own}${hot}`);
          } catch (e) {
            showError(e);
          } finally {
            off?.();
            exporting = null;
          }
        },
        enabled: () => exporting === null && !!session.current?.video && contentEnd() > 0,
        reason: () => (!session.current?.video ? "Open a video first, so the session has a picture." : "The session has no clips yet."),
      }),
      actions.register({
        id: "file.export.sesx",
        run: async () => {
          try {
            const done = await sessionExportSesx();
            if (!done) return;
            const r = done.report;
            const left: string[] = [];
            if (r.chainsLeftOut) left.push(`built-in effects in ${r.chainsLeftOut} Voice ${r.chainsLeftOut === 1 ? "Chain" : "Chains"} (plug-ins are kept)`);
            if (r.envelopesLeftOut) left.push(`envelopes on ${r.envelopesLeftOut} ${r.envelopesLeftOut === 1 ? "clip" : "clips"}`);
            if (r.clipsSimplified) left.push(`${r.clipsSimplified} looped ${r.clipsSimplified === 1 ? "clip" : "clips"} (written as plain clips)`);
            if (r.routingLeftOut) left.push(`bus routing on ${r.routingLeftOut} ${r.routingLeftOut === 1 ? "track or bus" : "tracks and buses"} (every track goes straight to the mix)`);
            if (r.markersLeftOut) left.push(`${r.markersLeftOut} ${r.markersLeftOut === 1 ? "marker" : "markers"}`);
            const name = done.path.split(/[\\/]/).pop();
            showNotice(`Exported ${name}: ${r.tracks} tracks, ${r.clips} clips.${left.length ? ` Left out: ${left.join(", ")}.` : ""} Keep saving your work as .altaudio.`);
          } catch (e) {
            showError(e);
          }
        },
        enabled: () => (session.current?.tracks.length ?? 0) > 0,
        reason: () => "The session has no tracks.",
      }),
      actions.register({
        id: "file.export.markers",
        run: () => {
          const saved = prefs.string(KEY_CHAPTER_FORMAT, "timestamps");
          markersExport = { format: CHAPTER_FORMATS.some((f) => f.id === saved) ? (saved as ChapterFormat) : "timestamps" };
        },
        enabled: () => (markerDoc()?.markers.length ?? 0) > 0,
        reason: () => "Add markers first (Edit > Markers).",
      }),
      actions.register({
        id: "file.export.interchange",
        run: () => {
          interchangeOpen = true;
        },
        enabled: () => !inWave() && (session.current?.tracks.length ?? 0) > 0,
        reason: () => (inWave() ? "Edit lists need a multitrack session." : "The session has no tracks."),
      }),
      ...FX_MENU.map((short) =>
        actions.register({
          id: `fx.add.${short}`,
          run: () => addEffectFromMenu(`altaudio.${short}`),
          enabled: () => fxTarget() !== null,
          reason: () => (inWave() ? "Open a file in the Waveform editor first." : "Select a track or one clip first."),
        }),
      ),
      actions.register({
        id: "fx.match-eq",
        run: () => {
          matchOpen = true;
        },
        enabled: () => !inWave() && (session.current?.tracks.length ?? 0) >= 2,
        reason: () => (inWave() ? "Match EQ works between two tracks in the Multitrack editor." : "Needs two tracks with audio on them."),
      }),
      actions.register({
        id: "fx.loudness-match",
        run: () => openLoudnessMatch(),
        enabled: () => exporting === null && (matchView.now === null || (matchView.now.inPanel && matchView.now.progress === null)) && (session.current?.tracks.some((t) => t.clips.length > 0) ?? false),
        reason: () => "The session has no clips yet.",
      }),
      actions.register({
        id: "file.export.stems",
        run: () => exportStems(),
        enabled: () => exporting === null && (session.current?.tracks.some((t) => t.clips.length > 0 && !t.muted) ?? false),
        reason: () => "The session has no unmuted tracks with clips.",
      }),
      actions.register({
        id: "edit.marker.cue",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const m = newMarker(uuid(), nextMarkerName(doc.markers, settings.current.markerName), playheadNow());
          await session.edit("Add Marker", { op: "add_markers", markers: [m] }, sessionHistory);
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.marker.retake",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const m = newMarker(uuid(), nextMarkerName(doc.markers, "Retake"), playheadNow());
          await session.edit("Add Retake Marker", { op: "add_markers", markers: [m] }, sessionHistory);
          if (take) showNotice("Retake marked.");
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.marker.cut-this",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const m = newMarker(uuid(), nextMarkerName(doc.markers, "Cut this"), playheadNow());
          await session.edit("Add Cut this Marker", { op: "add_markers", markers: [m] }, sessionHistory);
          if (take) showNotice("Cut this marked.");
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.marker.great-bit",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const m = newMarker(uuid(), nextMarkerName(doc.markers, "Great bit"), playheadNow());
          await session.edit("Add Great bit Marker", { op: "add_markers", markers: [m] }, sessionHistory);
          if (take) showNotice("Great bit marked.");
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.set-in",
        run: () => sessionInOut((sel) => markIn(sel, playheadNow(), session.current ? sessionEnd(session.current) : 0)),
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.set-out",
        run: () => sessionInOut((sel) => markOut(sel, playheadNow())),
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.clear-in",
        run: () => sessionInOut((sel) => clearIn(sel, session.current ? sessionEnd(session.current) : 0)),
        enabled: () => timeSel() !== null,
        reason: () => "There is no time selection.",
      }),
      actions.register({
        id: "edit.clear-out",
        run: () => sessionInOut((sel) => clearOut(sel, session.current ? sessionEnd(session.current) : 0)),
        enabled: () => timeSel() !== null,
        reason: () => "There is no time selection.",
      }),
      actions.register({
        id: "edit.marker.subclip",
        run: async () => {
          const doc = session.current;
          const r = timeSel();
          if (!doc || !r) return;
          const m = newMarker(uuid(), nextMarkerName(doc.markers, "Subclip"), r.start, r.end - r.start, "subclip");
          await session.edit("Add Subclip Marker", { op: "add_markers", markers: [m] }, sessionHistory);
        },
        enabled: () => timeSel() !== null,
        reason: () => "Select the part to mark with the Time Selection tool first.",
      }),
      actions.register({
        id: "edit.marker.cd-track",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const n = doc.markers.filter((x) => x.kind === "cd_track").length + 1;
          const m = newMarker(uuid(), `Track ${n}`, playheadNow(), 0, "cd_track");
          await session.edit("Add CD Track Marker", { op: "add_markers", markers: [m] }, sessionHistory);
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.marker.cart",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const r = timeSel();
          const m = r
            ? newMarker(uuid(), nextMarkerName(doc.markers, "Cart"), r.start, r.end - r.start, "cart_timer")
            : newMarker(uuid(), nextMarkerName(doc.markers, "Cart"), playheadNow(), 0, "cart_timer");
          await session.edit("Add Cart Timer Marker", { op: "add_markers", markers: [m] }, sessionHistory);
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.marker.chapter",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const r = timeSel();
          const m = r
            ? newMarker(uuid(), nextMarkerName(doc.markers, "Chapter"), r.start, r.end - r.start, "chapter")
            : newMarker(uuid(), nextMarkerName(doc.markers, "Chapter"), playheadNow(), 0, "chapter");
          await session.edit("Add Chapter Marker", { op: "add_markers", markers: [m] }, sessionHistory);
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.marker.ad-slot",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const r = timeSel();
          const secs = await promptText("Add Ad Slot", "Contracted length of the read (seconds)", r ? ((r.end - r.start) / doc.sample_rate).toFixed(1) : "30");
          if (secs === null) return;
          const len = Number(secs);
          if (!Number.isFinite(len) || len <= 0 || len > 3600) return showNotice("Enter a length in seconds, for example 30 or 60.");
          const contracted = Math.round(len * doc.sample_rate);
          const m = r
            ? newMarker(uuid(), nextMarkerName(doc.markers, "Ad"), r.start, r.end - r.start, "ad_slot")
            : newMarker(uuid(), nextMarkerName(doc.markers, "Ad"), playheadNow(), contracted, "ad_slot");
          await session.edit("Add Ad Slot", { op: "add_markers", markers: [{ ...m, contracted_duration: contracted }] }, sessionHistory);
        },
        enabled: () => session.current !== null,
      }),
      actions.register({
        id: "edit.marker.social",
        run: async () => {
          const doc = session.current;
          const r = timeSel();
          if (!doc || !r) return;
          const m = newMarker(uuid(), nextMarkerName(doc.markers, "Social Clip"), r.start, r.end - r.start, "social_clip");
          await session.edit("Add Social Clip", { op: "add_markers", markers: [m] }, sessionHistory);
        },
        enabled: () => timeSel() !== null,
        reason: () => "Select the part to share with the Time Selection tool first.",
      }),
      actions.register({
        id: "edit.marker.range",
        run: async () => {
          const doc = session.current;
          const r = timeSel();
          if (!doc || !r) return;
          const m = newMarker(uuid(), nextMarkerName(doc.markers, "Range"), r.start, r.end - r.start);
          await session.edit("Add Range Marker", { op: "add_markers", markers: [m] }, sessionHistory);
        },
        enabled: () => timeSel() !== null,
        reason: () => "Drag across empty space or the ruler to select a time range.",
      }),
      // Markers the Markers panel has picked: Rename and Delete act on the Waveform editor's file when it is in front, else the session.
      actions.register({
        id: "edit.marker.rename",
        run: async () => {
          const doc = markerDoc();
          if (!doc) return;
          const picked = pickedMarkers(doc.markers, editor.current().selectedMarkers);
          const m = picked.length === 1 ? picked[0]! : null;
          if (!m) return;
          const name = (await promptText("Rename Marker", "Marker name", m.name))?.trim();
          if (!name || name === m.name) return;
          const op = { op: "set_markers" as const, changes: [{ id: m.id, name }] };
          if (inWave()) await waveEdit("Rename Marker", op);
          else await session.edit("Rename Marker", op, sessionHistory);
        },
        enabled: () => {
          const doc = markerDoc();
          return !!doc && pickedMarkers(doc.markers, editor.current().selectedMarkers).length === 1;
        },
        reason: () => "Pick one marker in the Markers panel first.",
      }),
      actions.register({
        id: "edit.marker.delete",
        run: async () => {
          const doc = markerDoc();
          if (!doc) return;
          const ids = pickedMarkers(doc.markers, editor.current().selectedMarkers).map((m) => m.id);
          if (ids.length === 0) return;
          const op = { op: "remove_markers" as const, ids };
          if (inWave()) await waveEdit(deleteLabel(ids.length), op);
          else await session.edit(deleteLabel(ids.length), op, sessionHistory);
          editor.selectMarkers([]);
        },
        enabled: () => {
          const doc = markerDoc();
          return !!doc && pickedMarkers(doc.markers, editor.current().selectedMarkers).length > 0;
        },
        reason: () => "Pick one or more markers in the Markers panel first.",
      }),
      actions.register({
        id: "edit.marker.delete-all",
        run: async () => {
          const doc = markerDoc();
          if (!doc || doc.markers.length === 0) return;
          const op = { op: "remove_markers" as const, ids: doc.markers.map((m) => m.id) };
          if (inWave()) await waveEdit("Delete All Markers", op);
          else await session.edit("Delete All Markers", op, sessionHistory);
          editor.selectMarkers([]);
        },
        enabled: () => (markerDoc()?.markers.length ?? 0) > 0,
        reason: () => "There are no markers.",
      }),
      actions.register({
        id: "edit.snap.markers",
        run: () => editor.setSnap({ markers: !editor.current().snap.markers }),
        checked: () => editor.current().snap.markers,
        enabled: () => editor.current().snap.on,
      }),
      actions.register({
        id: "edit.snap.ruler",
        run: () => editor.setSnap({ ruler: !editor.current().snap.ruler }),
        checked: () => editor.current().snap.ruler,
        enabled: () => editor.current().snap.on,
      }),
      ...(
        [
          ["light", 4],
          ["normal", 8],
          ["strong", 16],
          ["very-strong", 28],
        ] as const
      ).map(([key, px]) =>
        actions.register({
          id: `edit.snap.strength.${key}`,
          run: () => editor.setSnap({ px }),
          checked: () => editor.current().snap.px === px,
          enabled: () => editor.current().snap.on,
        }),
      ),
      actions.register({
        id: "edit.snap-zero-mode",
        run: () => editor.setSnapZero(!editor.current().snapZero),
        checked: () => editor.current().snapZero,
      }),
      actions.register({
        id: "clip.auto-crossfade",
        run: () => editor.setAutoCrossfade(!editor.current().autoCrossfade),
        checked: () => editor.current().autoCrossfade,
      }),
      actions.register({
        id: "clip.color",
        run: () => {
          const clips = selectedClipDocs();
          if (clips.length) colorFor = { ids: clips.map((c) => c.id), current: clips[0]!.color };
        },
        enabled: () => editor.current().selectedClips.size > 0,
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "edit.copy",
        run: () => void copySelected(),
        enabled: () => inEditor() && editor.current().selectedClips.size > 0,
        reason: () => (inEditor() ? "Select clips first." : "Copy works on clips in the Editor."),
      }),
      actions.register({
        id: "edit.cut",
        run: async () => {
          if (!copySelected()) return;
          const ids = [...editor.current().selectedClips];
          await session.edit(ids.length === 1 ? "Cut Clip" : `Cut ${ids.length} Clips`, { op: "remove_clips", ids }, sessionHistory);
          editor.selectClips([]);
        },
        enabled: () => inEditor() && editor.current().selectedClips.size > 0,
        reason: () => (inEditor() ? "Select clips first." : "Cut works on clips in the Editor."),
      }),
      actions.register({
        id: "edit.paste",
        run: () => pasteAtPlayhead(),
        enabled: () => inEditor() && clipBoard !== null && (session.current?.tracks.length ?? 0) > 0,
        reason: () => (clipBoard ? "Click in the Editor first." : "Copy or cut clips first."),
      }),
      actions.register({
        id: "edit.ripple.clips",
        run: () => guarded("Ripple Delete", () => rippleDeleteClips(session.current!, editor.current().selectedClips), "Select clips first."),
        enabled: () => editor.current().selectedClips.size > 0,
        reason: () => "Select clips first.",
      }),
      actions.register({
        id: "edit.silence-time-clips",
        run: async () => {
          const doc = session.current;
          const r = timeSel();
          if (!doc || !r) return;
          const changes = silenceChanges(doc, editor.current().selectedClips, r.start, r.end);
          if (changes.length === 0) return showNotice("The time selection does not reach any selected clip that is not locked.");
          await editClips(changes.length === 1 ? "Silence Time Selection" : `Silence Time Selection in ${changes.length} Clips`, changes);
        },
        enabled: () => timeSel() !== null && editor.current().selectedClips.size > 0,
        reason: () => (timeSel() ? "Select clips first." : "Drag across empty space in the Editor to select a time range."),
      }),
      actions.register({
        id: "edit.ripple.time-track",
        run: () => {
          const r = timeSel();
          const t = editor.current().selectedTrack;
          if (!r || !t) return;
          return guarded("Ripple Delete", () => rippleDeleteRange(session.current!, [t], r.start, r.end, uuid), "Nothing to delete in that range.");
        },
        enabled: () => timeSel() !== null && editor.current().selectedTrack !== null,
        reason: () => (timeSel() ? "Select a track first." : "Drag across empty space in the Editor to select a time range."),
      }),
      actions.register({
        id: "edit.ripple.time-all",
        run: () => {
          const r = timeSel();
          const doc = session.current;
          if (!r || !doc) return;
          return guarded(
            "Ripple Delete",
            () => rippleDeleteAllTracks(doc, r.start, r.end, uuid),
            "Nothing to delete in that range.",
          ).then(() => {
            const cur = session.current;
            if (cur) session.setView({ ...cur.view, selection: null, playhead: r.start });
          });
        },
        enabled: () => timeSel() !== null,
        reason: () => "Drag across empty space in the Editor to select a time range.",
      }),
      actions.register({
        id: "edit.ripple.time-clips",
        run: () => {
          const r = timeSel();
          const doc = session.current;
          const picked = editor.current().selectedClips;
          if (!r || !doc || picked.size === 0) return;
          const tracks = doc.tracks.filter((t) => t.clips.some((c) => picked.has(c.id))).map((t) => t.id);
          return guarded("Ripple Delete in Selected Clips", () => rippleDeleteRange(doc, tracks, r.start, r.end, uuid, picked), "Nothing to delete in that range.");
        },
        enabled: () => timeSel() !== null && editor.current().selectedClips.size > 0,
        reason: () => (timeSel() ? "Select clips first." : "Drag across empty space in the Editor to select a time range."),
      }),
      actions.register({
        id: "edit.ripple.gap",
        run: () => {
          const doc = session.current;
          const t = editor.current().selectedTrack;
          if (!doc || !t) return;
          return closeGapAt(t, playheadNow());
        },
        enabled: () => editor.current().selectedTrack !== null,
        reason: () => "Select a track first.",
      }),
      ...selectClipActions(),
      actions.register({
        id: "edit.select-to-end",
        run: () => {
          const v = view();
          if (!v) return;
          const end = contentEnd();
          const at = playheadNow();
          if (end > at) session.setView({ ...v, selection: { start: at, end } });
        },
        enabled: () => contentEnd() > 0,
      }),
      actions.register({
        id: "view.zoom-selection",
        run: () => {
          const v = view();
          const r = timeSel();
          if (!v || !r) return;
          const w = editor.current().width;
          const span = r.end - r.start;
          const f = fit(span, w);
          session.setView({ ...v, samples_per_pixel: f.spp, scroll: Math.max(0, Math.round(r.start - span * 0.025)) });
        },
        enabled: () => timeSel() !== null,
        reason: () => "Drag across empty space in the Editor to select a time range.",
      }),
      actions.register({
        id: "clip.trim.selection",
        run: () => {
          const doc = session.current;
          const r = timeSel();
          if (!doc || !r) return;
          return editClips("Trim to Selection", trimToRange(doc, editor.current().selectedClips, r.start, r.end));
        },
        enabled: () => timeSel() !== null && editor.current().selectedClips.size > 0,
        reason: () => "Select clips and a time range first.",
      }),
      actions.register({
        id: "edit.snap.on",
        run: () => editor.setSnap({ on: !editor.current().snap.on }),
        checked: () => editor.current().snap.on,
      }),
      actions.register({
        id: "edit.snap.clips",
        run: () => editor.setSnap({ clips: !editor.current().snap.clips }),
        checked: () => editor.current().snap.clips,
        enabled: () => editor.current().snap.on,
      }),
      actions.register({
        id: "edit.snap.playhead",
        run: () => editor.setSnap({ playhead: !editor.current().snap.playhead }),
        checked: () => editor.current().snap.playhead,
        enabled: () => editor.current().snap.on,
      }),
      ...([-1, 1] as const).map((dir) =>
        actions.register({
          id: dir < 0 ? "clip.to-track-above" : "clip.to-track-below",
          run: () => moveClipsToTrack(dir),
          enabled: () => clipsTrackMove(dir) !== null,
          reason: () => (editor.current().selectedClips.size === 0 ? "Select clips first." : dir < 0 ? "The clips are already on the top track, or one is locked." : "The clips are already on the bottom track, or one is locked."),
        }),
      ),
      ...(["front", "back"] as const).map((move) =>
        actions.register({
          id: move === "front" ? "clip.bring-front" : "clip.send-back",
          run: async () => {
            const doc = session.current;
            if (!doc) return;
            const changes = stackChanges(doc, editor.current().selectedClips, move);
            if (changes.length === 0) return showNotice(move === "front" ? "The selected clips are already in front, or locked." : "The selected clips are already at the back, or locked.");
            await editClips(move === "front" ? "Bring Clip to Front" : "Send Clip to Back", changes);
          },
          enabled: () => editor.current().selectedClips.size > 0,
          reason: () => "Select a clip first.",
        }),
      ),
      ...Array.from({ length: BOARDS }, (_, n) =>
        actions.register({
          id: `edit.clipboard.${n + 1}`,
          run: () => setBoard(n),
          checked: () => boardNow === n,
        }),
      ),
      actions.register({
        id: "file.convert-sample-type",
        run: () => {
          const f = waveFile.current();
          if (f) convertReq = { source: f.path, format: { ...DEFAULT_FORMAT } };
        },
        enabled: () => exporting === null && waveIsOpen(),
        reason: () => (exporting ? "Wait for the current export to finish." : "Open an audio file in the Waveform editor first. The saved file on disk is converted into a new file beside it."),
      }),
      actions.register({
        id: "edit.repeat-last",
        run: async () => {
          const id = actions.repeatTarget();
          if (!id) return;
          const quiet = quietRepeats.get(id);
          if (quiet) await quiet();
          else await actions.run(id);
        },
        enabled: () => {
          const id = actions.repeatTarget();
          return id !== null && actions.isEnabled(id);
        },
        reason: () => (actions.repeatTarget() === null ? "Run an edit or an effect first." : "That command is not available right now."),
      }),
      // Repeat Last Command Dialog: runs the last command the ordinary way, so a dialog opens again with the last choice filled in.
      actions.register({
        id: "edit.repeat-last-dialog",
        run: async () => {
          const id = actions.repeatTarget();
          if (id) await actions.run(id);
        },
        enabled: () => {
          const id = actions.repeatTarget();
          return id !== null && actions.isEnabled(id);
        },
        reason: () => (actions.repeatTarget() === null ? "Run an edit or an effect first." : "That command is not available right now."),
      }),
      actions.register({ id: "clip.split", run: () => split(false), enabled: () => (session.current?.tracks.some((t) => t.clips.length > 0) ?? false) }),
      actions.register({ id: "clip.split-all", run: () => split(true), enabled: () => (session.current?.tracks.some((t) => t.clips.length > 0) ?? false) }),
      actions.register({
        id: "clip.trim.start",
        run: () => trimTo("start"),
        enabled: () => editor.current().selectedClips.size > 0,
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "clip.trim.end",
        run: () => trimTo("end"),
        enabled: () => editor.current().selectedClips.size > 0,
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "fx.gen.tone",
        run: () => {
          generateMode = "tone";
        },
        enabled: () => !inWave() && session.current !== null,
        reason: () => "Generate works in the Multitrack editor.",
      }),
      actions.register({
        id: "fx.gen.noise",
        run: () => {
          generateMode = "noise";
        },
        enabled: () => !inWave() && session.current !== null,
        reason: () => "Generate works in the Multitrack editor.",
      }),
      actions.register({
        id: "fx.gen.silence",
        run: () => {
          generateMode = "silence";
        },
        enabled: () => !inWave() && (session.current?.tracks.length ?? 0) > 0,
        reason: () => "Insert Silence works in the Multitrack editor.",
      }),
      actions.register({
        id: "multitrack.insert-silence",
        run: () => {
          generateMode = "silence";
        },
        enabled: () => !inWave() && (session.current?.tracks.length ?? 0) > 0,
        reason: () => "Insert Silence works in the Multitrack editor.",
      }),
      actions.register({
        id: "multitrack.record-options",
        run: () => {
          recordOptionsOpen = true;
        },
      }),
      ...AUDIO_TYPES.map((t) =>
        actions.register({
          id: `clip.type.${t.id}`,
          run: () => editClips(`Audio Type: ${t.label}`, selectedClipDocs().map((c) => ({ id: c.id, audio_type: t.id }))),
          enabled: () => selectedClipDocs().length > 0,
          reason: () => "Select clips first.",
          checked: () => {
            const c = selectedClipDocs();
            return c.length > 0 && c.every((x) => x.audio_type === t.id);
          },
        }),
      ),
      actions.register({
        id: "clip.type.none",
        run: () => editClips("Clear Audio Type", selectedClipDocs().filter((c) => c.audio_type).map((c) => ({ id: c.id, clear_audio_type: true }))),
        enabled: () => selectedClipDocs().some((c) => !!c.audio_type),
        reason: () => "None of the selected clips has an audio type.",
      }),
      ...AUDIO_TYPES.map((t) =>
        actions.register({
          id: `edit.select-type.${t.id}`,
          run: () => {
            const doc = session.current;
            if (!doc) return;
            const ids = doc.tracks.flatMap((tr) => tr.clips.filter((c) => c.audio_type === t.id).map((c) => c.id));
            editor.selectClips(ids);
            if (ids.length === 0) showNotice(`No clips are marked ${t.label}. Set a clip's type with Clip > Audio Type.`);
          },
          enabled: () => session.current?.tracks.some((tr) => tr.clips.some((c) => c.audio_type === t.id)) ?? false,
          reason: () => `No clips are marked ${t.label} yet. Set one with Clip > Audio Type.`,
        }),
      ),
      actions.register({
        id: "clip.stretch",
        run: () => {
          const c = selectedClipDocs();
          // Stretch lives in the Properties panel: show it with its section open.
          if (c.length === 1) {
            dock.show("properties");
            requestSection("stretch");
          }
        },
        enabled: () => {
          const c = selectedClipDocs();
          return c.length === 1 && !c[0]!.locked && !c[0]!.looped;
        },
        reason: () => {
          const c = selectedClipDocs();
          if (c.length !== 1) return "Select one clip.";
          if (c[0]!.locked) return "The clip is locked. Unlock it first (Clip > Lock Position).";
          return "Looped clips cannot stretch. Turn off Loop Clip first.";
        },
      }),
      actions.register({
        id: "multitrack.mic-mix",
        run: () => {
          micMixOpen = true;
        },
        enabled: () => !inWave() && session.current !== null && micTracks(session.current).length >= 2,
        reason: () => (inWave() ? "Auto Mic Mix works across the tracks of a Multitrack session." : "Needs two or more tracks with audio on them, one per mic."),
      }),
      actions.register({
        id: "multitrack.run-chain",
        run: async () => {
          try {
            const path = await chainPickOpen();
            if (!path) return;
            const loaded = await chainLoad(path);
            const handlers = chainHandlers(mixAnalyze, chainEnv());
            const why = preflight(loaded, handlers);
            if (why) return showNotice(why);
            const run = new ChainCommand(loaded, { doc: () => session.current, apply: (op) => session.apply(op), handlers });
            await sessionHistory.execute(run);
            showNotice(chainSummary(loaded.chain.name, run.reports));
          } catch (e) {
            showError(e);
          }
        },
        enabled: () => !inWave() && session.current !== null && session.current.tracks.some((t) => t.clips.length > 0),
        reason: () => (inWave() ? "Process chains work on a Multitrack session." : "Needs clips on the tracks."),
      }),
      actions.register({
        id: "multitrack.close-dead-space",
        run: () => void runCloseDeadSpace().catch(showError),
        enabled: () => !inWave() && session.current !== null && session.current.tracks.some((t) => t.clips.length > 0),
        reason: () => (inWave() ? "Close Dead Space works across the tracks of a Multitrack session." : "Needs clips on the tracks."),
      }),
      actions.register({
        id: "multitrack.sync-tracks",
        run: () => {
          syncOpen = true;
        },
        enabled: () => !inWave() && session.current !== null && session.current.tracks.filter((t) => t.clips.length > 0).length >= 2,
        reason: () => (inWave() ? "Sync Tracks works across the tracks of a Multitrack session." : "Needs two tracks with audio on them."),
      }),
      actions.register({
        id: "multitrack.reduce-bleed",
        run: () => {
          bleedOpen = true;
        },
        enabled: () => !inWave() && session.current !== null && session.current.tracks.filter((t) => t.clips.length > 0).length >= 2,
        reason: () => (inWave() ? "Reduce Bleed works across the tracks of a Multitrack session." : "Needs two tracks with audio on them."),
      }),
      ...Array.from({ length: PAD_COUNT }, (_, i) =>
        actions.register({
          id: `soundboard.pad-${i + 1}`,
          run: () => pressPad(i).catch(showError),
          label: () => {
            const p = soundboard.current[i];
            return p?.path ? `Pad ${i + 1}: ${p.label}` : `Pad ${i + 1} (empty)`;
          },
          enabled: () => !inWave() && session.current !== null,
          reason: () => (inWave() ? "The Soundboard puts sounds on a Multitrack session." : "Open or start a session first."),
        }),
      ),
      actions.register({
        id: "clip.make-takes",
        run: () => makeTakes().catch(showError),
        enabled: () => !inWave() && settings.current.takeLanes && session.current !== null && makeTakesOps(session.current, editor.current().selectedClips, () => "x") !== null,
        reason: () => (settings.current.takeLanes ? "Select two or more clips on one track first." : "Take lanes are off in Settings > Multitrack."),
      }),
      actions.register({
        id: "clip.flatten-takes",
        run: () => flattenTakes(selectedTakeSets()).catch(showError),
        enabled: () => !inWave() && settings.current.takeLanes && selectedTakeSets().length > 0,
        reason: () => (settings.current.takeLanes ? "Select a clip that is one of a set of takes first." : "Take lanes are off in Settings > Multitrack."),
      }),
      actions.register({
        id: "multitrack.insert-session",
        run: () => insertSessionAsClip().catch(showError),
        enabled: () => !inWave() && session.current !== null,
        reason: () => (inWave() ? "Insert Session as Clip works in a Multitrack session." : "Open or start a session first."),
      }),
      // Built in the Rust interface only: the web interface is on its way out.
      actions.register({
        id: "multitrack.find-music",
        run: () => {},
        enabled: () => false,
        reason: () => "Find Music is in the Rust interface. Turn it on in Edit > Settings > General.",
      }),
      actions.register({
        id: "multitrack.isolated-clips",
        run: () => {
          isolatedOpen = true;
        },
        enabled: () => !inWave() && session.current !== null && session.current.tracks.some((t) => t.clips.length > 0),
        reason: () => (inWave() ? "Find Isolated Short Clips works across the tracks of a Multitrack session." : "Needs clips on the tracks."),
      }),
      actions.register({
        id: "multitrack.duck-music",
        run: () => void runDuck().catch(showError),
        enabled: () => {
          const at = duckTarget();
          return !!at && at.keys.length > 0;
        },
        reason: () => (selectedTrack() ? "Needs another track with a voice on it to listen to." : "Select the music track first, or mark tracks Ducked (right-click a track header > Mix Role)."),
      }),
      actions.register({
        id: "multitrack.speaker-balance",
        run: () => void runSpeakerBalance().catch(showError),
        enabled: () => !balancing && session.current !== null && balanceItems(session.current).length >= 2,
        reason: () => (balancing ? "Measuring now." : "Needs two or more voice tracks with audio (music, effects and ambience tracks are left out)."),
      }),
      ...HOST_PROFILES.map((p) =>
        actions.register({
          id: `multitrack.profile.${p.id}`,
          run: () => void applyProfile(p.id).catch(showError),
          enabled: () => profileTrack() !== null,
          reason: () => "Select a track first.",
        }),
      ),
      actions.register({
        id: "multitrack.profile.clear",
        run: () => void applyProfile(null).catch(showError),
        enabled: () => !!profileTrack()?.host_profile_id,
        reason: () => "The selected track has no host profile.",
      }),
      actions.register({
        id: "clip.phase-align",
        run: () => void runPhaseAlign().catch(showError),
        enabled: () => {
          const d = session.current;
          return d !== null && alignPair(d, editor.current().selectedClips) !== null;
        },
        reason: () => "Select two clips of the same sound on two tracks. The upper one stays put; the lower one moves.",
      }),
      actions.register({
        id: "clip.music-fit",
        run: () => {
          const c = selectedClipDocs();
          // Remix (Fit Music to Length) lives in the Properties panel: show it with its section open.
          if (c.length === 1) {
            dock.show("properties");
            requestSection("remix");
          }
        },
        enabled: () => {
          const c = selectedClipDocs();
          return c.length === 1 && !c[0]!.locked && !c[0]!.looped;
        },
        reason: () => {
          const c = selectedClipDocs();
          if (c.length !== 1) return "Select one music clip.";
          if (c[0]!.locked) return "The clip is locked. Unlock it first (Clip > Lock Position).";
          return "Turn off Loop Clip first.";
        },
      }),
      actions.register({
        id: "clip.remove-music",
        run: () => void openRemoveMusic(),
        enabled: () => exporting === null,
        reason: () => "Wait for the current job to finish.",
      }),
      actions.register({
        id: "clip.stretch-reset",
        run: () => removeStretch(editor.current().selectedClips),
        enabled: () => selectedClipDocs().some((c) => !!c.stretch && !c.locked),
        reason: () => "Select a stretched clip.",
      }),
      actions.register({
        id: "clip.mask",
        run: () => {
          maskClipId = selectedClipDocs()[0]?.id ?? null;
        },
        enabled: () => {
          const all = selectedClipDocs();
          const one = all.length === 1 ? all[0] : undefined;
          return !!one && !one.locked && !one.reversed && !one.looped && !one.stretch && (one.effects?.slots ?? []).some((x) => x.enabled);
        },
        reason: () => "Select one clip that is not locked, reversed, looped or stretched, and put an effect in its Voice Chain.",
      }),
      actions.register({
        id: "clip.mask-clear",
        run: () => editClips("Remove Mask", selectedClipDocs().filter((c) => c.spectral_mask).map((c) => ({ id: c.id, clear_spectral_mask: true }))),
        enabled: () => selectedClipDocs().some((c) => !!c.spectral_mask && !c.locked),
        reason: () => "Select a masked clip.",
      }),
      actions.register({
        id: "clip.loop",
        run: () => {
          const doc = session.current;
          if (!doc) return;
          const { changes, on } = loopChanges(doc, editor.current().selectedClips);
          return editClips(on ? "Loop Clip" : "Stop Looping Clip", changes);
        },
        enabled: () => selectedClipDocs().some((c) => !c.locked),
        reason: () => "Select a clip that is not locked.",
        checked: () => {
          const c = selectedClipDocs();
          return c.length > 0 && c.every((x) => !!x.looped);
        },
      }),
      actions.register({
        id: "clip.unique",
        run: () => makeUniqueCopy(),
        enabled: () => exporting === null && selectedClipDocs().some((c) => !c.locked),
        reason: () => (exporting ? "Wait for the current export to finish." : "Select a clip that is not locked."),
      }),
      actions.register({
        id: "clip.merge",
        run: () => mergeClips(),
        enabled: () => exporting === null && mergeTarget() !== null,
        reason: () => (exporting ? "Wait for the current export to finish." : mergeReason()),
      }),
      actions.register({
        id: "clip.mute",
        run: () => {
          const clips = selectedClipDocs();
          const on = clips.every((c) => c.muted);
          return editClips(on ? "Unmute Clip" : "Mute Clip", clips.map((c) => ({ id: c.id, muted: !on })));
        },
        enabled: () => editor.current().selectedClips.size > 0,
        checked: () => {
          const c = selectedClipDocs();
          return c.length > 0 && c.every((x) => x.muted);
        },
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "clip.lock",
        run: () => {
          const clips = selectedClipDocs();
          const on = clips.every((c) => c.locked);
          return editClips(on ? "Unlock Clip" : "Lock Clip", clips.map((c) => ({ id: c.id, locked: !on })));
        },
        enabled: () => editor.current().selectedClips.size > 0,
        checked: () => {
          const c = selectedClipDocs();
          return c.length > 0 && c.every((x) => x.locked);
        },
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "clip.fade-in",
        run: () => toggleFade("in"),
        enabled: () => editor.current().selectedClips.size > 0,
        checked: () => {
          const c = selectedClipDocs();
          return c.length > 0 && c.every((x) => x.fade_in.length > 0);
        },
        reason: () => "Select a clip first.",
      }),
      ...FADE_SHAPES.map((sh) =>
        actions.register({
          id: `clip.shape.${sh.id}`,
          run: async () => {
            const changes = fadeShapeChanges(selectedClipDocs(), sh.id);
            if (changes.length === 0) return showNotice("The selected clips have no fades to reshape yet, or already use that shape.");
            await session.edit(`Fade shape: ${sh.label}`, { op: "set_clips", changes }, sessionHistory);
          },
          enabled: () => editor.current().selectedClips.size > 0,
          checked: () => {
            const fades = selectedClipDocs().flatMap((c) => [c.fade_in, c.fade_out]).filter((f) => f.length > 0);
            return fades.length > 0 && fades.every((f) => f.shape === sh.id);
          },
          reason: () => "Select a clip first.",
        }),
      ),
      actions.register({
        id: "clip.fade-out",
        run: () => toggleFade("out"),
        enabled: () => editor.current().selectedClips.size > 0,
        checked: () => {
          const c = selectedClipDocs();
          return c.length > 0 && c.every((x) => x.fade_out.length > 0);
        },
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "clip.gain",
        run: () => clipGain(),
        enabled: () => editor.current().selectedClips.size > 0,
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "clip.properties",
        run: () => dock.show("properties"),
        enabled: () => editor.current().selectedClips.size > 0,
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "clip.reveal",
        run: () => {
          const ids = editor.current().selectedClips;
          const media = new Set<string>();
          for (const t of session.current?.tracks ?? []) for (const c of t.clips) if (ids.has(c.id)) media.add(c.media_id);
          dock.show("files");
          mediaPool.setSelection(media);
        },
        enabled: () => editor.current().selectedClips.size > 0,
        reason: () => "Select a clip first.",
      }),
      actions.register({
        id: "file.restore-backup",
        run: async () => {
          const list = await sessionBackups();
          if (list.length === 0) showNotice("This session has no backups yet. A copy is made each time you save over an existing file, when backups are on in Edit > Settings.");
          else restoreOpen = list;
        },
        enabled: () => !!session.path,
        reason: () => "Save the session first. Its backups are kept beside its file.",
      }),
      actions.register({
        id: "file.collect-media",
        run: async () => {
          const file = session.path;
          if (!file) return;
          const n = await collectMedia(file, true);
          showNotice(n ? `Copied ${plural(n, "file")} into the session folder. The session now uses the copies.` : "Every file is already in the session folder.");
        },
        enabled: () => !!session.path && mediaPool.size + (session.current?.media.length ?? 0) > 0,
        reason: () => (session.path ? "No audio in the session." : "Save the session first: its audio is copied into the folder beside it."),
      }),
      actions.register({
        id: "file.close-unused",
        run: async () => {
          const used = usedMedia();
          const unused = mediaPool.current.items.filter((it) => !used.has(it.id)).map((it) => it.id);
          await closeWaveIfRemoved(unused, () => mediaPool.remove(unused, sessionHistory));
          showNotice(unused.length ? `Removed ${unused.length} unused ${unused.length === 1 ? "file" : "files"}.` : "Every file is used by a clip.");
        },
        enabled: () => mediaPool.size > 0,
        reason: () => "No files in the session.",
      }),
    );
    /** Ctrl+Tab and Ctrl+Shift+Tab: step through the Files panel's sessions, then its files, and wrap. */
    const stepOpen = async (dir: 1 | -1) => {
      type Stop = { kind: "session"; id: string } | { kind: "file"; path: string };
      const ring: Stop[] = [
        ...get(sessionRows).map((r): Stop => ({ kind: "session", id: r.id })),
        ...mediaPool.current.items.filter((it) => it.status === "ready").map((it): Stop => ({ kind: "file", path: it.path })),
      ];
      if (ring.length === 0) return;
      const open = inWave() ? waveFile.current() : null;
      const at = open
        ? ring.findIndex((r) => r.kind === "file" && r.path.toLowerCase() === open.path.toLowerCase())
        : ring.findIndex((r) => r.kind === "session" && get(sessionRows).find((x) => x.id === r.id)?.front);
      const next = ring[at < 0 ? (dir === 1 ? 0 : ring.length - 1) : (at + dir + ring.length) % ring.length]!;
      if (next.kind === "file") return openInWaveform(next.path);
      if (get(sessionRows).find((x) => x.id === next.id)?.front) return actions.run("view.editor.multitrack");
      await files.switchTo(next.id);
      await actions.run("view.editor.multitrack");
    };
    offs.push(
      actions.register({ id: "files.next-open", run: () => stepOpen(1).then(() => undefined).catch(showError), enabled: () => get(sessionRows).length + mediaPool.size > 1, reason: () => "Nothing else is open." }),
      actions.register({ id: "files.prev-open", run: () => stepOpen(-1).then(() => undefined).catch(showError), enabled: () => get(sessionRows).length + mediaPool.size > 1, reason: () => "Nothing else is open." }),
    );
    offs.push(
      actions.register({
        id: "files.close-selected",
        run: async () => {
          const ids = [...mediaPool.current.selected];
          await closeWaveIfRemoved(ids, () => removeFiles(ids));
        },
        enabled: () => mediaPool.current.selected.size > 0,
        reason: () => "Select one or more files in the Files panel.",
      }),
      actions.register({
        id: "files.close-all",
        // The same as File > Close All: every session and every file, asking only to save what has unsaved changes.
        run: () => closeEverything(),
        enabled: () => mediaPool.size > 0 || get(sessionRows).length > 0 || get(waveRowStore).length > 0,
        reason: () => "Nothing is open.",
      }),
      actions.register({
        id: "files.link-media",
        run: async () => {
          const item = mediaPool.selectedItems()[0];
          if (!item) return;
          const [path] = await pickMediaFiles();
          if (!path || path === item.path) return;
          if (mediaPool.current.items.some((it) => it.id !== item.id && it.path.toLowerCase() === path.toLowerCase())) {
            showNotice("That file is already in the Files panel.");
            return;
          }
          const ops = (session.current?.media ?? [])
            .filter((m) => m.path === item.path)
            .map((m) => ({ op: "set_media" as const, media: { ...m, path, relative_path: null } }));
          const parts = [
            ...(ops.length ? [session.command("Link Media", { op: "batch", ops })] : []),
            ...[mediaPool.repathCommand([{ id: item.id, path }], "Link Media")].filter((c) => c !== null),
          ];
          if (!parts.length) return;
          await sessionHistory.execute(new CompoundCommand("Link Media", parts));
          mediaPool.retry(item.id);
        },
        enabled: () => mediaPool.current.selected.size === 1,
        reason: () => "Select the one file to point at a new location.",
      }),
      actions.register({
        id: "files.dismiss-errors",
        run: async () => {
          const sel = mediaPool.current.selected;
          const failed = mediaPool.current.items.filter((it) => it.status === "error" && (sel.size === 0 || sel.has(it.id))).map((it) => it.id);
          await closeWaveIfRemoved(failed, () => removeFiles(failed));
        },
        enabled: () => mediaPool.current.items.some((it) => it.status === "error"),
        reason: () => "No files have errors.",
      }),
      actions.register({
        id: "files.dismiss-errors-selected",
        run: async () => {
          const sel = mediaPool.current.selected;
          const failed = mediaPool.current.items.filter((it) => it.status === "error" && sel.has(it.id)).map((it) => it.id);
          await closeWaveIfRemoved(failed, () => removeFiles(failed));
        },
        enabled: () => mediaPool.selectedItems().some((it) => it.status === "error"),
        reason: () => "None of the selected files has an error.",
      }),
      actions.register({
        id: "files.cancel-ops",
        run: () => {
          const n = mediaPool.cancelQueued();
          showNotice(n ? `Cancelled ${n} waiting ${n === 1 ? "read" : "reads"}.` : "Nothing was waiting.");
        },
        enabled: () => mediaPool.current.items.some((it) => it.status === "probing"),
        reason: () => "No files are being read.",
      }),
      actions.register({
        id: "files.cancel-ops-selected",
        run: () => {
          const n = mediaPool.cancelQueued(mediaPool.current.selected);
          showNotice(n ? `Cancelled ${n} waiting ${n === 1 ? "read" : "reads"}.` : "Nothing selected was waiting.");
        },
        enabled: () => mediaPool.selectedItems().some((it) => it.status === "probing"),
        reason: () => "None of the selected files is being read.",
      }),
    );
    offs.push(
      actions.register({ id: "file.new-session", run: () => askNewSession() }),
      actions.register({ id: "file.save-template", run: () => saveAsTemplate() }),
      actions.register({ id: "file.open", run: () => openAny() }),
      actions.register({ id: "file.save", run: () => pluginSync.captureAll().then(() => files.save()).then(() => undefined) }),
      actions.register({ id: "file.save-as", run: () => pluginSync.captureAll().then(() => files.saveAs()).then(() => undefined) }),
      actions.register({
        id: "fx.plugin-manager",
        run: () => {
          pluginManagerOpen = true;
        },
      }),
      actions.register({ id: "file.save-all", run: () => files.save().then(() => undefined) }),
      actions.register({ id: "file.close", run: () => (closeFilesSelection() ? undefined : files.close().then(() => undefined)) }),
      actions.register({ id: "file.import-session", run: () => files.importSession().then(() => undefined) }),
      actions.register({ id: "file.import-midi", run: () => importMidiFile(), enabled: () => !!session.current, reason: () => "Open a session first." }),
      actions.register({
        id: "file.export.midi",
        run: () => exportMidiFile(),
        enabled: () => (session.current?.tracks ?? []).some((t) => (t.midi_clips ?? []).length > 0),
        reason: () => "Add a MIDI track with notes first.",
      }),
      actions.register({ id: "file.close-all", run: () => closeEverything() }),
      actions.register({
        id: "file.close-session-media",
        run: () => closeSessionAndMedia().catch(showError),
        enabled: () => !!session.path || (session.current?.media.length ?? 0) > 0,
        reason: () => "Open or save a session first.",
      }),
      actions.register({
        id: "file.recent.none",
        run: () => {},
        enabled: () => false,
        visible: () => files.recentPaths().length === 0,
        reason: () => "Sessions and audio files you open or save appear here.",
      }),
    );
    offs.push(
      actions.register({ id: "file.recent.find.break", run: () => {}, visible: () => files.recentPaths().length > 0 }),
      actions.register({ id: "file.recent.clear", run: () => void clearRecent(), visible: () => files.recentPaths().length > 0 }),
    );
    for (let i = 0; i < RECENT_SLOTS; i++) {
      // The divider after the last session, shown when audio files follow it.
      offs.push(actions.register({ id: `file.recent.break.${i + 1}`, run: () => {}, visible: () => recentBreakAfter(files.recentPaths()) === i + 1 }));
      offs.push(
        actions.register({
          id: `file.recent.${i + 1}`,
          run: async () => {
            const p = files.recentPaths()[i];
            if (!p) return;
            // A session opens as before; an audio file opens in the Waveform editor like File > Open.
            try {
              await openPaths([p]);
            } catch (e) {
              files.forgetRecent(p);
              showError(e);
            }
          },
          visible: () => files.recentPaths()[i] !== undefined,
          label: () => {
            const p = files.recentPaths()[i];
            return p ? `${i + 1}  ${p}` : null;
          },
        }),
      );
    }
    const pluginsUrl = LINKS.plugins;
    if (pluginsUrl) offs.push(actions.register({ id: "help.plugins", run: () => openLink(pluginsUrl) }));
    const supportUrl = LINKS.support;
    if (supportUrl) offs.push(actions.register({ id: "help.support", run: () => openLink(supportUrl) }));
    // Shows the 3D Space panel (without closing it when already open).
    offs.push(
      actions.register({
        id: "multitrack.space",
        run: () => {
          if (!openPanels.has("space")) dock.toggle("space");
        },
      }),
    );
    // The marker menu's Show in Markers Panel: opens the panel or brings it to the front.
    offs.push(actions.register({ id: "markers.show", run: () => dock.show("markers") }));
    // Effects > Mark Breaths (experimental): adds a marker over each breath found in the selected clips. One undo step.
    offs.push(
      actions.register({
        id: "fx.mark-breaths",
        run: async () => {
          const doc = session.current;
          if (!doc) return;
          const found = findClips(doc, editor.current().selectedClips);
          if (found.length === 0) return showNotice("Select one or more clips first. Mark Breaths looks only at the clips you select.");
          try {
            const res = await findBreaths(found.map((f) => f.clip.id));
            const spans = res.flatMap((r) => r.spans).sort((a, b) => a[0] - b[0]);
            if (spans.length === 0) return showNotice("No breaths found in the selected clips.");
            const base = "Breath";
            const taken = doc.markers.filter((m) => /^Breath \d+$/.test(m.name)).length;
            const markers = spans.map((sp, i) => newMarker(uuid(), `${base} ${taken + i + 1}`, sp[0], sp[1] - sp[0]));
            await session.edit(`Mark ${spans.length} Breath${spans.length === 1 ? "" : "es"}`, { op: "add_markers", markers }, sessionHistory);
            showNotice(`Marked ${spans.length} breath${spans.length === 1 ? "" : "es"}. This finder is new, so check them by ear before you cut anything.`);
          } catch (e) {
            showError(e);
          }
        },
      }),
    );
    // Effects > QuickPass shows the panel (without closing it when already open).
    offs.push(
      actions.register({
        id: "fx.quickpass",
        run: () => {
          if (!openPanels.has("quickpass")) dock.toggle("quickpass");
        },
      }),
    );
    for (const p of PANELS) {
      offs.push(
        actions.register({
          id: `window.panel.${p.id}`,
          run: () => dock.toggle(p.id),
          checked: () => openPanels.has(p.id),
        }),
      );
    }
    return offs;
  }

  // Effect envelopes need each control's range; plug-ins change after a scan.
  // Running plug-ins are kept in step with the session while the app is open.
  $effect(() => {
    pluginSync.start();
    const stopCatalog = pluginsVersion.subscribe(() => {
      void pluginsRegistry()
        .then((r) => {
          menuPlugins = r.plugins
            .filter((p) => !p.instrument)
            .map((p) => ({ effect: p.effect, name: p.name, vendor: p.vendor, kind: p.kind }));
          actions.invalidate();
        })
        .catch(() => {});
      void effectsCatalog()
        .then((c) => {
          fxCatalog = c;
          setFxCatalog(c);
        })
        .catch(() => {});
    });
    return () => {
      stopCatalog();
      pluginSync.stop();
    };
  });

  /** The start-up check for newer Network Library versions runs once, after settings and libraries are both loaded. */
  const netNotice = { settings: false, libs: false, done: false };
  function maybeNetworkNotice() {
    if (netNotice.done || !netNotice.settings || !netNotice.libs) return;
    netNotice.done = true;
    const c = settings.current;
    if (!c.networkLibraryCheckOnOpen || !c.networkLibraryPath) return;
    const mine = libraries.current.libs.filter((l) => !libraries.isNetwork(l.dir)).map((l) => l.lib);
    if (mine.length === 0) return;
    networkLibraryScan(c.networkLibraryPath)
      .then(async (scan) => {
        const counts = networkUpdateCounts(mine, scan.library);
        const text = await twinCall("network.notice", { counts }, () => networkUpdateNotice(counts));
        if (text) showNotice(text);
      })
      .catch(() => {});
  }

  onMount(() => {
    if (isTauri()) {
      void startupMark("main window mounted").catch(() => {});
      requestAnimationFrame(() => requestAnimationFrame(() => void startupMark("first frame painted").catch(() => {})));
    }
    const mark = (stage: string) => {
      if (isTauri()) void startupMark(stage).catch(() => {});
    };
    void prefs
      .load()
      .then(() => (mark("settings loaded"), libraries.restore()))
      .then((missing) => {
        mark("libraries restored");
        netNotice.libs = true;
        maybeNetworkNotice();
        if (missing.length) showNotice(`Could not open ${missing.length === 1 ? "a library" : `${missing.length} libraries`}: ${missing.join(", ")}`);
      })
      .catch(showError);
    getAppInfo()
      .then((i) => (info = i))
      .catch((e: unknown) => (coreError = e instanceof Error ? e.message : String(e)));
    const offs = registerActions();
    offs.push(...registerWaveActions());
    offs.push(sessionHistory.subscribe(() => actions.invalidate()));
    offs.push(
      dock.open.subscribe((ids) => {
        openPanels = ids;
        actions.invalidate();
      }),
    );
    offs.push(keymap.changed.subscribe(() => actions.invalidate()));
    offs.push(mediaPool.subscribe(() => actions.invalidate()));
    offs.push(libraries.subscribe(() => actions.invalidate()));
    offs.push(session.subscribe(() => actions.invalidate()));
    offs.push(editor.subscribe(() => actions.invalidate()));
    offs.push(
      dock.workspaces.subscribe((w) => {
        const left = wsState.current;
        wsState = w;
        wsView = w;
        // The Music workspace is the music tools' home: choosing it turns them on, leaving it turns them off again.
        if (w.current === "music" && !settings.current.musicMode) settings.set({ ...settings.current, musicMode: true });
        else if (left === "music" && w.current !== "music" && settings.current.musicMode) {
          const cur = settings.current;
          settings.set({ ...cur, musicMode: false, metronome: { ...cur.metronome, on: false } });
        }
        actions.invalidate();
      }),
    );
    session
      .load()
      .then(() => prefs.load())
      .then(() => {
        if (isTauri()) void restoreWindowBounds();
        // Editor settings (snapping, crossfades, time format) carry over between runs.
        restoreSettings(prefs.raw(KEY_EDITOR));
        const savedSettings = prefs.raw(KEY_SETTINGS);
        settings.set(sanitizeSettings(savedSettings));
        netNotice.settings = true;
        maybeNetworkNotice();
        soundboard.set(sanitizePads(prefs.raw(KEY_PADS)));
        let lastPads = JSON.stringify(soundboard.current);
        offs.push(
          soundboard.subscribe((v) => {
            const now = JSON.stringify(v);
            if (now === lastPads) return;
            lastPads = now;
            prefs.set(KEY_PADS, v);
          }),
        );
        applyAppSettings(settings.current, false);
        // With "Sync with System", follow the computer when its light or dark setting changes.
        offs.push(watchSystemTheme(() => applyAppSettings(settings.current, false)));
        // A welcome on a fresh install, and the new pages only after a release that adds some. Nothing otherwise.
        welcomeOpen = welcomePlan(savedSettings);
        offs.push(startMetronome());
        // The weekly update check is off unless turned on in Settings > Privacy.
        const c = settings.current;
        if (updateDue(c.updateCheck, c.lastUpdateCheck, Date.now(), c.updateEvery) && !transport.current.playing) void checkUpdate(false);
        // Settings changed outside the Settings window (a view's right-click colors) are kept too.
        let lastSettings = JSON.stringify(settings.current);
        offs.push(
          settings.subscribe((v) => {
            const now = JSON.stringify(v);
            if (now === lastSettings) return;
            lastSettings = now;
            syncKeys();
            prefs.set(KEY_SETTINGS, v);
          }),
        );
        let last = JSON.stringify(settingsOf(editor.current()));
        offs.push(
          editor.subscribe((st) => {
            const now = JSON.stringify(settingsOf(st));
            if (now === last) return;
            last = now;
            prefs.set(KEY_EDITOR, settingsOf(st));
          }),
        );
      })
      .then(() => (mark("settings applied"), files.checkRecovery()))
      .then(() => mark("recovery checked"))
      // A session or audio file the app was started with, from File Explorer.
      .then(() => (isTauri() ? launchPaths() : []))
      .then((paths) => (paths.length ? openPaths(paths) : undefined))
      .then(() => mark("launch files opened"))
      // A quiet tidy-up a little after start, once nothing is being opened.
      .then(() => {
        if (!isTauri() || !settings.current.autoCleanCache) return;
        window.setTimeout(() => {
          void cacheClearUnused(files.recentPaths())
            .then((freed) => {
              if (freed > 50_000_000) showNotice(`Cleared ${(freed / 1e9).toFixed(1)} GB of old cache files.`);
            })
            .catch(() => {})
            .finally(() => void enforceCacheLimit(false));
        }, 30_000);
      })
      .then(() => {
        // The cache size limit, checked every ten minutes while the app runs.
        if (!isTauri()) return;
        const timer = window.setInterval(() => void enforceCacheLimit(true), 600_000);
        offs.push(() => window.clearInterval(timer));
      })
      .catch(showError)
      .finally(() => restartAutosave());
    if (isTauri()) {
      // Opened from File Explorer while running: the core brings this window forward and hands the files here.
      let gone = false;
      let stopOpen: (() => void) | null = null;
      void onOpenPaths((paths) => void openPaths(paths).catch(showError)).then((off) => (gone ? off() : (stopOpen = off)));
      offs.push(() => {
        gone = true;
        stopOpen?.();
      });
    }
    offs.push(() => files.stopAutosave());
    offs.push(sessionHistory.subscribe(updateTitle));
    offs.push(session.subscribe(updateTitle));
    offs.push(
      session.subscribe((d) => {
        format = d ? `${(d.sample_rate / 1000).toLocaleString("en-US", { maximumFractionDigits: 1 })} kHz, ${d.bit_depth}-bit` : null;
      }),
    );
    const refreshFree = () =>
      void diskFree(session.path ? session.path.replace(/[\\/][^\\/]*$/, "") : null).then(
        (n) => (freeText = n === null ? null : `${formatSize(n)} free`),
        () => (freeText = null),
      );
    refreshFree();
    const freeTimer = setInterval(refreshFree, 30000);
    offs.push(() => clearInterval(freeTimer));
    offs.push(session.subscribe(() => syncMonitor()));
    offs.push(editor.subscribe(() => (updateEditorTitle(), updateSessionRow())));
    offs.push(wave.subscribe(() => updateEditorTitle()));
    // Closing the file changes the file, not the edit list: the tab name follows it too (#456).
    offs.push(waveFile.subscribe(() => updateEditorTitle()));
    if (isTauri()) {
      let stopClose: (() => void) | null = null;
      let gone = false;
      void getCurrentWindow()
        .onCloseRequested(async (e) => {
          e.preventDefault();
          await exitSafely();
        })
        .then((off) => (gone ? off() : (stopClose = off)));
      offs.push(() => {
        gone = true;
        stopClose?.();
      });
    }
    offs.push(activeArea.subscribe(() => actions.invalidate()));
    if (body) offs.push(trackArea(body));
    let unbindDrop: (() => void) | null = null;
    let stopped = false;
    bindNativeFileDrop(fileDrop)
      .then((off) => (stopped ? off() : (unbindDrop = off)))
      .catch(showError);
    offs.push(() => {
      stopped = true;
      unbindDrop?.();
    });
    loadKeymapOverrides()
      .then((o) => keymap.setOverrides(o))
      .catch((e: unknown) => showError(`Saved shortcuts could not be read, using defaults: ${String(e)}`));
    offs.push(bindKeymap(keymap, actions, showError, showNotice));
    return () => offs.forEach((off) => off());
  });
</script>

<div class="shell">
  <header class="top">
    <MenuBar menus={settingsView.showSettingsMenu ? MENUS_WITH_SETTINGS : MENUS} {actions} {shortcutFor} onError={showError} onBlocked={showNotice} onItemContext={menuItemContext} popups={{ "fx.vst3": vst3Popup, "file.recent.find": recentPopup }} searches={{ Effects: effectsMenuSearch }} />
    <span class="top-divider" aria-hidden="true"></span>
    <label class="wsswitch" title="Switch workspace">
      <span>Workspace</span>
      <select value={wsView.current} onchange={(e) => void dock.switchTo(e.currentTarget.value)}>
        {#each wsView.items as w (w.id)}<option value={w.id}>{w.name}</option>{/each}
      </select>
    </label>
  </header>
  <ToolStrip {actions} {shortcutFor} favorites={settingsView.favorites} showFavorites={settingsView.quickActionsBar} labelFor={favoriteLabel} onFavoriteContext={openFavoriteContext} />
  {#if favMenu}
    <ContextMenu x={favMenu.x} y={favMenu.y} items={favMenu.items} onClose={() => (favMenu = null)} />
  {/if}

  <main class="body" bind:this={body}>
    <DockShell {dock} />
  </main>

  {#if centerNotice}
    <div class="center-notice" role="status" aria-live="polite">
      <div class="card">
        <button type="button" class="body-btn" onclick={() => (centerNotice = null)}>
          <span class="msg">{centerNotice}</span>
          <span class="hint">Click to close</span>
        </button>
        {#if centerReveal}
          <button type="button" class="reveal" onclick={() => { const p = centerReveal; centerNotice = null; if (p) revealMedia(p).catch((e: unknown) => showError(e)); }}>{revealLabel()}</button>
        {/if}
      </div>
    </div>
  {/if}
  <footer class="status">
    {#if info}
      <span>Core {info.version}</span>
      <span>Session format v{info.sessionSchemaVersion}</span>
    {:else if coreError}
      <span class="warn">Core not connected: {coreError}</span>
    {:else}
      <span>Connecting to core...</span>
    {/if}
    {#if notice}
      <span>{notice}</span>
    {/if}
    {#if lastError}
      <span class="warn">{lastError}</span>
    {/if}
    <span class="grow"></span>
    {#if dropouts > 0}
      <span class="warn" title="The sound broke up {dropouts} {dropouts === 1 ? 'time' : 'times'} during this playback: the computer could not mix the audio fast enough. Common causes are a busy processor, a heavy effect or plug-in, a slow drive, or a small audio buffer. Try a larger buffer in Edit > Settings, fewer live effects, or bounce the heavy tracks.">Dropouts: {dropouts}</span>
    {/if}
    {#if format}
      <span title="Session sample rate and bit depth">{format}</span>
    {/if}
    {#if freeText}
      <span title="Free space on the drive that holds the session (or Documents)">{freeText}</span>
    {/if}
  </footer>
</div>

{#if shortcutsOpen}
  <KeyboardShortcutsDialog {keymap} onChange={saveKeymap} onClose={() => (shortcutsOpen = false)} />
{/if}

{#if colorFor}
  <ClipColorDialog
    current={colorFor.current}
    onDone={(c) => {
      const target = colorFor;
      colorFor = null;
      if (target && c !== null) void editClips("Clip Color", target.ids.map((id) => ({ id, color: c }))).catch(showError);
    }}
  />
{/if}

{#if pitchDialog}
  <PitchDialog choices={pitchDialog.choices} scope={pitchDialog.scope} busy={pitchDialog.busy} onApply={(c) => void applyPitchEdit(c)} onClose={() => (pitchDialog = null)} />
{/if}

{#if tagsEdit}
  <TagsDialog
    name={tagsEdit.path.split(/[\\/]/).pop() ?? tagsEdit.path}
    tags={tagsEdit.tags}
    unsupported={!TAGGABLE.test(tagsEdit.path)}
    onSave={async (t) => {
      const path = tagsEdit?.path;
      tagsEdit = null;
      if (!path) return;
      try {
        showNotice((await tagsWrite(path, t)) ? "Tags saved." : "That format can't take tags here.");
      } catch (e) {
        showError(e);
      }
    }}
    onClose={() => (tagsEdit = null)}
  />
{/if}

{#if analysis}
  <AnalysisDialog
    report={analysis.report}
    progress={analysis.progress}
    tab={analysis.tab}
    scope={analysis.scope}
    onTab={(t) => {
      if (analysis) analysis = { ...analysis, tab: t };
    }}
    onMeasure={() => void runAnalysis()}
    onFix={(effect, values) => {
      analysis = null;
      void addEffectFromMenu(effect, values);
    }}
    onCancel={() => void exportCancel()}
    onClose={() => (analysis = null)}
  />
{/if}

{#if micMixOpen && session.current}
  <MicMixDialog
    tracks={micTracks(session.current).map((t) => ({ id: t.id, name: t.name }))}
    onAnalyze={measureMicMix}
    onApply={(a) => void writeMicMix(a)}
    onClose={() => (micMixOpen = false)}
  />
{/if}

{#if syncOpen && session.current}
  <SyncTracksDialog
    tracks={session.current.tracks.filter((t) => t.clips.length > 0).map((t) => ({ id: t.id, name: t.name }))}
    rate={session.current.sample_rate}
    initialSecond={editor.current().selectedTrack}
    onMeasure={measureSync}
    onApply={applySync}
    onClose={() => (syncOpen = false)}
  />
{/if}

{#if bleedOpen && session.current}
  <ReduceBleedDialog
    tracks={session.current.tracks.filter((t) => t.clips.length > 0).map((t) => ({ id: t.id, name: t.name }))}
    initialTarget={editor.current().selectedTrack}
    onRun={reduceBleed}
    onClose={() => (bleedOpen = false)}
  />
{/if}

{#if isolatedOpen && session.current}
  <IsolatedClipsDialog
    rate={session.current.sample_rate}
    find={(maxS, gapS) => (session.current ? isolatedClips(session.current, { maxLen: Math.round(maxS * session.current.sample_rate), gap: Math.round(gapS * session.current.sample_rate) }) : [])}
    onPlay={(c) => void transport.play(Math.max(0, c.start - (session.current?.sample_rate ?? 48000))).catch(showError)}
    onRemove={removeIsolatedClips}
    onClose={() => (isolatedOpen = false)}
  />
{/if}

{#if matchOpen && session.current}
  <MatchEqDialog
    tracks={session.current.tracks.map((t) => ({ id: t.id, name: t.name }))}
    initialSource={editor.current().selectedTrack}
    scope={timeSel() ? "the time selection" : "the whole session"}
    onMatch={measureEqMatch}
    onApply={(id, fit) => void addMatchEq(id, fit)}
    onClose={() => (matchOpen = false)}
  />
{/if}

{#if loud}
  <LoudnessDialog
    report={loud.report}
    progress={loud.progress}
    targetId={loud.target}
    region={loud.region}
    onRegion={(id) => {
      prefs.set(KEY_LOUD_REGION, id);
      if (loud) loud = { ...loud, region: id };
    }}
    scope={loud.scope}
    onTarget={(id) => {
      // A session with its own target keeps it for next time; picking another here is for this check only.
      if (!session.current?.loudness_target) prefs.set(KEY_LOUD_TARGET, id);
      if (loud) loud = { ...loud, target: id };
    }}
    onMeasure={() => void measureLoudness()}
    onCancel={() => void exportCancel()}
    onApplyGain={(db) => void applyMasterGain(db).catch(showError)}
    onClose={() => (loud = null)}
  />
{/if}

{#if pluginManagerOpen}
  <PluginManagerDialog
    pickFolder={() => exportPickFolder(null, "Add a Plug-in Folder")}
    onNotice={showNotice}
    onError={showError}
    onClose={() => (pluginManagerOpen = false)}
    beforeRestart={() => pluginSync.captureAll()}
  />
{/if}

{#if maskClipId && session.current}
  {@const doc = session.current}
  {@const mc = doc.tracks.flatMap((t) => t.clips).find((c) => c.id === maskClipId)}
  {#if mc}
    {@const len = clipLength(mc, doc.media.find((m) => m.id === mc.media_id), doc.sample_rate)}
    <ClipMaskDialog
      clipName={mc.name}
      length={len}
      rate={doc.sample_rate}
      initial={mc.spectral_mask?.boxes[0] ? fieldsOf(mc.spectral_mask.boxes[0], doc.sample_rate) : { startSeconds: 0, endSeconds: len / doc.sample_rate, lowHz: 0, highHz: 180 }}
      busy={maskBusy}
      onApply={(box) => void applyMask(mc.id, box)}
      onClose={() => (maskClipId = null)}
    />
  {/if}
{/if}

{#if addTracksOpen && session.current}
  <AddTracksDialog
    existing={session.current.tracks.map((t) => t.name)}
    afterName={selectedTrackDoc()?.name ?? null}
    music={settings.current.musicMode}
    onApply={(v) => void addTracks(v).catch(showError)}
    onClose={() => (addTracksOpen = false)}
  />
{/if}

{#if countdown !== null}
  <div class="countdown" role="status" aria-live="assertive">Recording in {countdown}<span>Press Record again to cancel</span></div>
{/if}

{#if settingsDraft}
  <SettingsDialog initial={settingsDraft} page={settingsPage} onApply={applySettingsDraft} onNotice={showNotice} recentSessions={() => files.recentPaths()} onClose={() => (settingsDraft = null)} />
{/if}

{#if recordOptionsOpen}
  <RecordOptionsDialog
    initial={recordOptions()}
    onApply={(o) => {
      prefs.set(KEY_RECORD, o);
      recordOptionsOpen = false;
    }}
    onClose={() => (recordOptionsOpen = false)}
  />
{/if}

{#if generateMode}
  {@const mode = generateMode}
  <GenerateDialog
    {mode}
    initial={generateDefaults()}
    trackName={selectedTrackDoc()?.name ?? null}
    selection={mode === "silence" && timeSel() ? (timeSel()!.end - timeSel()!.start) / (session.current?.sample_rate ?? 48000) : null}
    onApply={(v) => void applyGenerate(mode, v).catch(showError)}
    onClose={() => (generateMode = null)}
  />
{/if}

{#if removeMusicOpen}
  <RemoveMusicDialog
    clips={session.current && !inWave() ? removerWork(selectedClipDocs()).work.length : 0}
    files={removerFiles}
    status={removeMusicOpen}
    engine={settings.current.musicRemoverEngine}
    onEngine={(e) => settings.set({ ...settings.current, musicRemoverEngine: e })}
    onPickFiles={() => void pickRemoverFiles()}
    onOpenSettings={() => {
      removeMusicOpen = null;
      openSettings("Music Remover");
    }}
    onRun={(source: Source, keep: Keep, format: FileFormat) => (source === "files" ? removeMusicFromFiles(keep, format) : removeMusic(keep))}
    onClose={() => {
      removeMusicOpen = null;
      removerFiles = [];
    }}
  />
{/if}

{#if restoreOpen}
  <RestoreBackupDialog
    name={files.name}
    backups={restoreOpen}
    unsaved={files.unsaved}
    onRestore={async (b) => {
      if (await files.restoreBackup(b.path)) restoreOpen = null;
    }}
    onClose={() => (restoreOpen = null)}
  />
{/if}

{#if fitFor && session.current && fitClip()}
  {@const doc = session.current}
  {@const fit = fitClip()!}
  {@const sel = timeSel()}
  {@const fm = doc.media.find((x) => x.id === fit.clip.media_id)}
  <MusicFitDialog
    clipName={fit.clip.name}
    origin={fit.clip.source_in / (fm?.sample_rate || doc.sample_rate)}
    current={clipEnd(fit.clip, mediaOf(doc), doc.sample_rate) / doc.sample_rate - fit.clip.start / doc.sample_rate}
    selection={sel ? (sel.end - sel.start) / doc.sample_rate : null}
    plan={planFit}
    onApply={(p) => void applyFit(p).catch(showError)}
    onClose={() => (fitFor = null)}
  />
{/if}

{#if stretchFor && session.current && stretchClip()}
  {@const doc = session.current}
  {@const sc = stretchClip()!}
  {@const m = doc.media.find((x) => x.id === sc.media_id)}
  {@const sel = timeSel()}
  <StretchDialog
    clipName={sc.name}
    natural={naturalLength(sc, m, doc.sample_rate) / doc.sample_rate}
    current={clipEnd(sc, mediaOf(doc), doc.sample_rate) / doc.sample_rate - sc.start / doc.sample_rate}
    keepPitch={sc.stretch?.keep_pitch ?? true}
    selection={sel ? (sel.end - sel.start) / doc.sample_rate : null}
    stretched={!!sc.stretch}
    onApply={(secs, pitch, toSel) => void applyStretch(secs, pitch, toSel).catch(showError)}
    onReset={() => {
      const id = sc.id;
      stretchFor = null;
      void removeStretch([id]).catch(showError);
    }}
    onClose={() => (stretchFor = null)}
  />
{/if}

{#if interchangeOpen && session.current}
  <InterchangeDialog
    hasClips={session.current.tracks.some((t) => t.clips.length > 0)}
    hasMarkers={session.current.markers.length > 0}
    hasEffects={session.current.tracks.some(
      (t) => (t.effects?.slots.length ?? 0) > 0 || t.clips.some((c) => (c.effects?.slots.length ?? 0) > 0),
    )}
    initial={interchangeInitial()}
    run={async (req) => {
      const folder = await exportPickFolder(sessionFolder(), "Export Edit Lists To");
      return folder ? await exportInterchange(folder, req) : null;
    }}
    onRemember={(v) => prefs.set(KEY_INTERCHANGE, v)}
    onClose={() => (interchangeOpen = false)}
  />
{/if}

{#if markersExport && markerDoc()}
  <ExportMarkersDialog
    markers={markerDoc()!.markers}
    rate={markerDoc()!.sample_rate}
    format={markersExport.format}
    onFormat={(f) => {
      prefs.set(KEY_CHAPTER_FORMAT, f);
      if (markersExport) markersExport = { format: f };
    }}
    onSave={(content, f) => void saveMarkers(content, f).catch(showError)}
    onClose={() => (markersExport = null)}
  />
{/if}

{#if matchView.now && !matchView.now.inPanel}
  <LoudnessMatchDialog state={matchView.now} {...matchHandlers} />
{/if}

{#if exporting}
  <ExportProgress title={exporting.title} progress={exporting.progress} floating={exporting.floating === true} onCancel={() => {
      void exportCancel();
      void musicRemoverCancel();
    }} />
{/if}

{#if promptReq}
  <PromptDialog
    title={promptReq.title}
    label={promptReq.label}
    value={promptReq.value}
    onDone={(v) => {
      const r = promptReq?.resolve;
      promptReq = null;
      r?.(v);
    }}
  />
{/if}

{#if convertReq}
  <SampleSettingsDialog format={convertReq.format} onApply={(f) => void runConvertSampleType(f)} onClose={() => (convertReq = null)} />
{/if}

{#if propertiesOpen && session.current}
  <SessionPropertiesDialog doc={session.current} path={session.path} onDone={(v) => void applyProperties(v)} />
{/if}

{#if exportReq}
  <ExportDialog
    initial={exportReq.initial}
    scopes={exportReq.scopes}
    source={exportReq.source}
    chapterCount={session.current?.markers.filter((m) => m.kind === "chapter").length ?? 0}
    markerCount={session.current?.markers.length ?? 0}
    spaceLayout={session.current?.space?.layout ?? null}
    onBrowse={(from) => exportPickFolder(from || null, "Export To")}
    onScan={(scope, quick) => scanForExport(scope, quick)}
    onDone={(v) => void finishExportDialog(v)}
  />
{/if}

{#if waveSelReq}
  <ExportDialog
    simple
    doneLabel="Save"
    initial={waveSelReq.initial}
    scopes={waveSelReq.scopes}
    source={waveSelReq.source}
    markerCount={waveSelReq.markerCount}
    onBrowse={(from) => exportPickFolder(from || null, "Save To")}
    onDone={(v) => void finishSaveSelection(v)}
  />
{/if}

{#if waveAsReq}
  <ExportDialog
    simple
    doneLabel="Save"
    initial={waveAsReq.initial}
    scopes={waveAsReq.scopes}
    source={waveAsReq.source}
    onBrowse={(from) => exportPickFolder(from || null, "Save To")}
    onDone={(v) => void finishSaveAs(v)}
  />
{/if}

{#if publishReq}
  <PublishDialog
    initial={publishReq.initial}
    source={publishReq.source}
    chapterCount={session.current?.markers.filter((m) => m.kind === "chapter").length ?? 0}
    adCount={session.current?.markers.filter((m) => m.kind === "ad_slot").length ?? 0}
    onBrowse={(from) => exportPickFolder(from || null, "Publish To")}
    onScan={(quick) => scanForExport("all", quick)}
    onDone={(v) => void finishPublishDialog(v)}
  />
{/if}

{#if choice}
  <ChoiceDialog
    title={choice.title}
    message={choice.message}
    buttons={choice.buttons}
    onChoose={(v) => {
      const r = choice?.resolve;
      choice = null;
      r?.(v);
    }}
  />
{/if}

{#if newSessionReq}
  <NewSessionDialog
    initial={newSessionReq.initial}
    templates={newSessionReq.templates}
    error={newSessionReq.error ?? null}
    onBrowse={(current) => exportPickFolder(current || null, "Folder for New Sessions")}
    onDeleteTemplate={deleteTemplate}
    onDone={(v) => {
      newSessionReq = null;
      if (v) void makeNewSession(v);
    }}
  />
{/if}

{#if normalizeAsk}
  <NormalizeDialog
    levels={normalizeAsk.levels}
    stereo={normalizeAsk.stereo}
    initial={normalizeAsk.initial}
    onDone={(c) => {
      const ask = normalizeAsk;
      normalizeAsk = null;
      normalizeSeq++;
      if (c && ask && ask.levels) void runNormalize({ ...ask, levels: ask.levels }, c);
    }}
  />
{/if}

{#if newAudio}
  <NewAudioFileDialog
    initial={newAudio}
    onDone={(v) => {
      newAudio = null;
      if (v) void makeNewAudio(v);
      else recordAfterNew = false;
    }}
  />
{/if}

{#if updateToast && updateInfo && !updateOpen}
  <div class="update-toast" role="status">
    <div class="ut-head">
      <strong>Version {updateInfo.version} is available</strong>
      <span class="ut-from">You have {updateInfo.current}</span>
    </div>
    {#if highlights(updateInfo.notes).length > 0}
      <ul class="ut-list" aria-label="What's new">
        {#each highlights(updateInfo.notes) as line, i (i)}<li>{line}</li>{/each}
      </ul>
    {/if}
    <div class="ut-actions">
      <button type="button" onclick={() => (updateToast = false)}>Later</button>
      <button type="button" onclick={() => { updateToast = false; updateOpen = true; }}>All changes</button>
      {#if updateInfo.canInstall}
        <button type="button" class="ut-go" disabled={updateBusy} onclick={() => { updateToast = false; void installUpdate(); }}>Install and Restart</button>
      {:else}
        <button type="button" class="ut-go" onclick={() => { updateToast = false; openLink(LINKS.releases); }}>Download</button>
      {/if}
    </div>
  </div>
{/if}

{#if updateOpen && updateInfo}
  <UpdateDialog
    info={updateInfo}
    busy={updateBusy}
    onInstall={() => void installUpdate()}
    onPage={() => openLink(LINKS.releases)}
    onClose={() => (updateOpen = false)}
  />
{/if}

{#if controllersOpen}
  <ControllersDialog {controller} tracks={session.current?.tracks.length ?? 8} onClose={() => (controllersOpen = false)} />
{/if}
{#if guideOpen}
  <GuideDialog onClose={() => (guideOpen = false)} />
{/if}
{#if welcomeOpen}
  <WelcomeDialog
    kind={welcomeOpen.kind}
    pages={welcomeOpen.pages}
    onGuide={() => {
      closeWelcome();
      guideOpen = true;
    }}
    onClose={closeWelcome}
  />
{/if}
{#if logOpen}
  <LogDialog
    onClose={() => (logOpen = false)}
    onCopy={(text) => {
      void navigator.clipboard.writeText(text).then(
        () => showNotice("The log is copied. Paste it into your bug report."),
        () => showError("Could not copy to the clipboard."),
      );
    }}
  />
{/if}

{#if aboutOpen}
  <AboutDialog version={info?.version ?? null} onClose={() => (aboutOpen = false)} />
{/if}

<style>
  .update-toast {
    position: fixed;
    top: 40%;
    left: 50%;
    transform: translate(-50%, -50%);
    z-index: 5500;
    display: grid;
    gap: 10px;
    width: min(440px, calc(100vw - 32px));
    padding: 16px 20px 14px;
    border: 1px solid var(--accent);
    border-left-width: 5px;
    border-radius: 4px;
    background: var(--surface-2);
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.4),
      0 12px 32px rgba(0, 0, 0, 0.6);
    color: var(--text);
    font-size: 14px;
    animation: update-in 0.18s ease-out;
  }
  @keyframes update-in {
    from {
      opacity: 0;
      transform: translate(-50%, -46%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .update-toast {
      animation: none;
    }
  }
  .ut-head {
    display: grid;
    gap: 2px;
  }
  .ut-head strong {
    font-size: 16px;
  }
  .ut-from {
    color: var(--text-dim);
    font-size: var(--font-size-small);
  }
  .ut-list {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 3px;
    line-height: 1.4;
  }
  .ut-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .update-toast button {
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    background: var(--surface-3);
    color: var(--text);
    padding: 4px 12px;
    cursor: pointer;
  }
  .update-toast .ut-go {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--accent-text, #fff);
    font-weight: 600;
  }
  .update-toast button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .countdown {
    position: fixed;
    top: 40%;
    left: 50%;
    z-index: 6000;
    display: grid;
    gap: 4px;
    padding: 14px 28px;
    transform: translate(-50%, -50%);
    border: 1px solid var(--danger);
    border-radius: 4px;
    background: var(--surface-2);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.6);
    color: var(--text);
    font-size: 28px;
    font-weight: 600;
    text-align: center;
    pointer-events: none;
  }
  .countdown span {
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 400;
  }
  .shell {
    display: grid;
    grid-template-rows: 24px auto 1fr var(--row-height);
    height: 100%;
  }

  .top {
    display: flex;
    align-items: stretch;
    padding: 0;
    background: var(--surface-2);
    border-bottom: 1px solid var(--border);
  }

  .wsswitch {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    padding: 0 8px;
    color: var(--text-dim);
  }

  .top-divider {
    align-self: center;
    width: 1px;
    height: 16px;
    margin: 0 10px 0 auto;
    background: var(--border-strong);
  }

  .wsswitch select {
    height: 20px;
    max-width: 180px;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: var(--surface-3);
    color: var(--text);
    font: inherit;
  }

  .status .grow {
    flex: 1;
  }

  .body {
    min-height: 0;
    background: var(--surface-0);
  }

  .center-notice {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    pointer-events: none;
    z-index: 900;
  }
  .center-notice .card {
    pointer-events: auto;
    display: grid;
    gap: 8px;
    max-width: min(520px, 80vw);
    padding: 16px 22px;
    background: var(--header-b);
    border: 1px solid var(--accent);
    border-radius: 8px;
    box-shadow: 0 8px 32px rgba(0, 0, 0, 0.55);
  }
  .center-notice .body-btn {
    padding: 0;
    text-align: left;
    font: inherit;
    font-size: 14px;
    line-height: 1.45;
    color: var(--text);
    background: none;
    border: 0;
    cursor: pointer;
  }
  .center-notice .reveal {
    justify-self: start;
    padding: 4px 12px;
    font: inherit;
    color: var(--text);
    background: var(--surface-3);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    cursor: pointer;
  }
  .center-notice .msg {
    display: block;
  }
  .center-notice .hint {
    display: block;
    margin-top: 8px;
    font-size: 11px;
    opacity: 0.6;
  }
  .status {
    display: flex;
    gap: var(--space-4);
    align-items: center;
    padding: 0 var(--space-3);
    background: var(--surface-2);
    border-top: 1px solid var(--border);
    color: var(--text-dim);
    font-size: var(--font-size-small);
  }

  .warn {
    color: var(--danger);
  }
</style>
