// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** One line of Help > About > Open source notices. */
export interface Notice {
  name: string;
  version: string;
  license: string;
  kind: "rust" | "npm";
}

/** The notices whose name or licence contains the search text, ignoring case. */
export function filterNotices(all: readonly Notice[], query: string): Notice[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...all];
  return all.filter((n) => n.name.toLowerCase().includes(q) || n.license.toLowerCase().includes(q));
}
