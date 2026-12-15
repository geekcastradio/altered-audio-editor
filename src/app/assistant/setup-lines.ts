// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The lines a person pastes into an assistant program to connect it to the
 * editor. They name the companion program by its full path. None of them has
 * been tried against the real program yet; Settings says so.
 */

export interface SetupLine {
  client: string;
  where: string;
  text: string;
}

const NAME = "altered-audio-editor";

function json(path: string): string {
  return JSON.stringify({ mcpServers: { [NAME]: { command: path } } }, null, 2);
}

/** Quotes a path for a command line. A path has no quote marks of its own on Windows or Linux. */
function quoted(path: string): string {
  return `"${path}"`;
}

export function setupLines(path: string): SetupLine[] {
  return [
    { client: "Claude Desktop", where: "Add to claude_desktop_config.json (Settings > Developer > Edit Config), then restart it.", text: json(path) },
    { client: "Claude Code", where: "Run once in a terminal. Needs the claude command: the Claude Code desktop app does not add it. Install it with: irm https://claude.ai/install.ps1 | iex (PowerShell), then open a new terminal.", text: `claude mcp add ${NAME} -- ${quoted(path)}` },
    { client: "Gemini CLI", where: "Add to settings.json in your .gemini folder.", text: json(path) },
    { client: "LM Studio and other local programs", where: "Add to the program's MCP settings file (mcp.json in LM Studio).", text: json(path) },
  ];
}
