// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/** Wording for File > Restore From Backup. The list itself comes from the Rust core. */

import type { SessionBackup } from "./core";

/** "Saved Oct 19, 2026 at 9:30 AM", "Before the version 1 upgrade ..." or "Before an earlier restore ...". */
export function backupLabel(b: SessionBackup, locale?: string): string {
  const [d, t] = b.when.split(" ");
  const date = new Date(`${d}T${t}`);
  const when = Number.isNaN(date.getTime())
    ? b.when
    : date.toLocaleString(locale, { year: "numeric", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  if (b.kind === "upgrade") return `Before the upgrade from version ${b.version ?? "?"}, ${when}`;
  if (b.kind === "restore") return `Replaced by an earlier restore, ${when}`;
  return `Saved ${when}`;
}

/** File size in plain words. */
export function backupSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${+(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

/** The note shown before a restore goes ahead. */
export function restoreWarning(name: string, unsaved: boolean): string {
  const keep = `The file "${name}" is kept in the Backups folder as a "before restore" copy first, so nothing is lost.`;
  return unsaved ? `${keep} Changes you have not saved are not part of that copy and will be lost.` : keep;
}
