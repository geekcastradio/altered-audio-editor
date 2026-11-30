<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  A preset picker for an effect's window: a button that opens a search box over the presets in
  columns, instead of one long drop-down. Typing narrows the list (every word has to match, in any
  order), the arrow keys move through it, Enter picks the highlighted preset, Escape closes it.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { columnsFor, filterGroups, flatNames, keepHighlight, moveHighlight, type PickerGroup } from "./preset-picker";

  interface Props {
    groups: readonly PickerGroup[];
    /** The preset the effect shows now, if any. */
    value: string | null;
    /** What the button says when nothing is picked. */
    placeholder: string;
    /** The accessible name of the button. */
    label: string;
    onpick: (name: string) => void;
  }

  const { groups, value, placeholder, label, onpick }: Props = $props();

  const COLUMN_W = 190;
  let open = $state(false);
  let query = $state("");
  let hi = $state(0);
  let button = $state<HTMLButtonElement | null>(null);
  let pop = $state<HTMLDivElement | null>(null);
  let search = $state<HTMLInputElement | null>(null);
  let spot = $state({ left: 0, top: 0, width: COLUMN_W, maxHeight: 320 });

  const total = $derived(flatNames(groups).length);
  const shown = $derived(filterGroups(groups, query));
  const names = $derived(flatNames(shown));
  /** The column count follows the whole list, so the width does not jump while typing. */
  const cols = $derived(columnsFor(total));

  function place() {
    if (!button) return;
    const r = button.getBoundingClientRect();
    const width = Math.min(window.innerWidth - 8, Math.max(r.width, cols * COLUMN_W));
    const left = Math.max(4, Math.min(r.left, window.innerWidth - width - 4));
    const below = window.innerHeight - r.bottom - 8;
    const above = r.top - 8;
    // Open below unless there is clearly more room above.
    const down = below >= 220 || below >= above;
    const maxHeight = Math.max(160, Math.min(down ? below : above, 460));
    spot = { left, top: down ? r.bottom + 2 : Math.max(4, r.top - 2 - maxHeight), width, maxHeight };
  }

  async function show() {
    if (total === 0) return;
    query = "";
    place();
    open = true;
    const at = value === null ? -1 : flatNames(groups).indexOf(value);
    hi = at >= 0 ? at : 0;
    await tick();
    search?.focus();
    reveal();
  }

  function close(focusButton = true) {
    open = false;
    if (focusButton) button?.focus();
  }

  function pick(name: string) {
    close();
    onpick(name);
  }

  function reveal() {
    const list = pop?.querySelectorAll<HTMLElement>("[data-row]");
    list?.[hi]?.scrollIntoView({ block: "nearest" });
  }

  function onQuery() {
    hi = keepHighlight(names[hi] ?? null, names);
    // The list just changed, so look it up again from the new matches.
    hi = names.length === 0 ? -1 : Math.min(hi, names.length - 1);
    void tick().then(reveal);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      hi = moveHighlight(hi, e.key === "ArrowDown" ? 1 : -1, names.length);
      void tick().then(reveal);
    } else if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      const name = names[hi];
      if (name !== undefined) pick(name);
    } else if (e.key === "Tab") {
      close(false);
    }
  }

  function outside(e: PointerEvent) {
    if (!open) return;
    const t = e.target as Node | null;
    if (t && (pop?.contains(t) || button?.contains(t))) return;
    open = false;
  }

  const rowOf = (name: string) => names.indexOf(name);
</script>

<svelte:window onpointerdown={outside} onresize={() => open && place()} />

<button
  type="button"
  class="pick"
  bind:this={button}
  aria-label={label}
  aria-haspopup="listbox"
  aria-expanded={open}
  disabled={total === 0}
  title={total === 0 ? placeholder : "Search and pick a preset"}
  onclick={() => (open ? close() : void show())}
>
  <span class="cur" class:none={value === null}>{value ?? placeholder}</span>
  <span class="caret" aria-hidden="true">▾</span>
</button>

{#if open}
  <div class="pop" bind:this={pop} style="left:{spot.left}px;top:{spot.top}px;width:{spot.width}px;max-height:{spot.maxHeight}px">
    <input
      class="find"
      type="search"
      bind:this={search}
      bind:value={query}
      placeholder="Search {total} {total === 1 ? 'preset' : 'presets'}"
      aria-label="Search presets"
      autocomplete="off"
      spellcheck="false"
      oninput={onQuery}
      onkeydown={onKey}
    />
    <div class="list" role="listbox" aria-label={label} style="column-count:{cols}">
      {#each shown as g (g.label)}
        <div class="grp">
          {#if shown.length > 1}<div class="gl">{g.label}</div>{/if}
          {#each g.names as n (n)}
            {@const row = rowOf(n)}
            <button
              type="button"
              class="row"
              class:hi={row === hi}
              class:now={n === value}
              role="option"
              aria-selected={n === value}
              data-row
              onclick={() => pick(n)}
              onpointermove={() => (hi = row)}
            >
              {n}
            </button>
          {/each}
        </div>
      {:else}
        <div class="none">No preset matches "{query.trim()}".</div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .pick {
    display: flex;
    flex: 1 1 auto;
    min-width: 0;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    height: 22px;
    padding: 1px 6px;
    background: var(--surface-0);
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    color: var(--text);
    font: inherit;
    text-align: left;
  }
  .pick:disabled {
    opacity: 0.45;
  }
  .cur {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cur.none {
    color: var(--text-dim);
  }
  .caret {
    flex: none;
    color: var(--text-dim);
    font-size: 10px;
  }
  .pop {
    position: fixed;
    z-index: 6000;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    background: var(--surface-2);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    box-shadow: 0 8px 22px rgba(0, 0, 0, 0.6);
    color: var(--text);
  }
  .find {
    flex: none;
    box-sizing: border-box;
    width: calc(100% - 12px);
    height: 24px;
    margin: 6px;
    padding: 0 6px;
    background: var(--surface-0);
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    color: var(--text);
    font: inherit;
  }
  .list {
    overflow: auto;
    padding: 0 6px 6px;
    column-gap: 10px;
  }
  .grp {
    break-inside: avoid-column;
    margin-bottom: 6px;
  }
  .gl {
    padding: 2px 4px;
    color: var(--text-dim);
    font-size: 11px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .row {
    display: block;
    box-sizing: border-box;
    width: 100%;
    height: 22px;
    padding: 0 6px;
    overflow: hidden;
    background: none;
    border: 0;
    border-radius: 2px;
    color: inherit;
    font: inherit;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row.now {
    color: var(--accent);
  }
  .row.hi {
    background: var(--accent-dim);
    color: var(--text);
  }
  .none {
    padding: 8px 4px;
    color: var(--text-dim);
  }
</style>
