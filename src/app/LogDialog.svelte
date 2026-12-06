<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Help > Show Log. The errors since the app started, and how the window and video kept up while
  playing. It is all kept in memory only; Copy puts it on the clipboard for a bug report.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { loggedErrors } from "./bug-info";
  import { perfEvents, perfLines, resetPerf } from "./perf-log";

  interface Props {
    onClose: () => void;
    onCopy: (text: string) => void;
  }

  const { onClose, onCopy }: Props = $props();

  let tick = $state(0);
  const errors = $derived((void tick, [...loggedErrors()].reverse()));
  const perf = $derived((void tick, perfLines()));
  const events = $derived((void tick, [...perfEvents()].reverse()));

  const text = $derived(
    [
      "Performance while playing:",
      ...perf,
      "",
      events.length ? "Slow moments (newest first):" : "No slow moments noted.",
      ...events.map((e) => `[${e.at}] ${e.text}`),
      "",
      errors.length ? `Errors since the app started (newest first, ${errors.length}):` : "No errors since the app started.",
      ...errors.flatMap((e) => ["", `[${e.at}] ${e.message}`, ...(e.stack ? [e.stack] : [])]),
    ].join("\n"),
  );
</script>

<Dialog title="Log" width={640} {onClose}>
  <div class="log">
    <h3>Performance while playing</h3>
    <ul>
      {#each perf as line (line)}<li>{line}</li>{/each}
    </ul>
    <h3>Slow moments</h3>
    {#if events.length === 0}
      <p class="none">None noted.</p>
    {:else}
      <ul class="mono">
        {#each events as e, i (i)}<li>{e.at.slice(11, 19)} {e.text}</li>{/each}
      </ul>
    {/if}
    <h3>Errors since the app started</h3>
    {#if errors.length === 0}
      <p class="none">None.</p>
    {:else}
      <ul class="mono">
        {#each errors as e, i (i)}<li>{e.at.slice(11, 19)} {e.message}</li>{/each}
      </ul>
    {/if}
  </div>
  {#snippet footer()}
    <button type="button" onclick={() => (tick += 1)}>Refresh</button>
    <button
      type="button"
      onclick={() => {
        resetPerf();
        tick += 1;
      }}>Clear numbers</button
    >
    <button type="button" onclick={onClose}>Close</button>
    <button type="button" class="primary" onclick={() => onCopy(text)}>Copy</button>
  {/snippet}
</Dialog>

<style>
  .log {
    max-height: 60vh;
    overflow: auto;
    font-size: 12px;
  }
  h3 {
    margin: 10px 0 4px;
    font-size: 12px;
    color: var(--text-dim);
  }
  ul {
    margin: 0;
    padding-left: 16px;
  }
  .mono {
    font-family: var(--mono, monospace);
    font-size: 11px;
  }
  .none {
    margin: 0;
    color: var(--text-faint);
  }
</style>
