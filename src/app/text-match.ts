// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Search boxes match every word typed, in any order and in any of the fields: "depeche silence"
 * finds "Depeche Mode - Enjoy The Silence". Case is ignored. Empty text matches everything.
 */
export function matchesWords(query: string, ...fields: readonly string[]): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const text = fields.map((f) => f.toLowerCase());
  return words.every((w) => text.some((f) => f.includes(w)));
}
