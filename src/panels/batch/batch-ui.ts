// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * What Select All, Deselect and Remove do in the Batch Convert list. The panel keeps its own
 * selection, so it registers these while it is on screen and the Edit menu and shortcuts reach them.
 */
export interface BatchUi {
  selected(): number;
  total(): number;
  selectAll(): void;
  deselect(): void;
  remove(): void;
}

let current: BatchUi | null = null;

/** Registers the list's handlers. Returns a function that removes them. */
export function registerBatchUi(ui: BatchUi): () => void {
  current = ui;
  return () => {
    if (current === ui) current = null;
  };
}

export function batchUi(): BatchUi | null {
  return current;
}
