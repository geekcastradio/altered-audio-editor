// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import type { ContextItem } from "./ContextMenu.svelte";

/**
 * The top list of a right-click menu. With a search row and text typed, the rows above the search
 * row stay and what the search finds replaces the rows below it. With no text, the menu as it is.
 */
export function searchRows(items: readonly ContextItem[], query: string): readonly ContextItem[] {
  const at = items.findIndex((it) => it.kind === "search");
  const s = items[at];
  if (s?.kind !== "search" || !query.trim()) return items;
  const found = s.find(query.trim());
  const rows: readonly ContextItem[] = found.length ? found : [{ kind: "item", label: "No matches", disabled: true, run: () => {} }];
  return [...items.slice(0, at + 1), ...rows];
}
