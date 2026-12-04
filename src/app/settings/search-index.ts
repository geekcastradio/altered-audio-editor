// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import backup from "./BackupPage.svelte?raw";
import musicPage from "./MusicRemoverPage.svelte?raw";
import dialog from "./SettingsDialog.svelte?raw";
import { pageTexts } from "./search";

/** What each Settings page says, read once from the pages' own markup. */
export const SETTINGS_INDEX = pageTexts(dialog, { "Backup and Restore": backup, "Music Remover": musicPage });
