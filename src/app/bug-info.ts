// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The last few errors the app showed, kept in memory so Help > Copy
 * Bug Report Details can put them (with their stack traces) on the clipboard for
 * a bug report. Nothing is stored or sent anywhere.
 */

export interface RecordedError {
  at: string;
  message: string;
  stack: string;
}

const KEEP = 20;
const STACK_LINES = 14;
const errors: RecordedError[] = [];
/** Every error since the app started, up to this many, for Help > Show Log. The bug report keeps only the newest `KEEP`. */
const LOG_KEEP = 300;
const logged: RecordedError[] = [];

/** Home folders in text become `<user>`, so a report does not carry the user's name. */
export function scrub(text: string): string {
  return text
    .replace(/[A-Za-z]:[\\/]+Users[\\/]+[^\\/\s:)]+/gi, "<user>")
    .replace(/\/(?:home|Users)\/[^/\s:)]+/g, "<user>");
}

export function recordError(e: unknown, now: Date = new Date()): void {
  const err = e instanceof Error ? e : null;
  const entry = {
    at: now.toISOString(),
    message: scrub(err ? err.message : String(e)),
    stack: scrub(err?.stack?.split("\n").slice(0, STACK_LINES).join("\n") ?? ""),
  };
  errors.push(entry);
  if (errors.length > KEEP) errors.shift();
  logged.push(entry);
  if (logged.length > LOG_KEEP) logged.shift();
}

/** Every error since the app started (newest last), for the log window. */
export function loggedErrors(): readonly RecordedError[] {
  return logged;
}

export function recordedErrors(): readonly RecordedError[] {
  return errors;
}

export interface BugInfoContext {
  appVersion: string;
  system: string;
  /** Which editor is showing, and whether audio plays. */
  state: string[];
  /** Plug-in effect ids in the open documents. */
  plugins: string[];
  /** Audio driver, device and buffer lines. Left out when empty. */
  audio?: string[];
  /** The startup timing log, one line per stage. Left out when empty. */
  startup?: string[];
}

export function bugInfoText(ctx: BugInfoContext, list: readonly RecordedError[] = errors): string {
  const out = [`Altered Audio Editor ${ctx.appVersion}`, scrub(ctx.system), ...ctx.state];
  if (ctx.audio?.length) out.push(...ctx.audio.map(scrub));
  out.push(ctx.plugins.length ? `Plug-ins in use: ${ctx.plugins.join(", ")}` : "Plug-ins in use: none");
  if (ctx.startup?.length) out.push("", "Startup timing:", ...ctx.startup.map(scrub));
  if (list.length === 0) {
    out.push("", "No errors recorded since the app started.");
  } else {
    out.push("", `Errors since the app started (newest last, ${list.length}):`);
    for (const e of list) out.push("", `[${e.at}] ${e.message}`, ...(e.stack ? [e.stack] : []));
  }
  return out.join("\n");
}
