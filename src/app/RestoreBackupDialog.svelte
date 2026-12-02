<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  File > Restore From Backup: the copies kept beside the open session, newest first. Picking one
  puts it in place of the session file. The file it replaces is kept as a before-restore copy.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import type { SessionBackup } from "./core";
  import { backupLabel, backupSize, restoreWarning } from "./session-backups";

  interface Props {
    name: string;
    backups: SessionBackup[];
    unsaved: boolean;
    onRestore: (b: SessionBackup) => Promise<void>;
    onClose: () => void;
  }

  const { name, backups, unsaved, onRestore, onClose }: Props = $props();

  let chosen = $state<string>("");
  $effect(() => {
    if (!chosen && backups[0]) chosen = backups[0].path;
  });
  let busy = $state(false);
  let message = $state("");

  async function run() {
    const b = backups.find((x) => x.path === chosen);
    if (!b) return;
    busy = true;
    message = "";
    try {
      await onRestore(b);
    } catch (e) {
      message = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title="Restore From Backup" width={560} canClose={!busy} {onClose}>
  <p class="note">Pick the copy of "{name}" to go back to. Copies are made each time you save.</p>
  <div class="list" role="radiogroup" aria-label="Backups">
    {#each backups as b (b.path)}
      <label class="item" class:on={chosen === b.path}>
        <input type="radio" name="backup" value={b.path} bind:group={chosen} disabled={busy} />
        <span class="what">{backupLabel(b)}</span>
        <span class="size">{backupSize(b.size)}</span>
      </label>
    {/each}
  </div>
  <p class="note">{restoreWarning(name, unsaved)}</p>
  {#if message}<p class="advice">{message}</p>{/if}
  {#snippet footer()}
    <button type="button" onclick={onClose} disabled={busy}>Cancel</button>
    <button type="button" class="primary" onclick={() => void run()} disabled={busy || !chosen}>Restore</button>
  {/snippet}
</Dialog>

<style>
  .list {
    display: flex;
    flex-direction: column;
    max-height: 280px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 4px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 8px;
    cursor: pointer;
  }
  .item.on {
    background: var(--surface-2);
  }
  .what {
    flex: 1;
  }
  .size {
    color: var(--text-faint);
    font-size: var(--font-size-small);
  }
  .advice {
    margin: 0;
    padding: 6px 8px;
    border-left: 2px solid var(--accent);
    background: var(--surface-1);
    font-size: var(--font-size-small);
  }
</style>
