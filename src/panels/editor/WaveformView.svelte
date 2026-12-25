<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  The Waveform editor: one audio file drawn as one continuous waveform
  per channel, with a time selection, a level scale and a quick level
  control. The file is an edit list in the core (see wave-edit.ts); this
  view draws the result and turns gestures into actions.
-->
<script lang="ts">
  import { settings, wheelAnchorX, zoomRatios } from "../../stores/settings";
  import ColorPairPopover from "../../app/ColorPairPopover.svelte";
  import { SPECTRUM_HIGH, SPECTRUM_LOW, SPECTRUM_PRESETS } from "../../app/colors";
  import { KIND_COLORS, markerAt } from "../markers/markers";
  import { markerMenuItems } from "../markers/marker-menu";
  import { Scrubber } from "./scrubber";
  import { anchorFor, edgeAt } from "./selection-edge";
  import { deviceColumn, prepareCanvas, presentCanvas } from "./canvas-size";
  import { recordDraw } from "../../app/perf-log";
  import { themeVar } from "./css-cache";
  import { contentOffset, contentPlan, followEffect, maxScroll as scrollLimit, smoothScroll } from "./follow";
  import type { ActionRegistry } from "../../app/actions";
  import ContextMenu, { type ContextItem } from "../../app/ContextMenu.svelte";
  import { editor, type EditorState } from "../../stores/editor";
  import type { PeakStore } from "../../stores/peaks";
  import { liveTakes, type LiveTakes } from "../../stores/record";
  import { clipLength, sessionEnd, stretchOf, type ClipDoc, type Op, type SessionDoc, type SessionStore } from "../../stores/session";
  import type { TransportState, TransportStore } from "../../stores/transport";
  import { onDestroy } from "svelte";
  import { keepView, waveZoom, type WaveFile } from "../../stores/wave";
  import { allOn, canStack, toggleChannel, waveChannels } from "./wave-channels";
  import { spectrumView } from "../../stores/spectrum-view";
  import { channelLabels } from "../properties/channel-mix";
  import { laneWidths } from "../time-info/time-info";
  import { timeDisplayItems } from "./time-menu";
  import { levelAt, pointsOf } from "./envelope";
  import { snapToMarkers } from "./clip-edit";
  import { exactSampleLimit, fit, formatIn, peakRange, pickLevel, smoothPeakRange, rulerTicks, ticksFor, sampleAt, SAMPLE_SPP, xOf, zoomAround, type Viewport } from "./timeline";
  import { mediaFrames, mediaRms, wavePreviewCancel, wavePreviewColumns, waveZeroCrossings } from "../../app/core";
  import { rmsOver, type RmsOverview } from "./rms";
  import TransportBar from "./TransportBar.svelte";
  import SpectrumView from "./SpectrumView.svelte";
  import { themeTick } from "../../app/theme";
  import { chainCanBeDrawn } from "./chain-wave";
  import { boxKey, coveredBySomething, modsOf, nativeEligible, parseColor } from "./native-wave";
  import { nativeWaveRect, nativeWaveScene, nativeWaveStart, nativeWaveVisible, type NativeWaveScene } from "../../app/core";

  interface Props {
    wave: SessionStore;
    file: WaveFile | null;
    transport: TransportStore;
    peaks: PeakStore;
    actions: ActionRegistry;
    shortcutFor?: (id: string) => string | undefined;
    /** Applies a level change in dB to the selection, or the whole file. */
    onLevel: (db: number) => void;
    /** Applies a marker edit as one undo step. */
    onMarkerEdit?: (label: string, op: Op) => void;
  }

  const { wave, file, transport, peaks, actions, shortcutFor = () => undefined, onLevel, onMarkerEdit = () => {} }: Props = $props();

  const RULER_H = 22;
  const SCALE_W = 46;
  $effect(() => {
    const w = width;
    laneWidths.update((l) => (l.waveform === w ? l : { ...l, waveform: w }));
  });
  // Each file opens with every channel on.
  let channelFile: string | null = null;
  $effect(() => {
    const key = `${file?.path ?? ""}:${channels}`;
    if (key !== channelFile) {
      channelFile = key;
      waveChannels.set(allOn(channels));
    }
  });

  let doc = $state<SessionDoc | null>(null);
  $effect(() =>
    wave.subscribe((d) => {
      doc = d;
    }),
  );
  let tp = $state<TransportState | null>(null);
  $effect(() =>
    transport.subscribe((t) => {
      tp = t;
    }),
  );
  let ed = $state<EditorState>(editor.current());
  $effect(() =>
    editor.subscribe((s) => {
      ed = s;
    }),
  );
  let peakTick = $state(0);
  $effect(() => peaks.subscribe(() => peakTick++));
  /** The take being recorded into this file, drawn as it arrives. */
  let live = $state<LiveTakes | null>(null);
  $effect(() =>
    liveTakes.subscribe((v) => {
      live = v;
    }),
  );
  let tick = $state(0);
  $effect(() =>
    actions.changed.subscribe((n) => {
      tick = n;
    }),
  );

  const run = (id: string) => void actions.run(id);
  const can = (id: string) => {
    void tick;
    return actions.isEnabled(id);
  };
  const tip = (label: string, id: string) => {
    const k = shortcutFor(id);
    return k ? `${label} (${k})` : label;
  };

  let width = $state(800);
  let height = $state(300);
  let canvas = $state<HTMLCanvasElement | null>(null);
  let ruler = $state<HTMLCanvasElement | null>(null);
  let area = $state<HTMLElement | null>(null);
  let menu = $state<{ x: number; y: number; items: ContextItem[] } | null>(null);
  /** Amplitude zoom: 1 shows full scale; higher makes quiet audio bigger. */
  let ampZoom = $state(1);

  const rate = $derived(doc?.sample_rate ?? 48_000);
  const total = $derived(doc ? sessionEnd(doc) : 0);
  const view = $derived<Viewport>({ spp: doc?.view.samples_per_pixel ?? 1024, scroll: doc?.view.scroll ?? 0 });
  const playhead = $derived(tp?.playing ? tp.position : (doc?.view.playhead ?? 0));
  const selection = $derived(doc?.view.selection ?? null);
  /** Where the playhead is, in pixels from the left of the lanes, or null when out of view. Moved with a transform, not redrawn. */
  const phX = $derived.by(() => {
    const x = Math.round(xOf(playhead, view));
    return x >= 0 && x <= width ? x : null;
  });
  const channels = $derived(Math.max(1, Math.min(64, doc?.media[0]?.channels ?? 1)));
  /** Left over right, two Spectrum views, for a stereo file. */
  const stacked = $derived($spectrumView.stacked && canStack(channels));
  const chNames = $derived(channelLabels(channels));
  const clips = $derived((doc?.tracks[0]?.clips ?? []).slice().sort((a, b) => a.start - b.start));

  // The native surface (experimental, Windows): draws the lanes of a plain file on the graphics card.
  // Everything else, and any moment a menu or dialog is over the lanes, uses the drawing below.
  let laneBox = $state<HTMLElement | null>(null);
  let nativeSetting = $state(false);
  let nativeOk = $state(false);
  let nativeFailed = $state(false);
  let nativeCovered = $state(false);
  // Off unless switched on under Experimental. A new key, so an "on" saved before it was
  // hidden (2026-12-14) does not switch it back on by itself.
  $effect(() => settings.subscribe((v) => (nativeSetting = v.nativeWaveformTest)));
  $effect(() => {
    if (!nativeSetting || nativeOk || nativeFailed) return;
    void nativeWaveStart().then(
      (ok) => (nativeOk = ok),
      () => (nativeFailed = true),
    );
  });
  const nativeFit = $derived.by(() => {
    void peakTick;
    const m = doc?.media[0];
    if (!m || !doc) return false;
    const entry = peaks.get(m.path);
    return nativeEligible({
      enabled: nativeSetting && nativeOk && !nativeFailed,
      clips,
      mediaCount: doc.media.length,
      rate,
      fileRate: m.sample_rate,
      framesPerPx: view.spp,
      exactLimit: exactSampleLimit(entry.levels),
      peaksReady: entry.status === "ready" && !!entry.summary,
      hasMarkers: doc.markers.length > 0,
      hasPreview: previewCols !== null,
      showRms: ed.showRms,
      splitView: ed.showSpectrum || ed.showPitch,
      recording: !!(live && live.rate > 0 && live.waves["wave"]),
      levelDrag: levelDrag || ed.showHud,
      allChannelsOn: $waveChannels.slice(0, channels).every((v) => v !== false),
      customSelectionLook: selLook() !== null || !!document.documentElement.style.getPropertyValue("--lane-selected").trim(),
    });
  });
  const nativeOn = $derived(nativeFit && !nativeCovered);

  function setView(v: Partial<{ spp: number; scroll: number; playhead: number; selection: { start: number; end: number } | null }>, auto = false) {
    if (!doc) return;
    // Scrolling by hand while playing stops the following until playback starts again or the playhead is moved.
    // Zooming does not: the playhead stays in view and the following goes on.
    if (!auto && tp?.playing) {
      const effect = followEffect({ spp: doc.view.samples_per_pixel, scroll: doc.view.scroll }, v);
      if (effect === "release") followHeld = false;
      else if (effect === "hold") followHeld = true;
    }
    // The view never runs past the end of the file, or of the take being recorded into it.
    const maxScroll = scrollLimit({ total, width, spp: v.spp ?? view.spp, liveEnd: liveEnd(), following: auto });
    const next = {
      ...doc.view,
      samples_per_pixel: v.spp ?? doc.view.samples_per_pixel,
      scroll: Math.max(0, Math.min(maxScroll, Math.round(v.scroll ?? doc.view.scroll))),
      playhead: Math.max(0, Math.round(v.playhead ?? doc.view.playhead)),
      selection: v.selection === undefined ? doc.view.selection : v.selection,
    };
    // Nothing changed (the view is already clamped at the file's end): do not
    // publish a new document, or the follow effect below re-runs on it forever.
    const cur = doc.view;
    if (next.samples_per_pixel === cur.samples_per_pixel && next.scroll === cur.scroll && next.playhead === cur.playhead && next.selection === cur.selection) return;
    wave.setView(next);
  }

  // A newly opened file fits the window. The panel can still be growing
  // when the file opens (switching from the Multitrack view), so it fits
  // again while the width changes, until the user zooms or scrolls.
  let fittedFor = "";
  let fittedSpp = 0;
  let fittedWidth = 0;
  $effect(() => {
    if (!doc || !file || width <= 0) return;
    const key = file.path + doc.id;
    if (keepView.once && fittedFor !== key) {
      // A save swapped in a fresh document: leave the view where the user had it.
      keepView.once = false;
      fittedFor = key;
      fittedSpp = doc.view.samples_per_pixel;
      fittedWidth = width;
      return;
    }
    const untouched = fittedFor === key && doc.view.samples_per_pixel === fittedSpp && doc.view.scroll === 0;
    if (fittedFor === key && !(untouched && width !== fittedWidth)) return;
    fittedFor = key;
    const f = fit(total, width, 1);
    fittedSpp = f.spp;
    fittedWidth = width;
    setView({ spp: f.spp, scroll: 0 });
  });

  // Keep the playhead in view while playing, unless the view was scrolled
  // by hand: then leave it be until playback starts again or the
  // playhead is moved. Zooming keeps following.
  let followHeld = false;
  let wasPlaying = false;
  $effect(() => {
    const playingNow = !!tp?.playing;
    if (playingNow && !wasPlaying) followHeld = false;
    wasPlaying = playingNow;
    if (!playingNow || !tp || width <= 0 || !ed.followPlayhead) return;
    const x = xOf(tp.position, view);
    if (followHeld) return;
    // A selection that fills the view stays put while it plays, so zooming to it is not undone.
    const sel = selection;
    if (sel && tp.position >= sel.start && tp.position <= sel.end && xOf(sel.start, view) >= -1 && xOf(sel.end, view) <= width + 1) return;
    if (ed.followSmooth) {
      const next = smoothScroll({ position: tp.position, scroll: view.scroll, spp: view.spp, width, max: scrollLimit({ total, width, spp: view.spp, liveEnd: null, following: false }) });
      if (next !== view.scroll) setView({ scroll: next }, true);
      return;
    }
    if (x > width - 20 || x < 0) setView({ scroll: tp.position - 20 * view.spp }, true);
  });

  /** Where the take being recorded into this file has got to, or null when not recording. */
  function liveEnd(): number | null {
    const lw = live && live.rate > 0 ? live.waves["wave"] : undefined;
    if (!live || !lw || lw.blocks <= 0) return null;
    return live.at + Math.round((lw.frames * rate) / live.rate);
  }

  // Recording into this file: keep the end of the new audio in view as it grows,
  // under the same rule as playback (a hand scroll or zoom holds it until the next take).
  let wasLive = false;
  $effect(() => {
    void live?.tick;
    const lw = live && live.rate > 0 ? live.waves["wave"] : undefined;
    const liveNow = !!lw && lw.blocks > 0;
    if (liveNow && !wasLive) followHeld = false;
    wasLive = liveNow;
    if (!live || !lw || !liveNow || width <= 0 || followHeld) return;
    const head = live.at + Math.round((lw.frames * rate) / live.rate);
    const x = xOf(head, view);
    if (x > width - 20 || x < 0) setView({ scroll: head - 20 * view.spp }, true);
  });

  /** Farthest zoom out: the whole file fills the view, with no empty time after it. */
  const outermost = () => fit(total, width, 1).spp;

  /** Double-click: select what is in view, not the whole file. */
  function selectVisible() {
    if (!doc || width <= 0) return;
    const start = Math.max(0, Math.round(view.scroll));
    const end = Math.min(total, Math.round(view.scroll + width * view.spp));
    if (end > start) setView({ selection: { start, end } });
  }

  /** The view's zoom commands, used by the Zoom actions while this editor shows. */
  export function zoom(kind: "in" | "out" | "full" | "selection" | "amp-in" | "amp-out"): void {
    if (!doc) return;
    if (kind === "amp-in") ampZoom = Math.min(16, ampZoom * 2);
    else if (kind === "amp-out") ampZoom = Math.max(1, ampZoom / 2);
    else if (kind === "full") {
      const f = fit(total, width, 1);
      setView({ spp: f.spp, scroll: 0 });
    } else if (kind === "selection" && selection) {
      // The selection fills the view from edge to edge, with no gap on either side.
      const f = fit(selection.end - selection.start, width, 1);
      setView({ spp: f.spp, scroll: Math.max(0, selection.start) });
    } else if (kind === "in" || kind === "out") {
      const anchor = Math.max(0, Math.min(width, xOf(playhead, view)));
      const z = zoomAround(view, kind === "in" ? 0.5 : 2, anchor, outermost(), SAMPLE_SPP);
      setView({ spp: z.spp, scroll: z.scroll });
    }
  }

  waveZoom.run = (k) => zoom(k);
  onDestroy(() => {
    if (waveZoom.run) waveZoom.run = null;
  });

  /** Level of a piece at `rel` samples from its start, as a linear factor. */
  function pieceGain(c: ClipDoc, rel: number, len: number): number {
    if (c.muted) return 0;
    let g = 10 ** (c.gain_db / 20);
    const vol = pointsOf(c, "volume");
    if (vol.length) {
      const db = levelAt(vol, rel);
      g *= db <= -59.9 ? 0 : 10 ** (db / 20);
    }
    if (rel < c.fade_in.length) g *= rel / Math.max(1, c.fade_in.length);
    if (len - rel < c.fade_out.length) g *= (len - rel) / Math.max(1, c.fade_out.length);
    return g;
  }

  /**
   * Zoomed in past this many source frames per pixel, the waveform is
   * drawn from the file's exact samples (a line through them, with a dot
   * on each once they are far enough apart) instead of the peak cache.
   */
  const SAMPLE_VIEW = 8;
  /** Exact samples read for drawing, per file: a stretch around what is shown. */
  let exact = $state<Record<string, { start: number; count: number; channels: number; data: Float32Array }>>({});
  /** Changes only when a read lands that the picture was waiting for, so a read ahead of time does not redraw it. */
  let exactTick = $state(0);
  let exactFallback = false;
  const failed = new Set<string>();
  /** Paths with a read in flight: one at a time per file, so scrolling does not queue a read for every frame. */
  const reading = new Set<string>();
  function needFrames(path: string, from: number, to: number) {
    const have = exact[path];
    const span = to - from;
    // Covered with room to spare on both sides: nothing to do. Near an edge, the next stretch is read ahead
    // of time, so scrolling never falls back to the coarser drawing while a read finishes.
    if (have && from >= have.start + span && to <= have.start + have.count - span) return;
    if (reading.has(path)) return;
    // A wide stretch, mostly ahead: at a deep zoom a read every half view meant many reads a second.
    const start = Math.max(0, Math.floor(from - span * 3));
    const count = Math.min(Math.ceil(span * 9) + 2, Math.max(Math.ceil(span * 3) + 2, 1_500_000));
    reading.add(path);
    void mediaFrames(path, start, count)
      .then((r) => {
        exact = { ...exact, [path]: { start, count: r.data.length / r.channels, channels: r.channels, data: r.data } };
        if (exactFallback) exactTick += 1;
      })
      .catch((e: unknown) => {
        // The peak drawing stays up; say why once per file.
        if (!failed.has(path)) console.warn(`Exact samples could not be read from ${path}:`, e);
        failed.add(path);
      })
      .finally(() => reading.delete(path));
  }

  /**
   * The opening stretch of a file is read as soon as the file is open, so zooming right in and scrubbing the
   * first seconds never waits on a read. Later stretches are read as the view reaches them (needFrames).
   */
  const HEAD_FRAMES = 1_000_000;
  $effect(() => {
    const m = doc?.media[0];
    if (!m || exact[m.path] || reading.has(m.path) || failed.has(m.path)) return;
    const count = Math.min(HEAD_FRAMES, m.length);
    if (count <= 0) return;
    reading.add(m.path);
    void mediaFrames(m.path, 0, count)
      .then((r) => {
        if (!exact[m.path]) exact = { ...exact, [m.path]: { start: 0, count: r.data.length / r.channels, channels: r.channels, data: r.data } };
      })
      .catch(() => failed.add(m.path))
      .finally(() => reading.delete(m.path));
  });

  /**
   * The average level (RMS) of each file, read once when Show RMS is on (the whole file is read, so a
   * long one takes a moment) and drawn inside the waveform.
   */
  let rmsData = $state<Record<string, RmsOverview>>({});
  const rmsLoading = new Set<string>();
  const rmsFailed = new Set<string>();
  $effect(() => {
    const m = doc?.media[0];
    if (!ed.showRms || !m || rmsData[m.path] || rmsLoading.has(m.path) || rmsFailed.has(m.path)) return;
    rmsLoading.add(m.path);
    void mediaRms(m.path)
      .then((o) => (rmsData = { ...rmsData, [m.path]: o }))
      .catch((e: unknown) => {
        console.warn(`The average level could not be read from ${m.path}:`, e);
        rmsFailed.add(m.path);
      })
      .finally(() => rmsLoading.delete(m.path));
  });

  /**
   * What the previewed Voice Chain makes of the audio around the view, drawn over the waveform so the
   * picture follows what is heard. Made by the core as soon as the chain or the view changes (the old picture stays
   * until the new one is ready), for one pixel a column. Not made for a chain with a plug-in in it: the audio has
   * to be run through the plug-in again after every change, which a heavy one takes many seconds for.
   */
  interface PreviewCols {
    from: number;
    spp: number;
    channels: number;
    columns: number;
    data: Float32Array;
    key: string;
  }
  let previewCols = $state<PreviewCols | null>(null);
  let previewSeq = 0;
  let previewBusy = false;
  let previewTimer: ReturnType<typeof setTimeout> | null = null;
  /** The longest stretch the preview is made for (the core allows five minutes). */
  const PREVIEW_MAX_SECONDS = 300;
  $effect(() => {
    const d = doc;
    const spp = view.spp;
    const scroll = view.scroll;
    const w = width;
    const chain = d?.tracks[0]?.effects;
    const active = !!d && !!chain && chain.enabled && chain.slots.length > 0 && w > 0 && chainCanBeDrawn(chain, ed.showChainWave);
    if (!active || !chain) {
      if (previewBusy) void wavePreviewCancel().catch(() => {});
      previewSeq += 1;
      if (previewTimer) clearTimeout(previewTimer);
      if (previewCols) previewCols = null;
      return;
    }
    const key = JSON.stringify([chain, clips.map((c) => [c.id, c.start, c.source_in, c.source_out, c.gain_db, c.muted])]);
    const span = w * spp;
    const cur = previewCols;
    if (cur && cur.key === key && cur.spp === spp && scroll >= cur.from && scroll + span <= cur.from + cur.columns * spp) return;
    if (span > PREVIEW_MAX_SECONDS * rate) {
      previewSeq += 1;
      if (previewCols) previewCols = null;
      return;
    }
    const seq = ++previewSeq;
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(() => {
      const from = Math.max(0, Math.floor((scroll - span / 2) / spp) * spp);
      const columns = Math.max(1, Math.ceil((span * 2) / spp));
      previewBusy = true;
      void wavePreviewColumns(chain, from, from + columns * spp, columns)
        .then((r) => {
          if (seq === previewSeq) previewCols = r && r.columns > 0 ? { ...r, from, spp, key } : null;
        })
        .catch(() => {
          if (seq === previewSeq) previewCols = null;
        })
        .finally(() => {
          if (seq === previewSeq) previewBusy = false;
        });
    }, 30);
  });

  function css(name: string): string {
    return themeVar(name);
  }

  /** Light theme: the white overlays and grid lines would vanish, so they turn dark. */
  function isLight(): boolean {
    return document.documentElement.dataset.theme === "light";
  }

  /** A grid or overlay ink at `a` strength: white on dark, near black on light. */
  function ink(a: number): string {
    return isLight() ? `rgba(20, 20, 28, ${Math.min(1, a * 2).toFixed(2)})` : `rgba(255, 255, 255, ${a})`;
  }

  /**
   * The selection wash. A "Selected track lane" color set in Settings wins in both themes;
   * otherwise dark keeps its soft white and light gets a dark wash.
   */
  function selectionFill(a: number): string {
    const custom = document.documentElement.style.getPropertyValue("--lane-selected").trim();
    if (custom) return `color-mix(in srgb, ${custom} ${Math.round(Math.min(1, a * 4) * 100)}%, transparent)`;
    return isLight() ? `rgba(20, 20, 28, ${(a * 1.3).toFixed(2)})` : `rgba(255, 255, 255, ${a})`;
  }

  /** The Waveform editor's background: the color chosen in Settings, or the theme's. */
  function editorBg(): string {
    return css("--editor-bg") || css("--surface-0");
  }

  /** The colors inside a selected stretch, or null when Settings sets none of them. */
  function selLook(): { bg: string; wave: string } | null {
    const bg = css("--selection-bg");
    const wave = css("--selection-wave");
    if (!bg && !wave) return null;
    return { bg: bg || editorBg(), wave: wave || css("--wave") || css("--clip-1") || "#53c28b" };
  }

  /** dB marks on the level scale. */
  const MARKS = [0, -3, -6, -9, -12, -18, -24];

  let themeKey = $state(0);
  $effect(() => themeTick.subscribe((n) => (themeKey = n)));

  /** The off-screen canvas the waveform is drawn on before it is shown. */
  let backBuffer: HTMLCanvasElement | null = null;
  /** The content picture, what it was made from, and the stretch of the file it covers (in samples). */
  /** The content picture's own canvas, shown under the overlay and slid with a CSS transform while the view scrolls. */
  let contentCanvas = $state<HTMLCanvasElement | null>(null);
  let contentSig: unknown[] | null = null;
  let contentStart = 0;
  let lastScroll = 0;
  let lastDir = 1;
  let contentSpan = 0;

  /** The level grid, the centre lines, the lane dividers and the time grid, across `W` pixels. */
  function drawGrid(g: CanvasRenderingContext2D, W: number, h: number, bview: Viewport) {
    const laneH = h / channels;
    for (let ch = 0; ch < channels; ch++) {
      const top = ch * laneH;
      const mid = top + laneH / 2;
      const half = laneH / 2 - 2;
      // Level grid.
      g.strokeStyle = ink(0.06);
      g.lineWidth = 1;
      for (const db of MARKS) {
        const a = 10 ** (db / 20) * ampZoom;
        if (a > 1.0001) continue;
        for (const y of [mid - a * half, mid + a * half]) {
          g.beginPath();
          g.moveTo(0, Math.round(y) + 0.5);
          g.lineTo(W, Math.round(y) + 0.5);
          g.stroke();
        }
      }
      g.strokeStyle = ink(0.18);
      g.beginPath();
      g.moveTo(0, Math.round(mid) + 0.5);
      g.lineTo(W, Math.round(mid) + 0.5);
      g.stroke();
      if (ch > 0) {
        g.fillStyle = css("--border-strong");
        g.fillRect(0, Math.round(top), W + SCALE_W, 1);
      }
    }

    // Time grid at the ruler's labeled ticks.
    g.strokeStyle = ink(0.05);
    g.lineWidth = 1;
    for (const t of ticksFor(bview, W, rate, ed.timeFormat)) {
      if (!t.label) continue;
      const x = Math.round(t.x) + 0.5;
      g.beginPath();
      g.moveTo(x, 0);
      g.lineTo(x, h);
      g.stroke();
    }
  }

  /**
   * The part of the waveform that only changes when the audio, the zoom or the look changes: level grid,
   * time grid and the waveform itself, for the stretch of the file that `bview` shows across `W` pixels.
   * Scrolling inside that stretch only moves a picture of it; see the waveform effect.
   */
  function drawContent(g: CanvasRenderingContext2D, W: number, h: number, bview: Viewport, previewAt: (pos: number) => number, look?: { bg: string; wave: string }) {
    if (!doc) return;
    exactFallback = false;
    // Columns are drawn on whole device pixels (see deviceColumn), so they join on a screen scaled to a fraction.
    const dprNow = window.devicePixelRatio || 1;
    g.fillStyle = look?.bg ?? editorBg();
    g.fillRect(0, 0, W, h);
    const laneH = h / channels;
    const media = new Map(doc.media.map((m) => [m.id, m]));
    const waveColor = look?.wave ?? (css("--wave") || css("--clip-1") || "#53c28b");

    drawGrid(g, W, h, bview);

    // Each piece of the edit list, drawn where it now sits.
    g.fillStyle = waveColor;
    for (const clip of clips) {
      const m = media.get(clip.media_id);
      if (!m) continue;
      const len = clipLength(clip, m, rate);
      const x0 = Math.max(0, Math.floor(xOf(clip.start, bview)));
      const x1 = Math.min(W, Math.ceil(xOf(clip.start + len, bview)));
      if (x1 <= 0 || x0 >= W) continue;
      const entry = peaks.get(m.path);
      if (entry.status !== "ready" || !entry.summary) continue;
      const srcRate = m.sample_rate || entry.summary.sampleRate;
      const framesPerPx = (bview.spp * srcRate) / rate;
      const plain = !clip.looped && (clip.stretch == null || stretchOf(clip) === 1);
      if (framesPerPx <= Math.max(SAMPLE_VIEW, exactSampleLimit(entry.levels)) && plain) {
        // Exact samples: map every frame in bview to its spot, through the piece's level.
        const relA = Math.max(0, bview.scroll + x0 * bview.spp - clip.start);
        const relB = Math.min(len, bview.scroll + x1 * bview.spp - clip.start);
        const fA = Math.max(clip.source_in, Math.floor(clip.source_in + (relA * srcRate) / rate) - 1);
        const fB = Math.min(clip.source_out, Math.ceil(clip.source_in + (relB * srcRate) / rate) + 1);
        needFrames(m.path, fA, fB);
        const have = exact[m.path];
        const ready = have && fA >= have.start && fB <= have.start + Math.max(have.count, 0) + 1;
        if (ready) {
        const pxPerFrame = 1 / framesPerPx;
        g.strokeStyle = waveColor;
        g.lineWidth = 1.25;
        for (let ch = 0; ch < channels; ch++) {
          const top = ch * laneH;
          const mid = top + laneH / 2;
          const half = laneH / 2 - 2;
          const hc = Math.min(ch, have.channels - 1);
          const base = clip.start - (clip.source_in * rate) / srcRate;
          const toRel = rate / srcRate;
          // A piece with no envelope or fades has one constant gain, so the loop below needs no calls.
          const plainGain = !clip.muted && pointsOf(clip, "volume").length === 0 && clip.fade_in.length === 0 && clip.fade_out.length === 0;
          const constGain = plainGain ? 10 ** (clip.gain_db / 20) * ampZoom : 0;
          const data = have.data;
          const stride = have.channels;
          const inv = 1 / bview.spp;
          const sc = bview.scroll;
          const xAt = (f: number) => (base + f * toRel - sc) * inv;
          const yAt = (f: number) => {
            const rel = (f - clip.source_in) * toRel;
            const s = data[(f - have.start) * stride + hc] ?? 0;
            const v = plainGain ? s * constGain * previewAt(clip.start + rel) : s * pieceGain(clip, rel, len) * ampZoom * previewAt(clip.start + rel);
            return mid - (v > 1 ? 1 : v < -1 ? -1 : v) * half;
          };
          const at = (f: number) => [xAt(f), yAt(f)] as const;
          g.beginPath();
          for (let f = fA; f < fB; f++) {
            if (f === fA) g.moveTo(xAt(f), yAt(f));
            else g.lineTo(xAt(f), yAt(f));
          }
          g.stroke();
          if (pxPerFrame >= 6) {
            for (let f = fA; f < fB; f++) {
              const [x, y] = at(f);
              g.beginPath();
              g.arc(x, y, 2.25, 0, Math.PI * 2);
              g.fill();
            }
          }
        }
        continue;
        }
        // Not read yet (or could not be): the finest peaks below, until it is.
        exactFallback = true;
      }
      const level = pickLevel(entry.levels, framesPerPx);
      if (!level) continue;
      const pch = entry.summary.channels;
      const region = clip.source_out - clip.source_in;
      for (let px = x0; px < x1; px++) {
        const rel = bview.scroll + px * bview.spp - clip.start;
        if (rel < 0 || rel >= len) continue;
        let into = (rel * srcRate) / rate;
        if (clip.looped && region > 0) into = (((into + clip.looped.phase) % region) + region) % region;
        const s0 = clip.source_in + into;
        const s1 = Math.min(clip.source_out, s0 + framesPerPx);
        const k = pieceGain(clip, rel, len) * ampZoom * previewAt(clip.start + rel);
        const [cx, cw] = deviceColumn(px, dprNow);
        for (let ch = 0; ch < channels; ch++) {
          const top = ch * laneH;
          const mid = top + laneH / 2;
          const half = laneH / 2 - 2;
          const [lo, hi] = smoothPeakRange(level, pch, Math.min(ch, pch - 1), s0, Math.max(s0 + 1, s1));
          const y0 = mid - Math.min(1, hi * k) * half;
          const y1 = mid - Math.max(-1, lo * k) * half;
          g.fillRect(cx, y0, cw, Math.max(1, y1 - y0));
        }
      }
      // The average level (RMS), a darker bar inside the peaks.
      const rms = ed.showRms ? rmsData[m.path] : undefined;
      if (rms) {
        g.fillStyle = ink(0.5);
        for (let px = x0; px < x1; px++) {
          const rel = bview.scroll + px * bview.spp - clip.start;
          if (rel < 0 || rel >= len) continue;
          let into = (rel * srcRate) / rate;
          if (clip.looped && region > 0) into = (((into + clip.looped.phase) % region) + region) % region;
          const s0 = clip.source_in + into;
          const s1 = Math.min(clip.source_out, s0 + framesPerPx);
          const k = pieceGain(clip, rel, len) * ampZoom * previewAt(clip.start + rel);
          const [rx, rw] = deviceColumn(px, dprNow);
          for (let ch = 0; ch < channels; ch++) {
            const top = ch * laneH;
            const mid = top + laneH / 2;
            const half = laneH / 2 - 2;
            const v = Math.min(1, rmsOver(rms, Math.min(ch, rms.channels - 1), s0, Math.max(s0 + 1, s1)) * k) * half;
            if (v > 0.4) g.fillRect(rx, mid - v, rw, v * 2);
          }
        }
        g.fillStyle = waveColor;
      }
    }

    // The previewed Voice Chain's result, over the original: where the chain makes the audio quieter or louder,
    // the two differ, and where it does not, they match.
    const pv = previewCols;
    if (pv && pv.spp === bview.spp) {
      g.fillStyle = css("--accent") || "#4a9eff";
      g.globalAlpha = 0.85;
      for (let px = 0; px < W; px++) {
        const j = Math.round((bview.scroll + px * bview.spp - pv.from) / pv.spp);
        if (j < 0 || j >= pv.columns) continue;
        const [pvX, pvW] = deviceColumn(px, dprNow);
        for (let ch = 0; ch < channels; ch++) {
          const top = ch * laneH;
          const mid = top + laneH / 2;
          const half = laneH / 2 - 2;
          const c = Math.min(ch, pv.channels - 1);
          const lo = pv.data[(j * pv.channels + c) * 2] ?? 0;
          const hi = pv.data[(j * pv.channels + c) * 2 + 1] ?? 0;
          const y0 = mid - Math.min(1, hi * ampZoom) * half;
          const y1 = mid - Math.max(-1, lo * ampZoom) * half;
          if (y1 - y0 > 0.2) g.fillRect(pvX, y0, pvW, Math.max(1, y1 - y0));
        }
      }
      g.globalAlpha = 1;
      g.fillStyle = waveColor;
    }
    // A selected stretch with its own colors: the same picture again inside the stretch, over the first.
    const sel = selection;
    if (!look && sel && sel.end > sel.start && selLook()) {
      const a = Math.max(0, Math.floor(xOf(sel.start, bview)));
      const b = Math.min(W, Math.ceil(xOf(sel.end, bview)));
      if (b > a) {
        g.save();
        g.beginPath();
        g.rect(a, 0, b - a, h);
        g.clip();
        drawContent(g, W, h, bview, previewAt, selLook() ?? undefined);
        g.restore();
      }
    }
  }


  // The last front picture drawn while nothing on it depended on the scroll (see `still`).
  let stillKey = "";
  // Waveform.
  $effect(() => {
    void themeKey;
    void peakTick;
    void live?.tick;
    const c = canvas;
    if (!c || !doc) return;
    const w = width;
    const h = height;
    // Drawn off screen, then put on the visible canvas in one step, so a scrolling view never shows a half-drawn frame.
    const back = (backBuffer ??= document.createElement("canvas"));
    const g = prepareCanvas(back, w + SCALE_W, h, false);
    if (!g) return;
    // While the level knob is dragged, the stretch it will change is drawn at the new height.
    const previewK = levelDrag && level !== 0 ? 10 ** (level / 20) : 1;
    const sized = selection !== null && selection.end > selection.start;
    const previewA = sized ? (selection?.start ?? 0) : 0;
    const previewB = sized ? (selection?.end ?? Infinity) : Infinity;
    const previewAt = (pos: number) => (previewK !== 1 && pos >= previewA && pos < previewB ? previewK : 1);
    // The content picture (grid and waveform) covers half a view more on each side than is shown. While the
    // view scrolls inside it, only a copy is moved; it is drawn again when the audio, the zoom or the look
    // changes, or when the view runs out of it.
    const dpr = window.devicePixelRatio || 1;
    const spanSamples = w * view.spp;
    const sig = [view.spp, w, h, channels, ampZoom, themeKey, peakTick, doc?.tracks, doc?.media, exactTick, ed.showRms, rmsData, previewCols, previewK, previewA, previewB, ed.timeFormat, rate, dpr, selLook() ? `${selection?.start}-${selection?.end}-${css("--selection-bg")}-${css("--selection-wave")}` : ""];
    const same = contentSig !== null && contentSig.length === sig.length && sig.every((v, i) => v === contentSig?.[i]);
    const covered = same && view.scroll >= contentStart && view.scroll + spanSamples <= contentStart + contentSpan;
    if (!covered && contentCanvas && !nativeOn) {
      const dir = Math.sign(view.scroll - lastScroll);
      const plan = contentPlan({ scroll: view.scroll, spp: view.spp, width: w, dir: dir || lastDir, dpr });
      const bw = plan.width;
      const cg = prepareCanvas(contentCanvas, bw, h, true);
      if (cg) {
        contentStart = plan.start;
        contentSpan = bw * view.spp;
        const t0 = performance.now();
        drawContent(cg, bw, h, { ...view, scroll: contentStart }, previewAt);
        recordDraw("waveform picture", performance.now() - t0);
        contentSig = sig;
      }
    }
    if (view.scroll !== lastScroll) {
      lastDir = Math.sign(view.scroll - lastScroll) || lastDir;
      lastScroll = view.scroll;
    }
    // Scrolling inside the picture moves its layer on the graphics card. Nothing is drawn again for it.
    if (contentCanvas && contentSig !== null) {
      contentCanvas.style.transform = `translate3d(${-contentOffset(view.scroll, contentStart, view.spp, dpr)}px, 0, 0)`;
    }
    // With no selection, markers, take or end of file in view, the front picture holds only the level scale,
    // which does not move with the view: a scroll alone has nothing to draw there.
    const liveOn = !!(live && live.rate > 0 && live.waves["wave"] && (live.waves["wave"]?.blocks ?? 0) > 0);
    const still = !selection && doc.markers.length === 0 && !liveOn && xOf(total, view) >= w;
    const frontKey = [w, h, channels, ampZoom, themeKey, peakTick, doc].join("|");
    if (still && stillKey === frontKey) return;
    stillKey = still ? frontKey : "";
    const laneH = h / channels;
    const waveColor = css("--wave") || css("--clip-1") || "#53c28b";

    // The take being recorded: its live peak data, drawn by the same code as the clips above.
    const lw = live && live.rate > 0 ? live.waves["wave"] : undefined;
    if (live && lw && lw.blocks > 0) {
      const srcRate = live.rate;
      const len = Math.round((lw.frames * rate) / srcRate);
      const x0 = Math.max(0, Math.floor(xOf(live.at, view)));
      const x1 = Math.min(w, Math.ceil(xOf(live.at + len, view)));
      if (x1 > x0) {
        // The new take lies over what is there until Stop; hide it so the take reads alone.
        // The background and grid are drawn again there, so the lane looks the same while recording.
        g.save();
        g.beginPath();
        g.rect(x0, 0, x1 - x0, h);
        g.clip();
        g.fillStyle = editorBg() || "#111";
        g.fillRect(x0, 0, x1 - x0, h);
        drawGrid(g, w, h, view);
        g.restore();
        const framesPerPx = (view.spp * srcRate) / rate;
        const level = lw.levelFor(framesPerPx);
        g.fillStyle = waveColor;
        const dprLive = window.devicePixelRatio || 1;
        for (let px = x0; px < x1; px++) {
          const rel = view.scroll + px * view.spp - live.at;
          if (rel < 0 || rel >= len) continue;
          const [liveX, liveW] = deviceColumn(px, dprLive);
          const s0 = (rel * srcRate) / rate;
          const s1 = Math.min(lw.frames, s0 + framesPerPx);
          for (let ch = 0; ch < channels; ch++) {
            const top = ch * laneH;
            const mid = top + laneH / 2;
            const half = laneH / 2 - 2;
            const [lo, hi] = peakRange(level, lw.channels, Math.min(ch, lw.channels - 1), s0, Math.max(s0 + 1, s1));
            const y0 = mid - Math.min(1, hi * ampZoom) * half;
            const y1 = mid - Math.max(-1, lo * ampZoom) * half;
            g.fillRect(liveX, y0, liveW, Math.max(1, y1 - y0));
          }
        }
      }
    }

    // Past the end of the file: the lane looks the same as before it, grid included, with a thin line
    // at the end. While recording the end moves with the take, so no line is drawn.
    const endX = xOf(total, view);
    if (!live && endX >= 0 && endX < w) {
      g.fillStyle = ink(0.16);
      g.fillRect(Math.floor(endX), 0, 1, h);
    }

    // Selection.
    if (selection) {
      const a = Math.max(0, xOf(selection.start, view));
      const b = Math.min(w, xOf(selection.end, view));
      if (b > a) {
        // With its own background the stretch is painted in the picture behind; no wash on top.
        if (!css("--selection-bg")) {
          g.fillStyle = selectionFill(0.14);
          g.fillRect(a, 0, b - a, h);
        }
      }
    }

    // Playhead.
    // Markers: a flag on the ruler, a band for ranges, the name beside it.
    for (const m of doc.markers) {
      const mx = Math.round(xOf(m.position, view));
      const color = m.color || css(KIND_COLORS[m.kind]) || "#c8b040";
      if (m.duration > 0) {
        const ex = xOf(m.position + m.duration, view);
        if (ex >= 0 && mx <= w) {
          g.fillStyle = color;
          g.globalAlpha = 0.35;
          g.fillRect(Math.max(0, mx), RULER_H - 6, Math.min(w, ex) - Math.max(0, mx), 6);
          g.globalAlpha = 1;
        }
      }
      if (mx < -60 || mx > w) continue;
      g.fillStyle = color;
      g.fillRect(mx, 0, 2, RULER_H);
      g.fillText(m.name, mx + 4, 11);
    }
    // The playhead is a moving element (see phX), so playback does not redraw this picture.

    // Level scale on the right.
    g.fillStyle = css("--surface-2");
    g.fillRect(w, 0, SCALE_W, h);
    g.fillStyle = css("--border");
    g.fillRect(w, 0, 1, h);
    g.font = `10px ${css("--font-mono")}`;
    g.textBaseline = "middle";
    g.textAlign = "center";
    const scaleX = w + 1 + (SCALE_W - 1) / 2;
    g.fillStyle = css("--text-dim");
    for (let ch = 0; ch < channels; ch++) {
      const top = ch * laneH;
      const mid = top + laneH / 2;
      const half = laneH / 2 - 2;
      let lastY = -100;
      for (const db of MARKS) {
        const a = 10 ** (db / 20) * ampZoom;
        if (a > 1.0001) continue;
        const y = mid - a * half;
        if (Math.abs(y - lastY) < 11 || y < top + 5 || mid - y < 11) continue;
        lastY = y;
        g.fillText(String(db), scaleX, y);
        g.fillText(String(db), scaleX, mid + a * half);
      }
      g.fillText("-∞", scaleX, mid);
    }
    presentCanvas(c, back, w + SCALE_W, h);
  });

  // Native surface: follows the lane box, hides when something is over it, and takes the pointer back to the handlers.
  $effect(() => {
    if (!nativeFit || !laneBox || !area) return;
    const box = laneBox;
    const within = area;
    let raf = 0;
    let alive = true;
    let last = "";
    const tick = () => {
      if (!alive) return;
      const r = box.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      const b = { x: r.left, y: r.top, w: r.width, h: r.height };
      const shown = b.w >= 2 && b.h >= 2;
      const key = boxKey(b, dpr);
      if (shown && key !== last) {
        last = key;
        void nativeWaveRect(b.x, b.y, b.w, b.h, dpr);
      }
      const over = !shown || coveredBySomething(b, (x, y) => document.elementFromPoint(x, y), within) || document.querySelector('[aria-modal="true"], [role="menu"]') !== null;
      if (over !== nativeCovered) nativeCovered = over;
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      alive = false;
      cancelAnimationFrame(raf);
      nativeCovered = false;
    };
  });
  $effect(() => {
    void nativeWaveVisible(nativeOn).catch(() => {});
    // The page did not draw while the surface did, so its picture is out of date when the surface stands down.
    if (!nativeOn) contentSig = null;
  });
  $effect(() => {
    if (!nativeOn || !doc) return;
    const m = doc.media[0];
    if (!m) return;
    void themeKey;
    void peakTick;
    const sel = selection && selection.end > selection.start ? ([Math.max(0, xOf(selection.start, view)), Math.min(width, xOf(selection.end, view))] as [number, number]) : null;
    const light = isLight();
    const ink: [number, number, number, number] = light ? [20 / 255, 20 / 255, 28 / 255, 0.18] : [1, 1, 1, 0.18];
    const scene: NativeWaveScene = {
      path: m.path,
      stream: m.stream ?? null,
      framesPerPx: view.spp,
      scroll: view.scroll,
      width,
      channels,
      amp: ampZoom * 10 ** ((clips[0]?.gain_db ?? 0) / 20),
      selection: sel,
      playhead: phX,
      bg: parseColor(editorBg(), [0.07, 0.07, 0.08, 1]),
      wave: parseColor(css("--wave") || css("--clip-1"), [0.33, 0.76, 0.55, 1]),
      selectionColor: light ? [20 / 255, 20 / 255, 28 / 255, 0.18] : [1, 1, 1, 0.14],
      playheadColor: parseColor(css("--playhead"), [1, 0.3, 0.3, 1]),
      grid: ink,
      levelLines: MARKS.map((db) => 10 ** (db / 20) * ampZoom).filter((a) => a <= 1.0001),
      timeLines: ticksFor(view, width, rate, ed.timeFormat).filter((t) => t.label).map((t) => Math.round(t.x)),
    };
    pendingScene = scene;
    if (!sceneRaf) {
      sceneRaf = requestAnimationFrame(() => {
        sceneRaf = 0;
        const next = pendingScene;
        pendingScene = null;
        if (next) void nativeWaveScene(next).catch(() => {});
      });
    }
  });
  let pendingScene: NativeWaveScene | null = null;
  let sceneRaf = 0;

  // Mouse and wheel on the surface come back as client coordinates and run through the same handlers.
  let lastDown = { t: 0, x: 0, y: 0 };
  $effect(() => {
    if (!nativeSetting) return;
    const w = window as unknown as {
      __nativeWaveInput?: (m: { k: string; x: number; y: number; b?: number; m: number; dx?: number; dy?: number }) => void;
      __nativeWaveFailed?: (why: string) => void;
    };
    w.__nativeWaveFailed = (why) => {
      console.warn("The native waveform surface could not start:", why);
      nativeFailed = true;
    };
    w.__nativeWaveInput = (m) => {
      if (!canvas || !area) return;
      const mods = modsOf(m.m);
      const base = { bubbles: true, cancelable: true, clientX: m.x, clientY: m.y, ...mods };
      if (m.k === "wheel") {
        area.dispatchEvent(new WheelEvent("wheel", { ...base, deltaX: m.dx ?? 0, deltaY: m.dy ?? 0, deltaMode: 0 }));
        return;
      }
      const ptr = { ...base, pointerId: 1, pointerType: "mouse", isPrimary: true, button: m.b ?? 0 };
      if (m.k === "down") {
        canvas.dispatchEvent(new PointerEvent("pointerdown", { ...ptr, buttons: 1 << (m.b ?? 0) }));
        const now = performance.now();
        if ((m.b ?? 0) === 0 && now - lastDown.t < 400 && Math.abs(m.x - lastDown.x) < 4 && Math.abs(m.y - lastDown.y) < 4) {
          canvas.dispatchEvent(new MouseEvent("dblclick", { ...base, button: 0, detail: 2 }));
          lastDown = { t: 0, x: 0, y: 0 };
        } else lastDown = { t: now, x: m.x, y: m.y };
      } else if (m.k === "up") {
        canvas.dispatchEvent(new PointerEvent("pointerup", { ...ptr, buttons: 0 }));
        if (m.b === 2) area.dispatchEvent(new MouseEvent("contextmenu", { ...base, button: 2 }));
      } else {
        canvas.dispatchEvent(new PointerEvent("pointermove", { ...ptr, button: -1, buttons: 0 }));
      }
    };
    return () => {
      delete w.__nativeWaveInput;
      delete w.__nativeWaveFailed;
    };
  });

  // Ruler.
  $effect(() => {
    void themeKey;
    void peakTick;
    const c = ruler;
    if (!c || !doc) return;
    const w = width;
    const g = prepareCanvas(c, w + SCALE_W, RULER_H);
    if (!g) return;
    g.fillStyle = css("--surface-2");
    g.fillRect(0, 0, w + SCALE_W, RULER_H);
    g.fillStyle = css("--text-dim");
    g.strokeStyle = css("--border-strong");
    g.font = `10px ${css("--font-ui")}`;
    g.textBaseline = "top";
    for (const t of ticksFor(view, w, rate, ed.timeFormat)) {
      const x = Math.round(t.x) + 0.5;
      g.beginPath();
      g.moveTo(x, t.label ? 8 : 15);
      g.lineTo(x, RULER_H);
      g.stroke();
      if (t.label) g.fillText(ed.timeFormat === "time" || ed.timeFormat === "bars" ? t.label : formatIn(sampleAt(t.x, view), rate, ed.timeFormat), x + 3, 2);
    }
    if (selection) {
      const a = Math.max(0, xOf(selection.start, view));
      const b = Math.min(w, xOf(selection.end, view));
      if (b > a) {
        g.fillStyle = selectionFill(0.16);
        g.fillRect(a, 0, b - a, RULER_H);
      }
    }
    g.fillStyle = css("--text-faint");
    g.fillText("dB", w + 8, 6);
  });

  // Gestures.
  function xIn(e: { clientX: number }, el: HTMLElement): number {
    return e.clientX - el.getBoundingClientRect().left;
  }

  /** Moves a fresh selection's edges to the nearest zero crossings (within 20 ms) when snap mode is on. */
  async function snapToZero(start: number, end: number) {
    let a = start;
    let b = end;
    try {
      const r = await waveZeroCrossings([start, end], Math.round(rate * 0.02));
      if (r[0] !== undefined && r[1] !== undefined && r[1] > r[0]) [a, b] = [r[0], r[1]];
    } catch {
      // Keep the selection where it was dragged.
    }
    // The selection may have changed while the lookup ran; only move it if it is still this one.
    const now = doc?.view.selection;
    if (now && now.start === start && now.end === end) setView({ selection: { start: a, end: b }, ...(tp?.playing ? {} : { playhead: a }) });
  }

  /** A resize cursor over a border of the selection, so it is clear it can be grabbed. */
  function onHover(e: PointerEvent) {
    if (e.buttons !== 0 || !canvas) return;
    canvas.style.cursor = edgeAt(selection, xIn(e, canvas), view) ? "ew-resize" : "";
  }

  function onPointer(e: PointerEvent) {
    if (!doc || e.button !== 0) return;
    const el = e.currentTarget as HTMLElement;
    if (xIn(e, el) > width) return;
    e.preventDefault();
    const clamp = (s: number) => Math.max(0, Math.min(total, s));
    const v = view;
    // With Snap on and Markers ticked, a click or a drag edge within 8 pixels of a marker lands on it.
    const sn = editor.current().snap;
    const snapOn = sn.on && sn.markers;
    const at = (cx: number) => {
      const s = clamp(Math.round(sampleAt(cx - el.getBoundingClientRect().left, v)));
      return snapOn && doc ? clamp(snapToMarkers(s, doc.markers ?? [], Math.round(8 * v.spp))) : s;
    };
    // Pressing on a border of the current selection picks that border up; the other one stays put.
    const grab = !e.shiftKey && selection ? edgeAt(selection, xIn(e, el), v) : null;
    const anchor = grab && selection ? anchorFor(selection, grab) : e.shiftKey && selection ? (Math.abs(at(e.clientX) - selection.start) < Math.abs(at(e.clientX) - selection.end) ? selection.end : selection.start) : at(e.clientX);
    let dragged = (e.shiftKey && !!selection) || !!grab;
    let grabMoved = false;
    const startX = e.clientX;
    const move = (ev: PointerEvent) => {
      const s = at(ev.clientX);
      if (grab && !grabMoved && Math.abs(ev.clientX - startX) < 3) return;
      if (!dragged && Math.abs(s - anchor) / v.spp < 3) return;
      dragged = true;
      grabMoved = true;
      setView({ selection: { start: Math.min(anchor, s), end: Math.max(anchor, s) } });
    };
    const up = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      if (grab && !grabMoved && Math.abs(ev.clientX - startX) < 3) return; // grabbed and let go: nothing changes
      if (dragged) {
        move(ev);
        const sel = doc?.view.selection;
        if (sel && editor.current().snapZero) void snapToZero(sel.start, sel.end);
        // Stopped, the playhead goes to the selection's start. Playing, playback carries on from there, as a click does.
        else if (sel) {
          if (tp?.playing) void transport.seek(sel.start);
          else setView({ playhead: sel.start });
        }
        return;
      }
      // A click moves the playhead and clears the selection.
      setView({ selection: null });
      void transport.seek(anchor);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  }

  /** The top few pixels of the ruler are a hand: dragging there slides the view instead of moving the playhead. */
  const HAND_H = 6;
  function startPan(e: PointerEvent) {
    e.preventDefault();
    const x0 = e.clientX;
    const s0 = view.scroll;
    const spp = view.spp;
    document.body.style.cursor = "grabbing";
    const move = (ev: PointerEvent) => setView({ scroll: Math.max(0, s0 - (ev.clientX - x0) * spp) });
    const up = () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      document.body.style.cursor = "";
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  }

  /** The middle button slides the view sideways, over the ruler and the waveform. */
  function onMiddleDown(e: PointerEvent) {
    if (e.button !== 1 || !doc) return;
    e.stopPropagation();
    startPan(e);
  }

  function onRulerPointer(e: PointerEvent) {
    if (!doc) return;
    if (e.button === 1) {
      startPan(e);
      return;
    }
    if (e.button !== 0) return;
    const el0 = e.currentTarget as HTMLElement;
    if (e.clientY - el0.getBoundingClientRect().top < HAND_H) {
      startPan(e);
      return;
    }
    const x = xIn(e, el0);
    if (x > width) return;
    // Click or drag: the playhead follows the mouse. While playing,
    // playback moves there when the button is let go.
    e.preventDefault();
    const el = e.currentTarget as HTMLElement;
    // A click on a marker's flag also picks it in the Markers panel.
    const flag = markerAt(doc.markers, x, (s) => xOf(s, view));
    if (flag) {
      editor.selectMarkers([flag.id]);
      // Clicking a marker leaves no old selection behind, so Space plays from the marker.
      if (doc.view.selection) setView({ selection: null });
    }
    const at = (ev: PointerEvent) => Math.max(0, Math.min(total, Math.round(sampleAt(Math.max(0, Math.min(width, xIn(ev, el))), view))));
    const wasPlaying = !!tp?.playing;
    // With Play audio while scrubbing on, the sound follows the drag; otherwise only the playhead does.
    const scrub = new Scrubber(transport, settings.current.scrubAudio);
    const follow = (pos: number) => {
      if (wasPlaying) return;
      if (scrub.active) scrub.move(pos);
      else void transport.seek(pos);
    };
    let last = at(e);
    follow(last);
    const move = (ev: PointerEvent) => {
      last = at(ev);
      follow(last);
    };
    const up = () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      void scrub.end(last);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  }

  /** Right-click on the ruler: a marker's flag gets the marker menu, anywhere else the time display choices. */
  function onRulerMenu(e: MouseEvent) {
    e.preventDefault();
    const d = doc;
    const hit = d ? markerAt(d.markers, xIn(e, e.currentTarget as HTMLElement), (s) => xOf(s, view)) : null;
    if (!d || !hit) {
      menu = { x: e.clientX, y: e.clientY, items: timeDisplayItems() };
      return;
    }
    const items = markerMenuItems(hit, {
      rate: d.sample_rate,
      selection: d.view.selection,
      playlist: undefined,
      showInPanel: () => {
        editor.selectMarkers([hit.id]);
        void actions.run("markers.show");
      },
      goTo: (m) => void transport.seek(m.position),
      rename: (m) => {
        editor.selectMarkers([m.id]);
        void actions.run("edit.marker.rename");
      },
      change: (label, m, change) => onMarkerEdit(label, { op: "set_markers", changes: [{ id: m.id, ...change }] }),
      remove: (m) => onMarkerEdit("Delete Marker", { op: "remove_markers", ids: [m.id] }),
    });
    menu = { x: e.clientX, y: e.clientY, items: [...items, { kind: "sep" }, ...timeDisplayItems()] };
  }

  function onWheel(e: WheelEvent) {
    if (!area) return;
    const x = Math.max(0, Math.min(width, xIn(e, area)));
    // Over the time ruler the wheel always zooms, toward the pointer.
    const overRuler = e.currentTarget === ruler;
    if (e.altKey) {
      e.preventDefault();
      zoom(e.deltaY < 0 ? "amp-in" : "amp-out");
    } else if (overRuler || e.ctrlKey || (settings.current.wheelZooms && !e.shiftKey && Math.abs(e.deltaY) >= Math.abs(e.deltaX))) {
      e.preventDefault();
      const r = zoomRatios();
      const at = wheelAnchorX(x, width, xOf(playhead, view), overRuler);
      const z = zoomAround(view, e.deltaY > 0 ? r.zoomOut : r.zoomIn, at, outermost(), SAMPLE_SPP);
      setView({ spp: z.spp, scroll: z.scroll });
    } else {
      e.preventDefault();
      const d = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      setView({ scroll: view.scroll + d * view.spp });
    }
  }

  function onMenu(e: MouseEvent) {
    e.preventDefault();
    const act = (label: string, id: string): ContextItem => ({ kind: "item", label, shortcut: shortcutFor(id), disabled: !can(id), run: () => run(id) });
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        act("Cut", "edit.cut"),
        act("Copy", "edit.copy"),
        act("Paste", "edit.paste"),
        act("Delete", "edit.delete"),
        act("Crop", "edit.crop"),
        { kind: "sep" },
        act("Silence", "fx.silence"),
        act("Fade In", "fx.fade-in"),
        act("Fade Out", "fx.fade-out"),
        act("Amplify...", "fx.amplify"),
        act("Normalize...", "fx.normalize"),
        { kind: "sep" },
        act("Select All", "edit.select-all"),
        act("Deselect All", "edit.deselect"),
        ...(ed.showSpectrum
          ? ([{ kind: "sep" }, { kind: "item", label: "Spectrogram Colors...", run: () => (colorPop = { x: e.clientX, y: e.clientY }) }] as ContextItem[])
          : []),
      ],
    };
  }

  /** The spectrogram's color picker, opened from the right-click menu. */
  let colorPop = $state<{ x: number; y: number } | null>(null);
  let appColors = $state(settings.current.colors);
  $effect(() => settings.subscribe((v) => (appColors = v.colors)));
  function setSpectrumColors(low: string, high: string, scheme = "") {
    const c = settings.current;
    settings.set({ ...c, colors: { ...c.colors, spectrumLow: low, spectrumHigh: high, spectrumScheme: scheme } });
  }

  // Horizontal scroll bar.
  const thumbW = $derived(total > 0 ? Math.max(48, Math.min(width, (width * width * view.spp) / Math.max(total, width * view.spp))) : width);
  const thumbX = $derived(total > 0 ? Math.min(width - thumbW, (view.scroll / Math.max(1, total)) * width) : 0);
  /** A click on the bar beside the thumb centers the thumb there. */
  function onBarPointer(e: PointerEvent) {
    if (e.button !== 0 || e.target !== e.currentTarget || total <= 0) return;
    e.preventDefault();
    const x = e.clientX - (e.currentTarget as HTMLElement).getBoundingClientRect().left;
    setView({ scroll: Math.max(0, ((x - thumbW / 2) / Math.max(1, width)) * total) });
  }
  function onThumbPointer(e: PointerEvent) {
    e.preventDefault();
    const x0 = e.clientX;
    const s0 = view.scroll;
    const per = total / Math.max(1, width);
    const move = (ev: PointerEvent) => setView({ scroll: s0 + (ev.clientX - x0) * per });
    const up = () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  }

  // Quick level: drag left or right, release to apply.
  let level = $state(0);
  let levelDrag = $state(false);
  function onLevelPointer(e: PointerEvent) {
    e.preventDefault();
    const x0 = e.clientX;
    const y0 = e.clientY;
    levelDrag = true;
    const move = (ev: PointerEvent) => {
      const step = ev.shiftKey ? 0.02 : 0.1;
      // Right or up turns it up; left or down turns it down.
      const d = ev.clientX - x0 - (ev.clientY - y0);
      level = Math.round(Math.max(-30, Math.min(20, d * step)) * 10) / 10;
    };
    const up = () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      levelDrag = false;
      const db = level;
      level = 0;
      if (db !== 0) onLevel(db);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  }

  // Share of the height the waveform gets when the spectrum shows.
  let split = $state(0.4);
  let section = $state<HTMLElement | null>(null);
  function onSplitPointer(e: PointerEvent) {
    e.preventDefault();
    const box = area?.getBoundingClientRect();
    const total = section?.getBoundingClientRect();
    if (!box || !total) return;
    const top = box.top;
    const spectrumBottom = total.bottom - 60;
    const move = (ev: PointerEvent) => {
      const h = spectrumBottom - top;
      if (h > 0) split = Math.max(0.12, Math.min(0.88, (ev.clientY - top) / h));
    };
    const up = () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  }

  const fileName = $derived(file ? file.path.split(/[\\/]/).pop() : "");
  const info = $derived(
    doc && file
      ? [`${(rate / 1000).toLocaleString("en-US")} kHz`, channels === 1 ? "Mono" : channels === 2 ? "Stereo" : `${channels} channels`, file.bitDepth ? `${file.bitDepth}-bit` : file.format]
          .filter(Boolean)
          .join("  ")
      : "",
  );
