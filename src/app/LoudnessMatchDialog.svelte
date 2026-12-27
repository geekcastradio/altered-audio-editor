<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Effects > Loudness Match: measures each selected clip, or each track
  when no clips are selected, and sets clip gain so each one reaches the
  chosen loudness target. Rows that would push peaks over the target's
  limit are flagged and left unticked. Applying is one undoable step.
-->
<script lang="ts" module>
  import type { MatchBasis, MatchRow } from "./loudness-match";

  export interface MatchHandlers {
    onBasis: (b: MatchBasis) => void;
    onLevel: (db: number) => void;
    onTolerance: (db: number) => void;
    onTarget: (id: string) => void;
    onRegion: (id: string) => void;
    onMeasure: () => void;
    onCancel: () => void;
    /** `limit` is the ceiling in dBTP when the limiter option is on, else null. */
    onApply: (rows: MatchRow[], limit: number | null) => void;
    onClose: () => void;
  }
</script>

<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { BROADCAST_REGIONS, targetById, targetsFor } from "./loudness";
  import type { MatchState } from "./match-view.svelte";

  interface Props extends MatchHandlers {
    state: MatchState;
  }

  const { state: at, onBasis, onLevel, onTolerance, onTarget, onRegion, onMeasure, onCancel, onApply, onClose }: Props = $props();
  const mode = $derived(at.mode);
  const rows = $derived(at.rows);
  /** 0 to 1 while measuring, null when idle. */
  const progress = $derived(at.progress);
  const targetId = $derived(at.target);
  const region = $derived(at.region);
  const basis = $derived(at.basis);
  /** The dB level for a Peak or RMS match. */
  const level = $derived(at.level);
  /** How close, in dB, an item must already be to leave it alone. */
  const tolerance = $derived(at.tolerance);
  const panel = $derived(at.inPanel);

  const target = $derived(targetById(targetId, region));
  const targets = $derived(targetsFor(region));
  let skip = $state<ReadonlySet<string>>(new Set());
  /** Add a True Peak limiter to the tracks whose peaks would go over the limit. */
  let limit = $state(false);
  /** The limiter's ceiling: the target's own true-peak limit, or the level chosen for the match (never above full scale). */
  const limitCeiling = $derived(basis === "loudness" ? target.peak : basis === "rms" ? -1 : Math.min(0, level));
  $effect(() => {
    // New measurements: untick rows that would clip or cannot change (rows a limiter will catch stay ticked).
    skip = new Set((rows ?? []).filter((r) => !r.measurable || (r.peakWarning && !limit)).map((r) => r.key));
  });
  const chosen = $derived((rows ?? []).filter((r) => r.measurable && !skip.has(r.key) && r.change !== 0));
  const nowUnit = $derived(basis === "loudness" ? "LUFS" : basis === "truepeak" ? "dBTP" : "dB");
  const afterUnit = $derived(basis === "loudness" || basis === "truepeak" ? "dBTP" : "dB");
  const db = (v: number) => (Number.isFinite(v) ? `${v > 0 ? "+" : ""}${v.toFixed(1)}` : "-");
  function setLimit(on: boolean) {
    limit = on;
    // Rows that would clip are ticked while a limiter will catch them, unticked otherwise.
    const next = new Set(skip);
    for (const r of rows ?? []) {
      if (!r.measurable || !r.peakWarning) continue;
      if (on) next.delete(r.key);
      else next.add(r.key);
    }
    skip = next;
  }
  function toggle(key: string) {
    const next = new Set(skip);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    skip = next;
  }
</script>

