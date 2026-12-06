// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Web links shown in the Help menu. A null link shows its menu item
 * disabled until the page exists. The core only opens https links on
 * the hosts in `src-tauri/src/commands/links.rs`.
 *
 * These are the only places the app touches the web, and only when the
 * user picks them. There is no telemetry, update check or sign-in.
 */
export const LINKS = {
  website: "https://thegcrn.com/",
  /** Plugins page. Redirects to the GitHub repo until the page is live. */
  plugins: "https://thegcrn.com/aae-plugins/" as string | null,
  /** Optional support page (Help > Support Altered Audio Editor). Never shown anywhere else. */
  support: "https://paypal.me/scp21" as string | null,
  /** Source code and issues. */
  github: "https://github.com/geekcastradio/altered-audio-editor",
  /** Questions, ideas and show-and-tell on GitHub. */
  discussions: "https://github.com/geekcastradio/altered-audio-editor/discussions",
  releases: "https://github.com/geekcastradio/altered-audio-editor/releases/latest",
  /** Opens the bug form. */
  report: "https://github.com/geekcastradio/altered-audio-editor/issues/new/choose",
  /** The GCRN Community chat invite. */
  discord: "https://discord.gg/yAhcfmfevd",
  /** The Altered Audio Editor forum on the same Discord, for ideas and help with the editor. */
  discordForum: "https://discord.gg/5BaEzDbCrW",
  /** The Altered Audio Editor Discord server, for conversations about the editor. */
  discordAae: "https://discord.gg/kamefJd4fD",
  /** The project lead's book, Altered Audio: Podcasting Demystified. */
  book: "https://www.barnesandnoble.com/w/altered-audio-steve-phillips/1147888459",
} as const;
