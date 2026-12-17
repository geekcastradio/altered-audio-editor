<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Help > About.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import logo from "../assets/logo-dark.png";
  import notices from "../assets/third-party.json";
  import { filterNotices, type Notice } from "./notices";

  interface Props {
    version: string | null;
    onClose: () => void;
  }

  const { version, onClose }: Props = $props();

  let showNotices = $state(false);
  let query = $state("");
  const all = notices as Notice[];
  const shown = $derived(filterNotices(all, query));
</script>

<Dialog title="About Altered Audio Editor" width={500} {onClose}>
  <div class="text">
    <img class="logo" src={logo} alt="" width="372" height="134" />
    <p class="version">Version {version ?? "unknown"}</p>
    <p>A free, open-source multitrack audio editor for podcasters and voiceover.</p>
    <p class="privacy">
      No account, no sign-in, no telemetry, no tracking. The app goes online only when you pick Help > Check for Updates or a link
      in the Help menu, or if you turn on the weekly update check (off by default). Your audio and sessions stay on your computer.
    </p>
    <p>Copyright (c) The GeekCast Radio Network, LLC.</p>
    <p class="fine">
      Licensed under the GNU General Public License v3.0 or later. This program comes with no warranty.
      You may redistribute it under the terms of that license.
    </p>
    <p class="fine">Not affiliated with or endorsed by Adobe.</p>
    {#if showNotices}
      <div class="notices">
        <p class="fine">
          Altered Audio Editor is built on these open-source libraries, each under its own licence. {all.length} are listed, including
          some used only on certain systems. Credit for code we adapted is in ATTRIBUTION.md in the source.
        </p>
        <input type="search" placeholder="Search by name or licence" aria-label="Search notices" bind:value={query} onkeydown={(e) => e.stopPropagation()} />
        <div class="list" role="list">
          {#each shown as n (n.kind + n.name + n.version)}
            <div class="item" role="listitem"><span class="nm">{n.name} {n.version}</span><span class="lic">{n.license}</span></div>
          {:else}
            <p class="fine">Nothing matches.</p>
          {/each}
        </div>
      </div>
    {/if}
  </div>
  {#snippet footer()}
    <button type="button" onclick={() => (showNotices = !showNotices)}>{showNotices ? "Hide open source notices" : "Open source notices"}</button>
    <button type="button" class="primary" onclick={onClose}>OK</button>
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
  .logo {
    display: block;
    width: 100%;
    height: auto;
    border-radius: 4px;
  }
  .version {
    color: var(--value);
  }
  .privacy {
    padding: 6px 8px;
    border-left: 2px solid var(--accent);
    background: var(--surface-1);
    color: var(--text-dim);
    font-size: var(--font-size-small);
  }
  .fine {
    color: var(--text-dim);
    font-size: var(--font-size-small);
  }
  .notices {
    display: grid;
    gap: 6px;
  }
  .list {
    max-height: 220px;
    overflow: auto;
    border: 1px solid var(--border, #444);
    border-radius: 4px;
  }
  .item {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 2px 8px;
    font-size: var(--font-size-small);
  }
  .lic {
    color: var(--text-dim);
    text-align: right;
  }
</style>
