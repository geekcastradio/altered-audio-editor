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
