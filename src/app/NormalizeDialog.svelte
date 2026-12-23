<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Effects > Normalize: shows the peak, average level (RMS) and loudness (LUFS) of the selection,
  and raises or lowers it to a target of one of those, for both sides together or each on its own.
-->
<script lang="ts" module>
  import type { NormalizeKind } from "../panels/editor/normalize";

  export interface NormalizeChoice {
    kind: NormalizeKind;
    target: number;
    perChannel: boolean;
  }
</script>

<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { NORMALIZE_KINDS, kindInfo, levelOf, planNormalize, show, type ChannelLevels } from "../panels/editor/normalize";

  interface Props {
    /** The measured levels, or null while the file is still being measured (the dialog shows at once). */
    levels: ChannelLevels | null;
    /** The file has two channels, so each side can be done on its own. */
    stereo: boolean;
    initial: NormalizeChoice;
    onDone: (choice: NormalizeChoice | null) => void;
  }

  const { levels, stereo, initial, onDone }: Props = $props();

  // svelte-ignore state_referenced_locally
  let kind = $state<NormalizeKind>(initial.kind);
  // svelte-ignore state_referenced_locally
  let target = $state(initial.target);
  // svelte-ignore state_referenced_locally
  let perChannel = $state(initial.perChannel && stereo);

  const info = $derived(kindInfo(kind));
  const result = $derived(levels ? planNormalize(levels, kind, target, perChannel && stereo) : null);
  const clips = $derived(result?.ok === true && result.plan.peakAfter !== null && result.plan.peakAfter > 0);

  function pickKind(k: NormalizeKind) {
    kind = k;
    target = kindInfo(k).initial;
  }

  function done() {
    if (result?.ok) onDone({ kind, target, perChannel: perChannel && stereo });
  }

  const rows: { label: string; kind: NormalizeKind; unit: string }[] = [
    { label: "Peak", kind: "peak", unit: "dB" },
    { label: "Average (RMS)", kind: "rms", unit: "dB" },
    { label: "Loudness", kind: "lufs", unit: "LUFS" },
  ];
</script>

<Dialog title="Normalize" width={520} onClose={() => onDone(null)} onEnter={done}>
  <table class="levels" aria-label="Levels of the selection">
    <thead>
      <tr><th></th>{#if stereo}<th>Left</th><th>Right</th>{/if}<th>{stereo ? "Both" : "Level"}</th></tr>
    </thead>
    <tbody>
      {#each rows as r (r.kind)}
        <tr class:aim={r.kind === kind}>
          <th scope="row">{r.label} ({r.unit})</th>
          {#if stereo}<td>{levels ? show(levelOf(levels, r.kind, 0)) : "..."}</td><td>{levels ? show(levelOf(levels, r.kind, 1)) : "..."}</td>{/if}
          <td>{levels ? show(levelOf(levels, r.kind, "both")) : "..."}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <label class="row">
    <span>Normalize to</span>
    <select value={kind} onchange={(e) => pickKind(e.currentTarget.value as NormalizeKind)}>
      {#each NORMALIZE_KINDS as k (k.id)}
        <option value={k.id}>{k.label}</option>
      {/each}
    </select>
  </label>
  <label class="row">
    <span>Target</span>
    <span><input type="number" min={info.min} max={info.max} step="0.1" bind:value={target} /> {info.unit}</span>
  </label>
  <p class="note">{info.hint}</p>
  {#if stereo}
    <label><input type="checkbox" bind:checked={perChannel} /> Each side on its own (left and right each reach the target)</label>
  {/if}
  {#if !result}
    <p class="after" role="status">Measuring the file...</p>
  {:else if result.ok}
    <p class="after">
      {#if result.plan.perChannel}Left {result.plan.gains[0] >= 0 ? "+" : ""}{result.plan.gains[0].toFixed(2)} dB, right {result.plan.gains[1] >= 0 ? "+" : ""}{result.plan.gains[1].toFixed(2)} dB.{:else}{result.plan.gains[0] >= 0 ? "+" : ""}{result.plan.gains[0].toFixed(2)} dB.{/if}
      {#if result.plan.peakAfter !== null}Highest peak afterwards: {result.plan.peakAfter.toFixed(1)} dB.{/if}
    </p>
    {#if clips}<p class="warn">That pushes the peaks above 0 dB, so an export will clip. Add a Limiter in the Voice Chain, or aim lower.</p>{/if}
  {:else}
    <p class="warn">{result.reason}</p>
  {/if}
  {#snippet footer()}
    <button type="button" onclick={() => onDone(null)}>Cancel</button>
    <button type="button" class="primary" disabled={!result?.ok} onclick={done}>Normalize</button>
  {/snippet}
</Dialog>

<style>
  .levels {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  .levels th,
  .levels td {
    padding: 3px 8px;
    text-align: right;
    border-bottom: 1px solid var(--border);
  }
  .levels th[scope="row"] {
    text-align: left;
    font-weight: normal;
  }
  .levels thead th {
    color: var(--text-faint);
    font-weight: normal;
  }
  .aim {
    background: var(--surface-1);
    color: var(--text);
  }
  .after {
    margin: 0;
  }
  .warn {
    margin: 0;
    padding: 6px 8px;
    border-left: 2px solid var(--accent);
    background: var(--surface-1);
    font-size: var(--font-size-small);
  }
</style>
