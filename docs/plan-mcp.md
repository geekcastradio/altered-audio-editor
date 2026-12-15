# Plan: MCP control (2026-12-15)

Project lead decision: build it, and let people connect the AI agent of their choice.

## What "their choice of agent" means

The Model Context Protocol is an open standard. Any client that can start a local program and talk to it over standard input and output can use the editor: Claude Desktop and Claude Code, Cursor, Codex, VS Code, Gemini CLI, and local-model apps such as LM Studio. We ship one small program, `altered-audio-mcp`, and the Help guide gives a copy-paste setup line for each common client. We do not build in any one vendor.

Supported clients (decided 2026-12-15): Claude (Desktop and Claude Code), Gemini (Gemini CLI) and local models (LM Studio and similar apps that start stdio servers). All three start a local program over stdio, so one transport covers them. ChatGPT is not a target: its custom connectors take remote HTTPS servers only, so it would need a tunnel that sends editor data over the internet. There is no HTTP mode and no tunnel support. Each client is marked tried or untried in the guide, and none is tried yet. The editor itself never talks to an agent, never holds a key and never makes a network call.

## Parts

1. **`altered-audio-mcp` (new crate, own small binary).** Speaks MCP over stdio. Holds no session data. For each tool call it asks the running editor and returns the answer. If the editor is not running or the bridge is off, every tool says so in plain words.
2. **The bridge (in the core).** A local pipe server: a named pipe on Windows, a Unix socket (mode 0600) on Linux and macOS. Never a network port. A random token is written to a file in the settings folder that only this user can read, and the companion sends it with each request. Off by default.
3. **The interface handler.** The session, selection and undo stack live in the interface, so the core forwards each request to the interface as an event and the interface answers through one command. This keeps one source of truth and makes every edit go through the same actions the menus use.
4. **Settings > Privacy (or a new Assistants page).** Two separate switches, both off: "Let an assistant read this session" and "Let an assistant make changes". Plain text says what each allows, that it stays on this computer, and that an assistant may send what it reads to its own service. A line shows whether a client is connected. A button copies the setup line.
5. **Installer.** The full installer offers a choice to leave the companion out (already decided 2026-12-05).

## Tools, in order

Read only (first PR set): `get_session` (name, rate, length, track list), `get_tracks`, `get_clips` (by track or range), `get_markers`, `get_selection_and_playhead`, `get_loudness` (the Check Loudness numbers for the session or a clip), `get_history` (the undo list), `list_actions` (names of menu actions that can be run).

Changes (second switch, later PRs): `add_marker`, `move_playhead`, `select`, `split_at_playhead`, `delete_clips`, `move_clip`, `set_track_gain`, `mute_solo`, `run_action` (a named menu action from an allow list), `undo`, `redo`. Export and anything that writes outside the session folder need a per-call confirmation inside the editor, not just the switch.

## Rules

- Every change is one undo step labelled "Assistant: ..." in History, so it can be undone.
- A change is refused while recording, and playback state is only changed by the transport tools.
- No tool opens files by path, deletes files, runs programs, or reaches the network. Paths in answers stay inside the session.
- The token file and pipe are per user. A request without the token is dropped.
- New dependency: a named pipe crate for Windows (`interprocess`, MIT or Apache-2.0). Licence checked and credited in `ATTRIBUTION.md` before it lands. The MCP framing itself is plain JSON-RPC lines and is written by us; no SDK is pulled in unless one passes the same check.

## Order of work

1. This plan and the decision entry (this PR).
2. Bridge in the core with the pipe, token and the two switches, plus a ping tool. Tests run on Linux with the Unix socket. Built 2026-12-15 (`src-tauri/src/mcp_bridge.rs`, Settings > MCP and Tools). The pipe uses the `interprocess` crate on both platforms (0BSD or Apache-2.0; the plan said MIT or Apache-2.0, which was wrong). The Windows pipe is compiled by CI only and not tried.
3. `altered-audio-mcp` with the stdio framing and the read-only tools; interface handler for them. Built 2026-12-15: the companion (`src-tauri/mcp`), an end-to-end test against the real bridge, and the interface handler (`src/app/assistant/read-tools.ts`). Release packaging of the companion is the last part of this step.
4. Setup lines in the guide and the connected indicator.
5. Change tools one group at a time, each with an undo test.

## Not tested here

Windows named pipes, and every real client. I can test the companion against a scripted client on Linux. Each named client needs trying on your PC; the guide will say which ones have been tried.

## Risks

- An assistant that can edit can also make a mess, so changes stay behind a second switch and one-step undo.
- What an assistant reads may leave the computer through the assistant's own service. The Settings text says so; we cannot control it.
- A session open in a dialog or during recording gives half answers. The handler answers "busy" then.
