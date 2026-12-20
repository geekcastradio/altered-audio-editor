// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import type { Library, LibraryItem } from "../app/core";
import { twinShadow } from "../app/twin";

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
  const out = noticeTs(counts);
  twinShadow("network.notice", { counts }, out);
  return out;
}

function noticeTs(counts: readonly { name: string; count: number }[]): string | null {
  if (counts.length === 0) return null;
  const total = counts.reduce((n, c) => n + c.count, 0);
  const where = counts.length === 1 ? counts[0]!.name : `${counts.length} libraries`;
  return `${total} ${total === 1 ? "item" : "items"} in ${where} ${total === 1 ? "has" : "have"} a newer version in the Network Library. Nothing changes until you choose Update from Network Library in the Libraries panel.`;
}

/** One Network Library bin, with the items in it that the library does not hold a copy of yet. */
export interface PullChoice {
  collection: { id: string; name: string };
  /** Items in the bin, in bin order. */
  total: number;
  /** Items in the bin that `lib` has no copy of. Pulling adds only these. */
  fresh: LibraryItem[];
}

/**
 * What pulling each Network Library bin into `lib` would add. An item counts as
 * already there when `lib` holds a copy that came from it, whatever its version:
 * pulling never replaces a copy (Update from Network Library does that).
 */
export function pullChoices(lib: Library, net: Library): PullChoice[] {
  const have = new Set<string>();
  for (const it of lib.items) if (it.origin?.library === net.id) have.add(it.origin.item);
  const byId = new Map(net.items.map((i) => [i.id, i]));
  return net.collections.map((c) => {
    const items = c.items.map((id) => byId.get(id)).filter((i): i is LibraryItem => !!i);
    return {
      collection: { id: c.id, name: c.name },
      total: items.length,
      fresh: items.filter((i) => !have.has(i.origin?.item ?? i.id)),
    };
  });
}

/** The items to copy for the ticked bins, each once even if it sits in several. */
export function pullItems(choices: readonly PullChoice[], picked: ReadonlySet<string>): LibraryItem[] {
  const seen = new Set<string>();
  const out: LibraryItem[] = [];
  for (const c of choices) {
    if (!picked.has(c.collection.id)) continue;
    for (const it of c.fresh) if (!seen.has(it.id)) (seen.add(it.id), out.push(it));
  }
  return out;
}
