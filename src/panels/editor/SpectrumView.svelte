<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  The spectrum under the waveform in the Waveform editor: time across,
  frequency up, loudness as color, with an optional pitch line. The
  spectral tools select areas here (box, lasso, brush) or repair a
  painted spot straight away. The mouse wheel over the frequency scale
  zooms the frequencies around the pointer (never past what the sample
  rate holds); over the spectrum it zooms time, as over the waveform.
  Right-click for the frequency zoom, Hertz or note names, a more linear
  or more logarithmic scale, the analysis resolution and the colors.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { prepareCanvas, presentCanvas } from "./canvas-size";
  import { recordDraw } from "../../app/perf-log";
  import { themeVar } from "./css-cache";
  import { sameAudio } from "./doc-content";
  import { OVERVIEW_BUDGET, OVERVIEW_ROWS, HEAD_SECONDS, buildOrder, chunksFor, covers, overviews, planOverview, startSweeping, type Chunk, type Overview } from "./spectrum-overview";
  import { wavePitch, waveSpectrogram } from "../../app/core";
  import type { SpectralTool } from "../../stores/editor";
  import type { SessionDoc } from "../../stores/session";
  import { spectralAudition, spectralChannel, spectralSelection } from "../../stores/wave";
  import { paneChannels, paneShows, waveChannels } from "./wave-channels";
  import { editor } from "../../stores/editor";
  import { sampleAt, xOf, type Viewport } from "./timeline";
  import { freqAt, fracOf, freqTicks, FULL_VIEW, rowEdges, SPECTRUM_LUT, FIRE_LUT, viewFrac, viewFreq, viewRange, zoomFreq, type SpectralShape } from "./spectrum";
  import { adjustBox, bandBox, moveBox, boxFromValues, boxValues, cursorFor, hitBox, rangeText, type BoxHit, type BoxShape } from "./spectrum-box";
  import { ROSEUS_LUT } from "./roseus-lut";
  import { FFT_SIZES, spectrumView, type SpectrumViewState } from "../../stores/spectrum-view";
  import { noteName } from "./midi";
  import ContextMenu, { type ContextItem } from "../../app/ContextMenu.svelte";
  import { settings } from "../../stores/settings";
  import { SPECTRUM_HIGH, SPECTRUM_LOW, spectrumLut } from "../../app/colors";
  import { themeTick } from "../../app/theme";

  interface Props {
    doc: SessionDoc;
    view: Viewport;
    /** Width of the time area, without the scale. */
    width: number;
    scaleWidth: number;
    total: number;
    playhead: number;
    selection: { start: number; end: number } | null;
    tool: SpectralTool;
    brushSize: number;
    showSpectrum: boolean;
    showPitch: boolean;
    onSeek: (sample: number) => void;
    onSelectTime: (sel: { start: number; end: number } | null) => void;
    /** Runs a named action (the spectral edits). */
    run: (id: string) => void;
    tip: (label: string, id: string) => string;
    /** The wheel over the spectrum itself: time zoom and scroll, as over the waveform. */
    onTimeWheel?: (e: WheelEvent) => void;
    /** Opens the spectrogram color picker at a point. */
    onColors?: (x: number, y: number) => void;
    /** With the left and right views stacked: the one channel this view shows (0 left, 1 right). Null for the single view. */
    channel?: number | null;
  }

  const { doc, view, width, scaleWidth, total, playhead, selection, tool, brushSize, showSpectrum, showPitch, onSeek, onSelectTime, run, tip, onTimeWheel = () => {}, onColors = () => {}, channel = null }: Props = $props();
  /** The playhead's x in pixels, or null when out of view. */
  const phX = $derived.by(() => {
    const x = Math.round(xOf(playhead, view));
    return x >= 0 && x <= width ? x : null;
  });

  let sv = $state<SpectrumViewState>({ ...FULL_VIEW, notes: false, fft: 0, stacked: false });
  $effect(() => spectrumView.subscribe((v) => (sv = v)));
  const setSv = (patch: Partial<SpectrumViewState>) => spectrumView.update((v) => ({ ...v, ...patch }));

  let height = $state(200);
  let canvas = $state<HTMLCanvasElement | null>(null);
  let image = $state<{ data: Uint8Array; columns: number; rows: number; start: number; end: number } | null>(null);
  let pitch = $state<{ hz: number[]; start: number; end: number } | null>(null);
  let note = $state<string | null>(null);
  /** The whole selection, and the channel it was drawn on. A stacked view shows it only when it is its own. */
  let allShapes = $state<readonly SpectralShape[] | null>(null);
  let owner = $state<number | null>(null);
  $effect(() =>
    spectralSelection.subscribe((r) => {
      allShapes = r;
    }),
  );
  $effect(() =>
    spectralChannel.subscribe((c) => {
      owner = c;
    }),
  );
  const shapes = $derived<readonly SpectralShape[] | null>(paneShows(channel, owner) ? allShapes : null);
  /** Sets the selection from this view, remembering which channel it belongs to. */
  function put(next: readonly SpectralShape[] | null) {
    spectralChannel.set(next === null ? null : channel);
    spectralSelection.set(next);
  }
  /** Where Play Selected Area is now, in samples. Null when it is not playing. */
  let audition = $state<number | null>(null);
  $effect(() =>
    spectralAudition.subscribe((a) => {
      audition = a;
    }),
  );
  /** The shape being drawn now, before it joins the selection. */
  let drawing = $state<SpectralShape | null>(null);
  let hover = $state<{ x: number; y: number } | null>(null);

  /** The one committed box, when the selection is exactly one box: the one that can be adjusted and typed in. */
  const oneBox = $derived<BoxShape | null>(shapes && shapes.length === 1 && shapes[0]!.kind === "box" ? (shapes[0] as BoxShape) : null);
  const boxPixels = (b: BoxShape) => ({ left: xOf(b.start, view), right: xOf(b.end, view), top: yOfFrac(b.top), bottom: yOfFrac(b.bottom) });
  /** What the pointer is on of the adjustable box, for the cursor and for taking hold. */
  const overBox = $derived<BoxHit | null>(tool === "box" && oneBox && hover && hover.x <= width ? hitBox(boxPixels(oneBox), hover.x, hover.y) : null);

  const rate = $derived(doc.sample_rate);
  const nyquist = $derived(rate / 2);
  const values = $derived(oneBox ? boxValues(oneBox, rate, nyquist) : null);
  /** A number typed in one of the box fields. Anything that is not a number leaves the box as it was. */
  function typed(field: "start" | "end" | "low" | "high", e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    if (!values) return;
    const n = Number(input.value.replace(",", ".").trim());
    const next = boxFromValues({ ...values, [field]: n }, rate, total, nyquist);
    if (next) put([next]);
    else input.value = String(field === "start" || field === "end" ? values[field].toFixed(3) : +values[field].toFixed(1));
  }
  const range = $derived({
    start: Math.max(0, Math.round(view.scroll)),
    end: Math.min(total, Math.round(view.scroll + width * view.spp)),
  });

  // Which channels are on: the spectrum shows only those, so a left or right fix can be seen where it is.
  let channels = $state<boolean[]>([true, true]);
  $effect(() =>
    waveChannels.subscribe((c) => {
      channels = c;
    }),
  );

  // The whole file's Spectrum, worked out in the background a chunk at a time, nearest the view first, and kept
  // under a memory budget (see spectrum-overview.ts). It is what shows the moment the view opens or scrolls; the
  // strip below adds the fine detail. A rebuild after an edit waits for a quiet moment.
  let ovCur: Overview | null = null;
  let ovWanted = "";
  let ovTick = $state(0);
  let lastMove = 0;
  let docRev = 0;
  let lastDoc: SessionDoc | null = null;
  let lastFile = "";
  $effect(() => {
    void view.scroll;
    void view.spp;
    lastMove = performance.now();
  });
  const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
  async function buildOverview(ov: Overview, edges: number[], on: boolean[]) {
    ov.building = true;
    try {
      for (;;) {
        if (ovWanted !== ov.key) break;
        const headSamples = HEAD_SECONDS * rate;
        const order = buildOrder(ov, (range.start + range.end) / 2, headSamples);
        const i = order[0];
        if (i === undefined) break;
        // Give the view the processor while it scrolls or fetches its own strip. The opening stretch does not
        // wait: it is made ready first so scrubbing the start of a file never has to draw anything.
        const inHead = i * ov.plan.chunkSamples < headSamples;
        // (It still waits for the view's own fetch to finish, so the two never compete for the processor.)
        while (ovWanted === ov.key && (busy.size > 0 || (!inHead && performance.now() - lastMove < 250))) await sleep(80);
        if (ovWanted !== ov.key) break;
        const start = i * ov.plan.chunkSamples;
        const end = Math.min(ov.total, start + ov.plan.chunkSamples);
        const columns = Math.max(1, Math.ceil((end - start) / ov.plan.spc));
        const data = await waveSpectrogram(start, end, columns, OVERVIEW_ROWS, edges, 0, on);
        ov.chunks[i] = { start, end, columns, rows: OVERVIEW_ROWS, data };
        ov.version += 1;
        if (ovCur === ov) ovTick += 1;
        await sleep(0);
      }
    } catch {
      // The file closed or the work failed: what is built stays, and the next change tries again.
    } finally {
      ov.building = false;
    }
  }
  $effect(() => {
    const on = channel !== null ? paneChannels(channel, channels.length) : [...channels];
    const edges = rowEdges(OVERVIEW_ROWS, sv, nyquist);
    const file = `${doc.media[0]?.path ?? "wave"}|${channel ?? "m"}`;
    // A new session object for a change of view is not new audio (see sameAudio).
    if (!sameAudio(doc, lastDoc)) {
      lastDoc = doc;
      docRev += 1;
    }
    const t = total;
    if (t <= 0) return;
    const key = [file, docRev, rate, t, on.join(","), sv.log, sv.lo, sv.hi ?? "n"].join("|");
    ovWanted = key;
    // Already the overview in use (a scroll or zoom runs this effect too): nothing to start or wait for.
    if (ovCur?.key === key) return;
    // A new file starts at once; a change to the same file waits for a quiet moment.
    const wait = file === lastFile && ovCur ? 1200 : 0;
    lastFile = file;
    const timer = setTimeout(() => {
      if (ovWanted !== key) return;
      let ov = overviews.get(key, Date.now());
      if (!ov) {
        const plan = planOverview(t, OVERVIEW_BUDGET);
        ov = { file, key, plan, total: t, rows: OVERVIEW_ROWS, chunks: Array.from({ length: plan.chunkCount }, () => null), version: 0, lastUsed: Date.now(), building: false };
        overviews.put(ov, Date.now());
      }
      ovCur = ov;
      ovTick += 1;
      startSweeping(() => ovWanted);
      if (!ov.building) void buildOverview(ov, edges, on);
    }, wait);
    return () => clearTimeout(timer);
  });

  // Fetch the spectrogram for what is in view. The strip fetched runs half a view past each side, so
  // paging during playback and dragging the slider stay on drawn pixels. A new fetch starts only when the
  // view nears the strip's edge or the zoom, size or settings change, and only one runs at a time: when it
  // lands, the view is checked again. (A wait that restarted on every scroll step never ran while the
  // view scrolled smoothly.)
  let strip = "";
  const busy = new Set<number>();
  let lastK = 0;
  let lastDir = 1;
  let latestKey = "";
  let fetched = $state(0);
  type Strip = { data: Uint8Array; columns: number; rows: number; start: number; end: number };
  const strips = new Map<number, Strip>();
  const MAX_STRIPS = 14;
  let stripDoc: SessionDoc | null = null;
  let stripSet = "";
  let curK = 0;
  $effect(() => {
    void fetched;
    void ovTick;
    const { start, end } = range;
    const span = end - start;
    const rows = Math.max(16, Math.min(512, Math.round(height)));
    const edges = rowEdges(rows, sv, nyquist);
    const fft = sv.fft;
    const on = channel !== null ? paneChannels(channel, channels.length) : [...channels];
    const key = [view.spp, width, rows, fft, on.join(","), sv.log, sv.lo, sv.hi ?? "n"].join("|");
    void doc;
    latestKey = key;
    if (end <= start || width <= 0) {
      image = null;
      strip = "";
      return;
    }
    // Wide zoom with the overview in place: it is all the picture needs, so nothing is fetched or kept.
    const ovr = ovCur;
    if (ovr && ovr.key === ovWanted && view.spp >= ovr.plan.spc && covers(ovr, start, end)) {
      image = null;
      strip = "";
      note = null;
      return;
    }
    // The strips sit on a grid one view wide, three wide each, so the ones beside the view can be made
    // ready before they are needed: playing on or dragging the slider only swaps in a strip that is
    // already drawn.
    const G = Math.max(1, Math.round(width * view.spp));
    const k = Math.floor(start / G);
    curK = k;
    if (!sameAudio(doc, stripDoc) || key !== stripSet) {
      stripDoc = doc;
      stripSet = key;
      strips.clear();
    }
    const have = strips.get(k);
    if (have) {
      if (untrack(() => image) !== have) image = have;
      strip = key;
      note = null;
    }
    // Which way the view is moving, so the strips ahead are made first (while playing, the ones behind are of no use).
    const moved = Math.sign(k - lastK);
    lastK = k;
    if (moved !== 0) lastDir = moved;
    const dir = lastDir;
    const need = !have && !busy.has(k);
    // The strip the view is on is never held up behind a strip made in advance: up to two are made at once.
    const order = need ? [k] : [];
    if (busy.size + order.length < 2) {
      for (const jj of [k + dir, k + 2 * dir, k + 3 * dir, k - dir, k + 4 * dir, k - 2 * dir]) {
        if (jj >= 0 && jj * G < total && !strips.has(jj) && !busy.has(jj) && jj !== k) {
          order.push(jj);
          break;
        }
      }
    }
    for (const j of order) {
      const from = Math.max(0, (j - 1) * G);
      const to = Math.min(total, (j + 2) * G);
      const columns = Math.max(1, Math.min(2048, Math.round((width * (to - from)) / G)));
      busy.add(j);
      waveSpectrogram(from, to, columns, rows, edges, fft, on)
        .then((data) => {
          // Settings changed while it ran: the result is for something else. Anything else is kept.
          if (latestKey === key) {
            strips.set(j, { data, columns, rows, start: from, end: to });
            // Keep the strips nearest the view; the rest go.
            while (strips.size > MAX_STRIPS) {
              let far = -1;
              let farD = -1;
              for (const id of strips.keys()) {
                const d = Math.abs(id - untrack(() => curK));
                if (d > farD) {
                  far = id;
                  farD = d;
                }
              }
              strips.delete(far);
            }
          }
        })
        .catch((e) => {
          if (latestKey === key && j === k) {
            image = null;
            strip = "";
            note = String(e);
          }
        })
        .finally(() => {
          busy.delete(j);
          fetched += 1;
        });
    }
  });

  // The pitch line, when shown.
  let pseq = 0;
  $effect(() => {
    const { start, end } = range;
    const on = showPitch;
    void doc;
    const my = ++pseq;
    if (!on || end <= start || width <= 0) {
      pitch = null;
      return;
    }
    const columns = Math.max(1, Math.min(1024, Math.round(width / 2)));
    const t = setTimeout(() => {
      wavePitch(start, end, columns)
        .then((hz) => {
          if (my === pseq) pitch = { hz, start, end };
        })
        .catch(() => {
          if (my === pseq) pitch = null;
        });
    }, 120);
    return () => clearTimeout(t);
  });

  // Places on screen for frequencies, through the view's scale. Selection
  // shapes keep the edits' own log axis (`frac` below), so they stay on the
  // same sounds whatever the view shows.
  const yOf = (hz: number) => (1 - viewFrac(hz, sv, nyquist)) * height;
  const yOfFrac = (f: number) => yOf(freqAt(f, nyquist));
  const fracAtY = (y: number) => fracOf(viewFreq(1 - y / height, sv, nyquist), nyquist);

  function css(name: string): string {
    return themeVar(name) || "#888";
  }

  /** The scale's marks: frequencies in Hz, or note names at their pitches. */
  function scaleMarks(h: number): [number, string][] {
    if (!sv.notes) return freqTicks(sv, nyquist, h).map((f) => [f, label(f)]);
    const [lo, hi] = viewRange(sv, nyquist);
    const out: [number, string][] = [];
    let lastY = Infinity;
    // Every C, or every note when zoomed in far enough to read them.
    const every = yOf(493.88) - yOf(523.25) >= 14 ? 1 : 12;
    for (let p = 0; p <= 135; p++) {
      const f = 440 * Math.pow(2, (p - 69) / 12);
      if (f <= lo || f >= hi) continue;
      const y = yOf(f);
      if (lastY - y < 14) continue;
      if (every === 12 && p % 12 !== 0) continue;
      out.push([f, noteName(p)]);
      lastY = y;
    }
    return out;
  }

  /** The wheel: over the scale it zooms the frequencies around the pointer; over the spectrum, time. */
  function onWheel(e: WheelEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const x = e.clientX - box.left;
    if (x <= width) {
      onTimeWheel(e);
      return;
    }
    e.preventDefault();
    const hz = viewFreq(1 - (e.clientY - box.top) / height, sv, nyquist);
    setSv(zoomFreq(sv, hz, e.deltaY > 0 ? 1.25 : 0.8, nyquist));
  }

  let menu = $state<{ x: number; y: number; items: ContextItem[] } | null>(null);
  const zoomed = $derived(sv.hi !== null || sv.lo > (sv.log >= 0.5 ? 30 : 0) + 1);
  /** Right-click: frequency zoom, labels, scale, resolution and colors. */
  function onMenu(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const hz = viewFreq(1 - (e.clientY - box.top) / height, sv, nyquist);
    // 0 is automatic: the frame length follows the zoom. Stepping from it starts at the middle choice.
    const auto = sv.fft === 0;
    const fi = FFT_SIZES.indexOf((auto ? 2048 : sv.fft) as (typeof FFT_SIZES)[number]);
    const logSteps = [0, 0.25, 0.5, 0.75, 1];
    const li = logSteps.findIndex((k) => Math.abs(k - sv.log) < 0.01);
    const at = (k: number) => {
      // A new scale keeps the range in view, fit to that scale's floor.
      const next = { ...sv, log: k };
      setSv(k >= 0.5 && sv.lo < 30 && sv.hi === null ? { ...next, lo: 30 } : k < 0.5 && sv.lo === 30 && sv.hi === null ? { ...next, lo: 0 } : next);
    };
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { kind: "item", label: "Play Selected Area", disabled: !shapes || shapes.length === 0, reason: "Draw a selection with Box, Lasso or Brush first.", run: () => run("fx.spectrum.play") },
        { kind: "item", label: "Preview Voice Chain on Selected Area", disabled: !shapes || shapes.length === 0, reason: "Draw a selection with Box, Lasso or Brush first.", run: () => run("fx.spectrum.preview-context") },
        { kind: "item", label: "Apply Voice Chain to Selected Area", disabled: !shapes || shapes.length === 0, reason: "Draw a selection with Box, Lasso or Brush first.", run: () => run("fx.spectrum.apply-chain") },
        { kind: "item", label: "Stack Left and Right Views", checked: sv.stacked, run: () => run("view.spectrum-stacked") },
        { kind: "sep" },
        { kind: "item", label: "Zoom In (Frequency)", run: () => setSv(zoomFreq(sv, hz, 0.5, nyquist)) },
        { kind: "item", label: "Zoom Out (Frequency)", disabled: !zoomed, reason: "Showing every frequency already.", run: () => setSv(zoomFreq(sv, hz, 2, nyquist)) },
        { kind: "item", label: "Zoom Reset (Frequency)", disabled: !zoomed, reason: "Showing every frequency already.", run: () => setSv({ lo: sv.log >= 0.5 ? 30 : 0, hi: null }) },
        { kind: "sep" },
        { kind: "item", label: "Hertz", checked: !sv.notes, run: () => setSv({ notes: false }) },
        { kind: "item", label: "Notes", checked: sv.notes, run: () => setSv({ notes: true }) },
        { kind: "sep" },
        { kind: "item", label: "More Logarithmic", disabled: li === logSteps.length - 1, reason: "Fully logarithmic already.", run: () => at(logSteps[Math.min(logSteps.length - 1, (li < 0 ? 2 : li) + 1)]!) },
        { kind: "item", label: "More Linear", disabled: li === 0, reason: "Fully linear already.", run: () => at(logSteps[Math.max(0, (li < 0 ? 2 : li) - 1)]!) },
        { kind: "item", label: "Full Logarithmic", checked: sv.log === 1, run: () => at(1) },
        { kind: "item", label: "Full Linear", checked: sv.log === 0, run: () => at(0) },
        { kind: "sep" },
        { kind: "item", label: "Automatic Resolution (sharp in time when zoomed in)", checked: auto, run: () => setSv({ fft: 0 }) },
        { kind: "item", label: `Increase Spectral Resolution (${FFT_SIZES[Math.min(FFT_SIZES.length - 1, fi + 1)]})`, disabled: fi === FFT_SIZES.length - 1, reason: "At the finest resolution.", run: () => setSv({ fft: FFT_SIZES[Math.min(FFT_SIZES.length - 1, fi + 1)]! }) },
        { kind: "item", label: `Decrease Spectral Resolution (${FFT_SIZES[Math.max(0, fi - 1)]})`, disabled: fi === 0, reason: "At the coarsest resolution.", run: () => setSv({ fft: FFT_SIZES[Math.max(0, fi - 1)]! }) },
        { kind: "sep" },
        { kind: "item", label: "Spectrogram Colors...", run: () => onColors(e.clientX, e.clientY) },
      ],
    };
  }

  function label(hz: number): string {
    return hz >= 1000 ? `${+(hz / 1000).toFixed(2)}k` : `${+hz.toFixed(hz < 100 ? 1 : 0)}`;
  }

  function drawShape(g: CanvasRenderingContext2D, s: SpectralShape, live: boolean) {
    g.save();
    g.fillStyle = live ? "rgba(255, 255, 255, 0.16)" : "rgba(255, 255, 255, 0.12)";
    g.strokeStyle = "#ffffff";
    g.lineWidth = 1;
    g.setLineDash([4, 3]);
    if (s.kind === "box") {
      const a = xOf(s.start, view);
      const b = xOf(s.end, view);
      const top = yOfFrac(s.top);
      const bottom = yOfFrac(s.bottom);
      g.fillRect(a, top, b - a, bottom - top);
      // Keep the outline inside the picture, so a box on the bottom or right edge keeps its border.
      const x0 = Math.min(width - 0.5, Math.max(0.5, Math.round(a) + 0.5));
      const y0 = Math.min(height - 0.5, Math.max(0.5, Math.round(top) + 0.5));
      const x1 = Math.min(width - 0.5, Math.max(0.5, Math.round(b) + 0.5));
      const y1 = Math.min(height - 0.5, Math.max(0.5, Math.round(bottom) + 0.5));
      g.strokeRect(x0, y0, x1 - x0, y1 - y0);
    } else if (s.kind === "lasso") {
      if (s.points.length > 1) {
        g.beginPath();
        s.points.forEach(([t, f], i) => (i === 0 ? g.moveTo(xOf(t, view), yOfFrac(f)) : g.lineTo(xOf(t, view), yOfFrac(f))));
        if (!live) g.closePath();
        if (!live) g.fill();
        g.stroke();
      }
    } else {
      // Brush strokes: a thick round line, scaled so it matches the brush shape.
      const rx = Math.max(0.5, s.rx / view.spp);
      const ry = Math.max(0.5, s.ry * height);
      g.setLineDash([]);
      g.strokeStyle = "rgba(255, 255, 255, 0.28)";
      g.lineCap = "round";
      g.lineJoin = "round";
      g.lineWidth = rx * 2;
      g.scale(1, ry / rx);
      g.beginPath();
      s.points.forEach(([t, f], i) => {
        const x = xOf(t, view);
        const y = (yOfFrac(f) * rx) / ry;
        if (i === 0) g.moveTo(x, y);
        else g.lineTo(x, y);
      });
      if (s.points.length === 1) g.lineTo(xOf(s.points[0]![0], view) + 0.01, (yOfFrac(s.points[0]![1]) * rx) / ry);
      g.stroke();
    }
    g.restore();
  }

  let themeKey = $state(0);
  $effect(() => themeTick.subscribe((n) => (themeKey = n)));

  let lut32 = new Uint32Array(256);
  let lut32Of: unknown = null;
  /** Colors a picture of 0 to 255 values through the palette, into `into` (made when there is none). */
  function colorize(data: Uint8Array, columns: number, rows: number, into: HTMLCanvasElement | null): HTMLCanvasElement {
    const t0 = performance.now();
    const off = new ImageData(columns, rows);
    // One 32-bit write per pixel through a table made once per palette (little-endian RGBA: alpha 255 in the top byte).
    if (lut32Of !== lut) {
      lut32 = new Uint32Array(256);
      for (let v = 0; v < 256; v++) lut32[v] = ((255 << 24) | (lut[v * 3 + 2]! << 16) | (lut[v * 3 + 1]! << 8) | lut[v * 3]!) >>> 0;
      lut32Of = lut;
    }
    const px = new Uint32Array(off.data.buffer);
    const n = Math.min(data.length, px.length);
    for (let i = 0; i < n; i++) px[i] = lut32[data[i]!]!;
    const pic = into ?? document.createElement("canvas");
    pic.width = columns;
    pic.height = rows;
    pic.getContext("2d")?.putImageData(off, 0, 0);
    recordDraw("spectrogram colors", performance.now() - t0);
    return pic;
  }
  /** Colored pictures of the few overview chunks near the view, kept so scrolling does not color them again. */
  const pictures = new Map<Chunk, HTMLCanvasElement>();
  let picLut: unknown = null;
  function overviewPicture(ch: Chunk): HTMLCanvasElement {
    let pic = pictures.get(ch);
    if (pic) {
      pictures.delete(ch);
    } else {
      pic = colorize(ch.data, ch.columns, ch.rows, null);
      if (pictures.size >= 16) {
        const oldest = pictures.keys().next().value;
        if (oldest) pictures.delete(oldest);
      }
    }
    pictures.set(ch, pic);
    return pic;
  }
  $effect(() => () => pictures.clear());

  /** The off-screen canvas the view is drawn on, and the colored picture of the current image. */
  let backBuffer: HTMLCanvasElement | null = null;
  let picture: HTMLCanvasElement | null = null;
  let pictureOf: unknown = null;
  let pictureLut: unknown = null;

  $effect(() => {
    void themeKey;
    const c = canvas;
    if (!c) return;
    const w = width + scaleWidth;
    const h = height;
    // Drawn off screen and shown in one step, and the canvas is never resized while the view scrolls.
    const back = (backBuffer ??= document.createElement("canvas"));
    const g = prepareCanvas(back, Math.max(1, w), Math.max(1, h), false);
    if (!g) return;
    const t0 = performance.now();
    g.fillStyle = "#08080d";
    g.fillRect(0, 0, w, h);

    // The whole-file overview, under the strip: what is on screen the moment the view opens or scrolls.
    void ovTick;
    const ovr = ovCur;
    if (ovr) {
      overviews.get(ovr.key, Date.now());
      if (picLut !== lut) {
        pictures.clear();
        picLut = lut;
      }
      g.save();
      g.beginPath();
      g.rect(0, 0, width, h);
      g.clip();
      g.globalAlpha = showSpectrum ? 1 : 0.35;
      g.imageSmoothingEnabled = true;
      for (const i of chunksFor(ovr.plan, ovr.total, view.scroll, view.scroll + width * view.spp)) {
        const ch = ovr.chunks[i];
        if (!ch) continue;
        const pic = overviewPicture(ch);
        const x0 = xOf(ch.start, view);
        const x1 = xOf(ch.end, view);
        if (pic.width > 0 && pic.height > 0) g.drawImage(pic, x0, 0, x1 - x0 + 0.5, h);
      }
      g.restore();
    }

    // The image, placed by sample so it lines up while a new one loads. Its colored picture is made once
    // per image, so scrolling and zooming only place it.
    if (image) {
      if (pictureOf !== image || pictureLut !== lut) {
        picture = colorize(image.data, image.columns, image.rows, picture);
        pictureOf = image;
        pictureLut = lut;
      }
      const x0 = xOf(image.start, view);
      const x1 = xOf(image.end, view);
      g.save();
      g.beginPath();
      g.rect(0, 0, width, h);
      g.clip();
      // With only the pitch line on, the spectrum stays as a dim backdrop.
      g.globalAlpha = showSpectrum ? 1 : 0.35;
      g.imageSmoothingEnabled = true;
      if (picture && picture.width > 0 && picture.height > 0) g.drawImage(picture, x0, 0, x1 - x0, h);
      g.restore();
    }

    // Pitch line.
    if (showPitch && pitch && pitch.hz.length) {
      const n = pitch.hz.length;
      const step = (pitch.end - pitch.start) / n;
      g.save();
      g.strokeStyle = "#a6ff4d";
      g.lineWidth = 2;
      g.lineJoin = "round";
      g.beginPath();
      let last = 0;
      for (let i = 0; i < n; i++) {
        const hz = pitch.hz[i]!;
        if (hz <= 0) {
          last = 0;
          continue;
        }
        const x = xOf(pitch.start + (i + 0.5) * step, view);
        const y = yOf(hz);
        // Break the line at big jumps: those are octave slips, not glides.
        if (last > 0 && Math.abs(Math.log2(hz / last)) < 0.35) g.lineTo(x, y);
        else g.moveTo(x, y);
        last = hz;
      }
      g.stroke();
      g.restore();
    }

    // Time selection, faint, so it matches the waveform above.
    if (selection) {
      const a = Math.max(0, xOf(selection.start, view));
      const b = Math.min(width, xOf(selection.end, view));
      if (b > a) {
        g.fillStyle = "rgba(255, 255, 255, 0.08)";
        g.fillRect(a, 0, b - a, h);
      }
    }

    for (const s of shapes ?? []) drawShape(g, s, false);
    if (drawing) drawShape(g, drawing, true);

    // Brush outline under the pointer.
    if (hover && (tool === "brush" || tool === "spot")) {
      g.save();
      g.strokeStyle = tool === "spot" ? "#ffd27a" : "#ffffff";
      g.lineWidth = 1;
      g.beginPath();
      g.arc(hover.x, hover.y, brushSize / 2, 0, Math.PI * 2);
      g.stroke();
      g.restore();
    }

    // The playhead is a moving element (see phX), so playback does not redraw the picture.

    // Where Play Selected Area is now.
    if (audition !== null) {
      const ax = xOf(audition, view);
      if (ax >= 0 && ax <= width) {
        g.fillStyle = css("--playhead");
        g.fillRect(Math.round(ax) - 1, 0, 3, h);
      }
    }

    // Frequency scale.
    g.fillStyle = css("--surface-1");
    g.fillRect(width, 0, scaleWidth, h);
    g.fillStyle = css("--text-faint");
    g.font = `10px ${css("--font-ui")}`;
    g.textBaseline = "middle";
    for (const [hz, text] of scaleMarks(h)) {
      const y = yOf(hz);
      // Keep clear of the "Hz" heading at the top.
      if (y < 17 || y > h - 6) continue;
      g.fillRect(width, Math.round(y), 4, 1);
      g.fillText(text, width + 7, y);
    }
    g.fillText(sv.notes ? "Note" : "Hz", width + 7, 7);
    // Which channel a stacked view shows.
    if (channel !== null) {
      g.font = `bold 11px ${css("--font-ui")}`;
      g.fillStyle = "rgba(255, 255, 255, 0.75)";
      g.fillText(channel === 0 ? "L" : "R", 6, 11);
    }
    presentCanvas(c, back, Math.max(1, w), Math.max(1, h));
    recordDraw("spectrogram", performance.now() - t0);
  });

  const cursor = $derived(tool === "time" ? "text" : (cursorFor(overBox) ?? (tool === "brush" || tool === "spot" ? "none" : "crosshair")));

  function onPointer(e: PointerEvent) {
    if (e.button !== 0) return;
    const el = e.currentTarget as HTMLElement;
    const box = el.getBoundingClientRect();
    const x0 = e.clientX - box.left;
    const v = view;
    const sAt = (cx: number) => Math.max(0, Math.min(total, Math.round(sampleAt(cx - box.left, v))));
    const fAt = (cy: number) => Math.max(0, Math.min(1, fracAtY(cy - box.top)));
    if (x0 > width) {
      // Dragging on the frequency scale selects a band across the time selection, or the whole file.
      if (tool === "time" || tool === "spot") return;
      e.preventDefault();
      const fa = fAt(e.clientY);
      const add = e.shiftKey;
      let moved = false;
      const mv = (ev: PointerEvent) => {
        if (!moved && Math.abs(ev.clientY - e.clientY) < 3) return;
        moved = true;
        drawing = bandBox(fa, fAt(ev.clientY), selection, total);
      };
      const upBand = () => {
        window.removeEventListener("pointermove", mv, true);
        window.removeEventListener("pointerup", upBand, true);
        const shape = drawing;
        drawing = null;
        if (!moved || !shape) return;
        put(add && shapes ? [...shapes, shape] : [shape]);
      };
      window.addEventListener("pointermove", mv, true);
      window.addEventListener("pointerup", upBand, true);
      return;
    }
    e.preventDefault();
    // A drag that starts on the edit box moves or resizes it.
    const grabbed = tool === "box" && oneBox && !e.shiftKey ? hitBox(boxPixels(oneBox), x0, e.clientY - box.top) : null;
    if (grabbed && oneBox) {
      const base = oneBox;
      const sa = sampleAt(x0, v);
      const fa0 = fracAtY(e.clientY - box.top);
      const mvBox = (ev: PointerEvent) => {
        const ds = sampleAt(ev.clientX - box.left, v) - sa;
        const df = fracAtY(ev.clientY - box.top) - fa0;
        // Moving keeps the box's size as drawn, whatever scale the view shows.
        put([
          grabbed === "move"
            ? moveBox(base, ds, df, -(ev.clientY - e.clientY) / height, total, (f) => viewFrac(freqAt(f, nyquist), sv, nyquist), (vv) => fracOf(viewFreq(vv, sv, nyquist), nyquist))
            : adjustBox(base, grabbed, ds, df, total),
        ]);
      };
      const upBox = () => {
        window.removeEventListener("pointermove", mvBox, true);
        window.removeEventListener("pointerup", upBox, true);
      };
      window.addEventListener("pointermove", mvBox, true);
      window.addEventListener("pointerup", upBox, true);
      return;
    }
    const s0 = sAt(e.clientX);
    const f0 = fAt(e.clientY);
    const add = e.shiftKey;
    let dragged = false;

    if (tool === "brush" || tool === "spot") {
      const r = brushSize / 2;
      drawing = { kind: "brush", points: [[s0, f0]], rx: r * v.spp, ry: r / height };
      dragged = true;
    } else if (tool === "lasso") {
      drawing = { kind: "lasso", points: [[s0, f0]] };
    }

    const move = (ev: PointerEvent) => {
      if (!dragged && Math.abs(ev.clientX - e.clientX) < 3 && Math.abs(ev.clientY - e.clientY) < 3) return;
      dragged = true;
      const s1 = sAt(ev.clientX);
      const f1 = fAt(ev.clientY);
      hover = { x: ev.clientX - box.left, y: ev.clientY - box.top };
      if (tool === "time") {
        onSelectTime({ start: Math.min(s0, s1), end: Math.max(s0, s1) });
      } else if (tool === "box") {
        drawing = { kind: "box", start: Math.min(s0, s1), end: Math.max(s0, s1), bottom: Math.min(f0, f1), top: Math.max(f0, f1) };
      } else if (drawing && drawing.kind !== "box") {
        drawing = { ...drawing, points: [...drawing.points, [s1, f1]] };
      }
    };
    const up = () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      const shape = drawing;
      drawing = null;
      if (!dragged) {
        // A click: clear selections and move the playhead.
        if (!add) put(null);
        if (tool === "time") onSelectTime(null);
        onSeek(s0);
        return;
      }
      if (tool === "time" || !shape) return;
      if (shape.kind === "lasso" && shape.points.length < 3) return;
      if (tool === "spot") {
        // Repair straight away, then forget the stroke.
        put([shape]);
        run("fx.spectrum.repair");
        return;
      }
      put(add && shapes ? [...shapes, shape] : [shape]);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  }

  // The bar of spectral edits sits over the selection.
  const bar = $derived.by(() => {
    if (!shapes || shapes.length === 0 || tool === "spot") return null;
    let left = Infinity;
    let top = Infinity;
    for (const s of shapes) {
      if (s.kind === "box") {
        left = Math.min(left, xOf(s.start, view));
        top = Math.min(top, yOfFrac(s.top));
      } else {
        for (const [t, f] of s.points) {
          left = Math.min(left, xOf(t, view));
          top = Math.min(top, yOfFrac(f) - (s.kind === "brush" ? s.ry * height : 0));
        }
      }
    }
    return { x: Math.max(4, Math.min(width - 390, left)), y: Math.max(4, top - (oneBox ? 58 : 30)) };
  });

  // The palette: the built-in one, or the quiet and loud colors picked in Settings or the right-click menu.
  let lut = $state<Uint8Array>(spectrumLut(SPECTRUM_LOW, SPECTRUM_HIGH));
  $effect(() =>
    settings.subscribe((v) => {
      const c = v.colors;
      // Custom quiet and loud colors win; then the named schemes; otherwise Roseus.
      lut = c.spectrumLow || c.spectrumHigh ? spectrumLut(c.spectrumLow || SPECTRUM_LOW, c.spectrumHigh || SPECTRUM_HIGH) : c.spectrumScheme === "aae" ? SPECTRUM_LUT : c.spectrumScheme === "fire" ? FIRE_LUT : c.spectrumScheme === "classic" ? spectrumLut(SPECTRUM_LOW, SPECTRUM_HIGH) : ROSEUS_LUT;
    }),
  );
