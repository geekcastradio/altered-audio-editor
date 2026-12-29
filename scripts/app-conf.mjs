// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

/**
 * Writes app/tauri.conf.json, what the packager reads to make installers of the program without
 * the web view. It is made from src-tauri/tauri.conf.json, so the name, version, folder, uninstall
 * entry, file types, licences and update key are always the same as in the program people have now,
 * and the one replaces the other in place. Run it after anything changed that file (the release
 * steps add the separator there).
 *
 *   node scripts/app-conf.mjs
 */

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const c = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
/** Paths in the original are from src-tauri; these are from app. @param {string} p */
const from = (p) => (p.startsWith("../") ? p : `../src-tauri/${p}`);

// No page, so nothing to build and nothing to load.
c.build = {};
delete c.app;
const b = c.bundle;
b.icon = b.icon.map(from);
b.resources = Object.fromEntries(Object.entries(b.resources).map(([k, v]) => [from(k), v]));
b.resources["../native-ui/fonts/OFL.txt"] = "licenses/OFL-SourceSans3.txt";
b.macOS.entitlements = from(b.macOS.entitlements);
if (b.macOS.files) b.macOS.files = Object.fromEntries(Object.entries(b.macOS.files).map(([k, v]) => [k, from(v)]));
b.macOS.infoPlist = "../src-tauri/Info.plist";
// The web view's own installer is not fetched or run.
b.windows.webviewInstallMode = { type: "skip" };
writeFileSync(join(root, "app", "tauri.conf.json"), `${JSON.stringify(c, null, 2)}\n`);
console.log(`app/tauri.conf.json written for version ${c.version}.`);
