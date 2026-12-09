<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Help > Check for Updates: a newer version was found. Nothing installs
  until Install and Restart is clicked.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { CHANGE_LABEL, parseChanges, plainNotes, type UpdateInfo } from "./update";

  interface Props {
    info: UpdateInfo;
    busy: boolean;
    onInstall: () => void;
    onPage: () => void;
    onClose: () => void;
  }

  const { info, busy, onInstall, onPage, onClose }: Props = $props();

  const changes = $derived(parseChanges(info.notes));
  let picked = $state(0);
  const shown = $derived(changes[Math.min(picked, changes.length - 1)]);
</script>

<Dialog title="Version {info.version} is available" width={720} canClose={!busy} {onClose}>
  <div class="text">
    <p class="version">You have version {info.current}.</p>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    {#if changes.length > 0}
      <div class="changes">
        <ul class="list" aria-label="What changed">
          {#each changes as c, i (i)}
            <li>
              <button type="button" class="item" class:on={i === picked} aria-current={i === picked ? "true" : undefined} onclick={() => (picked = i)} onfocus={() => (picked = i)}>
                <span class="tag {c.kind}">{CHANGE_LABEL[c.kind]}</span>
                <span class="line">{c.text}</span>
              </button>
            </li>
          {/each}
        </ul>
        {#if shown}
          <div class="detail {shown.kind}" aria-live="polite">
            <svg class="icon" viewBox="0 0 48 48" width="56" height="56" aria-hidden="true">
              {#if shown.kind === "fixed"}
                <path d="M30 8a10 10 0 0 0-9 14L8 35l5 5 13-13a10 10 0 0 0 14-9l-6 6-6-2-2-6z" />
              {:else if shown.kind === "added"}
                <path d="M24 6l5 12 13 1-10 9 3 13-11-7-11 7 3-13-10-9 13-1z" />
              {:else if shown.kind === "inside"}
                <circle cx="24" cy="24" r="7" />
                <path d="M24 6v6M24 36v6M6 24h6M36 24h6M11 11l4 4M33 33l4 4M37 11l-4 4M15 33l-4 4" />
              {:else}
                <path d="M8 18h26M28 10l8 8-8 8M40 32H14M20 24l-8 8 8 8" />
              {/if}
            </svg>
            <p class="what">{CHANGE_LABEL[shown.kind]}</p>
            <p class="full">{shown.text}</p>
          </div>
        {/if}
      </div>
    {:else if info.notes}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="notes" tabindex="0" aria-label="What changed">{plainNotes(info.notes)}</div>
    {/if}
    {#if info.canInstall}
      <p class="fine">Save your work first. The update downloads, installs and restarts the app. Unsaved sessions are offered a recovery copy, but saving is safer.</p>
    {:else}
      <p class="fine">This copy cannot update itself (the portable zip, or a system without installer updates). Download the new version from the releases page.</p>
    {/if}
  </div>
  {#snippet footer()}
    <button type="button" onclick={onClose} disabled={busy}>Later</button>
    <button type="button" onclick={onPage} disabled={busy}>Release Page</button>
    {#if info.canInstall}
      <button type="button" class="primary" onclick={onInstall} disabled={busy}>{busy ? "Installing..." : "Install and Restart"}</button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .text {
    display: grid;
    gap: 8px;
    user-select: text;
  }
  .text p {
    margin: 0;
    line-height: 1.45;
  }
  .version {
    color: var(--value);
  }
  .notes {
    max-height: 200px;
    overflow: auto;
    padding: 6px 8px;
    border-left: 2px solid var(--accent);
    background: var(--surface-1);
    white-space: pre-wrap;
  }
  .changes {
    display: grid;
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
    gap: 10px;
    min-width: 0;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 260px;
    overflow-y: auto;
    overflow-x: hidden;
    border: 1px solid var(--border);
    background: var(--surface-1);
  }
  .item {
    display: grid;
    grid-template-columns: 70px minmax(0, 1fr);
    gap: 8px;
    align-items: start;
    width: 100%;
    /* The shared dialog button is a fixed 26px; a row of wrapped text needs its own height. */
    height: auto;
    padding: 5px 8px;
    border: 0;
    border-radius: 0;
    border-left: 2px solid transparent;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .item:hover {
    background: var(--surface-2);
  }
  .item.on {
    background: var(--surface-2);
    border-left-color: var(--accent);
  }
  .item:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .tag {
    font-size: var(--font-size-small);
    color: var(--text-dim);
  }
  .line {
    overflow-wrap: anywhere;
  }
  .detail {
    display: grid;
    align-content: start;
    justify-items: center;
    gap: 6px;
    padding: 12px 10px;
    border: 1px solid var(--border);
    background: var(--surface-1);
    text-align: center;
    max-height: 260px;
    overflow-y: auto;
    overflow-x: hidden;
    min-width: 0;
  }
  .icon {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .detail.fixed .icon,
  .detail.added .icon {
    fill: color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .what {
    color: var(--value);
    font-weight: 600;
  }
  .full {
    text-align: left;
    overflow-wrap: anywhere;
  }
  .fine {
    color: var(--text-dim);
    font-size: var(--font-size-small);
  }
</style>
