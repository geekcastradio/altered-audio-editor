<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Clip > Remove Music: splits the selected clips into voice and music on this computer's graphics
  card, and keeps the part you choose. The model file is downloaded by hand and picked here; the
  app itself never uses the network.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { FILE_FORMATS, SEPARATOR_MODELS, type FileFormat, type Keep } from "./music-remover";
  import type { RemoverStatus } from "./core";

  interface Props {
    /** How many selected clips can be split, or how many files are chosen. */
    clips: number;
    /** The chosen recordings in file mode; null when the dialog is for selected clips. */
    files?: string[] | null;
    onPickFiles?: () => void;
    status: RemoverStatus;
    onPickModel: () => Promise<string | null>;
    onOpenPage: () => void;
    onRun: (keep: Keep, format: FileFormat) => Promise<string>;
    onClose: () => void;
  }

  const { clips, files = null, onPickFiles, status, onPickModel, onOpenPage, onRun, onClose }: Props = $props();

  let keep = $state<Keep>("voice");
  let format = $state<FileFormat>("flac");
  let busy = $state(false);
  let message = $state("");

  async function pick() {
    const error = await onPickModel();
    if (error) message = error;
    else message = "";
  }

  async function run() {
    busy = true;
    message = "";
    try {
      message = await onRun(keep, format);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title={files ? "Remove Music from Files" : "Remove Music"} width={560} labelWidth={150} canClose={!busy} {onClose}>
  {#if files}
    <p class="note">Splits whole recordings into voice and music, one after another, and saves the part you pick as a new file in a folder you choose. A long episode is read into a very large temporary file first, which is the slow first step; FLAC output keeps the result about half the size of a WAV. It runs on this computer's graphics card, so nothing is sent anywhere. Your original files are not changed. A long episode takes a while, so try one short file first. The Cancel button on the progress card stops the whole list.</p>
  {:else}
    <p class="note">Splits the selected {clips === 1 ? "clip" : "clips"} into voice and music, then keeps the part you pick. It runs on this computer's graphics card, so nothing is sent anywhere. Each clip is split into a copy; your original files are not changed, and one undo puts them back. Long recordings take a few minutes. Try a short clip first.</p>
  {/if}
  {#if !status.separator}
    <p class="advice">This build of the editor does not include the separator program, so Remove Music is not available in it.</p>
  {:else}
    <div class="models" role="group" aria-label="Model">
      {#each SEPARATOR_MODELS as m (m.id)}
        <div class="model">
          <div class="head">
            <strong>{m.name}</strong>
            <span class="meta">{m.bundled ? "built in" : m.size}, splits into {m.makes}</span>
            <span class="state" class:ready={status.model}>{status.model ? "In place" : "Needs its file"}</span>
          </div>
          <p class="note">{m.about} {m.licence}</p>
          {#if !m.bundled}
            {#if !status.model}
              <p class="note">1) Open the download page and save {m.fileName}. 2) Choose that file here. The editor keeps a copy in {status.modelFolder}.</p>
            {/if}
            <div class="row buttons">
              {#if m.page}<button type="button" onclick={onOpenPage} title={m.page}>Open Download Page</button>{/if}
              <button type="button" class:primary={!status.model} onclick={() => void pick()} disabled={busy}>{status.model ? "Choose a Different File..." : "Choose Model File..."}</button>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
  {#if status.separator && status.model}
    <label class="row">
      <span>Keep</span>
      <select bind:value={keep} disabled={busy}>
        <option value="voice">The voice (takes the music out)</option>
        <option value="music">The music (takes the voice out)</option>
      </select>
    </label>
    {#if files}
      <label class="row">
        <span>Save as</span>
        <select bind:value={format} disabled={busy}>
          {#each FILE_FORMATS as f (f.id)}
            <option value={f.id}>{f.label}</option>
          {/each}
        </select>
      </label>
      <div class="row buttons">
        <span class="note grow">{files.length === 0 ? "No recordings chosen yet." : `${files.length} ${files.length === 1 ? "recording" : "recordings"} chosen.`}</span>
        <button type="button" onclick={() => onPickFiles?.()} disabled={busy}>Choose Recordings...</button>
      </div>
    {/if}
  {/if}
  {#if message}<p class="advice">{message}</p>{/if}
  {#snippet footer()}
    {#if busy}
      <span class="note">Working. Cancel on the progress card stops it.</span>
    {:else}
      <button type="button" onclick={onClose}>Close</button>
      <button type="button" class="primary" onclick={() => void run()} disabled={!status.separator || !status.model || clips === 0}>Remove Music</button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .models {
    display: grid;
    gap: 6px;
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
  .buttons {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
  }
  .grow {
    flex: 1;
    align-self: center;
  }
</style>
