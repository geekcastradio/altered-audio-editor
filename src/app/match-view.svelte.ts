// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import type { MatchBasis, MatchItem, MatchRow } from "./loudness-match";

/** What Loudness Match is set to and has measured. The dialog and the panel show the same one. */
export interface MatchState {
  /** It stands in the Loudness Match panel, not in the dialog. */
  inPanel: boolean;
  mode: "clips" | "tracks";
  items: MatchItem[];
  rows: MatchRow[] | null;
  progress: number | null;
  target: string;
  region: string;
  basis: MatchBasis;
  level: number;
  tolerance: number;
}

export const matchView = $state<{ now: MatchState | null }>({ now: null });
