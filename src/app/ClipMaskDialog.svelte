<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Clip > Mask to Frequency Range: the clip's Voice Chain acts only inside a box
  of time (seconds from the clip's start) and frequency (Hz). The rest of the
  clip plays untouched. The original file is never changed.
-->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { describeBox, maskBox, type MaskFields } from "../panels/editor/clip-mask";

  interface Props {
    clipName: string;
    /** Clip length in session samples, and the session rate. */
    length: number;
    rate: number;
    /** What the box starts as. */
    initial: MaskFields;
    /** True while the masked copy is being made. */
    busy?: boolean;
    onApply: (box: ReturnType<typeof maskBox>) => void;
    onClose: () => void;
  }

  const { clipName, length, rate, initial, busy = false, onApply, onClose }: Props = $props();
  // The dialog is made fresh each time it opens, so the starting box is read once.
  // svelte-ignore state_referenced_locally
  let start = $state(initial.startSeconds);
  // svelte-ignore state_referenced_locally
  let end = $state(initial.endSeconds);
  // svelte-ignore state_referenced_locally
  let low = $state(initial.lowHz);
  // svelte-ignore state_referenced_locally
  let high = $state(initial.highHz);
  const box = $derived(maskBox({ startSeconds: Number(start), endSeconds: Number(end), lowHz: Number(low), highHz: Number(high) }, length, rate));
  const apply = () => {
    if (!busy) onApply(box);
  };
</script>

<Dialog title="Mask to Frequency Range" width={420} {onClose} onEnter={apply} canClose={!busy}>
  <p class="note">{clipName}: the clip's Voice Chain will change the sound only inside this box.</p>
  <label class="row"><span>From (s)</span><input type="number" min="0" step="0.1" bind:value={start} /></label>
  <label class="row"><span>To (s)</span><input type="number" min="0" step="0.1" bind:value={end} /></label>
  <label class="row"><span>Low (Hz)</span><input type="number" min="0" step="10" bind:value={low} /></label>
  <label class="row"><span>High (Hz)</span><input type="number" min="0" step="10" bind:value={high} /></label>
  <p class="note">Box: {describeBox(box, rate)}</p>
  {#if busy}<p class="note" role="status">Rendering the masked sound...</p>{/if}
  {#snippet footer()}
    <button type="button" onclick={onClose} disabled={busy}>Cancel</button>
    <button type="button" class="primary" onclick={apply} disabled={busy}>Apply Mask</button>
  {/snippet}
</Dialog>
