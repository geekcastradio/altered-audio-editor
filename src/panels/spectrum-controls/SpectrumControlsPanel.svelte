<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Spectrum Controls: how the Waveform editor's spectrum is drawn, in one
  place that can sit beside the Levels panel. The frequency range, how
  logarithmic the scale is, Hertz or note names, the analysis resolution,
  stacked left and right views and the color palette. The same choices
  are in the spectrum's right-click menu; both change the same settings.
-->
<script lang="ts">
  import { SPECTRUM_PRESETS } from "../../app/colors";
  import { settings } from "../../stores/settings";
  import { FFT_SIZES, spectrumView, type SpectrumViewState } from "../../stores/spectrum-view";

  let sv = $state<SpectrumViewState | null>(null);
  $effect(() => spectrumView.subscribe((v) => (sv = v)));
  let scheme = $state(settings.current.colors.spectrumScheme);
  let custom = $state(!!(settings.current.colors.spectrumLow || settings.current.colors.spectrumHigh));
  $effect(() =>
    settings.subscribe((v) => {
      scheme = v.colors.spectrumScheme;
      custom = !!(v.colors.spectrumLow || v.colors.spectrumHigh);
    }),
  );

  const set = (patch: Partial<SpectrumViewState>) => spectrumView.update((v) => ({ ...v, ...patch }));
  const named = SPECTRUM_PRESETS.filter((p) => p.swatch);

  function pick(p: (typeof SPECTRUM_PRESETS)[number]) {
    const c = settings.current;
    settings.set({ ...c, colors: { ...c.colors, spectrumLow: p.low, spectrumHigh: p.high, spectrumScheme: p.scheme ?? "" } });
  }

  /** Whole-spectrum range edits: blank means the edge of the file. */
  function range(which: "lo" | "hi", e: Event) {
    const text = (e.currentTarget as HTMLInputElement).value.trim();
    if (which === "hi" && text === "") return set({ hi: null });
    const n = Number(text);
    if (!Number.isFinite(n) || n < 0) return;
    set(which === "lo" ? { lo: n } : { hi: n });
  }
  function scale(e: Event) {
    const k = Number((e.currentTarget as HTMLInputElement).value) / 100;
    set({ log: k, lo: k >= 0.5 && (sv?.lo ?? 0) < 30 && sv?.hi === null ? 30 : sv?.lo ?? 0 });
  }
</script>

<section class="spec-controls" aria-label="Spectrum Controls">
  {#if sv}
    <div class="group">
      <h4>Range</h4>
      <label>Low <input type="text" inputmode="decimal" value={+sv.lo.toFixed(1)} aria-label="Lowest frequency in hertz" onchange={(e) => range("lo", e)} /> Hz</label>
      <label>High <input type="text" inputmode="decimal" placeholder="top" value={sv.hi === null ? "" : +sv.hi.toFixed(1)} aria-label="Highest frequency in hertz, blank for the top" onchange={(e) => range("hi", e)} /> Hz</label>
      <button type="button" onclick={() => set({ lo: sv!.log >= 0.5 ? 30 : 0, hi: null })} disabled={sv.hi === null && sv.lo <= (sv.log >= 0.5 ? 30 : 0) + 1}>Show All</button>
    </div>
    <div class="group">
      <h4>Scale</h4>
      <label>Linear <input type="range" min="0" max="100" step="25" value={Math.round(sv.log * 100)} aria-label="Scale from linear to logarithmic" oninput={scale} /> Log</label>
      <div class="row">
        <label><input type="radio" name="spec-labels" checked={!sv.notes} onchange={() => set({ notes: false })} /> Hertz</label>
        <label><input type="radio" name="spec-labels" checked={sv.notes} onchange={() => set({ notes: true })} /> Notes</label>
      </div>
    </div>
    <div class="group">
      <h4>Detail</h4>
      <label>
        Resolution
        <select value={sv.fft} onchange={(e) => set({ fft: Number(e.currentTarget.value) })} aria-label="Spectral resolution">
          <option value={0}>Automatic</option>
          {#each FFT_SIZES as n (n)}
            <option value={n}>{n}</option>
          {/each}
        </select>
      </label>
      <label><input type="checkbox" checked={sv.stacked} onchange={(e) => set({ stacked: e.currentTarget.checked })} /> Stack left and right</label>
    </div>
    <div class="group palette">
      <h4>Colors</h4>
      <div class="swatches" role="radiogroup" aria-label="Spectrum palette">
        {#each named as p (p.name)}
          <button
            type="button"
            class="swatch"
            class:on={!custom && (p.scheme ?? "") === scheme}
            style:background={p.swatch}
            title={p.name}
            aria-label={p.name}
            role="radio"
            aria-checked={!custom && (p.scheme ?? "") === scheme}
            onclick={() => pick(p)}
          ></button>
        {/each}
      </div>
      <p class="hint">Right-click the spectrum, then Spectrogram Colors, for your own pair.</p>
    </div>
  {/if}
</section>

<style>
  .spec-controls {
    display: flex;
    flex-wrap: wrap;
    align-content: flex-start;
    gap: 10px 18px;
    height: 100%;
    overflow: auto;
    padding: 6px 10px;
    box-sizing: border-box;
    background: var(--surface-1);
    font-size: var(--font-size-small);
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 130px;
  }
  h4 {
    margin: 0;
    font-size: var(--font-size-small);
    font-weight: 600;
    color: var(--text-faint);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .row {
    display: flex;
    gap: 12px;
  }
  input[type="text"] {
    width: 64px;
  }
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .swatch {
    width: 54px;
    height: 16px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 3px;
    cursor: pointer;
  }
  .swatch.on {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .hint {
    margin: 0;
    max-width: 200px;
    color: var(--text-faint);
  }
</style>
