<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Pulls whole bins from the Network Library into the open library. Only items the
  library does not hold a copy of are added. Nothing is ticked until the person ticks it.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import type { LibraryItem } from "./core";
  import { pullItems, type PullChoice } from "../stores/network-library";

  interface Props {
    choices: PullChoice[];
    /** The name of the library the items will be copied into. */
    into: string;
    onDone: (items: LibraryItem[] | null) => void;
  }

  const { choices, into, onDone }: Props = $props();

  let picked = $state<Set<string>>(new Set());
  const items = $derived(pullItems(choices, picked));
  const usable = $derived(choices.filter((c) => c.fresh.length > 0));

  function toggle(id: string) {
    const next = new Set(picked);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    picked = next;
  }
</script>

<Dialog title="Pull from Network Library" width={460} onClose={() => onDone(null)}>
  {#if choices.length === 0}
    <p>The Network Library has no bins yet. Items can still be copied one at a time.</p>
  {:else if usable.length === 0}
    <p>{into} already has a copy of everything in the Network Library bins.</p>
  {:else}
    <p>Tick the bins to copy into {into}. Only items it does not have yet are added. Copies you already have are never replaced here, and nothing in your sessions changes.</p>
    <ul class="list">
      {#each choices as c (c.collection.id)}
        <li>
          <label class:none={c.fresh.length === 0}>
            <input type="checkbox" disabled={c.fresh.length === 0} checked={picked.has(c.collection.id)} onchange={() => toggle(c.collection.id)} />
            <span>{c.collection.name}</span>
            <span class="count">{c.fresh.length === 0 ? "nothing new" : `${c.fresh.length} new of ${c.total}`}</span>
          </label>
        </li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    <button type="button" onclick={() => onDone(null)}>{usable.length === 0 ? "Close" : "Cancel"}</button>
    {#if usable.length > 0}
      <button type="button" class="primary" disabled={items.length === 0} onclick={() => onDone(items)}>Copy {items.length || ""}</button>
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
  label.none {
    opacity: 0.55;
  }
  .count {
    margin-left: auto;
    color: var(--text-dim, #aaa);
    font-size: 12px;
  }
</style>
