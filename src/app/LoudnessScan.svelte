<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  A scan of the mix before it is exported: how loud it is, where its
  peaks reach, and what the file will come out as with the chosen
  loudness target. The scan runs when asked and is dropped when the
  target, the mix or the format changes, so it never shows stale numbers.
-->
<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { predictExport, targetsFor, type LoudnessReport } from "./loudness";
  import { settings } from "../stores/settings";

  interface Props {
    /** The loudness target id chosen in the dialog, or "". */
    target: string;
    /** True when the file is written as mono. */
    mono?: boolean;
    /** Anything that makes an old scan stale when it changes. */
    stamp: string;
    /** `quick` reads a few slices of the mix instead of all of it. */
    scan: (quick: boolean) => Promise<LoudnessReport | null>;
  }

  const { target, mono = false, stamp, scan }: Props = $props();

  let report = $state<LoudnessReport | null>(null);
  let seen = $state("");
  let busy = $state(false);
  /** How far the scan has played through the mix, 0 to 1 (null until the first report). */
  let progress = $state<number | null>(null);
  $effect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    void listen<{ done: number; total: number }>("export-progress", (e) => {
      if (busy && e.payload.total > 0) progress = e.payload.done / e.payload.total;
    }).then((f) => (gone ? f() : (off = f)));
    return () => {
      gone = true;
      off?.();
    };
  });

  $effect(() => {
    if (stamp !== seen) {
      report = null;
      seen = stamp;
    }
  });

  const goal = $derived(target ? (targetsFor().find((t) => t.id === target) ?? null) : null);
  const prediction = $derived(report ? predictExport(report, goal, mono) : null);

  /** Settings > Loudness: scan on request, on its own (whole or quick), or not at all. */
  const mode = $derived(settings.current.exportScan);
  /** A scan that started on its own for this stamp, so a stale answer is not asked for twice. */
  let autoFor = "";

  $effect(() => {
    if ((mode === "always" || mode === "quick") && autoFor !== stamp + mode && !busy) {
      autoFor = stamp + mode;
      void run(mode === "quick");
    }
  });

  const clock = (s: number) => {
    const t = Math.round(s);
    const h = Math.floor(t / 3600);
    const m = Math.floor((t % 3600) / 60);
    const sec = t % 60;
    return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}` : `${m}:${String(sec).padStart(2, "0")}`;
  };

  async function run(quick = mode === "quick") {
    if (busy) return;
    busy = true;
    progress = null;
    try {
      const r = await scan(quick);
      if (r && !r.cancelled) {
        seen = stamp;
        report = r;
      }
    } finally {
      busy = false;
    }
  }
</script>

{#if mode !== "never"}
<div class="scan">
  <div class="row">
    <button type="button" onclick={() => run()} disabled={busy} title="Plays the mix through the loudness meter without writing a file, then says what the export will come out as.">
      {busy ? (progress === null ? "Scanning…" : `Scanning ${Math.round(progress * 100)}%`) : report ? "Scan again" : mode === "quick" ? "Quick scan" : "Scan loudness"}
    </button>
    {#if report}
      <span class="nums">
        <span>Loudness <b>{(mono ? report.integratedMono : report.integrated).toFixed(1)}</b> LUFS</span>
        <span>Peak <b>{report.truePeak.toFixed(1)}</b> dBTP</span>
        <span>Range <b>{report.range.toFixed(1)}</b> LU</span>
        {#if report.noiseFloor != null}<span>Room tone <b>{report.noiseFloor.toFixed(0)}</b> dBFS</span>{/if}
        {#if !report.sampled}<span>Length <b>{clock(report.seconds)}</b></span>{/if}
      </span>
    {/if}
  </div>
  {#if prediction}
    <p class="verdict {prediction.grade}">
      {#if prediction.grade !== "pass"}<b>{prediction.grade === "fail" ? "Worth a look before you publish." : "Close, but not on target."}</b>{" "}{/if}{prediction.summary}
      {#if report?.sampled}<span class="est"> Quick scan: an estimate from short slices, so a peak between them can be missed.</span>{/if}
    </p>
  {/if}
</div>
{/if}

<style>
  .scan {
    display: grid;
    gap: 6px;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 14px;
    align-items: center;
  }

  .nums {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    color: var(--text-dim);
  }

  b {
    color: var(--value);
    font-weight: 600;
  }

  .verdict {
    margin: 0;
    padding: 6px 8px;
    border-left: 3px solid var(--border-strong);
    background: var(--surface-0);
    color: var(--text);
  }

  .est {
    color: var(--text-dim);
  }

  .verdict.pass {
    border-left-color: #4caf50;
  }

  .verdict.close {
    border-left-color: #e0a030;
  }

  .verdict.fail {
    border-left-color: var(--danger);
  }

  button {
    height: 24px;
    padding: 0 12px;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: var(--surface-3);
    color: var(--text);
    font: inherit;
  }

  button:disabled {
    opacity: 0.6;
  }
</style>
