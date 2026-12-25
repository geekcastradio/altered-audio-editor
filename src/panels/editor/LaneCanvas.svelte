<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  One track lane: clips with their waveforms, drawn on a canvas sized to
  the visible width. Redraws when the view, the track, or peaks change.
-->
<script lang="ts">
  import { mediaKey } from "../../app/media-source";
  import { deviceColumn, prepareCanvas, presentCanvas } from "./canvas-size";
  import { drawGainHandle, gainBox } from "./clip-gain";
  import type { LayerRows } from "./clip-layers";
  import { overlapSpans } from "./clip-overlap";
  import type { PeakEntry, PeakStore } from "../../stores/peaks";
  import { clipLength, stretchOf, type ClipDoc, type FadeDoc, type MediaRefDoc, type TrackDoc } from "../../stores/session";
  import type { LiveWave } from "../../stores/record";
  import { channelLabels } from "../properties/channel-mix";
  import { recordDraw } from "../../app/perf-log";
  import { defaultTrackColor, trackHeight, peakRange, pickLevel, xOf, type Viewport, TRACK_GAP } from "./timeline";
  import { chipBox, chipLabel, fxLaneOf, pointsOf, rangeOf, restValue, valueToY, type EnvKind, type FxLane } from "./envelope";
  import { holds, stepPoints } from "./chain-lanes";
  import { exactSamples, SAMPLE_VIEW } from "../../stores/exact-samples";
  import { themeTick } from "../../app/theme";

  interface Props {
    track: TrackDoc;
    media: ReadonlyMap<string, MediaRefDoc>;
    sessionRate: number;
    view: Viewport;
    width: number;
    selectedClips: ReadonlySet<string>;
    trackSelected: boolean;
    /** Row number, for alternating lane shades. */
    index?: number;
    /** Waveform display scale. */
    ampZoom?: number;
    /** A take being recorded on this track: where it starts, the input rate, and min/max blocks. */
    liveTake?: { at: number; rate: number; wave: LiveWave; tick: number } | null;
    peaks: PeakStore;
    /** Changes whenever any peak data changes. */
    peakTick: number;
    /** Draw clip volume envelopes. */
    showVolume?: boolean;
    /** Draw clip pan envelopes. */
    showPan?: boolean;
    /** Effect-setting envelopes, and which setting each clip shows. */
    showFx?: boolean;
    fxLanes?: Record<string, FxLane>;
    /** Draw stretch handles in each clip's top corners. */
    stretchHandles?: boolean;
    /** Not heard (the track is muted, or others are soloed): every clip greyed out. */
    silent?: boolean;
    /** Envelope points picked with Shift or Ctrl, drawn with a bright rim. */
    envSelected?: { clip: string; env: EnvKind; idx: number[] } | null;
  /** Unfold Layers: the band each clip is drawn in, or null to draw clips over the whole lane. */
  layers?: LayerRows | null;
  }

  const { track, media, sessionRate, view: viewIn, width, selectedClips, trackSelected, index = 0, ampZoom = 1, liveTake = null, peaks, peakTick, showVolume = false, showPan = false, showFx = false, fxLanes = {}, stretchHandles = false, silent = false, envSelected = null, layers = null }: Props = $props();
  // The lane is drawn with the scroll rounded to a whole pixel column, so each column always holds the same
  // stretch of audio (no shimmer as the view moves) and a sub-pixel scroll does not draw the lane again.
  const snapScroll = $derived(Math.round(viewIn.scroll / viewIn.spp) * viewIn.spp);
  const view = $derived.by<Viewport>(() => ({ spp: viewIn.spp, scroll: snapScroll }));

  let canvas = $state<HTMLCanvasElement | null>(null);
  let themeKey = $state(0);
  $effect(() => themeTick.subscribe((n) => (themeKey = n)));

  function css(name: string): string {
    return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || "#888";
  }

  /** Fade gain for t from 0 to 1. Matches the playback engine. */
  function fadeGain(shape: FadeDoc["shape"], t: number, bend = 0): number {
    const b = Math.max(-1, Math.min(1, bend || 0));
    const u = Math.pow(Math.min(1, Math.max(0, t)), b === 0 ? 1 : Math.pow(4, -b));
    if (shape === "logarithmic") return 1 - (1 - u) * (1 - u);
    if (shape === "cosine") return 0.5 - 0.5 * Math.cos(Math.PI * u);
    if (shape === "exponential") return u * u;
    if (shape === "equal_power") return Math.sin((Math.PI / 2) * u);
    return u;
  }

  /** The clip's fade gain `tl` session frames into a clip `len` long, so the drawn waveform follows its fades. */
  function fadeAt(clip: ClipDoc, tl: number, len: number): number {
    let g = 1;
    const fi = clip.fade_in.length;
    const fo = clip.fade_out.length;
    if (fi > 0 && tl < fi) g *= fadeGain(clip.fade_in.shape, Math.max(0, tl) / fi, clip.fade_in.curve);
    if (fo > 0 && tl > len - fo) g *= fadeGain(clip.fade_out.shape, Math.max(0, len - tl) / fo, clip.fade_out.curve);
    return g;
  }

  /** Shades the silent side of a fade and draws its curve. */
  function drawFade(g: CanvasRenderingContext2D, fade: FadeDoc, from: number, to: number, top: number, height: number, rising: boolean) {
    if (fade.length <= 0 || to - from < 1) return;
    const bottom = top + height;
    const steps = Math.max(2, Math.ceil(to - from));
    g.beginPath();
    g.moveTo(from, top);
    for (let i = 0; i <= steps; i++) {
      const x = from + ((to - from) * i) / steps;
      const t = i / steps;
      const gain = fadeGain(fade.shape, rising ? t : 1 - t, fade.curve);
      g.lineTo(x, bottom - gain * height);
    }
    g.lineTo(to, top);
    g.closePath();
    g.fillStyle = "rgba(0, 0, 0, 0.2)";
    g.fill();
    g.beginPath();
    for (let i = 0; i <= steps; i++) {
      const x = from + ((to - from) * i) / steps;
      const t = i / steps;
      const y = bottom - fadeGain(fade.shape, rising ? t : 1 - t, fade.curve) * height;
      if (i === 0) g.moveTo(x, y);
      else g.lineTo(x, y);
    }
    g.strokeStyle = "rgba(255, 255, 255, 0.7)";
    g.lineWidth = 1;
    g.stroke();
  }

  /** Mixes a color toward white by `amount` (0 to 1). Unknown formats come back unchanged. */
  function lighten(c: string, amount: number, toward = 255): string {
    const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c.trim());
    let r: number, gr: number, b: number;
    if (m) {
      const h = m[1]!.length === 3 ? m[1]!.replace(/./g, (x) => x + x) : m[1]!;
      [r, gr, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
    } else {
      const n = /^rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/i.exec(c.trim());
      if (!n) return c;
      [r, gr, b] = [Number(n[1]), Number(n[2]), Number(n[3])];
    }
    const mix = (v: number) => Math.round(v + (toward - v) * amount);
    return `rgb(${mix(r)}, ${mix(gr)}, ${mix(b)})`;
  }

  /** Mix a color toward black. The light theme draws waveforms dark on a tinted clip. */
  const darken = (c: string, amount: number) => lighten(c, amount, 0);

  /** Clips in one group share a color of their own, so a group stands out from the single clips. */
  function groupColor(group: string): string {
    let h = 0;
    for (let i = 0; i < group.length; i++) h = (h * 31 + group.charCodeAt(i)) >>> 0;
    const hue = [28, 48, 150, 180, 265, 300, 330, 100][h % 8]!;
    const sat = 0.72;
    const l = 0.55;
    const a = sat * Math.min(l, 1 - l);
    const f = (n: number) => {
      const k = (n + hue / 30) % 12;
      const v = l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
      return Math.round(v * 255).toString(16).padStart(2, "0");
    };
    return `#${f(0)}${f(8)}${f(4)}`;
  }
  function clipColor(clip: ClipDoc): string {
    if (clip.group) return groupColor(clip.group);
    const c = clip.color ?? track.color ?? defaultTrackColor(index);
    return c.startsWith("--") ? css(c) : c;
  }

  // Redraw when exact samples (for close zoom) arrive.
  let exactTick = $state(0);
  $effect(() => exactSamples.subscribe(() => exactTick++));

  // Waveform data for this lane's own files only, so a file that finishes
  // loading redraws the lanes that use it, not every lane in the session.
  const peakKey = $derived.by(() => {
    void peakTick;
    let key = "";
    for (const c of track.clips) {
      const m = media.get(c.media_id);
      const e = m ? peaks.get(mediaKey(m)) : null;
      key += e ? `${e.status}${Math.round(e.progress * 20)}.${e.levels.length}|` : "-|";
    }
    return key;
  });

  /** The off-screen canvas the lane is drawn on before it is shown. */
  let backBuffer: HTMLCanvasElement | null = null;

  $effect(() => {
    void peakKey;
    void themeKey;
    void exactTick;
    void liveTake?.tick;
    const c = canvas;
    if (!c) return;
    const t0 = performance.now();
    const dpr = window.devicePixelRatio || 1;
    const h = trackHeight(track);
    // Drawn off screen and shown in one step; the canvas is not resized while the view scrolls.
    const back = (backBuffer ??= document.createElement("canvas"));
    const g = prepareCanvas(back, Math.max(1, width), Math.max(1, h), false);
    if (!g) return;
    // The bottom TRACK_GAP pixels are the dark break between tracks.
    const laneH = h - TRACK_GAP;
    // The light theme draws clips with a stronger tint, dark waveforms and dark names.
    const light = document.documentElement.dataset.theme === "light";
    g.fillStyle = trackSelected ? css("--lane-selected") : css(index % 2 ? "--lane-b" : "--lane-a");
    g.fillRect(0, 0, width, laneH);

    const titleH = 14;
    // A take being recorded is drawn as a clip of its own, from its live
    // peak data, by the same code as every finished clip.
    const lw = liveTake && liveTake.rate > 0 && liveTake.wave.blocks > 0 ? liveTake : null;
    const fadeNone = { length: 0, shape: "linear", curve: 0 };
    const liveClip: ClipDoc | null = lw
      ? { id: "__live__", name: "Recording", media_id: "__live__", start: lw.at, source_in: 0, source_out: lw.wave.frames, gain_db: 0, muted: false, locked: false, color: null, fade_in: fadeNone, fade_out: fadeNone }
      : null;
    const liveMedia = lw ? ({ id: "__live__", path: "__live__", sample_rate: lw.rate, channels: lw.wave.channels, length: lw.wave.frames } as unknown as MediaRefDoc) : null;
    const liveEntry = lw
      ? ({
          status: "ready",
          progress: 1,
          error: null,
          summary: { sampleRate: lw.rate, channels: lw.wave.channels, levels: [], length: lw.wave.frames },
          levels: [lw.wave.levelFor((view.spp * lw.rate) / sessionRate)],
        } as unknown as PeakEntry)
      : null;
    const overlaps = overlapSpans(track.clips, media, sessionRate);
    for (const clip of liveClip ? [...track.clips, liveClip] : track.clips) {
      // Unfolded: each layer gets a band of the lane, and the clip is drawn as if that band were the lane.
      const band = layers && clip !== liveClip ? (layers.row.get(clip.id) ?? 0) : 0;
      const lh = layers && clip !== liveClip ? laneH / layers.rows : laneH;
      g.setTransform(dpr, 0, 0, dpr, 0, dpr * band * lh);
      const m = clip === liveClip ? liveMedia! : media.get(clip.media_id);
      const len = clipLength(clip, m, sessionRate);
      const x0 = xOf(clip.start, view);
      const x1 = xOf(clip.start + len, view);
      if (x1 < 0 || x0 > width) continue;
      const left = Math.max(0, x0);
      const right = Math.min(width, x1);
      const selected = selectedClips.has(clip.id);
      const color = clipColor(clip);

      // Body and title bar.
      g.globalAlpha = clip.muted || clip.take?.active === false ? 0.35 : 1;
      g.fillStyle = color;
      g.globalAlpha *= light ? 0.42 : 0.2;
      g.fillRect(left, 1, right - left, lh - 2);
      // No solid title bar (as in Audition): the name floats over the clip, in light text.
      g.globalAlpha = clip.muted || clip.take?.active === false ? 0.35 : 1;
      g.fillStyle = light ? "#15151a" : "#eef0f4";
      g.font = `11px ${css("--font-ui")}`;
      g.textBaseline = "middle";
      g.save();
      g.beginPath();
      g.rect(left, 1, right - left, titleH + 3);
      g.clip();
      const st = stretchOf(clip);
      // A stretched clip says so in its title, with the pitch mode.
      const semis = clip.looped || !clip.stretch?.keep_pitch ? 0 : (clip.stretch.pitch ?? 0);
      const pitchText = semis ? `  ${semis > 0 ? "+" : ""}${Math.round(semis * 100) / 100} st` : "";
      const label = st === 1 && !semis ? clip.name : `${clip.name}  ${st === 1 ? "" : `${Math.round(st * 1000) / 10}%`}${clip.stretch?.keep_pitch === false ? " tape" : ""}${pitchText}`;
      // Clear of the stretch handle in the corner, when shown.
      // The name sits a little lower and further in, so the selected clip's thick outline never covers it.
      const indent = stretchHandles && !clip.looped && !clip.locked && x1 - x0 > 26 ? 17 : 7;
      g.fillText(label, Math.max(x0, 0) + indent, 1 + titleH / 2 + 2);
      g.restore();

      // Waveform.
      const body = { top: 1 + titleH, height: lh - 2 - titleH };
      const entry = clip === liveClip ? liveEntry : m ? peaks.get(mediaKey(m)) : null;
      if (entry?.status === "ready" && entry.summary) {
        const ch = entry.summary.channels;
        const srcRate = m!.sample_rate || entry.summary.sampleRate;
        // A stretched clip covers less (or more) of its file per pixel.
        const ratio = stretchOf(clip);
        const framesPerPx = (view.spp * srcRate) / sessionRate / ratio;
        const level = pickLevel(entry.levels, framesPerPx);
        if (!level || level.data.length === 0) {
          // Ready but nothing to draw: say so instead of leaving the clip blank.
          g.save();
          g.fillStyle = css("--danger");
          g.font = `11px ${css("--font-ui")}`;
          g.fillText(`No waveform data (${entry.levels.length} levels)`, left + 6, body.top + 12);
          g.restore();
        }
        // Zoomed in close: the file's exact samples, a line through them
        // with a dot on each once they are 6 pixels apart.
        const exact =
          framesPerPx <= SAMPLE_VIEW && clip !== liveClip && !clip.looped && !clip.reversed && ratio === 1 && m
            ? exactSamples.get(
                mediaKey(m),
                Math.max(clip.source_in, Math.floor(clip.source_in + ((view.scroll + left * view.spp - clip.start) * srcRate) / sessionRate) - 1),
                Math.min(clip.source_out, Math.ceil(clip.source_in + ((view.scroll + right * view.spp - clip.start) * srcRate) / sessionRate) + 1),
              )
            : null;
        // The waveform grows and shrinks with the clip's level.
        const clipLevel = Math.pow(10, (clip.gain_db ?? 0) / 20);
        if (exact) {
          const tone = light ? darken(color, 0.55) : lighten(color, 0.55);
          g.strokeStyle = tone;
          g.fillStyle = tone;
          g.lineWidth = 1.25;
          g.globalAlpha = clip.muted || clip.take?.active === false ? 0.35 : 1;
          const laneH = body.height / ch;
          const fA = Math.max(clip.source_in, exact.start, Math.floor(clip.source_in + ((view.scroll + left * view.spp - clip.start) * srcRate) / sessionRate) - 1);
          const fB = Math.min(clip.source_out, exact.start + exact.count, Math.ceil(clip.source_in + ((view.scroll + right * view.spp - clip.start) * srcRate) / sessionRate) + 1);
          const pxPerFrame = 1 / framesPerPx;
          g.save();
          g.beginPath();
          g.rect(left, body.top, right - left, body.height);
          g.clip();
          for (let k = 0; k < ch; k++) {
            const mid = body.top + laneH * (k + 0.5);
            const hc = Math.min(k, exact.channels - 1);
            const at = (f: number): [number, number] => {
              const tl = ((f - clip.source_in) * sessionRate) / srcRate;
              const v = Math.max(-1, Math.min(1, (exact.data[(f - exact.start) * exact.channels + hc] ?? 0) * ampZoom * clipLevel * fadeAt(clip, tl, len)));
              return [xOf(clip.start + tl, view), mid - v * (laneH / 2 - 1)];
            };
            g.beginPath();
            for (let f = fA; f < fB; f++) {
              const [x, y] = at(f);
              if (f === fA) g.moveTo(x, y);
              else g.lineTo(x, y);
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
          g.restore();
          g.globalAlpha = 1;
        } else if (level) {
          // Much lighter than the clip body so the waveform stands out.
          g.fillStyle = light ? darken(color, 0.55) : lighten(color, 0.55);
          g.globalAlpha = clip.muted || clip.take?.active === false ? 0.35 : 1;
          const laneH = body.height / ch;
          // A looped clip wraps back to the start of its region.
          const region = clip.source_out - clip.source_in;
          const phase = clip.looped ? clip.looped.phase : 0;
          // Columns on whole device pixels, so they join on a screen scaled to a fraction (see deviceColumn).
          const dprNow = window.devicePixelRatio || 1;
          for (let px = Math.floor(left); px < Math.ceil(right); px++) {
            const [colX, colW] = deviceColumn(px, dprNow);
            const tl0 = view.scroll + px * view.spp - clip.start;
            let into = (tl0 * srcRate) / sessionRate / ratio;
            if (clip.looped && region > 0) into = (((into + phase) % region) + region) % region;
            const s0 = clip.source_in + into;
            const s1 = s0 + framesPerPx;
            if (s1 < clip.source_in || s0 >= clip.source_out) continue;
            const faded = fadeAt(clip, tl0 + view.spp / 2, len);
            for (let k = 0; k < ch; k++) {
              // Reversed: positions count from the file's end.
              const fileLen = m?.length ?? clip.source_out;
              const [a0, a1] = [Math.max(s0, clip.source_in), Math.min(s1, clip.source_out)];
              const [lo0, hi0] = clip.reversed ? peakRange(level, ch, k, fileLen - a1, fileLen - a0) : peakRange(level, ch, k, a0, a1);
              // Inverted: drawn upside down.
              const [lo, hi] = clip.inverted ? [-hi0, -lo0] : [lo0, hi0];
              const mid = body.top + laneH * (k + 0.5);
              const amp = (v: number) => Math.max(-1, Math.min(1, v * ampZoom * clipLevel * faded));
              const y0 = mid - amp(hi) * (laneH / 2 - 1);
              const y1 = mid - amp(lo) * (laneH / 2 - 1);
              g.fillRect(colX, y0, colW, Math.max(1, y1 - y0));
            }
          }
          g.globalAlpha = 1;
        }
        // Multichannel files: each row's channel name, when rows are tall enough.
        if (ch > 2 && body.height / ch >= 12) {
          const names = channelLabels(ch);
          const rowH = body.height / ch;
          g.save();
          g.font = `9px ${css("--font-mono")}`;
          g.fillStyle = "rgba(255, 255, 255, 0.6)";
          g.textBaseline = "top";
          for (let k = 0; k < ch; k++) g.fillText(names[k]!, Math.max(x0, 0) + 16, body.top + rowH * k + 2);
          g.restore();
        }
        // Looped clips: a dashed line where each repeat begins.
        if (clip.looped && clip.source_out > clip.source_in) {
          const regionTl = ((clip.source_out - clip.source_in) * sessionRate) / srcRate;
          const firstTl = regionTl - (clip.looped.phase * sessionRate) / srcRate;
          if (regionTl / view.spp >= 4) {
            g.save();
            g.strokeStyle = "rgba(255, 255, 255, 0.55)";
            g.setLineDash([3, 3]);
            g.lineWidth = 1;
            for (let t = firstTl; t < clip.looped.length; t += regionTl) {
              const lx = Math.round(xOf(clip.start + t, view)) + 0.5;
              if (lx < left || lx > right) continue;
              g.beginPath();
              g.moveTo(lx, body.top);
              g.lineTo(lx, body.top + body.height);
              g.stroke();
            }
            g.restore();
          }
        }
      } else {
        // Status text, kept inside the clip so neighbors never overlap.
        g.save();
        g.beginPath();
        g.rect(left, body.top, right - left, body.height);
        g.clip();
        g.font = `11px ${css("--font-ui")}`;
        if (!entry || entry.status === "error") {
          g.fillStyle = css("--danger");
          const why = entry?.error === "File not found" || !entry ? "Media offline" : `No waveform: ${entry.error ?? ""}`;
          g.fillText(why, left + 6, body.top + 12);
        } else {
          g.fillStyle = css("--text-dim");
          g.fillText(`Building waveform ${Math.round(entry.progress * 100)}%`, left + 6, body.top + 12);
        }
        g.restore();
      }

      // Where another clip lies on this one (and no crossfade is meant): a short red line along its top.
      const lap = overlaps.get(clip.id);
      if (lap) {
        g.save();
        g.globalAlpha = 1;
        g.fillStyle = css("--danger");
        for (const [a, b] of lap) {
          const lx0 = Math.max(left, xOf(a, view));
          const lx1 = Math.min(right, xOf(b, view));
          if (lx1 > lx0) g.fillRect(lx0, 1, Math.max(lx1 - lx0, 2), 3);
        }
        g.restore();
      }

      // Fades, and their handles in the title bar.
      g.globalAlpha = 1;
      const fi = x0 + clip.fade_in.length / view.spp;
      const fo = x1 - clip.fade_out.length / view.spp;
      g.save();
      g.beginPath();
      g.rect(left, body.top, right - left, body.height);
      g.clip();
      drawFade(g, clip.fade_in, x0, fi, body.top, body.height, true);
      drawFade(g, clip.fade_out, fo, x1, body.top, body.height, false);
      g.restore();
      if (x1 - x0 > 30) {
        // Fade handles sit just under the title bar, a small two-tone box showing the fade curve.
        const hy = 1 + titleH + 3;
        for (const [hx, fade, rising] of [[fi, clip.fade_in, true], [fo, clip.fade_out, false]] as const) {
          if (hx < -8 || hx > width + 8) continue;
          const cx = Math.min(Math.max(hx, x0 + 8), x1 - 8);
          const bx = Math.round(cx) - 6;
          const S = 13;
          // A small two-tone box: the part under the fade curve is light, the part above is dark.
          g.save();
          g.beginPath();
          g.rect(bx, hy, S, S);
          g.clip();
          g.fillStyle = "rgba(14, 14, 16, 0.6)";
          g.fillRect(bx, hy, S, S);
          g.beginPath();
          g.moveTo(bx, hy + S);
          const pts = 12;
          for (let i = 0; i <= pts; i++) {
            const t = i / pts;
            g.lineTo(bx + t * S, hy + S - fadeGain(fade.shape, rising ? t : 1 - t, fade.curve) * S);
          }
          g.lineTo(bx + S, hy + S);
          g.closePath();
          g.fillStyle = "rgba(226, 232, 240, 0.72)";
          g.fill();
          g.restore();
          g.strokeStyle = "rgba(235, 238, 244, 0.7)";
          g.lineWidth = 1;
          g.strokeRect(bx + 0.5, hy + 0.5, S - 1, S - 1);
        }
      }
      // Stretch handles: a white triangle filling each top corner of the
      // title bar (11 pixels, matching the Editor's hit test). Brighter on
      // a clip that is already stretched.
      if (stretchHandles && !clip.looped && !clip.locked && x1 - x0 > 26) {
        const s = 11;
        g.fillStyle = clip.stretch ? "#ffffff" : "rgba(255, 255, 255, 0.8)";
        g.strokeStyle = "#0e0e10";
        g.lineWidth = 1;
        for (const [cx, dir] of [[x0 + 1, 1], [x1 - 1, -1]] as const) {
          if (cx < -s || cx > width + s) continue;
          g.beginPath();
          g.moveTo(cx, 1);
          g.lineTo(cx + dir * s, 1);
          g.lineTo(cx, 1 + s);
          g.closePath();
          g.fill();
          g.stroke();
        }
      }
      // Envelope chip: which envelope lines show; click it to change.
      const chip = chipBox(x0, x1, chipLabel(showVolume, showPan, showFx));
      let tagRight = right - 14;
      if (chip && chip.x >= left && chip.x + chip.w <= right) {
        g.fillStyle = "rgba(14, 14, 16, 0.55)";
        g.beginPath();
        g.roundRect(chip.x, 2, chip.w, titleH - 2, 3);
        g.fill();
        g.fillStyle = "#f2f2f2";
        g.font = `10px ${css("--font-ui")}`;
        g.textBaseline = "middle";
        g.fillText(`${chipLabel(showVolume, showPan, showFx)} \u25BE`, chip.x + 6, 1 + titleH / 2);
        tagRight = chip.x - 6;
      }
      if (clip.locked || clip.group || clip.looped) {
        const tag = [
          clip.looped ? "Looped" : "",
          clip.group ? "Grouped" : "",
          clip.locked ? "Locked" : "",
        ]
          .filter(Boolean)
          .join("  ");
        g.font = `10px ${css("--font-ui")}`;
        const w = g.measureText(tag).width;
        if (tagRight - left > w + 40) {
          g.fillStyle = "#0e0e10";
          g.textBaseline = "middle";
          g.fillText(tag, tagRight - w, 1 + titleH / 2);
        }
      }

      // Envelopes: a line across the body with a handle per point.
      // Volume is yellow, pan is blue (full left at the top).
      // An effect setting is violet, its top the control's highest value.
      const fxLane = showFx ? fxLaneOf(clip, fxLanes) : null;
      const shown: [EnvKind, string][] = [];
      if (showVolume) shown.push(["volume", "255, 215, 94"]);
      if (showPan) shown.push(["pan", "120, 235, 255"]);
      if (fxLane) shown.push(["fx", "205, 150, 255"]);
      for (const [kind, rgb] of shown) {
        const pts = pointsOf(clip, kind, fxLane);
        const range = rangeOf(kind, clip, fxLane);
        const rest = restValue(kind, clip, fxLane);
        const yAt = (v: number) => valueToY(kind, v, body.top + 2, body.height - 4, range);
        g.save();
        g.beginPath();
        g.rect(left, body.top, right - left, body.height);
        g.clip();
        g.strokeStyle = pts.length ? `rgb(${rgb})` : `rgba(${rgb}, 0.8)`;
        g.lineWidth = 1.5;
        g.beginPath();
        if (pts.length === 0) {
          g.moveTo(x0, yAt(rest));
          g.lineTo(x1, yAt(rest));
        } else {
          g.moveTo(x0, yAt(pts[0]!.value));
          const line = kind === "fx" && fxLane && holds(fxLane.slot, fxLane.param) ? stepPoints(pts) : pts;
          for (const p of line) g.lineTo(xOf(clip.start + p.position, view), yAt(p.value));
          g.lineTo(x1, yAt(pts[pts.length - 1]!.value));
        }
        g.stroke();
        const picked = envSelected && envSelected.clip === clip.id && envSelected.env === kind ? envSelected.idx : [];
        pts.forEach((p, k) => {
          const px = Math.round(xOf(clip.start + p.position, view));
          const py = Math.round(yAt(p.value));
          if (picked.includes(k)) {
            // Picked: a larger handle with a dark outline and a bright rim.
            g.fillStyle = "rgba(0, 0, 0, 0.8)";
            g.fillRect(px - 5, py - 5, 10, 10);
            g.fillStyle = "#ffffff";
            g.fillRect(px - 4, py - 4, 8, 8);
            g.fillStyle = `rgb(${rgb})`;
            g.fillRect(px - 2, py - 2, 4, 4);
          } else {
            g.fillStyle = `rgb(${rgb})`;
            g.fillRect(px - 3, py - 3, 6, 6);
          }
        });
        g.restore();
      }

      // Raised edge: a light top and left, a dark bottom and right, so clips stand off the lane.
      g.globalAlpha = clip.muted || clip.take?.active === false ? 0.35 : 1;
      g.fillStyle = "rgba(255, 255, 255, 0.28)";
      g.fillRect(left, 1, right - left, 1);
      if (x0 >= 0) g.fillRect(x0 + 1, 1, 1, lh - 3);
      g.fillStyle = "rgba(0, 0, 0, 0.55)";
      g.fillRect(left, lh - 2, right - left, 1);
      if (x1 <= width) g.fillRect(x1 - 2, 1, 1, lh - 3);

      // Outline.
      g.globalAlpha = 1;
      if (selected) {
        // Clear selection: a light wash over the whole clip, a dark halo and a thick white outline.
        g.fillStyle = light ? "rgba(28, 120, 196, 0.16)" : "rgba(255, 255, 255, 0.14)";
        g.fillRect(left, 1, right - left, lh - 2);
        g.strokeStyle = light ? "rgba(255, 255, 255, 0.85)" : "rgba(0, 0, 0, 0.7)";
        g.lineWidth = 4;
        g.strokeRect(x0 + 0.5, 1.5, x1 - x0 - 1, lh - 3);
        g.strokeStyle = light ? "#0b3d6b" : "#ffffff";
        g.lineWidth = 2;
        g.strokeRect(x0 + 0.5, 1.5, x1 - x0 - 1, lh - 3);
      } else {
        g.strokeStyle = color;
        g.lineWidth = 1;
        g.strokeRect(x0 + 0.5, 1.5, x1 - x0 - 1, lh - 3);
      }
      // Level handle in the bottom-left corner (see clip-gain.ts), with the level when it is not 0.
      const gb = clip === liveClip ? null : gainBox(x0, x1, lh - 2, 1 + titleH);
      if (gb) drawGainHandle(g, gb, clip.gain_db, `10px ${css("--font-ui")}`);
    }

    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    // A thin line between the bands of an unfolded track.
    if (layers && layers.rows > 1) {
      g.fillStyle = "rgba(255, 255, 255, 0.12)";
      for (let r = 1; r < layers.rows; r++) g.fillRect(0, Math.round((laneH / layers.rows) * r), width, 1);
    }

    // The playhead is a moving element over the lanes, so playback does not draw the lane again.

    // Break between tracks.
    g.fillStyle = css("--track-gap");
    g.fillRect(0, laneH, width, TRACK_GAP);
    presentCanvas(c, back, Math.max(1, width), Math.max(1, h));
    recordDraw("lane", performance.now() - t0);
  });
</script>

<canvas bind:this={canvas} class:silent aria-hidden="true"></canvas>

<style>
  /* A track not heard: its clips are greyed out. */
  canvas.silent {
    filter: grayscale(1) brightness(0.8);
  }
  canvas {
    display: block;
  }
</style>
