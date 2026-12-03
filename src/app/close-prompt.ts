// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Whether the close question also offers Save All and Don't Save Any. Those are for several
 * audio files with unsaved edits. A session on its own gets Save, Don't Save and Cancel.
 */
export function offerSaveAll(unsavedFiles: number): boolean {
  return unsavedFiles > 1;
}
