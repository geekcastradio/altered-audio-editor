// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import type { Library, LibraryItem } from "../app/core";

/** One copied item whose Network Library original has changed. */
export interface NetworkUpdate {
  /** The item in the show library, as it is now. */
  item: LibraryItem;
  /** The Network Library's current item. */
  latest: LibraryItem;
}

/**
 * Items in `lib` that were copied from the Network Library `net` and whose
 * original has since changed (a newer version, or different audio). Items from
 * another network library, items that no longer exist there, and items that
 * are already current are left out.
 */
export function networkUpdates(lib: Library, net: Library): NetworkUpdate[] {
  const latest = new Map<string, LibraryItem>();
  for (const it of net.items) if (it.origin) latest.set(it.origin.item, it);
  const out: NetworkUpdate[] = [];
  for (const item of lib.items) {
    const o = item.origin;
    if (!o || o.library !== net.id) continue;
    const now = latest.get(o.item);
    if (!now?.origin) continue;
    if (now.origin.version !== o.version || now.origin.hash !== o.hash) out.push({ item, latest: now });
  }
  return out;
}

/** How many copied items in each library have a newer version in the Network Library. Libraries with none are left out. */
export function networkUpdateCounts(libs: readonly Library[], net: Library): { name: string; count: number }[] {
  return libs
    .map((l) => ({ name: l.name, count: networkUpdates(l, net).length }))
    .filter((c) => c.count > 0);
}

/** The one-line notice for those counts, or null when nothing has changed. */
export function networkUpdateNotice(counts: readonly { name: string; count: number }[]): string | null {
  if (counts.length === 0) return null;
  const total = counts.reduce((n, c) => n + c.count, 0);
  const where = counts.length === 1 ? counts[0]!.name : `${counts.length} libraries`;
  return `${total} ${total === 1 ? "item" : "items"} in ${where} ${total === 1 ? "has" : "have"} a newer version in the Network Library. Nothing changes until you choose Update from Network Library in the Libraries panel.`;
}