</script>

<div class="spectrum" bind:clientHeight={height}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <canvas
    bind:this={canvas}
    style:cursor={cursor}
    onpointerdown={onPointer}
    onpointermove={(e) => {
      const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
      hover = { x: e.clientX - b.left, y: e.clientY - b.top };
    }}
    onpointerleave={() => (hover = null)}
    onwheel={onWheel}
    oncontextmenu={onMenu}
  ></canvas>
  {#if phX !== null}<div class="ph-line" style:transform="translate3d({phX}px, 0, 0)"></div>{/if}
  {#if note}
    <p class="note">{note}</p>
  {/if}
  {#if bar}
    <div class="bar" style:left="{bar.x}px" style:top="{bar.y}px" role="toolbar" aria-label="Spectral edit">
      {#if oneBox && values}
        <div class="fields" title={rangeText(values)}>
          <label>From <input type="text" inputmode="decimal" aria-label="Start time in seconds" value={values.start.toFixed(3)} onchange={(e) => typed("start", e)} /> s</label>
          <label>to <input type="text" inputmode="decimal" aria-label="End time in seconds" value={values.end.toFixed(3)} onchange={(e) => typed("end", e)} /> s</label>
          <label>Low <input type="text" inputmode="decimal" aria-label="Low frequency in hertz" value={+values.low.toFixed(1)} onchange={(e) => typed("low", e)} /> Hz</label>
          <label>High <input type="text" inputmode="decimal" aria-label="High frequency in hertz" value={+values.high.toFixed(1)} onchange={(e) => typed("high", e)} /> Hz</label>
        </div>
      {/if}
      <div class="row">
      <button type="button" title={tip("Hear only the selected area. The file is not changed.", "fx.spectrum.play")} onclick={() => run("fx.spectrum.play")}>Play</button>
      <button type="button" title={tip("Reduce the selected area by 12 dB", "fx.spectrum.reduce-12")} onclick={() => run("fx.spectrum.reduce-12")}>-12 dB</button>
      <button type="button" title={tip("Reduce the selected area by 24 dB", "fx.spectrum.reduce-24")} onclick={() => run("fx.spectrum.reduce-24")}>-24 dB</button>
      <button type="button" title={tip("Remove the selected area", "fx.spectrum.remove")} onclick={() => run("fx.spectrum.remove")}>Remove</button>
      <button type="button" title={tip("Fill the selected area from the audio around it", "fx.spectrum.repair")} onclick={() => run("fx.spectrum.repair")}>Repair</button>
      <label class="strength" title="How far Repair moves the selected area toward the fill: 100% fills it completely, less keeps some of the original. Applies to the next Repair.">
        <input type="range" min="5" max="100" step="5" value={$editor.repairStrength} aria-label="Repair strength" oninput={(e) => editor.setRepairStrength(Number(e.currentTarget.value))} />
        <span>{$editor.repairStrength}%</span>
      </label>
      <button type="button" class="x" title="Clear the spectral selection" aria-label="Clear" onclick={() => put(null)}>&times;</button>
      </div>
    </div>
  {/if}
</div>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menu.items} onClose={() => (menu = null)} />
{/if}

<style>
  .spectrum {
    position: relative;
    min-height: 0;
    overflow: hidden;
    border-top: 3px solid var(--track-gap);
  }

  canvas {
    display: block;
  }

  /* The playhead, slid with a transform while playing. */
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

  .note {
    position: absolute;
    top: 50%;
    left: 50%;
    margin: 0;
    color: var(--text-dim);
    transform: translate(-50%, -50%);
    pointer-events: none;
  }

  .bar {
    position: absolute;
    display: flex;
    flex-direction: column;
    gap: 3px;
    align-items: stretch;
    padding: 2px 4px;
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    background: color-mix(in srgb, var(--surface-2) 92%, transparent);
    font-size: var(--font-size-small);
  }

  .bar .row {
    display: flex;
    gap: 4px;
    align-items: center;
  }

  .strength {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: 4px;
    color: var(--text-dim);
    font-size: 11px;
  }
  .strength input {
    width: 70px;
  }
  .fields {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--text-dim);
  }

  .fields input {
    width: 58px;
    height: 18px;
    padding: 0 3px;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: var(--surface-3);
    color: var(--text);
    font: inherit;
    text-align: right;
  }

  .fields input:focus {
    border-color: var(--accent);
    outline: none;
  }

  .bar button {
    height: 20px;
    padding: 0 6px;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: var(--surface-3);
    color: var(--text);
    font: inherit;
  }

  .bar button:hover {
    border-color: var(--accent);
  }

  .bar .x {
    padding: 0 5px;
    color: var(--text-dim);
  }
</style>
