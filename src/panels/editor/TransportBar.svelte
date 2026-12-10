<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  The bar under an editor: the position clock, transport buttons, and
  zoom buttons. Shared by the Multitrack and Waveform editors; each
  passes its own transport and zoom.
-->
<script lang="ts" module>
  export type ZoomKind = "in" | "out" | "full" | "selection" | "amp-in" | "amp-out" | "tracks-in" | "tracks-out";
</script>

<script lang="ts">
  import { editor, type EditorState } from "../../stores/editor";
  import type { TransportState, TransportStore } from "../../stores/transport";
  import { formatIn } from "./timeline";
  import { parseTime } from "./time-entry";
  import { settings } from "../../stores/settings";
  import ContextMenu, { type ContextItem } from "../../app/ContextMenu.svelte";
  import { listenMute, monoCheck, soloSide } from "../../stores/mono-check";
  import { recordControl, recording, type RecordingState } from "../../stores/record";

  interface Props {
    transport: TransportStore;
    rate: number;
    playhead: number;
    /** Where the audio ends, for Go to End. */
    end: number;
    /** A time selection, for Zoom to Selection. */
    hasSelection: boolean;
    shortcutFor?: (id: string) => string | undefined;
    zoom: (kind: ZoomKind) => void;
    /** Show amplitude zoom. */
    amplitude?: boolean;
    /** Show track height zoom (Multitrack editor). */
    tracks?: boolean;
    /** Nothing is open: only Record works, as it opens a new audio file to record into. */
    idle?: boolean;
    /** The audio has one channel, so there is no left or right to mute and nothing to fold. */
    mono?: boolean;
  }

  const { transport, rate, playhead, end, hasSelection, shortcutFor = () => undefined, zoom, amplitude = false, tracks = false, idle = false, mono = false }: Props = $props();


  /** Loop Playback and Skip Selection act on the time selection. A change while playing restarts from the same spot. */
  function togglePlayMode(mode: "loop" | "skip") {
    editor.togglePlayMode(mode);
    if (tp?.playing) void transport.play(tp.position);
  }
  const modeTip = (mode: "loop" | "skip") => {
    const on = ed.playMode === mode;
    const what = mode === "loop" ? "Loop Playback: repeat the time selection" : "Skip Selection: play around the time selection to hear a cut before you make it";
    return `${what}${on ? " (on)" : ""}${hasSelection ? "" : ". Make a time selection to use it."}`;
  };

  let tp = $state<TransportState | null>(null);
  $effect(() =>
    transport.subscribe((t) => {
      tp = t;
    }),
  );
  let rec = $state<RecordingState>({ active: false, seconds: 0, peak: 0 });
  $effect(() =>
    recording.subscribe((r) => {
      rec = r;
    }),
  );
  let ed = $state<EditorState>(editor.current());
  $effect(() =>
    editor.subscribe((s) => {
      ed = s;
    }),
  );

  /** Stop ends a recording in progress as well as playback. */
  function stopAll() {
    if (rec.active) recordControl.toggle?.();
    else void transport.stop();
  }

  const tip = (label: string, id?: string) => {
    const k = id ? shortcutFor(id) : undefined;
    return k ? `${label} (${k})` : label;
  };
  const clock = $derived(formatIn(playhead, rate, ed.timeFormat));

  // Click the clock to type a time and press Enter to move the playhead there. Right-click it to pick the format.
  let editing = $state(false);
  let draft = $state("");
  let bad = $state(false);
  let clockMenu = $state<{ x: number; y: number } | null>(null);

  function startEdit() {
    if (idle) return;
    draft = clock;
    bad = false;
    editing = true;
  }
  function commitEdit() {
    const at = parseTime(draft, rate, ed.timeFormat, settings.current.timecodeFps);
    if (at === null) {
      bad = true;
      return;
    }
    editing = false;
    void transport.seek(Math.max(0, Math.min(end, at)));
  }
  function editKey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Enter") commitEdit();
    else if (e.key === "Escape") editing = false;
    else bad = false;
  }
  /** Focus the field and select what is in it, so typing replaces the time. */
  function focusAll(el: HTMLInputElement) {
    el.focus();
    el.select();
  }
  const FORMATS = [
    ["time", "Minutes and seconds"],
    ["seconds", "Seconds"],
    ["bars", "Bars and beats"],
    ["samples", "Samples"],
    ["timecode", "Timecode"],
  ] as const;
  const clockItems = $derived<ContextItem[]>(
    FORMATS.map(([f, label]) => ({ kind: "item", label, checked: ed.timeFormat === f, run: () => editor.setTimeFormat(f) })),
  );

  /** Rewind and fast forward step 5 seconds, 1 with Shift. */
  function nudge(e: MouseEvent, dir: -1 | 1) {
    const step = (e.shiftKey ? 1 : 5) * rate;
    void transport.seek(Math.max(0, Math.min(end, playhead + dir * step)));
  }