{#snippet content()}
    <p class="note">
      {panel ? "Measures each selected clip, or each whole track when no clip is selected, and sets clip gain so it reaches the target." : mode === "clips" ? "Each selected clip is measured on its own and its gain set to reach the target." : "Each track is measured as a whole and the same gain change goes to every clip on it. Select clips first to match them one by one."}
    </p>
    <label class="row">
      <span>Match by</span>
      <select value={basis} disabled={progress !== null} onchange={(e) => onBasis(e.currentTarget.value as MatchBasis)}>
        <option value="loudness">Loudness (LUFS)</option>
        <option value="peak">Peak (loudest sample)</option>
        <option value="truepeak">True Peak (between samples)</option>
        <option value="rms">Total RMS (average level)</option>
      </select>
    </label>
    {#if basis !== "loudness"}
      <label class="row">
        <span>Level</span>
        <input type="number" min="-60" max="0" step="0.5" value={level} disabled={progress !== null} onchange={(e) => onLevel(Math.max(-60, Math.min(0, Number(e.currentTarget.value) || 0)))} />
      </label>
    {/if}
    <label class="row">
      <span>Tolerance</span>
      <span class="tol">
        <input type="number" min="0" max="12" step="0.1" value={tolerance} disabled={progress !== null} onchange={(e) => onTolerance(Math.max(0, Math.min(12, Number(e.currentTarget.value) || 0)))} />
        <span class="hint" title="Items already this close are left alone.">{panel ? "dB" : "dB. Items already this close are left alone."}</span>
      </span>
    </label>
    {#if basis === "loudness"}
      <label class="row">
        <span>Target</span>
        <select value={targetId} disabled={progress !== null} onchange={(e) => onTarget(e.currentTarget.value)}>
          {#each targets as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
        </select>
      </label>
    {/if}
    {#if basis === "loudness" && target.id === "broadcast"}
      <label class="row">
        <span>Region</span>
        <select value={region} disabled={progress !== null} onchange={(e) => onRegion(e.currentTarget.value)}>
          {#each BROADCAST_REGIONS as r (r.id)}<option value={r.id}>{r.name}: {r.standard}, {r.lufs} LUFS</option>{/each}
        </select>
      </label>
    {/if}
  
    {#if progress !== null}
      <div class="bar"><div style:width="{Math.round(progress * 100)}%"></div></div>
      <p class="note">Measuring... {Math.round(progress * 100)}%</p>
    {:else if rows}
      <div class="table" aria-label="Measurements">
        <div class="head"><span></span><span>{mode === "clips" ? "Clip" : "Track"}</span><span>Now</span><span>Change</span><span>Peak after</span></div>
        {#each rows as r (r.key)}
          <label class="line" class:warn={r.peakWarning} class:off={!r.measurable}>
            <input type="checkbox" checked={r.measurable && !skip.has(r.key)} disabled={!r.measurable} onchange={() => toggle(r.key)} />
            <span class="nm">{r.label}</span>
            <span>{r.measurable ? `${r.measured.toFixed(1)} ${nowUnit}` : "Silent"}</span>
            <span>{!r.measurable ? "-" : r.change === 0 ? "In range" : `${db(r.change)} dB`}</span>
            <span>{r.measurable ? `${db(r.peakAfter)} ${afterUnit}` : "-"}</span>
          </label>
        {/each}
      </div>
      {#if rows.some((r) => r.peakWarning)}
        <p class="note warn">Rows marked in red would peak above {basis === "loudness" ? `${target.peak} dBTP` : basis === "truepeak" ? "full scale (0 dBTP)" : "full scale (0 dB)"}, so they start unticked. Tick the limiter option below to catch those peaks, lower their loudest moments, or tick the rows to apply anyway.</p>
        <label class="limit">
          <input type="checkbox" checked={limit} onchange={(e) => setLimit(e.currentTarget.checked)} />
          <span>Add a True Peak limiter at {limitCeiling} dBTP to the track of every row marked in red. A clip's whole track gets it, and its Limiter can be changed or removed in the track's Voice Chain.</span>
        </label>
      {/if}
    {:else}
      <p class="note">Measure to see how far each {mode === "clips" ? "clip" : "track"} is from {basis === "loudness" ? `${target.lufs} LUFS` : `${level} ${basis === "truepeak" ? "dBTP true peak" : basis === "peak" ? "dB peak" : "dB RMS"}`}.</p>
    {/if}
{/snippet}
{#snippet footer()}
    {#if progress !== null}
      <button type="button" onclick={onCancel}>Cancel</button>
    {:else}
      {#if !panel}<button type="button" onclick={onClose}>Close</button>{/if}
      <button type="button" onclick={onMeasure}>{rows ? "Measure Again" : "Measure"}</button>
      <button type="button" class="primary" disabled={chosen.length === 0} onclick={() => onApply(chosen, limit && chosen.some((r) => r.peakWarning) ? limitCeiling : null)}>Apply to {chosen.length} {chosen.length === 1 ? "item" : "items"}</button>
    {/if}
  {/snippet}

{#if panel}
  <section class="dlg match-panel" aria-label="Loudness Match" style:--dlg-label="72px">
    {@render content()}
    <div class="buttons">{@render footer()}</div>
  </section>
{:else}
  <Dialog title="Loudness Match" width={560} labelWidth={72} canClose={progress === null} {onClose} {footer}>
    {@render content()}
  </Dialog>
{/if}

<style>
  .limit {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 6px 0 10px;
    font-size: 12px;
  }
  .note {
    margin: 0;
    color: var(--text-dim);
  }
  .tol {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .tol input {
    width: 64px;
  }
  .hint {
    color: var(--text-faint);
  }
  .bar {
    height: 6px;
    background: var(--surface-0);
  }
  .bar div {
    height: 100%;
    background: var(--accent);
  }
  .table {
    max-height: 40vh;
    overflow: auto;
    border: 1px solid var(--border);
    background: var(--surface-0);
  }
  .head,
  .line {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) 86px 74px 86px;
    gap: 6px;
    align-items: center;
    padding: 3px 8px;
    font-variant-numeric: tabular-nums;
  }
  .head {
    position: sticky;
    top: 0;
    background: var(--surface-1);
    color: var(--text-dim);
  }
  .nm {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .warn {
    color: var(--danger);
  }
  .off {
    color: var(--text-faint);
  }
  /* In its panel: as wide as the panel, square, and each row on two lines. */
  .match-panel {
    display: flex;
    flex-direction: column;
    gap: 10px;
    height: 100%;
    max-width: none;
    padding: 8px;
    overflow: auto;
    border: 0;
    border-radius: 0;
    background: var(--surface-1);
    box-shadow: none;
  }
  .match-panel select,
  .match-panel input[type="number"] {
    background: var(--surface-0);
  }
  .match-panel .table {
    flex: none;
    max-height: none;
  }
  .match-panel .head {
    display: none;
  }
  .match-panel .line {
    grid-template-columns: 22px auto auto minmax(0, 1fr);
    column-gap: 10px;
    border-bottom: 1px solid var(--border);
  }
  .match-panel .line input {
    grid-row: 1 / 3;
  }
  .match-panel .nm {
    grid-column: 2 / -1;
  }
  .buttons {
    display: grid;
    gap: 6px;
  }
</style>
