<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Lists library items whose Network Library original has changed. Only the ticked
  ones are replaced. Nothing is ticked until the person ticks it.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import type { NetworkUpdate } from "../stores/network-library";

  interface Props {
    updates: NetworkUpdate[];
    onDone: (chosen: NetworkUpdate[] | null) => void;
  }

  const { updates, onDone }: Props = $props();

  let picked = $state<Set<string>>(new Set());
  const chosen = $derived(updates.filter((u) => picked.has(u.item.id)));

  function toggle(id: string) {
    const next = new Set(picked);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    picked = next;
  }
</script>

<Dialog title="Update from Network Library" width={460} onClose={() => onDone(null)}>
  {#if updates.length === 0}
    <p>Everything copied from the Network Library is up to date.</p>
  {:else}
    <p>These items have a newer version in the Network Library. Tick the ones to replace. Your copy is replaced in this library only, and Undo puts it back.</p>
    <ul class="list">
      {#each updates as u (u.item.id)}
        <li>
          <label>
            <input type="checkbox" checked={picked.has(u.item.id)} onchange={() => toggle(u.item.id)} />
            <span>{u.item.name}</span>
            <span class="ver">version {u.item.origin?.version} to {u.latest.origin?.version}</span>
          </label>
        </li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    <button type="button" onclick={() => onDone(null)}>{updates.length === 0 ? "Close" : "Cancel"}</button>
    {#if updates.length > 0}
      <button type="button" onclick={() => (picked = picked.size === updates.length ? new Set() : new Set(updates.map((u) => u.item.id)))}>{picked.size === updates.length ? "Clear" : "Select All"}</button>
      <button type="button" class="primary" disabled={chosen.length === 0} onclick={() => onDone(chosen)}>Update {chosen.length || ""}</button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .list {
    list-style: none;
    margin: 8px 0 0;
    padding: 0;
    max-height: 260px;
    overflow: auto;
  }
  label {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 3px 0;
  }
  .ver {
    margin-left: auto;
    color: var(--text-dim, #aaa);
    font-size: 12px;
  }
</style>