</script>

<div class="bar">
  <div class="left">
  {#if editing}
    <input
      class="clock clock-edit"
      class:bad
      type="text"
      spellcheck="false"
      autocomplete="off"
      aria-label="Type a time and press Enter"
      title={bad ? "Not a time. Try 90 (seconds), 1:30 or 1:02:03.5. Escape cancels." : "Type a time and press Enter. Escape cancels."}
      bind:value={draft}
      use:focusAll
      onkeydown={editKey}
      onblur={() => (editing = false)}
    />
  {:else}
    <button
      type="button"
      class="clock"
      disabled={idle}
      title="Playhead position. Click to type a time and jump there. Right-click to change how the time is shown."
      onclick={startEdit}
      oncontextmenu={(e) => {
        e.preventDefault();
        clockMenu = { x: e.clientX, y: e.clientY };
      }}
    >
      {clock}
    </button>
  {/if}
  </div>

  <div class="transport" role="group" aria-label="Transport">
    <button type="button" class="tool" disabled={idle} title={tip("Stop", "multitrack.stop")} aria-label="Stop" onclick={stopAll}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="4" width="8" height="8" rx="1" fill="currentColor" /></svg>
    </button>
    <button
      type="button"
      class="tool play"
      disabled={idle}
      class:on={tp?.playing}
      title={tip(tp?.playing ? "Pause" : "Play", "multitrack.play-pause")}
      aria-label={tp?.playing ? "Pause" : "Play"}
      onclick={() => void transport.toggle()}
    >
      {#if tp?.playing}
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="3.5" width="3" height="9" rx="0.5" fill="currentColor" /><rect x="9" y="3.5" width="3" height="9" rx="0.5" fill="currentColor" /></svg>
      {:else}
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 3v10l8-5z" fill="currentColor" /></svg>
      {/if}
    </button>
    <span class="sep"></span>
    <button type="button" class="tool" disabled={idle} title="Go to Start" aria-label="Go to start" onclick={() => void transport.seek(0)}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3v10" stroke="currentColor" stroke-width="1.6" /><path d="M13 3.5v9L6 8z" fill="currentColor" /></svg>
    </button>
    <button type="button" class="tool" disabled={idle} title="Rewind 5 seconds (Shift: 1 second)" aria-label="Rewind" onclick={(e) => nudge(e, -1)}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 4v8L2.5 8zM14 4v8L8.5 8z" fill="currentColor" /></svg>
    </button>
    <button type="button" class="tool" disabled={idle} title="Fast Forward 5 seconds (Shift: 1 second)" aria-label="Fast forward" onclick={(e) => nudge(e, 1)}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 4v8l5.5-4zM8 4v8l5.5-4z" fill="currentColor" /></svg>
    </button>
    <button type="button" class="tool" disabled={idle} title="Go to End" aria-label="Go to end" onclick={() => void transport.seek(end)}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 3.5v9L10 8z" fill="currentColor" /><path d="M12.5 3v10" stroke="currentColor" stroke-width="1.6" /></svg>
    </button>
    <span class="sep"></span>
    <button
      type="button"
      class="tool rec"
      class:on={rec.active}
      title={rec.active ? "Stop Recording" : tip("Record: armed tracks record their inputs (in the Waveform editor, records into the file at the playhead)", "multitrack.record")}
      aria-label={rec.active ? "Stop recording" : "Record"}
      aria-pressed={rec.active}
      onclick={() => recordControl.toggle?.()}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="4.5" fill="currentColor" /></svg>
    </button>
    {#if rec.active}
      <span class="rec-time" aria-live="polite">REC {Math.floor(rec.seconds / 60)}:{String(Math.floor(rec.seconds % 60)).padStart(2, "0")}</span>
      <span class="rec-meter" aria-hidden="true"><span style:width="{Math.min(100, rec.peak * 100)}%" class:hot={rec.peak > 0.9}></span></span>
    {/if}
    <button
      type="button"
      class="tool"
      disabled={idle}
      class:on={ed.playMode === "loop"}
      title={modeTip("loop")}
      aria-label="Loop playback"
      aria-pressed={ed.playMode === "loop"}
      onclick={() => togglePlayMode("loop")}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6.5h7.5l-2-2M12 9.5H4.5l2 2" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
    </button>
    <button
      type="button"
      class="tool"
      disabled={idle}
      class:on={ed.playMode === "skip"}
      title={modeTip("skip")}
      aria-label="Skip selection"
      aria-pressed={ed.playMode === "skip"}
      onclick={() => togglePlayMode("skip")}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.5v9M10 3.5v9" stroke="currentColor" stroke-width="1" stroke-dasharray="1.5 1.5" /><path d="M2 11c1.5-6 10.5-6 12 0" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M14 11l-2.2-.6M14 11l.5-2.2" stroke="currentColor" stroke-width="1.3" /></svg>
    </button>
    <span class="sep"></span>
    <span class="listen" class:active={soloSide($listenMute) !== null || $monoCheck} role="group" aria-label="Listening checks (the file and exports are not changed)" title="Listening checks. They change what you hear, never the file or an export.">
      <svg class="speaker" viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 6.5h2.4L8 3.8v8.4L4.9 9.5H2.5z" fill="currentColor" /><path d="M10.5 6c1 1.2 1 2.8 0 4M12.2 4.5c1.8 2 1.8 5 0 7" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" /></svg>
      <button type="button" class="tool lr" class:on={soloSide($listenMute) === "left"} disabled={(idle || mono) && soloSide($listenMute) !== "left"} title={mono ? "Listen to the left side: this audio has one channel, so there is no left side." : idle ? "Listen to the left side: nothing to play yet." : "Hear the left side only, on both speakers. Click again for both. Listening only: the file and exports are not changed."} aria-label="Listen to the left side only" aria-pressed={soloSide($listenMute) === "left"} onclick={() => void listenMute.solo("left").catch(() => {})}>L</button>
      <button type="button" class="tool lr" class:on={soloSide($listenMute) === "right"} disabled={(idle || mono) && soloSide($listenMute) !== "right"} title={mono ? "Listen to the right side: this audio has one channel, so there is no right side." : idle ? "Listen to the right side: nothing to play yet." : "Hear the right side only, on both speakers. Click again for both. Listening only: the file and exports are not changed."} aria-label="Listen to the right side only" aria-pressed={soloSide($listenMute) === "right"} onclick={() => void listenMute.solo("right").catch(() => {})}>R</button>
      <button type="button" class="tool lr" class:on={$monoCheck} disabled={(idle || mono) && !$monoCheck} title={mono ? "Mono: this audio already has one channel." : idle ? "Mono: nothing to play yet." : "Mono: hear the mix folded to mono. Listening only: the file and exports are not changed."} aria-label="Mono" aria-pressed={$monoCheck} onclick={() => void monoCheck.toggle().catch(() => {})}>M</button>
    </span>
  </div>

  <div class="zoom" role="group" aria-label="Zoom">
    {#if amplitude}
      <button type="button" class="tool" disabled={idle} title="Zoom In Amplitude (Alt + mouse wheel)" aria-label="Zoom in amplitude" onclick={() => zoom("amp-in")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v12M5 5l3-3 3 3M5 11l3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.3" /></svg>
      </button>
      <button type="button" class="tool" disabled={idle} title="Zoom Out Amplitude (Alt + mouse wheel)" aria-label="Zoom out amplitude" onclick={() => zoom("amp-out")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2v12M5 2l3 3 3-3M5 14l3-3 3 3" fill="none" stroke="currentColor" stroke-width="1.3" /></svg>
      </button>
      <span class="sep"></span>
    {/if}
    {#if tracks}
      <button type="button" class="tool" disabled={idle} title="Taller Tracks" aria-label="Taller tracks" onclick={() => zoom("tracks-in")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="2.5" width="12" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.2" /><rect x="2" y="9" width="12" height="4.5" rx="1" fill="none" stroke="currentColor" stroke-width="1.2" /><path d="M8 3.8v2M7 4.8h2" stroke="currentColor" stroke-width="1.1" /></svg>
      </button>
      <button type="button" class="tool" disabled={idle} title="Shorter Tracks" aria-label="Shorter tracks" onclick={() => zoom("tracks-out")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="4" width="12" height="3" rx="1" fill="none" stroke="currentColor" stroke-width="1.2" /><rect x="2" y="9" width="12" height="3" rx="1" fill="none" stroke="currentColor" stroke-width="1.2" /></svg>
      </button>
      <span class="sep"></span>
    {/if}
    <button type="button" class="tool" disabled={idle} title={tip("Zoom In", "view.zoom-in")} aria-label="Zoom in" onclick={() => zoom("in")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5 7h4M7 5v4M10.5 10.5l3.5 3.5" stroke="currentColor" stroke-width="1.4" /></svg>
    </button>
    <button type="button" class="tool" disabled={idle} title={tip("Zoom Out", "view.zoom-out")} aria-label="Zoom out" onclick={() => zoom("out")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M5 7h4M10.5 10.5l3.5 3.5" stroke="currentColor" stroke-width="1.4" /></svg>
    </button>
    <button type="button" class="tool" title={tip("Zoom to Selection", "view.zoom-selection")} aria-label="Zoom to selection" disabled={idle || !hasSelection} onclick={() => zoom("selection")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3v10M14 3v10" stroke="currentColor" stroke-width="1.4" /><path d="M5 8h6M5 8l2-2M5 8l2 2M11 8l-2-2M11 8l-2 2" fill="none" stroke="currentColor" stroke-width="1.2" /></svg>
    </button>
    <button type="button" class="tool" disabled={idle} title={tip("Zoom Out Full", "view.zoom-session")} aria-label="Zoom out full" onclick={() => zoom("full")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 5V2h3M11 2h3v3M14 11v3h-3M5 14H2v-3" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
    </button>
  </div>
</div>

{#if clockMenu}
  <ContextMenu x={clockMenu.x} y={clockMenu.y} items={clockItems} onClose={() => (clockMenu = null)} />
{/if}

<style>
  /* The three groups sit in one row and wrap to a second when the panel is narrow, so the
     * clock never lands on top of the buttons. */
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 6px;
    align-items: center;
    justify-content: center;
    min-height: 32px;
    padding: 2px 8px;
    border-top: 1px solid var(--border);
    background: var(--surface-1);
  }

  .clock {
    flex: none;
    min-width: 128px;
    padding: 0 4px;
    border: 0;
    background: none;
    color: var(--value);
    font-family: var(--font-mono);
    font-size: 18px;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.02em;
    text-align: left;
  }

  .listen {
    display: inline-flex;
    gap: 2px;
    align-items: center;
    padding: 0 3px;
    border-radius: 3px;
  }
  .listen .speaker {
    width: 13px;
    height: 13px;
    margin-right: 2px;
    opacity: 0.55;
  }
  /* A mute or the mono fold is on: tint the group so it is not forgotten. */
  .listen.active {
    outline: 1px solid var(--warn, #d9a441);
  }
  .listen.active .speaker {
    opacity: 1;
    color: var(--warn, #d9a441);
  }
  .tool.lr:disabled {
    opacity: 0.35;
  }

  .clock-edit {
    width: 128px;
    box-sizing: border-box;
    outline: 1px solid var(--accent, #4a9eff);
    border-radius: 2px;
    background: var(--surface-0, #111);
  }
  .clock-edit.bad {
    outline-color: var(--danger, #e5534b);
  }
  .clock:disabled {
    opacity: 1;
    cursor: default;
  }

  .transport,
  .zoom {
    display: flex;
    gap: 2px;
    align-items: center;
  }

  .transport {
    flex: none;
  }

  .left {
    display: flex;
    flex: 1 1 0;
    gap: 8px;
    align-items: center;
    min-width: max-content;
  }

  .zoom {
    flex: 1 1 0;
    justify-content: flex-end;
    min-width: max-content;
  }

  .sep {
    width: 1px;
    height: 16px;
    margin: 0 4px;
    background: var(--border);
  }

  .tool {
    display: grid;
    place-items: center;
    width: 26px;
    height: 24px;
    border: 1px solid transparent;
    border-radius: 3px;
    background: none;
    color: var(--text-dim);
  }

  .tool svg {
    width: 14px;
    height: 14px;
  }

  .tool:hover:not(:disabled) {
    border-color: var(--border-strong);
    color: var(--text);
  }

  .tool:disabled {
    opacity: 0.35;
  }

  .tool.play.on {
    color: var(--clip-1);
  }

  .tool.on:not(.play) {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--text);
  }

  .tool.lr {
    font-size: 11px;
    font-weight: 600;
  }
  .tool.rec {
    color: var(--danger);
  }

  .tool.rec.on {
    border-color: var(--danger);
    background: color-mix(in srgb, var(--danger) 25%, transparent);
    animation: rec-blink 1s steps(2, start) infinite;
  }

  @keyframes rec-blink {
    to {
      background: transparent;
    }
  }

  .rec-time {
    margin-left: 4px;
    color: var(--danger);
    font-family: var(--font-mono);
    font-size: var(--font-size-small);
    white-space: nowrap;
  }

  .rec-meter {
    position: relative;
    width: 60px;
    height: 6px;
    margin-left: 4px;
    border-radius: 2px;
    background: var(--surface-0);
    overflow: hidden;
  }

  .rec-meter span {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--clip-1);
  }

  .rec-meter span.hot {
    background: var(--danger);
  }
</style>
