// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * The switch in Edit > Settings > General: start with the native interface, not this one. On until
 * somebody turns it off. It is kept in the preferences under one key, which the program reads before any window
 * exists (`src-tauri/src/ui_switch.rs`). To be removed with the web interface.
 */

/** The preference the start-up switch reads. */
export const NATIVE_UI_KEY = "experimental.native-ui";

/** Is the switch on? Anything but `false` counts as on. */
export function nativeUiOn(prefs: { raw(key: string): unknown }): boolean {
  return prefs.raw(NATIVE_UI_KEY) !== false;
}

/** The preference the Rust rule checks choice keeps (read by `src-tauri/src/twin_check.rs`). */
export const RUST_RULES_KEY = "experimental.rust-rules";

/** The saved choice. Anything else counts as off. */
export function rustRulesChoice(prefs: { raw(key: string): unknown }): "off" | "shadow" | "swap" {
  const v = prefs.raw(RUST_RULES_KEY);
  return v === "shadow" || v === "swap" ? v : "off";
}
