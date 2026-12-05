<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- Copyright (c) The GeekCast Radio Network, LLC. -->
<!-- This file is part of Altered Audio Editor. -->

<script lang="ts">
  /**
   * Settings > Music Remover: the models Remove Music can run, what each one is and its licence,
   * and where its file goes. The model file is downloaded by hand and picked here; the app itself
   * never uses the network. Remove Music (Clip menu) only uses what is set up here.
   */
  import { onMount } from "svelte";
  import { musicRemoverPickModel, musicRemoverStatus, openLink, type RemoverStatus } from "../core";
  import { MODEL_PAGE, SEPARATOR_MODELS, modelReady, type Engine } from "../music-remover";
  import type { AppSettings } from "../../stores/settings";

  let status = $state<RemoverStatus | null>(null);
  let message = $state("");

  onMount(() => {
    void musicRemoverStatus().then(
      (s) => (status = s),
      (e) => (message = String(e)),
    );
  });

  /** The settings being edited; the dialog applies them when it is accepted. */
  const { app }: { app: AppSettings } = $props();

  function use(id: Engine) {
    app.musicRemoverEngine = id;
  }

  async function pick(id: Engine) {
    message = "";
    try {
      const s = await musicRemoverPickModel(id);
      if (s) status = s;
    } catch (e) {
      message = e instanceof Error ? e.message : String(e);
    }
  }

  function open(url: string) {
    void openLink(url).catch((e) => (message = String(e)));
  }
</script>

<div class="page">
  <p class="note">Remove Music (Clip menu) splits a recording into voice and music on this computer's graphics card. Nothing is sent anywhere. It needs a model file, which you download once by hand and add here. The editor keeps a copy in its own folder, so you can delete the download afterwards.</p>
  {#if status && !status.separator}
    <p class="advice">This build of the editor does not include the separator program, so Remove Music is not available in it.</p>
  {:else}
    {#each SEPARATOR_MODELS as m (m.id)}
      <div class="model">
        <div class="head">
          <strong>{m.name}</strong>
          <span class="meta">{m.bundled ? "built in" : m.size}, splits into {m.makes}</span>
          <span class="state" class:ready={status && modelReady(status, m.id as Engine)}>{status === null ? "Checking..." : modelReady(status, m.id as Engine) ? "In place" : "Needs its file"}</span>
        </div>
        <p class="note">{m.about} {m.licence}</p>
        {#if m.bundled && status?.mdxBundled}
          <p class="note">Built into this installer. Nothing to download.</p>
        {:else}
          {#if status && !modelReady(status, m.id as Engine)}
            <p class="note">1) {m.page ? "Open the download page and save" : "Get"} {m.fileName}. 2) Choose that file here. The editor keeps a copy in {status.modelFolder}.</p>
          {:else if status}
            <p class="note">The editor's copy is in {status.modelFolder}.</p>
          {/if}
          <div class="row">
            {#if m.page}<button type="button" onclick={() => open(m.page ?? MODEL_PAGE)} title={m.page}>Open Download Page</button>{/if}
            <button type="button" onclick={() => void pick(m.id as Engine)} disabled={status === null}>{status && modelReady(status, m.id as Engine) ? "Choose a Different File..." : "Choose Model File..."}</button>
          </div>
        {/if}
        <label class="use"><input type="radio" name="rm-engine" checked={app.musicRemoverEngine === m.id} onchange={() => use(m.id as Engine)} /> Use this model for Remove Music</label>
      </div>
    {/each}
  {/if}
  {#if message}<p class="advice">{message}</p>{/if}
</div>

<style>
  /* Same look as the other Settings pages. Those styles live in SettingsDialog and do not reach this component. */
  .page {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .note {
    margin: 0;
    color: var(--text-dim);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .model {
    display: grid;
    gap: 4px;
    padding: 6px 8px;
    border: 1px solid var(--border);
    background: var(--surface-1);
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    align-items: baseline;
  }
  .meta {
    color: var(--text-dim);
    font-size: var(--font-size-small);
  }
  .state {
    margin-left: auto;
    color: var(--text-faint);
    font-size: var(--font-size-small);
  }
  .use {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .state.ready {
    color: var(--accent);
  }
  .advice {
    margin: 0;
    padding: 6px 8px;
    border-left: 2px solid var(--accent);
    background: var(--surface-1);
    color: var(--text);
    font-size: var(--font-size-small);
    white-space: pre-line;
  }
</style>
