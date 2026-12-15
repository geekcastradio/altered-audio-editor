// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

import { describe, expect, it } from "vitest";
import { setupLines } from "./setup-lines";

describe("setup lines", () => {
  it("keeps a Windows path whole in the JSON and the command", () => {
    const path = "C:\\Program Files\\Altered Audio Editor\\altered-audio-mcp.exe";
    const lines = setupLines(path);
    expect(lines.map((l) => l.client)).toEqual(["Claude Desktop", "Claude Code", "Gemini CLI", "LM Studio and other local programs"]);
    const parsed = JSON.parse(lines[0]!.text) as { mcpServers: Record<string, { command: string }> };
    expect(parsed.mcpServers["altered-audio-editor"]?.command).toBe(path);
    expect(lines[1]!.text).toBe(`claude mcp add altered-audio-editor -- "${path}"`);
  });
});
