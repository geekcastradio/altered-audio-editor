<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Effects > Loudness Match as a panel that stays open beside the session.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import LoudnessMatchDialog, { type MatchHandlers } from "../app/LoudnessMatchDialog.svelte";
  import { matchView } from "../app/match-view.svelte";

  const { handlers, onReady }: { handlers: MatchHandlers; onReady: () => void } = $props();

  // With the dialog closed the panel takes its own state up again.
  $effect(() => {
    if (matchView.now === null) untrack(onReady);
  });
</script>

{#if matchView.now?.inPanel}
  <LoudnessMatchDialog state={matchView.now} {...handlers} />
{:else}
  <p>Loudness Match is open in its dialog.</p>
{/if}

<style>
  p {
    padding: 8px;
    color: var(--text-dim);
  }
</style>