</script>

<section
  class="wave"
  style:grid-template-rows={(ed.showSpectrum || ed.showPitch) && doc && file ? `auto auto minmax(0, ${split}fr) 5px minmax(0, ${1 - split}fr) auto auto` : undefined}
  aria-label="Waveform"
  data-area="waveform"
  bind:this={section}
>
  <div class="head">
    {#if file}
      <span class="name" title={file.path}>{fileName}</span>
      <span class="info">{info}</span>
      {#if file.untitled}<span class="unsaved">Not saved yet</span>{/if}
      <span class="spacer"></span>
      <button
        type="button"
        class="tool text"
        class:on={ed.followPlayhead}
        aria-pressed={ed.followPlayhead}
        title={tip(ed.followPlayhead ? (ed.followSmooth ? "Follow Smooth: the view scrolls with the playhead once it reaches the middle. Click for Off." : "Follow: the view pages when the playhead reaches the edge. Click for Follow Smooth.") : "Follow is off. Click to turn it on (then again for Follow Smooth).", "view.follow-playhead")}
        onclick={() => {
          // Off, then Follow (pages), then Follow Smooth, then off again.
          if (!ed.followPlayhead) editor.setFollowSmooth(false), editor.setFollowPlayhead(true);
          else if (!ed.followSmooth) editor.setFollowSmooth(true);
          else editor.setFollowSmooth(false), editor.setFollowPlayhead(false);
        }}>{ed.followPlayhead && ed.followSmooth ? "Follow Smooth" : "Follow"}</button
      >
      <button
        type="button"
        class="tool text"
        class:on={ed.showSpectrum}
        aria-pressed={ed.showSpectrum}
        title={tip("Show Spectrum: frequencies over time under the waveform, for selecting and removing sounds", "view.spectrum")}
        onclick={() => run("view.spectrum")}>Spectrum</button
      >
      <button type="button" class="tool text" title={tip("Save", "file.save")} onclick={() => run("file.save")}>Save</button>
      <button type="button" class="tool text" title={tip("Close File", "file.close")} onclick={() => run("file.close")}>Close</button>
    {:else}
      <span class="info">Waveform editor</span>
    {/if}
  </div>

  {#if doc && file}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="ruler-box">
      <canvas
        class="ruler"
        bind:this={ruler}
        onpointerdown={onRulerPointer}
        onpointermove={(e) => { const c = e.currentTarget as HTMLElement; c.style.cursor = e.clientY - c.getBoundingClientRect().top < 6 ? "grab" : ""; }}
        onwheel={onWheel}
        oncontextmenu={onRulerMenu}
      ></canvas>
      {#if phX !== null}<div class="ph-mark" style:transform="translate3d({phX}px, 0, 0)"></div>{/if}
    </div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="area" bind:this={area} bind:clientHeight={height} onpointerdowncapture={onMiddleDown} onwheel={onWheel} oncontextmenu={onMenu}>
      <div class="measure" bind:clientWidth={width} style:right="{SCALE_W}px"></div>
      <div class="content-clip" bind:this={laneBox} style:width="{width}px" style:height="{height}px"><canvas class="content-layer" bind:this={contentCanvas}></canvas></div>
      <canvas class="overlay" bind:this={canvas} onpointerdown={onPointer} onpointermove={onHover} ondblclick={selectVisible}></canvas>
      {#if phX !== null}<div class="ph-line" style:transform="translate3d({phX}px, 0, 0)"></div>{/if}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      {#if ed.showHud}
        <div class="hud" class:active={levelDrag} onpointerdown={onLevelPointer} title="Drag right or up to turn the selection (or the whole file) up, left or down to turn it down. Release to apply. Shift for fine steps.">
          <span class="knob">
            <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M8 8l{3.5 * Math.sin((level / 30) * 2.4)} {-3.5 * Math.cos((level / 30) * 2.4)}" stroke="currentColor" stroke-width="1.6" /></svg>
          </span>
          <span class="val">{level > 0 ? "+" : ""}{level.toFixed(1)} dB</span>
        </div>
      {/if}
      {#if channels > 1}
        {#each chNames as label, ch (ch)}
          {@const name = channels === 2 ? (ch === 0 ? "left" : "right") : label}
          {@const on = $waveChannels[ch] ?? true}
          {#if !on}<div class="chdim" style:top="{(ch * height) / channels}px" style:height="{height / channels}px" style:right="{SCALE_W}px"></div>{/if}
          {#if height / channels >= 14}
            <button
              type="button"
              class="chbtn"
              class:on
              style:top="{(ch * height) / channels + (height / channels >= 24 ? 4 : 1)}px"
              aria-pressed={on}
              title={on
                ? `Switch the ${name} channel off: edits, effects, copy and paste then reach only the channels still on${channels === 2 ? ` (${ch === 0 ? "Up" : "Down"} picks this channel alone)` : ""}`
                : `Switch the ${name} channel back on`}
              onclick={() => waveChannels.update((c) => toggleChannel(c, ch))}>{label}</button
            >
          {/if}
        {/each}
      {/if}
    </div>
    {#if ed.showSpectrum || ed.showPitch}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="divider" title="Drag to share the space between the waveform and the spectrum" onpointerdown={onSplitPointer}></div>
      <div class="spectra">
        {#each stacked ? [0, 1] : [null] as pane (pane)}
          <SpectrumView
            {doc}
            {view}
            {width}
            scaleWidth={SCALE_W}
            {total}
            {playhead}
            {selection}
            tool={ed.spectralTool}
            brushSize={ed.brushSize}
            showSpectrum={ed.showSpectrum}
            showPitch={ed.showPitch}
            onSeek={(s) => void transport.seek(s)}
            onSelectTime={(sel) => setView({ selection: sel })}
            {run}
            {tip}
            onTimeWheel={onWheel}
            onColors={(x, y) => (colorPop = { x, y })}
            channel={pane}
          />
        {/each}
      </div>
    {/if}
    <div class="hbar">
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="track" style:margin-right="{SCALE_W}px" onpointerdown={onBarPointer}>
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="thumb" style:width="{thumbW}px" style:left="{thumbX}px" onpointerdown={onThumbPointer}></div>
      </div>
    </div>
    <TransportBar {transport} {rate} {playhead} end={total} hasSelection={!!selection} {shortcutFor} zoom={(k) => { if (k !== "tracks-in" && k !== "tracks-out") zoom(k); }} amplitude mono={channels < 2} />
  {:else}
    <div class="empty">
      <p>No file is open in the Waveform editor.</p>
      <p class="hint">Double-click a file in the Files panel, or select a clip and choose Clip &gt; Open in Waveform Editor.</p>
    </div>
  {/if}
</section>

{#if colorPop}
  <ColorPairPopover
    x={colorPop.x}
    y={colorPop.y}
    title="Spectrogram colors"
    lowLabel="Quiet"
    highLabel="Loud"
    low={appColors.spectrumLow}
    high={appColors.spectrumHigh}
    lowDefault={SPECTRUM_LOW}
    highDefault={SPECTRUM_HIGH}
    presets={SPECTRUM_PRESETS}
    onChange={setSpectrumColors}
    onClose={() => (colorPop = null)}
  />
{/if}
{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menu.items} onClose={() => (menu = null)} />
{/if}

<style>
  .wave {
    display: grid;
    grid-template-rows: auto auto 1fr auto auto;
    grid-template-columns: minmax(0, 1fr);
    height: 100%;
    overflow: hidden;
    background: var(--surface-0);
  }

  .spectra {
    display: grid;
    grid-auto-rows: minmax(0, 1fr);
    min-height: 0;
  }

  .divider {
    cursor: row-resize;
    background: var(--track-gap);
  }

  .divider:hover {
    background: var(--accent-dim);
  }

  .tool.on {
    border-color: var(--accent);
    color: var(--text);
  }

  .head {
    display: flex;
    gap: 8px;
    align-items: center;
    min-height: 26px;
    padding: 2px 8px;
    border-bottom: 1px solid var(--border);
    background: var(--surface-1);
  }

  .name {
    overflow: hidden;
    color: var(--text);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .info {
    color: var(--text-faint);
    font-size: var(--font-size-small);
    white-space: pre;
  }

  .unsaved {
    color: var(--clip-5);
    font-size: var(--font-size-small);
  }

  .spacer {
    flex: 1;
  }

  .tool {
    height: 20px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: 2px;
    background: none;
    color: var(--text-dim);
    font: inherit;
    font-size: var(--font-size-small);
  }

  .tool:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }

  .ruler-box {
    position: relative;
    min-width: 0;
  }

  /* The playhead: a 1 px line over the lanes and a marker on the ruler, slid with a transform while playing. */
  .ph-line {
    position: absolute;
    top: 0;
    left: 0;
    width: 1px;
    height: 100%;
    background: var(--playhead);
    pointer-events: none;
    will-change: transform;
  }

  .ph-mark {
    position: absolute;
    left: -5px;
    top: 15px;
    width: 11px;
    height: 7px;
    background: var(--playhead);
    clip-path: polygon(0 0, 100% 0, 50% 100%);
    pointer-events: none;
    will-change: transform;
  }

  .ruler {
    display: block;
    cursor: text;
    border-bottom: 1px solid var(--border);
  }

  .area {
    position: relative;
    min-height: 0;
    overflow: hidden;
  }
  /* A channel switched off: edits pass it by. */
  .chdim {
    position: absolute;
    left: 0;
    background: rgba(0, 0, 0, 0.55);
    pointer-events: none;
  }
  .chbtn {
    position: absolute;
    /* Centered in the 46px level strip. */
    right: 15px;
    min-width: 16px;
    height: 16px;
    padding: 0 2px;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: var(--surface-1, #111);
    color: var(--text-faint);
    font: inherit;
    font-size: 10px;
    line-height: 14px;
    cursor: pointer;
  }
  .chbtn.on {
    border-color: var(--accent);
    color: var(--accent);
  }

  .measure {
    position: absolute;
    top: 0;
    left: 0;
    height: 0;
  }

  .area canvas {
    display: block;
    cursor: text;
  }

  /* The waveform picture sits under the overlay canvas and is slid, not redrawn, while the view scrolls. */
  .content-clip {
    position: absolute;
    top: 0;
    left: 0;
    overflow: hidden;
    pointer-events: none;
  }

  .area canvas.content-layer {
    position: absolute;
    top: 0;
    left: 0;
    will-change: transform;
  }

  .area canvas.overlay {
    position: relative;
  }

  .hud {
    position: absolute;
    top: 10px;
    left: 50%;
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 3px 8px;
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    background: color-mix(in srgb, var(--surface-2) 88%, transparent);
    color: var(--text-dim);
    font-size: var(--font-size-small);
    transform: translateX(-50%);
    user-select: none;
  }

  .hud.active {
    border-color: var(--accent);
    color: var(--text);
  }

  .hud {
    cursor: ew-resize;
  }

  .knob {
    display: grid;
    place-items: center;
    cursor: ew-resize;
    color: var(--text);
  }

  .knob svg {
    width: 16px;
    height: 16px;
  }

  .val {
    min-width: 56px;
    color: var(--value);
    font-family: var(--font-mono);
  }

  .hbar {
    height: 14px;
    padding: 1px 0;
    background: var(--surface-1);
  }

  .hbar .track {
    position: relative;
    height: 100%;
  }

  .thumb {
    position: absolute;
    top: 0;
    bottom: 0;
    border-radius: 4px;
    background: var(--border-strong);
  }

  .thumb:hover {
    background: var(--text-dim);
  }

  .empty {
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 4px;
    grid-row: 2 / -1;
    color: var(--text-dim);
  }

  .empty p {
    margin: 0;
  }

  .hint {
    color: var(--text-faint);
    font-size: var(--font-size-small);
  }
</style>
