<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Clip > Remove Music: splits the selected clips, or recordings chosen from disk, into voice and
  music on this computer's graphics card, and keeps the part you choose. The model file is set up
  in Settings > Music Remover; the app itself never uses the network.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { FILE_FORMATS, SEPARATOR_MODELS, modelReady, type Engine, type FileFormat, type Keep, type Source } from "./music-remover";
  import type { RemoverStatus } from "./core";

  interface Props {
    /** How many selected clips can be split (0 when there is no session or nothing suitable is selected). */
    clips: number;
    /** The recordings chosen from disk. */
    files: string[];
    onPickFiles: () => void;
    status: RemoverStatus;
    onOpenSettings: () => void;
    /** The engine that will split the recordings. */
    engine: Engine;
    onEngine: (engine: Engine) => void;
    onRun: (source: Source, keep: Keep, format: FileFormat) => Promise<string>;
    onClose: () => void;
  }

  const { clips, files, onPickFiles, status, onOpenSettings, engine, onEngine, onRun, onClose }: Props = $props();

  // svelte-ignore state_referenced_locally
  let picked = $state<Source | null>(null);
  /** The clips when some are selected, otherwise files from disk, until the person picks. */
  const source = $derived<Source>(picked ?? (clips > 0 ? "clips" : "files"));
  let keep = $state<Keep>("voice");
  let format = $state<FileFormat>("flac");
  let busy = $state(false);
  let message = $state("");

  const ready = $derived(status.separator && modelReady(status, engine));
  const anyModel = $derived(status.model || status.mdxModel);
  const count = $derived(source === "clips" ? clips : files.length);

  async function run() {
    busy = true;
    message = "";
    try {
      message = await onRun(source, keep, format);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title="Remove Music" width={560} labelWidth={150} canClose={!busy} {onClose}>
  <p class="note">Splits recordings into voice and music, then keeps the part you pick. It runs on this computer's graphics card, so nothing is sent anywhere. Your original files are not changed. Long recordings take a few minutes, so try a short one first.</p>
  {#if !status.separator}
    <p class="advice">This build of the editor does not include the separator program, so Remove Music is not available in it.</p>
  {:else if !anyModel}
    <p class="advice">No model is set up yet. Add one in Settings > Music Remover, then come back here.</p>
    <div class="row buttons">
      <button type="button" class="primary" onclick={onOpenSettings}>Open Settings > Music Remover</button>
    </div>
  {:else}
    <label class="row">
      <span>Model</span>
      <select value={engine} disabled={busy} onchange={(e) => onEngine((e.currentTarget as HTMLSelectElement).value as Engine)}>
        {#each SEPARATOR_MODELS as m (m.id)}
          <option value={m.id}>{m.name}{modelReady(status, m.id as Engine) ? "" : " (needs its file)"}</option>
        {/each}
      </select>
    </label>
    {#if !modelReady(status, engine)}
      <p class="advice">This model has no file yet. Add it in <button type="button" class="link" onclick={onOpenSettings} disabled={busy}>Settings > Music Remover</button>, or pick another model.</p>
    {:else}
      <span class="note">Models and where they come from: <button type="button" class="link" onclick={onOpenSettings} disabled={busy}>Settings > Music Remover</button></span>
    {/if}
    <fieldset class="source" disabled={busy}>
      <legend>Split</legend>
      <label><input type="radio" name="rm-source" value="clips" checked={source === "clips"} disabled={clips === 0} onchange={() => (picked = "clips")} /> The selected clips in this session ({clips === 0 ? "none selected" : clips}) <span class="why">Each clip is swapped for a copy on the new file. One undo puts the originals back.</span></label>
      <label><input type="radio" name="rm-source" value="files" checked={source === "files"} onchange={() => (picked = "files")} /> Recordings from disk <span class="why">No session needed. Each result is a new file in a folder you pick.</span></label>
    </fieldset>
    <label class="row">
      <span>Keep</span>
      <select bind:value={keep} disabled={busy}>
        <option value="voice">The voice (takes the music out)</option>
        <option value="music">The music (takes the voice out)</option>
      </select>
    </label>
    {#if source === "files"}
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
        <button type="button" onclick={onPickFiles} disabled={busy}>Choose Recordings...</button>
      </div>
    {/if}
  {/if}
  {#if message}<p class="advice">{message}</p>{/if}
  {#snippet footer()}
    {#if busy}
      <span class="note">Working. Cancel on the progress card stops it.</span>
    {:else}
      <button type="button" onclick={onClose}>Close</button>
      <button type="button" class="primary" onclick={() => void run()} disabled={!ready || count === 0}>Remove Music</button>
    {/if}
  {/snippet}
</Dialog>

<style>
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
  .source {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 4px 8px 6px;
    border: 1px solid var(--border);
  }
  .why {
    color: var(--text-faint);
    font-style: italic;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
  }
</style>
